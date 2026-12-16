//! The files `._x` of FAT and exFAT, which hold the marks of `x` (its extended attributes): the system copies, moves and
//! removes one with its `x`, and takes one that lies alone for a leftover, removing it once `x` is made: as in Finder,
//! that is left to the system (the user's decision). A `._x` that holds no marks is a file of the user's that only has
//! such a name. Measured on macOS 27.2 (plan 022, 01/02).

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::fd::BorrowedFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::same_disk::SameDisk;
use commander_core::{
    NameSet, REPORT_FAILED_BESIDE_SIDECAR, REPORT_SKIPPED_SIDECAR, Text, TextArg, VolumeFacts, Volumes, core_text,
    file_holds_marks, fold_name, is_beside_its_file,
};
use rustix::fs::{AtFlags, Mode, OFlags, openat, statat};
use rustix::io::Errno;

/// Why a name is not made on a volume with `._` files. A `._x` that lies alone is in the way of no name: the system
/// removes it, or takes it for the marks of `x`, once `x` is made, as in Finder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Clash {
    /// The name is `._x`, and `x` is there: it would turn into its marks.
    Of {
        /// The name of `x`, as it is there.
        of: OsString,
    },
}

impl Clash {
    /// What a report says of the item `name` that was not made.
    pub(crate) fn text(&self, name: &str) -> Text {
        match self {
            Clash::Of { of } => core_text(REPORT_SKIPPED_SIDECAR)
                .with("name", TextArg::Text(name.to_owned()))
                .with("of", TextArg::Text(of.to_string_lossy().into_owned())),
        }
    }
}

/// The rules of the names of files of marks are the core's, one place for the listing and the operations.
pub(crate) use commander_core::{
    is_sidecar_name as is_marks_name, sidecar_name_of as sidecar_of, sidecar_owner as owner_of,
};

/// What `name` would meet in the opened folder, looked at now; never through a link. A look that fails is an error.
/// Only a name `._x` is looked at, for its `x`.
pub(crate) fn clash(folder: BorrowedFd<'_>, name: &OsStr) -> io::Result<Option<Clash>> {
    let Some(of) = owner_of(name) else { return Ok(None) };
    Ok(is_at(folder, of)?.then(|| Clash::Of { of: of.to_os_string() }))
}

/// `clash` where the volume has `._` files (`sidecars`), as the system's error; nothing elsewhere.
pub(crate) fn clash_where(sidecars: bool, folder: BorrowedFd<'_>, name: &OsStr) -> Result<Option<Clash>, Errno> {
    if !sidecars {
        return Ok(None);
    }
    clash(folder, name).map_err(|error| Errno::from_io_error(&error).unwrap_or(Errno::IO))
}

/// Something is at `name` in the opened folder.
pub(crate) fn is_at(folder: BorrowedFd<'_>, name: &OsStr) -> Result<bool, Errno> {
    match statat(folder, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => Ok(true),
        Err(Errno::NOENT) => Ok(false),
        Err(errno) => Err(errno),
    }
}

/// Whether the file at `path` holds the marks of another one (`file_holds_marks`: a regular file alone is read); never
/// through a link, never waiting on a pipe.
pub(crate) fn holds_marks(path: &Path) -> bool {
    let flags = (OFlags::NOFOLLOW | OFlags::NONBLOCK).bits().cast_signed();
    File::options().read(true).custom_flags(flags).open(path).is_ok_and(|file| file_holds_marks(&file))
}

/// As `holds_marks`, of the file `name` in the opened folder.
pub(crate) fn holds_marks_at(folder: BorrowedFd<'_>, name: &OsStr) -> bool {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    openat(folder, name, flags, Mode::empty()).map(File::from).is_ok_and(|file| file_holds_marks(&file))
}

/// The names of one folder without each `._x` whose `x` is among them (case ignored, `fold_name`) and that
/// `holds_marks`.
pub(crate) fn without_sidecars(folder: &Path, names: Vec<OsString>) -> Vec<OsString> {
    let all = NameSet::new(names.iter().map(|name| name.to_string_lossy().into_owned()));
    let is_with_its_file = |name: &OsString| is_beside_its_file(name, &all) && holds_marks(&folder.join(name));
    names.into_iter().filter(|name| !is_with_its_file(name)).collect()
}

/// Of the items `paths`, each `._x` that `holds_marks` and whose `x` is one of them in the same folder (case ignored),
/// where that folder's volume has `._` files (`sidecars`), with that `x`: the system acts on it with its `x`, so it is
/// left out.
pub(crate) fn sidecar_items(paths: &[&Path], sidecars: impl Fn(&Path) -> bool) -> HashMap<PathBuf, PathBuf> {
    let all: HashMap<(&Path, String), &Path> = paths
        .iter()
        .filter_map(|path| {
            let folded = path.file_name().map(|name| fold_name(&name.to_string_lossy()));
            Some(((path.parent()?, folded?), *path))
        })
        .collect();
    let item_of = |path: &Path| {
        let (folder, of) = (path.parent()?, path.file_name().and_then(owner_of)?);
        let item = all.get(&(folder, fold_name(&of.to_string_lossy())))?;
        (sidecars(folder) && holds_marks(path)).then(|| item.to_path_buf())
    };
    paths.iter().filter_map(|path| Some((path.to_path_buf(), item_of(path)?))).collect()
}

/// Of `targets`, where items land in folders of a volume with `._` files, each `._x` whose `x` lands in the same folder
/// (case ignored) or is there now, with the name of `x`: it would turn into the marks of `x`.
pub(crate) fn sidecars_of_others(targets: &[&Path]) -> HashMap<PathBuf, OsString> {
    let landing: HashSet<(&Path, String)> = targets
        .iter()
        .filter_map(|path| path.parent().zip(path.file_name().map(|name| fold_name(&name.to_string_lossy()))))
        .collect();
    let mut met = HashMap::new();
    for target in targets {
        let (Some(folder), Some(of)) = (target.parent(), target.file_name().and_then(owner_of)) else { continue };
        let lands = landing.contains(&(folder, fold_name(&of.to_string_lossy())));
        if lands || std::fs::symlink_metadata(folder.join(of)).is_ok() {
            met.insert(target.to_path_buf(), of.to_os_string());
        }
    }
    met
}

/// The line of an item `x` at `path` that is left alone, as a file `._x` of its own is beside it (`own_file_beside`),
/// which the system would remove with `x`; `None` when there is none.
pub(crate) fn left_beside(path: &Path) -> Option<Text> {
    let (name, sidecar) = path.file_name().zip(own_file_beside(path))?;
    Some(
        core_text(REPORT_FAILED_BESIDE_SIDECAR)
            .with("name", TextArg::Text(name.to_string_lossy().into_owned()))
            .with("sidecar", TextArg::Text(sidecar.to_string_lossy().into_owned())),
    )
}

/// The name of the file `._x` beside `path` (`x`) that holds no marks: a file of its own, which the system would remove
/// with `x`. A name of marks has none.
pub(crate) fn own_file_beside(path: &Path) -> Option<OsString> {
    let name = path.file_name()?;
    if is_marks_name(name) {
        return None;
    }
    let sidecar = sidecar_of(name);
    let beside = path.with_file_name(&sidecar);
    (std::fs::symlink_metadata(&beside).is_ok() && !holds_marks(&beside)).then_some(sidecar)
}

/// Of `paths`, each `._x` whose `x` is one of them in the same folder (by the exact name, as `paired` takes them).
pub(crate) fn with_their_owners(paths: &[&Path]) -> HashSet<PathBuf> {
    let all: HashSet<&Path> = paths.iter().copied().collect();
    let has_its_owner = |path: &Path| {
        path.file_name().and_then(owner_of).is_some_and(|owner| all.contains(path.with_file_name(owner).as_path()))
    };
    paths.iter().filter(|path| has_its_owner(path)).map(|path| path.to_path_buf()).collect()
}

/// Where a `._x` goes in an order: beside its `x`, before it or after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Beside {
    /// Acted on first, it is never left to the system to remove with `x`.
    Before,
    /// Renamed within its volume, `x` takes it along: it is looked at once `x` went.
    After,
}

/// `items`, each `._x` whose `x` is one of them in the same folder (by the exact name) moved right beside its `x`, as
/// `beside` says of that `x`; every other item keeps its place.
pub(crate) fn paired<T>(items: Vec<T>, path: impl Fn(&T) -> &Path, beside: impl Fn(&T) -> Beside) -> Vec<T> {
    let at: HashMap<&Path, usize> = items.iter().enumerate().map(|(index, item)| (path(item), index)).collect();
    // For each item `x`, the position of its `._x`; and each such `._x`.
    let mut sidecar_of_owner: Vec<Option<usize>> = vec![None; items.len()];
    let mut is_paired = vec![false; items.len()];
    for (index, item) in items.iter().enumerate() {
        let Some(owner) = path(item).file_name().and_then(owner_of) else { continue };
        if let Some(&owner) = at.get(path(item).with_file_name(owner).as_path()) {
            sidecar_of_owner[owner] = Some(index);
            is_paired[index] = true;
        }
    }
    let sides: Vec<Beside> = items.iter().map(&beside).collect();
    let mut left: Vec<Option<T>> = items.into_iter().map(Some).collect();
    let mut ordered = Vec::with_capacity(left.len());
    for index in 0..left.len() {
        if is_paired[index] {
            continue;
        }
        let sidecar = sidecar_of_owner[index].and_then(|sidecar| left[sidecar].take());
        let item = left[index].take();
        match sides[index] {
            Beside::Before => ordered.extend(sidecar.into_iter().chain(item)),
            Beside::After => ordered.extend(item.into_iter().chain(sidecar)),
        }
    }
    ordered
}

/// Whether the volumes a run meets keep marks in `._` files (`Volumes::sidecars`), asked once per volume and kept: by
/// its device and the epoch the disks' table gives it, as the next disk may be given the same device number. A volume
/// that cannot be read is taken as one that has them, and is asked again next time: the looks are made. The lock is
/// held around the map alone, never across a call to the volumes.
#[derive(Debug, Default)]
pub(crate) struct SidecarVolumes(Mutex<HashMap<(u64, Option<u64>), bool>>);

impl SidecarVolumes {
    /// What `facts`, read already on `disk` (`SameDisk::read`), say of their volume.
    pub(crate) fn know(&self, disk: SameDisk, facts: &VolumeFacts) {
        self.known().insert(disk.key(), facts.sidecars);
    }

    /// Whether the volume of the folder `folder` has `._` files. A volume known already answers; else the device and
    /// the answer are read together, from one look at the folder, and kept under that device and its epoch: the epoch
    /// read before the look where the device is the same, so that an answer is never kept for a later mount.
    pub(crate) fn of(&self, volumes: &dyn Volumes, folder: &Path) -> bool {
        let before = volumes.device(folder).ok().map(|device| (device, volumes.epoch(device)));
        if let Some(sidecars) = before.and_then(|volume| self.known().get(&volume).copied()) {
            return sidecars;
        }
        let Ok((device, sidecars)) = volumes.sidecars(folder) else { return true };
        let volume = before.filter(|(known, _)| *known == device).unwrap_or_else(|| (device, volumes.epoch(device)));
        self.known().insert(volume, sidecars);
        sidecars
    }

    fn known(&self) -> MutexGuard<'_, HashMap<(u64, Option<u64>), bool>> {
        // What is kept is a list of answers: one that a panic left half written is still each a whole answer.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::fd::AsFd;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use commander_core::VolumeError;
    use commander_testing::FixtureTree;

    use super::*;

    fn names(names: &[&str]) -> Vec<OsString> {
        names.iter().map(OsString::from).collect()
    }

    fn marks() -> Vec<u8> {
        [&commander_core::SIDECAR_MARKS[..], b"the marks"].concat()
    }

    /// Volumes that tell the device of a folder alone as `device` says, and answer a whole look at it with `whole`,
    /// counting those looks. No device alone: a folder that can be written in but not read.
    struct Looked {
        device: Option<u64>,
        whole: Option<(u64, bool)>,
        asked: AtomicUsize,
        /// The epoch the disks' table gives every device; `None`, no table.
        epoch: Option<u64>,
    }

    impl Looked {
        fn new(device: Option<u64>, whole: Option<(u64, bool)>) -> Looked {
            Looked { device, whole, asked: AtomicUsize::new(0), epoch: None }
        }

        /// The same volumes, the disks' table giving every device `epoch`.
        fn of_epoch(self, epoch: u64) -> Looked {
            Looked { epoch: Some(epoch), ..self }
        }

        fn asked(&self) -> usize {
            self.asked.load(Ordering::SeqCst)
        }
    }

    impl Volumes for Looked {
        fn facts(&self, _path: &Path) -> Result<VolumeFacts, VolumeError> {
            Err(VolumeError::Unreadable)
        }

        fn sidecars(&self, _path: &Path) -> Result<(u64, bool), VolumeError> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.whole.ok_or(VolumeError::Unreadable)
        }

        fn device(&self, _path: &Path) -> Result<u64, VolumeError> {
            self.device.ok_or(VolumeError::Unreadable)
        }

        fn is_mounted_at(&self, _folder: &Path, _device: u64, _above: u64) -> bool {
            false
        }

        fn epoch(&self, _device: u64) -> Option<u64> {
            self.epoch
        }
    }

    mod negative {
        use std::os::unix::fs::PermissionsExt;

        use super::*;

        #[test]
        fn a_name_that_is_only_dots_has_no_owner() {
            for name in ["._", "._.", "._..", "x", ".x", "_x"] {
                assert_eq!(owner_of(OsStr::new(name)), None, "{name}");
            }
        }

        #[test]
        fn a_sidecar_of_a_sidecar_has_no_owner() {
            assert_eq!(owner_of(OsStr::new("._._x")), None);
        }

        #[test]
        fn a_file_without_marks_is_kept_in_the_list() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("x"), "x").unwrap();
            fs::write(tree.root().join("._x"), "a file of the user's").unwrap();
            fs::write(tree.root().join("._y"), [0x00, 0x05, 0x16]).unwrap();
            fs::write(tree.root().join("y"), "y").unwrap();

            let kept = without_sidecars(tree.root(), names(&["._x", "x", "._y", "y"]));

            assert_eq!(kept, names(&["._x", "x", "._y", "y"]));
        }

        #[test]
        fn a_pipe_named_as_a_sidecar_holds_no_marks_and_is_never_waited_on() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("x"), "x").unwrap();
            tree.fifo("._x").unwrap();
            let folder = File::open(tree.root()).unwrap();

            assert_eq!(without_sidecars(tree.root(), names(&["._x", "x"])), names(&["._x", "x"]));
            assert!(!holds_marks_at(folder.as_fd(), OsStr::new("._x")));
        }

        #[test]
        fn a_pipe_that_holds_the_bytes_of_marks_is_never_read() {
            use std::io::{Read as _, Write as _};

            let tree = FixtureTree::build(&[]).unwrap();
            let pipe = tree.fifo("._x").unwrap();
            // Held open for reading and writing, so the bytes wait in the pipe for whoever reads it.
            let mut held = File::options().read(true).write(true).open(&pipe).unwrap();
            held.write_all(&marks()).unwrap();
            let folder = File::open(tree.root()).unwrap();

            assert!(!holds_marks(&pipe));
            assert!(!holds_marks_at(folder.as_fd(), OsStr::new("._x")));
            let mut left = vec![0; marks().len()];
            held.read_exact(&mut left).unwrap();
            assert_eq!(left, marks());
        }

        #[test]
        fn a_sidecar_without_its_file_is_kept_in_the_list() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("._x"), marks()).unwrap();

            assert_eq!(without_sidecars(tree.root(), names(&["._x", "y"])), names(&["._x", "y"]));
        }

        #[test]
        fn a_folder_that_cannot_be_looked_at_is_an_error() {
            let tree = FixtureTree::build(&[]).unwrap();
            let shut = tree.root().join("shut");
            fs::create_dir(&shut).unwrap();
            let folder = File::open(&shut).unwrap();
            fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).unwrap();

            let looked = clash(folder.as_fd(), OsStr::new("._x"));
            fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).unwrap();

            assert_eq!(looked.unwrap_err().raw_os_error(), Some(Errno::ACCESS.raw_os_error()));
        }

        #[test]
        fn an_order_without_pairs_is_kept() {
            let items = ["b", "._a", "c/._b", "._._b"];

            assert_eq!(paired(items.to_vec(), |item| Path::new(item), |_| Beside::Before), items);
        }

        #[test]
        fn a_folder_that_cannot_be_looked_at_is_taken_for_one_with_sidecars() {
            let volumes = Looked::new(None, None);
            let known = SidecarVolumes::default();

            assert!(known.of(&volumes, Path::new("/box")));
            assert!(known.of(&volumes, Path::new("/box")));
            assert_eq!(volumes.asked(), 2);
        }

        #[test]
        fn an_answer_is_never_given_for_another_disk_mounted_on_the_same_device() {
            let first = Looked::new(Some(2), Some((2, false))).of_epoch(7);
            let next = Looked::new(Some(2), Some((2, true))).of_epoch(8);
            let known = SidecarVolumes::default();
            assert!(!known.of(&first, Path::new("/d")));

            assert!(known.of(&next, Path::new("/d")));
            assert_eq!(next.asked(), 1);
        }

        #[test]
        fn a_lone_sidecar_is_in_the_way_of_no_name() {
            // macOS removes it, or takes it for the marks of `x`, once `x` is made, as in Finder (the user's decision).
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("._x"), "alone").unwrap();
            let folder = File::open(tree.root()).unwrap();

            assert_eq!(clash(folder.as_fd(), OsStr::new("x")).unwrap(), None);
        }

        #[test]
        fn a_name_with_nothing_beside_it_clashes_with_nothing() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("._._x"), "x").unwrap();
            let folder = File::open(tree.root()).unwrap();

            for name in ["x", "._x", "._._x", "._"] {
                assert_eq!(clash(folder.as_fd(), OsStr::new(name)).unwrap(), None, "{name}");
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_sidecar_with_its_file_is_left_out() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("x"), "x").unwrap();
            fs::write(tree.root().join("._x"), marks()).unwrap();

            assert_eq!(without_sidecars(tree.root(), names(&["._x", "x", "y"])), names(&["x", "y"]));
        }

        #[test]
        fn the_case_of_the_name_is_ignored() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("._X.txt"), marks()).unwrap();

            assert_eq!(without_sidecars(tree.root(), names(&["._X.txt", "x.TXT"])), names(&["x.TXT"]));
        }

        #[test]
        fn a_name_of_marks_beside_its_file_is_told() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("y"), "y").unwrap();
            let folder = File::open(tree.root()).unwrap();

            assert_eq!(clash(folder.as_fd(), OsStr::new("._y")).unwrap(), Some(Clash::Of { of: "y".into() }));
        }

        #[test]
        fn a_sidecar_goes_right_before_or_after_its_file() {
            let items = vec!["b", "d/x", "a", "._b", "d/._x"];
            let beside = |item: &&str| if item.starts_with('d') { Beside::After } else { Beside::Before };

            assert_eq!(paired(items, |item| Path::new(item), beside), ["._b", "b", "d/x", "d/._x", "a"]);
        }

        #[test]
        fn a_folder_whose_device_cannot_be_told_alone_is_looked_at_whole() {
            let volumes = Looked::new(None, Some((1, false)));

            assert!(!SidecarVolumes::default().of(&volumes, Path::new("/box")));
        }

        #[test]
        fn an_answer_is_kept_under_the_device_it_was_read_from() {
            // Another volume was mounted over the folder between the two looks.
            let moved = Looked::new(Some(1), Some((2, false)));
            let on_two = Looked::new(Some(2), Some((2, true)));
            let known = SidecarVolumes::default();

            assert!(!known.of(&moved, Path::new("/d")));
            assert!(!known.of(&moved, Path::new("/d")));
            assert!(!known.of(&on_two, Path::new("/e")));
            assert_eq!((moved.asked(), on_two.asked()), (2, 0));
        }

        #[test]
        fn a_file_of_marks_is_told_by_its_first_bytes() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("._x"), marks()).unwrap();

            assert!(holds_marks(&tree.root().join("._x")));
        }
    }
}
