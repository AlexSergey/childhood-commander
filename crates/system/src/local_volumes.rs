//! The volumes of the real disk, read from the system once per call.

use std::ffi::CStr;
use std::fs::File;
use std::os::fd::AsFd;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use commander_core::{ByteSize, DestinationLimits, VolumeError, VolumeFacts, Volumes};
use rustix::fs::{Mode, OFlags, open};

/// `MNT_RDONLY` and `MNT_LOCAL` of `<sys/mount.h>`.
const MNT_RDONLY: u32 = 0x0000_0001;
const MNT_LOCAL: u32 = 0x0000_1000;

/// The real system's volumes: `fstat`, `fstatfs` and `pathconf` on the folder, opened without following a link.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalVolumes;

impl Volumes for LocalVolumes {
    fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError> {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW;
        let folder = File::from(open(path, flags, Mode::empty()).map_err(|_| VolumeError::Unreadable)?);
        let device = folder.metadata().map_err(|_| VolumeError::Unreadable)?.dev();
        let stat = rustix::fs::fstatfs(folder.as_fd()).map_err(|_| VolumeError::Unreadable)?;
        let file_system = file_system_name(&stat.f_fstypename);
        let read_only = stat.f_flags & MNT_RDONLY != 0;
        let free = stat.f_bavail.checked_mul(u64::from(stat.f_bsize)).map(ByteSize::new);
        let limits = commander_macos::path_limits(path).map_err(|_| VolumeError::Unreadable)?;
        Ok(VolumeFacts {
            device,
            read_only,
            clones: file_system == "apfs",
            trash: stat.f_flags & MNT_LOCAL != 0 && !read_only,
            free,
            limits: DestinationLimits::of(&file_system, limits.name_max, limits.case_sensitive, limits.file_size_bits),
            file_system,
        })
    }
}

/// The NUL-terminated `f_fstypename`, lossy.
fn file_system_name(raw: &[std::ffi::c_char]) -> String {
    let bytes: Vec<u8> = raw.iter().map(|byte| byte.to_ne_bytes()[0]).take_while(|byte| *byte != 0).collect();
    CStr::from_bytes_until_nul(&[bytes.as_slice(), &[0]].concat())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use commander_testing::{FixtureTree, Node};

    mod negative {
        use commander_core::{VolumeError, Volumes};

        use super::*;
        use crate::LocalVolumes;

        #[test]
        fn a_missing_path_is_unreadable() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert_eq!(LocalVolumes.facts(&tree.root().join("missing")), Err(VolumeError::Unreadable));
        }

        #[test]
        fn a_file_is_not_a_volume_folder() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();

            assert_eq!(LocalVolumes.facts(&tree.root().join("a.txt")), Err(VolumeError::Unreadable));
        }
    }

    mod positive {
        use commander_core::{CharacterRule, NameUnits, Volumes};

        use super::*;
        use crate::{LocalVolumes, SystemProbe, VolumeProbe};

        #[test]
        fn a_temporary_folder_is_apfs_and_clones() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            let facts = LocalVolumes.facts(tree.root()).unwrap();

            assert_eq!(facts.file_system, "apfs");
            assert!(!facts.read_only);
            assert!(facts.clones);
            assert!(facts.trash);
            assert_eq!(facts.limits.name_units, NameUnits::Utf8Bytes);
            assert_eq!(facts.limits.characters, CharacterRule::Unix);
            assert_eq!(facts.limits.name_max, 255);
        }

        #[test]
        fn the_device_is_the_probes() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            let facts = LocalVolumes.facts(tree.root()).unwrap();

            assert_eq!(Some(facts.device), SystemProbe.device(tree.root()));
        }
    }
}
