//! The volumes of the real disk, read from the system once per call.

use std::ffi::{CStr, OsStr};
use std::fmt;
use std::fs::{self, File};
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Arc;

use commander_core::{ByteSize, DestinationLimits, Disks, VolumeError, VolumeFacts, VolumeKeeps, Volumes};
use rustix::fs::{Mode, OFlags, open};
use rustix::io::Errno;

use crate::probe::{free_on, statfs_bytes};

/// `MNT_RDONLY` and `MNT_LOCAL` of `<sys/mount.h>`.
const MNT_RDONLY: u32 = 0x0000_0001;
const MNT_LOCAL: u32 = 0x0000_1000;

/// The real system's volumes: `fstat`, `fstatfs` and `pathconf` on the folder, opened without following a link; the
/// device alone by `lstat`; the epoch of a device from the disks' table in memory, where one is given.
#[derive(Clone, Default)]
pub struct LocalVolumes {
    disks: Option<Arc<dyn Disks>>,
}

impl LocalVolumes {
    /// The volumes, the epoch of each device told by `disks`.
    pub fn over(disks: Arc<dyn Disks>) -> LocalVolumes {
        LocalVolumes { disks: Some(disks) }
    }
}

impl fmt::Debug for LocalVolumes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalVolumes").field("disks", &self.disks.is_some()).finish()
    }
}

impl Volumes for LocalVolumes {
    /// By `lstat`: a folder that can be written in but not read has its device too; a link, a file or a path that is not
    /// there has none.
    fn device(&self, path: &Path) -> Result<u64, VolumeError> {
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.is_dir() => Ok(metadata.dev()),
            _ => Err(VolumeError::Unreadable),
        }
    }

    fn is_mounted_at(&self, folder: &Path, device: u64, above: u64) -> bool {
        is_mounted_at(folder, device, above)
    }

    /// From the disks' table, never the system; `None` without one.
    fn epoch(&self, device: u64) -> Option<u64> {
        self.disks.as_ref()?.epoch_of(device)
    }

    fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError> {
        let folder = open_folder(path)?;
        let device = folder.metadata().map_err(|_| VolumeError::Unreadable)?.dev();
        let stat = rustix::fs::fstatfs(folder.as_fd()).map_err(|_| VolumeError::Unreadable)?;
        let file_system = file_system_name(&stat.f_fstypename);
        let read_only = is_read_only(&stat);
        let statfs_free = statfs_bytes(stat.f_bavail, u64::from(stat.f_bsize));
        let total = statfs_bytes(stat.f_blocks, u64::from(stat.f_bsize));
        let free = free_on(path, statfs_free, total).map(ByteSize::new);
        let limits = commander_macos::path_limits(path).map_err(|_| VolumeError::Unreadable)?;
        let (keeps, sidecars) = kept_by(&file_system, limits.permissions, limits.extended_attributes);
        Ok(VolumeFacts {
            device,
            read_only,
            clones: file_system == "apfs",
            trash: stat.f_flags & MNT_LOCAL != 0 && !read_only,
            free,
            limits: DestinationLimits::of(&file_system, limits.name_max, limits.case_sensitive, limits.file_size_bits),
            keeps,
            sidecars,
            file_system,
        })
    }

    /// Both from the folder opened once: its device by `fstat`, the flag by one `fstatfs`, never its free space nor its
    /// limits. A folder that cannot be opened for reading, a link or a file is unreadable.
    fn read_only(&self, path: &Path) -> Result<(u64, bool), VolumeError> {
        let folder = open_folder(path)?;
        let device = folder.metadata().map_err(|_| VolumeError::Unreadable)?.dev();
        let stat = rustix::fs::fstatfs(folder.as_fd()).map_err(|_| VolumeError::Unreadable)?;
        Ok((device, is_read_only(&stat)))
    }

    /// Both from the folder opened once; a folder that can be written in but not read (a drop box) is asked by its
    /// path instead: its device from `lstat`, the answer by the same rule.
    fn sidecars(&self, path: &Path) -> Result<(u64, bool), VolumeError> {
        let folder = match open(path, FOLDER, Mode::empty()) {
            Ok(folder) => File::from(folder),
            Err(Errno::ACCESS) => return sidecars_by_path(path),
            Err(_) => return Err(VolumeError::Unreadable),
        };
        let device = folder.metadata().map_err(|_| VolumeError::Unreadable)?.dev();
        Ok((device, has_sidecars(commander_macos::keeps_extended_attributes(folder.as_fd()))))
    }
}

/// The one rule of `VolumeFacts::read_only`: the volume is mounted read only.
fn is_read_only(stat: &rustix::fs::StatFs) -> bool {
    stat.f_flags & MNT_RDONLY != 0
}

/// What a volume of `file_system` keeps, and whether it has `._` files, from what it says: no permissions only when
/// it says so, no `._` files only when it says it keeps extended attributes itself; dates to two seconds on `msdos`.
fn kept_by(file_system: &str, permissions: Option<bool>, extended_attributes: Option<bool>) -> (VolumeKeeps, bool) {
    let date_step = if file_system == "msdos" { 2 } else { 1 };
    (VolumeKeeps { permissions: permissions != Some(false), date_step }, has_sidecars(extended_attributes))
}

/// `Volumes::sidecars` of the folder `path` that cannot be opened for reading: its device from `lstat`, which follows
/// no link, then the volume asked by the path. A link, a file or a question that fails is unreadable.
fn sidecars_by_path(path: &Path) -> Result<(u64, bool), VolumeError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| VolumeError::Unreadable)?;
    if !metadata.is_dir() {
        return Err(VolumeError::Unreadable);
    }
    let extended_attributes =
        commander_macos::keeps_extended_attributes_at(path).map_err(|_| VolumeError::Unreadable)?;
    Ok((metadata.dev(), has_sidecars(extended_attributes)))
}

/// The one rule of `VolumeFacts::sidecars`: a volume has `._` files unless it says it keeps extended attributes itself;
/// one that does not say is taken for one that has them, so the looks for a lone `._x` are made.
pub(crate) fn has_sidecars(extended_attributes: Option<bool>) -> bool {
    extended_attributes != Some(true)
}

/// Whether another volume is mounted at `folder`, on `device`, in a folder on `above`: the devices differ and `folder`
/// is its volume's mount point, or that cannot be told. The system is asked only when the devices differ. The one rule
/// of a mount point, for the operations' walk (`Volumes::is_mounted_at`) and the local listing (`Entry::other_volume`).
pub(crate) fn is_mounted_at(folder: &Path, device: u64, above: u64) -> bool {
    device != above && is_its_mount_point(folder).unwrap_or(true)
}

/// Whether `folder` is the mount point of its volume, as `fstatfs` names it: one item with it, by device and inode. A
/// folder that the system joins to its sealed volume names the data volume's mount point, which is another item.
/// `None` when it cannot be told.
fn is_its_mount_point(folder: &Path) -> Option<bool> {
    let opened = open_folder(folder).ok()?;
    let held = opened.metadata().ok()?;
    let stat = rustix::fs::fstatfs(opened.as_fd()).ok()?;
    let point = fs::symlink_metadata(OsStr::from_bytes(&until_nul(&stat.f_mntonname))).ok()?;
    Some((held.dev(), held.ino()) == (point.dev(), point.ino()))
}

/// The bytes of a NUL-terminated name of the system.
pub(crate) fn until_nul(raw: &[std::ffi::c_char]) -> Vec<u8> {
    raw.iter().map(|byte| byte.to_ne_bytes()[0]).take_while(|byte| *byte != 0).collect()
}

/// How a folder of a volume is opened: for reading, never through a link.
const FOLDER: OFlags = OFlags::RDONLY.union(OFlags::DIRECTORY).union(OFlags::NOFOLLOW);

/// The folder `path`, opened without following a link.
fn open_folder(path: &Path) -> Result<File, VolumeError> {
    open(path, FOLDER, Mode::empty()).map(File::from).map_err(|_| VolumeError::Unreadable)
}

/// The NUL-terminated `f_fstypename`, lossy.
fn file_system_name(raw: &[std::ffi::c_char]) -> String {
    let bytes = until_nul(raw);
    CStr::from_bytes_until_nul(&[bytes.as_slice(), &[0]].concat())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use commander_testing::{FixtureTree, Node};

    /// A folder that can be written in and entered but not read (`0o300`, a drop box) while it is held: open again
    /// after, so that the tree can be removed.
    struct Closed(std::path::PathBuf);

    impl Closed {
        fn at(folder: &std::path::Path) -> Closed {
            set_mode(folder, 0o300);
            Closed(folder.to_path_buf())
        }
    }

    impl Drop for Closed {
        fn drop(&mut self) {
            set_mode(&self.0, 0o755);
        }
    }

    fn set_mode(folder: &std::path::Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    /// Disks that give the device number `n` the epoch `10 * n`.
    struct Numbered;

    impl commander_core::Disks for Numbered {
        fn list(&self) -> Vec<commander_core::DiskInfo> {
            Vec::new()
        }

        fn watch(&self, _: commander_core::DisksWatcher) {}

        fn act(
            &self,
            _: &commander_core::DiskId,
            _: commander_core::ZoneAct,
            _: &commander_core::CancelToken,
        ) -> Result<(), commander_core::DiskError> {
            Err(commander_core::DiskError::Unsupported)
        }

        fn act_if(
            &self,
            _: &commander_core::DiskId,
            _: commander_core::ZoneAct,
            _: &commander_core::CancelToken,
            _: &commander_core::DiskJudge<'_>,
        ) -> Result<(), commander_core::DiskError> {
            Err(commander_core::DiskError::Unsupported)
        }

        fn epoch_of(&self, device: u64) -> Option<u64> {
            Some(device * 10)
        }
    }

    mod negative {
        use commander_core::{VolumeError, VolumeKeeps, Volumes};

        use super::*;
        use crate::LocalVolumes;
        use crate::local_volumes::kept_by;

        #[test]
        fn without_the_disks_no_device_has_an_epoch() {
            assert_eq!(LocalVolumes::default().epoch(4), None);
        }

        #[test]
        fn a_missing_path_is_unreadable() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert_eq!(LocalVolumes::default().facts(&tree.root().join("missing")), Err(VolumeError::Unreadable));
        }

        #[test]
        fn a_missing_folder_has_no_device() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert_eq!(LocalVolumes::default().device(&tree.root().join("missing")), Err(VolumeError::Unreadable));
        }

        #[test]
        fn a_link_to_a_folder_has_no_device() {
            let tree = FixtureTree::build(&[Node::Folder("present"), Node::File("a.txt", 1)]).unwrap();
            std::os::unix::fs::symlink(tree.root().join("present"), tree.root().join("link")).unwrap();

            assert_eq!(LocalVolumes::default().device(&tree.root().join("link")), Err(VolumeError::Unreadable));
            assert_eq!(LocalVolumes::default().device(&tree.root().join("a.txt")), Err(VolumeError::Unreadable));
        }

        #[test]
        fn a_volume_that_does_not_say_is_taken_as_today() {
            for file_system in ["apfs", "msdos", "exfat", "smbfs"] {
                let step = if file_system == "msdos" { 2 } else { 1 };

                let (keeps, _) = kept_by(file_system, None, None);

                assert_eq!(keeps, VolumeKeeps { permissions: true, date_step: step }, "{file_system}");
            }
            let (keeps, sidecars) = kept_by("exfat", Some(false), Some(true));
            assert_eq!((keeps.permissions, sidecars), (false, false));
            let (keeps, sidecars) = kept_by("msdos", Some(true), Some(false));
            assert_eq!((keeps, sidecars), (VolumeKeeps { permissions: true, date_step: 2 }, true));
        }

        #[test]
        fn a_volume_that_does_not_say_whether_it_keeps_extended_attributes_has_sidecars() {
            for file_system in ["apfs", "msdos", "exfat", "smbfs"] {
                let (_, sidecars) = kept_by(file_system, None, None);

                assert!(sidecars, "{file_system}");
            }
        }

        #[test]
        fn a_folder_that_cannot_be_asked_is_taken_for_a_mounted_one() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert!(LocalVolumes::default().is_mounted_at(&tree.root().join("missing"), 1, 2));
        }

        #[test]
        fn a_folder_of_one_device_is_never_asked() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            // Asked, a missing folder would be taken for a mounted one.
            assert!(!LocalVolumes::default().is_mounted_at(&tree.root().join("missing"), 1, 1));
        }

        #[test]
        fn a_link_to_a_folder_that_cannot_be_read_is_not_followed() {
            let tree = FixtureTree::build(&[Node::Folder("box")]).unwrap();
            std::os::unix::fs::symlink(tree.root().join("box"), tree.root().join("link")).unwrap();
            let _open = Closed::at(&tree.root().join("box"));

            assert_eq!(LocalVolumes::default().sidecars(&tree.root().join("link")), Err(VolumeError::Unreadable));
        }

        #[test]
        fn a_file_is_not_a_volume_folder() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();

            assert_eq!(LocalVolumes::default().facts(&tree.root().join("a.txt")), Err(VolumeError::Unreadable));
            assert_eq!(LocalVolumes::default().sidecars(&tree.root().join("a.txt")), Err(VolumeError::Unreadable));
            assert_eq!(LocalVolumes::default().read_only(&tree.root().join("a.txt")), Err(VolumeError::Unreadable));
        }

        #[test]
        fn a_missing_folder_or_a_link_has_no_read_only_flag() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();
            std::os::unix::fs::symlink(tree.root().join("present"), tree.root().join("link")).unwrap();

            assert_eq!(LocalVolumes::default().read_only(&tree.root().join("missing")), Err(VolumeError::Unreadable));
            assert_eq!(LocalVolumes::default().read_only(&tree.root().join("link")), Err(VolumeError::Unreadable));
        }
    }

    mod positive {
        use std::ffi::OsStr;
        use std::fs;
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::MetadataExt;

        use std::sync::Arc;

        use commander_core::{CharacterRule, NameUnits, VolumeKeeps, Volumes};

        use super::*;
        use crate::LocalVolumes;

        #[test]
        fn the_epoch_of_a_device_is_the_disks() {
            let disks = Arc::new(Numbered);

            assert_eq!(LocalVolumes::over(disks).epoch(4), Some(40));
        }

        #[test]
        fn a_temporary_folder_is_apfs_and_clones() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            let facts = LocalVolumes::default().facts(tree.root()).unwrap();

            assert_eq!(facts.file_system, "apfs");
            assert!(!facts.read_only);
            assert!(facts.clones);
            assert!(facts.trash);
            assert_eq!(facts.limits.name_units, NameUnits::Utf8Bytes);
            assert_eq!(facts.limits.characters, CharacterRule::Unix);
            assert_eq!(facts.limits.name_max, 255);
        }

        #[test]
        fn a_temporary_folder_keeps_everything_to_the_second() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            let facts = LocalVolumes::default().facts(tree.root()).unwrap();

            assert_eq!(facts.keeps, VolumeKeeps::ALL);
            assert!(!facts.sidecars);
            assert_eq!(LocalVolumes::default().sidecars(tree.root()), Ok((facts.device, facts.sidecars)));
        }

        #[test]
        fn the_free_space_of_the_question_is_the_tabs() {
            use crate::probe::{free_from, free_on, space_of};

            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();
            let missing = tree.root().join("missing");

            for (free, total) in [(40, 100), (400, 100)] {
                let tab = space_of(None, free, total).free.get();

                assert_eq!(free_from(None, free, total), tab);
                assert_eq!(free_on(&missing, Some(free), Some(total)), Some(tab));
            }
        }

        #[test]
        fn a_folder_on_the_same_volume_is_no_mount_point() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();
            let folder = tree.root().join("present");
            let device = fs::symlink_metadata(&folder).unwrap().dev();

            // Other devices are given, so the system is asked.
            assert!(!LocalVolumes::default().is_mounted_at(&folder, device, device + 1));
            // The mount point of the tree's own volume.
            let stat = rustix::fs::statfs(tree.root()).unwrap();
            let point =
                std::path::PathBuf::from(OsStr::from_bytes(&crate::local_volumes::until_nul(&stat.f_mntonname)));
            let device = fs::symlink_metadata(&point).unwrap().dev();
            assert!(LocalVolumes::default().is_mounted_at(&point, device, device + 1));
        }

        #[test]
        fn a_folder_that_can_be_written_but_not_read_is_asked_by_its_path() {
            let tree = FixtureTree::build(&[Node::Folder("box")]).unwrap();
            let folder = tree.root().join("box");
            let device = fs::symlink_metadata(&folder).unwrap().dev();
            let _open = Closed::at(&folder);

            assert_eq!(LocalVolumes::default().sidecars(&folder), Ok((device, false)));
        }

        #[test]
        fn a_folder_that_can_be_written_but_not_read_has_its_device() {
            let tree = FixtureTree::build(&[Node::Folder("box")]).unwrap();
            let folder = tree.root().join("box");
            let device = fs::symlink_metadata(&folder).unwrap().dev();
            let _open = Closed::at(&folder);

            assert_eq!(LocalVolumes::default().device(&folder), Ok(device));
        }

        #[test]
        fn the_device_alone_is_the_one_of_the_folders_metadata() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert_eq!(LocalVolumes::default().device(tree.root()), Ok(fs::metadata(tree.root()).unwrap().dev()));
        }

        #[test]
        fn a_temporary_folder_is_writable_on_its_device() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert_eq!(
                LocalVolumes::default().read_only(tree.root()),
                Ok((fs::metadata(tree.root()).unwrap().dev(), false))
            );
        }

        #[test]
        fn the_device_is_the_one_of_the_folders_metadata() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            let facts = LocalVolumes::default().facts(tree.root()).unwrap();

            assert_eq!(facts.device, fs::metadata(tree.root()).unwrap().dev());
        }
    }
}
