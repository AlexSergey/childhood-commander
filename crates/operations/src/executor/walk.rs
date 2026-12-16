//! The plan's walk: what is at a path and below it, read without following a link and without opening a special.

use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use commander_core::{CancelToken, CoreKey, EntryKind, REPORT_FAILED_SPECIAL, REPORT_REFUSED_MOUNT_POINT, Volumes};
use rustix::fs::{Dir, FileType, Mode, OFlags, Stat, open};

use crate::deletion::Removal;
use crate::sidecar::{Beside, paired, without_sidecars};

/// What the walk found at one path, read with `symlink_metadata` (a link is an item, never followed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    /// Where it is.
    pub path: PathBuf,
    /// What it is.
    pub kind: FoundKind,
    /// A file's bytes; 0 for anything else.
    pub size: u64,
    /// Its device.
    pub device: u64,
    /// Its inode.
    pub inode: u64,
    /// When it was last written: seconds and nanoseconds. A folder's changes with its content.
    pub modified: (i64, i64),
}

/// What makes an item itself: its kind, device and inode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    kind: FoundKind,
    device: u64,
    inode: u64,
}

impl Identity {
    /// The identity of a folder on `device` with `inode`.
    pub(crate) fn folder(device: u64, inode: u64) -> Identity {
        Identity { kind: FoundKind::Folder, device, inode }
    }
}

impl Found {
    /// What makes this item itself.
    pub(crate) fn identity(&self) -> Identity {
        Identity { kind: self.kind, device: self.device, inode: self.inode }
    }

    /// What tells this item, as it was found.
    pub(crate) fn itself(&self) -> Itself {
        let Found { kind, size, device, inode, modified, .. } = *self;
        Itself { kind, device, inode, size, modified }
    }

    /// `self`, looked at at the place of `copy`, is that copy still: a file or a link by all that is known of it, a
    /// folder by its kind, device and inode alone.
    pub(crate) fn is_still(&self, copy: &Found) -> bool {
        let is_one = self.path == copy.path && self.identity() == copy.identity();
        is_one && (self.kind == FoundKind::Folder || self == copy)
    }
}

/// What tells one item, read in one call and never through a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Itself {
    kind: FoundKind,
    device: u64,
    inode: u64,
    /// As `Found::size`.
    size: u64,
    /// Seconds and nanoseconds.
    modified: (i64, i64),
}

impl Itself {
    /// What is at `path` now.
    pub(crate) fn at(path: &Path) -> io::Result<Itself> {
        Ok(Itself::of(&fs::symlink_metadata(path)?))
    }

    /// The item that `metadata` is of.
    pub(crate) fn of(metadata: &Metadata) -> Itself {
        let file_type = metadata.file_type();
        let kind = if file_type.is_symlink() {
            FoundKind::Link
        } else if file_type.is_dir() {
            FoundKind::Folder
        } else if file_type.is_file() {
            FoundKind::File
        } else {
            FoundKind::Special
        };
        Itself {
            kind,
            device: metadata.dev(),
            inode: metadata.ino(),
            size: if kind == FoundKind::File { metadata.len() } else { 0 },
            modified: (metadata.mtime(), metadata.mtime_nsec()),
        }
    }

    /// The item that `stat` is of, as `of` tells it.
    pub(crate) fn of_stat(stat: &Stat) -> Itself {
        let kind = match FileType::from_raw_mode(stat.st_mode) {
            FileType::Symlink => FoundKind::Link,
            FileType::Directory => FoundKind::Folder,
            FileType::RegularFile => FoundKind::File,
            _ => FoundKind::Special,
        };
        Itself {
            kind,
            device: device_of(stat),
            inode: stat.st_ino,
            size: if kind == FoundKind::File { stat.st_size.cast_unsigned() } else { 0 },
            modified: (stat.st_mtime, stat.st_mtime_nsec),
        }
    }

    /// What is at `path` now, if anything is.
    pub(crate) fn there(path: &Path) -> io::Result<Option<Itself>> {
        match Itself::at(path) {
            Ok(now) => Ok(Some(now)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub(crate) fn kind(&self) -> FoundKind {
        self.kind
    }

    pub(crate) fn identity(&self) -> Identity {
        Identity { kind: self.kind, device: self.device, inode: self.inode }
    }

    /// `self`, looked at right after a rename of our own, is `before`, looked at right before it. A folder's date is
    /// not compared: it changes with its content.
    pub(crate) fn is_renamed_from(&self, before: &Itself) -> bool {
        let is_dated = self.kind == FoundKind::Folder || self.modified == before.modified;
        let same_facts = (self.kind, self.size) == (before.kind, before.size) && is_dated;
        let is_empty_file = self.kind == FoundKind::File && self.size == 0;
        is_renamed(same_facts, self.identity() == before.identity(), is_empty_file)
    }

    /// The same item at the same place, as large as it was: a sync may have rounded its date.
    pub(crate) fn is_one_with(&self, other: &Itself) -> bool {
        self.identity() == other.identity() && self.size == other.size
    }

    /// This item, found at `path`.
    fn found_at(self, path: &Path) -> Found {
        let Itself { kind, device, inode, size, modified } = self;
        Found { path: path.to_path_buf(), kind, size, device, inode, modified }
    }
}

/// The device that `stat` is of, as one number with the one `Itself::at` gives.
pub(crate) fn device_of(stat: &Stat) -> u64 {
    i64::from(stat.st_dev).cast_unsigned()
}

/// The one rule of both executors. The kind, the size and the date are as they were (`same_facts`), and the inode too,
/// unless it is an empty file: FAT and exFAT give that one another inode at every rename.
pub(crate) fn is_renamed(same_facts: bool, same_inode: bool, is_empty_file: bool) -> bool {
    same_facts && (same_inode || is_empty_file)
}

/// What a rename of ours put at `path`, as it is there now. When that is not `before` any more, or cannot be looked at:
/// `before` at that path, which no later look equals unless it is that very item, so nothing goes on its word.
pub(crate) fn renamed_to(path: &Path, before: &Itself) -> Found {
    look(path).ok().filter(|now| now.itself().is_renamed_from(before)).unwrap_or_else(|| before.found_at(path))
}

/// What kind of entry the walk found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FoundKind {
    /// A regular file.
    File,
    /// A symbolic link.
    Link,
    /// A folder.
    Folder,
    /// A FIFO, a socket or a block or character device.
    Special,
    /// A folder at which another volume is mounted: never entered, never removed.
    Mounted,
}

impl FoundKind {
    /// How the deletion point removes a file or a link of this kind: a link as itself, anything else as a file.
    pub(crate) fn removal(self) -> Removal {
        if self == FoundKind::Link { Removal::Link } else { Removal::File }
    }

    /// The words of the report's line of an entry of this kind that no operation takes: a special file and another
    /// volume; `None` for any other.
    pub(crate) fn left_alone(self) -> Option<CoreKey> {
        match self {
            FoundKind::Special => Some(REPORT_FAILED_SPECIAL),
            FoundKind::Mounted => Some(REPORT_REFUSED_MOUNT_POINT),
            FoundKind::File | FoundKind::Link | FoundKind::Folder => None,
        }
    }

    /// The kind a question shows: a special file is shown as a file.
    pub(crate) fn entry_kind(self) -> EntryKind {
        match self {
            FoundKind::Folder | FoundKind::Mounted => EntryKind::Folder,
            FoundKind::Link => EntryKind::Link,
            FoundKind::File | FoundKind::Special => EntryKind::File,
        }
    }
}

/// Why a walk stopped.
#[derive(Debug)]
pub(crate) enum WalkError {
    /// The token was set between two entries.
    Cancelled,
    /// An entry or a folder could not be read.
    Io {
        /// Where.
        path: PathBuf,
        /// What failed.
        error: io::Error,
    },
}

/// One item, unwalked.
pub(crate) fn look(path: &Path) -> io::Result<Found> {
    Ok(Itself::at(path)?.found_at(path))
}

/// `root` and, for a folder, everything below it depth first (a folder before its content, names in byte order),
/// no link followed, a special never opened, a folder at which another volume is mounted (`volumes`, against the device
/// of the folder it is in, `root` too) listed as `Mounted` and never read; `cancel` checked between entries. A folder
/// is listed through a descriptor of it that is checked to be the folder looked at: one that another took the place of
/// since, as a volume mounted then, is listed as `Mounted` too. `sidecars`: the volume of `root`'s folder keeps marks
/// in `._` files; the names of each folder are then taken by `without_sidecars`, and a `._x` that is left, a file of
/// its own, comes right before its `x`, so that it is acted on first.
pub(crate) fn walk(
    root: &Path,
    volumes: &dyn Volumes,
    sidecars: bool,
    cancel: &CancelToken,
) -> Result<Vec<Found>, WalkError> {
    let mut found = Vec::new();
    // Each path with the device of the folder it is in; the root's is looked at with the root.
    let mut stack = vec![(root.to_path_buf(), None)];
    while let Some((path, above)) = stack.pop() {
        if cancel.is_cancelled() {
            return Err(WalkError::Cancelled);
        }
        let mut entry = look(&path).map_err(|error| WalkError::Io { path: path.clone(), error })?;
        if is_mounted_against(volumes, &entry, || above.or_else(|| device_above(&path))) {
            entry.kind = FoundKind::Mounted;
        }
        if entry.kind == FoundKind::Folder {
            match listed(&entry, sidecars).map_err(|error| WalkError::Io { path: path.clone(), error })? {
                Some(names) => {
                    stack.extend(names.into_iter().rev().map(|name| (path.join(name), Some(entry.device))));
                }
                None => entry.kind = FoundKind::Mounted,
            }
        }
        found.push(entry);
    }
    Ok(found)
}

/// The names in the folder `found` in the walk's order, read through `listed_as`; `None` when what is at its path is not
/// that folder any more.
fn listed(found: &Found, sidecars: bool) -> io::Result<Option<Vec<OsString>>> {
    let names = listed_as(&found.path, found.identity())?;
    Ok(names.map(|names| in_walk_order(&found.path, names, sidecars, Beside::Before)))
}

/// The names in the folder at `path`, read from the very descriptor of it that is checked by `fstat` to be `identity`,
/// opened as itself, never through a link; `None` when it is not that folder any more, as when a volume was mounted on
/// it since it was looked at.
pub(crate) fn listed_as(path: &Path, identity: Identity) -> io::Result<Option<Vec<OsString>>> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let folder = Dir::new(open(path, flags, Mode::empty())?)?;
    if Itself::of_stat(&folder.stat()?).identity() != identity {
        return Ok(None);
    }
    let mut names = Vec::new();
    for entry in folder {
        let name = entry?.file_name().to_bytes().to_vec();
        if !matches!(name.as_slice(), b"." | b"..") {
            names.push(OsString::from_vec(name));
        }
    }
    Ok(Some(names))
}

/// Whether another volume is mounted at `found`, a folder, against the folder it is in as that is now. What cannot be
/// told is one.
pub(crate) fn is_mounted(volumes: &dyn Volumes, found: &Found) -> bool {
    is_mounted_against(volumes, found, || device_above(&found.path))
}

/// Whether another volume is mounted at `found`, which lies in a folder on the device `above` gives (`None`: that
/// folder cannot be looked at, and what cannot be told is one). Only a folder can be one: `above` is asked of no other.
fn is_mounted_against(volumes: &dyn Volumes, found: &Found, above: impl FnOnce() -> Option<u64>) -> bool {
    match found.kind {
        FoundKind::Mounted => true,
        kind if can_be_mounted(kind.entry_kind()) => {
            above().is_none_or(|above| volumes.is_mounted_at(&found.path, found.device, above))
        }
        FoundKind::File | FoundKind::Link | FoundKind::Special | FoundKind::Folder => false,
    }
}

/// Whether another volume can be mounted at an item of `kind`: only at a folder.
pub(crate) fn can_be_mounted(kind: EntryKind) -> bool {
    kind == EntryKind::Folder
}

/// The device of the folder `item` is in, as it is now; `None` when it cannot be looked at.
pub(crate) fn device_above(item: &Path) -> Option<u64> {
    item.parent().and_then(|folder| look(folder).ok()).map(|folder| folder.device)
}

/// An entry on `device`, below an item whose folder is on `above`, lies on another disk, or that cannot be told: no
/// removal crosses into it.
pub(crate) fn crosses(device: u64, above: Option<u64>) -> bool {
    above != Some(device)
}

/// `found` is still what the plan saw: the same kind, device and inode.
pub(crate) fn unchanged(found: &Found) -> bool {
    look(&found.path).is_ok_and(|now| same_item(&now, found))
}

/// `now` is the item the plan saw: the same kind, device and inode.
pub(crate) fn same_item(now: &Found, planned: &Found) -> bool {
    now.identity() == planned.identity()
}

/// The names in `folder` in the walk's order: in byte order, and with `sidecars` by `without_sidecars`, each `._x`
/// that is left beside its `x` as `beside` says.
pub(crate) fn names_in(folder: &Path, sidecars: bool, beside: Beside) -> io::Result<Vec<OsString>> {
    Ok(in_walk_order(folder, children(folder)?, sidecars, beside))
}

/// The names `names` of `folder` in the walk's order, as `names_in` gives them.
pub(crate) fn in_walk_order(folder: &Path, names: Vec<OsString>, sidecars: bool, beside: Beside) -> Vec<OsString> {
    let mut names = if sidecars { without_sidecars(folder, names) } else { names };
    names.sort();
    if sidecars { paired(names, |name| Path::new(name), |_| beside) } else { names }
}

/// The names in a folder.
fn children(folder: &Path) -> io::Result<Vec<OsString>> {
    fs::read_dir(folder)?.map(|entry| Ok(entry?.file_name())).collect()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use commander_testing::{FakeVolumes, FixtureTree, Node};

    use super::*;

    fn relative(tree: &FixtureTree, found: &[Found]) -> Vec<(String, FoundKind)> {
        found
            .iter()
            .map(|entry| {
                let path = entry.path.strip_prefix(tree.root()).unwrap();
                (path.to_string_lossy().into_owned(), entry.kind)
            })
            .collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_link_is_an_item_never_followed() {
            let tree = FixtureTree::build(&[Node::File("outside/keep.txt", 1), Node::Folder("t")]).unwrap();
            symlink(tree.root().join("outside"), tree.root().join("t/out")).unwrap();

            let found = walk(&tree.root().join("t"), &FakeVolumes::new(), false, &CancelToken::new()).unwrap();

            assert_eq!(
                relative(&tree, &found),
                [("t".to_owned(), FoundKind::Folder), ("t/out".to_owned(), FoundKind::Link)]
            );
        }

        #[test]
        fn a_mounted_volume_is_listed_and_never_read() {
            let tree = FixtureTree::build(&[
                Node::File("t/m/secret.txt", 1),
                Node::File("t/a.txt", 1),
                Node::File("t/n/b", 1),
            ])
            .unwrap();
            let volumes = FakeVolumes::new().mounted(&tree.root().join("t/m"));
            // Read, it would fail the walk.
            fs::set_permissions(tree.root().join("t/m"), fs::Permissions::from_mode(0o000)).unwrap();

            let found = walk(&tree.root().join("t"), &volumes, false, &CancelToken::new());

            fs::set_permissions(tree.root().join("t/m"), fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(
                relative(&tree, &found.unwrap()),
                [
                    ("t".to_owned(), FoundKind::Folder),
                    ("t/a.txt".to_owned(), FoundKind::File),
                    ("t/m".to_owned(), FoundKind::Mounted),
                    ("t/n".to_owned(), FoundKind::Folder),
                    ("t/n/b".to_owned(), FoundKind::File),
                ]
            );
        }

        /// Volumes that, asked of the folder `at` of `tree`, put its folder `other` in its place and answer that none
        /// is mounted there: what is at `at` changes between the look and the listing, as a volume mounted then.
        struct MountedWhileAsked<'t> {
            tree: &'t FixtureTree,
            at: &'static str,
            other: &'static str,
        }

        impl Volumes for MountedWhileAsked<'_> {
            fn facts(&self, _path: &Path) -> Result<commander_core::VolumeFacts, commander_core::VolumeError> {
                Err(commander_core::VolumeError::Unreadable)
            }

            fn device(&self, _path: &Path) -> Result<u64, commander_core::VolumeError> {
                Err(commander_core::VolumeError::Unreadable)
            }

            fn is_mounted_at(&self, folder: &Path, _device: u64, _above: u64) -> bool {
                if folder == self.tree.root().join(self.at) {
                    self.tree.rename(self.at, "covered").unwrap();
                    self.tree.rename(self.other, self.at).unwrap();
                }
                false
            }
        }

        #[test]
        fn a_folder_that_changed_between_the_look_and_the_listing_is_never_listed() {
            let tree = FixtureTree::build(&[Node::Folder("t/m"), Node::File("other/intruder.txt", 1)]).unwrap();
            let volumes = MountedWhileAsked { tree: &tree, at: "t/m", other: "other" };

            let found = walk(&tree.root().join("t"), &volumes, false, &CancelToken::new()).unwrap();

            assert_eq!(
                relative(&tree, &found),
                [("t".to_owned(), FoundKind::Folder), ("t/m".to_owned(), FoundKind::Mounted)]
            );
        }

        #[test]
        fn an_item_that_is_a_mounted_volume_is_never_read() {
            let tree = FixtureTree::build(&[Node::File("t/secret.txt", 1)]).unwrap();
            let volumes = FakeVolumes::new().mounted(&tree.root().join("t"));

            let found = walk(&tree.root().join("t"), &volumes, false, &CancelToken::new()).unwrap();

            assert_eq!(relative(&tree, &found), [("t".to_owned(), FoundKind::Mounted)]);
            assert_eq!(look(&tree.root().join("t")).unwrap().kind, FoundKind::Folder);
        }

        #[test]
        fn an_entry_on_another_device_or_below_a_folder_not_read_crosses_into_another_disk() {
            assert!(crosses(2, Some(1)));
            assert!(crosses(1, None));
        }

        #[test]
        fn a_cancelled_walk_stops() {
            let tree = FixtureTree::build(&[Node::File("t/a.txt", 1)]).unwrap();
            let cancel = CancelToken::new();
            cancel.cancel();

            assert!(matches!(
                walk(&tree.root().join("t"), &FakeVolumes::new(), false, &cancel),
                Err(WalkError::Cancelled)
            ));
        }

        #[test]
        fn a_fifo_is_special() {
            let tree = FixtureTree::build(&[]).unwrap();
            let pipe = tree.fifo("pipe").unwrap();

            assert_eq!(look(&pipe).unwrap().kind, FoundKind::Special);
        }

        /// `a.txt` with `text`, as it is.
        fn itself(text: &str) -> Itself {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("a.txt"), text).unwrap();
            Itself::at(&tree.root().join("a.txt")).unwrap()
        }

        #[test]
        fn an_item_of_another_size_date_or_kind_is_not_the_one_renamed() {
            for before in [itself(""), itself("full")] {
                let (secs, nanos) = before.modified;
                for now in [
                    Itself { size: before.size + 1, ..before },
                    Itself { modified: (secs + 1, nanos), ..before },
                    Itself { modified: (secs, nanos + 1), ..before },
                    Itself { kind: FoundKind::Link, ..before },
                    Itself { kind: FoundKind::Special, ..before },
                ] {
                    assert!(!now.is_renamed_from(&before), "{now:?}");
                }
            }
        }

        #[test]
        fn a_full_file_with_another_inode_is_not_the_one_renamed() {
            let before = itself("full");

            assert!(!Itself { inode: before.inode + 1, ..before }.is_renamed_from(&before));
            assert!(!Itself { device: before.device + 1, ..before }.is_renamed_from(&before));
        }

        #[test]
        fn a_link_or_a_folder_with_another_inode_is_not_the_one_renamed() {
            for kind in [FoundKind::Link, FoundKind::Folder, FoundKind::Special] {
                let before = Itself { kind, ..itself("") };

                assert!(!Itself { inode: before.inode + 1, ..before }.is_renamed_from(&before), "{kind:?}");
            }
        }

        #[test]
        fn what_is_not_ours_after_a_rename_never_equals_a_later_look() {
            let tree =
                FixtureTree::build(&[Node::File("ours", 1), Node::File("his", 1), Node::Folder("shut")]).unwrap();
            let path = |name: &str| tree.root().join(name);
            let ours = Itself::at(&path("ours")).unwrap();

            let another = renamed_to(&path("his"), &ours);
            let nothing = renamed_to(&path("none"), &ours);
            fs::write(path("none"), "0").unwrap();
            fs::write(path("shut/his"), "0").unwrap();
            let mode = |mode| fs::set_permissions(path("shut"), fs::Permissions::from_mode(mode)).unwrap();
            mode(0o000);
            let unseen = renamed_to(&path("shut/his"), &ours);
            mode(0o755);

            for (kept, name) in [(another, "his"), (nothing, "none"), (unseen, "shut/his")] {
                assert_eq!((kept.itself(), kept.path.as_path()), (ours, path(name).as_path()));
                assert!(!look(&kept.path).unwrap().is_still(&kept), "{name}");
            }
        }

        #[test]
        fn a_file_or_a_link_of_another_date_is_not_still_itself() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();
            symlink("nowhere", tree.root().join("link")).unwrap();
            for name in ["a.txt", "link"] {
                let now = look(&tree.root().join(name)).unwrap();

                assert!(now.is_still(&now));
                assert!(!now.is_still(&Found { modified: (now.modified.0, now.modified.1 + 1), ..now.clone() }));
            }
        }

        #[test]
        fn a_replaced_item_is_changed() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();
            let before = look(&tree.root().join("a.txt")).unwrap();
            tree.rename("a.txt", "aside.txt").unwrap();
            fs::write(tree.root().join("a.txt"), "new").unwrap();

            assert!(!unchanged(&before));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn lists_a_folder_before_its_content_in_byte_order() {
            let tree =
                FixtureTree::build(&[Node::File("t/b/c.txt", 2), Node::File("t/a.txt", 3), Node::File("t/B.txt", 1)])
                    .unwrap();

            let found = walk(&tree.root().join("t"), &FakeVolumes::new(), false, &CancelToken::new()).unwrap();

            assert_eq!(
                relative(&tree, &found),
                [
                    ("t".to_owned(), FoundKind::Folder),
                    ("t/B.txt".to_owned(), FoundKind::File),
                    ("t/a.txt".to_owned(), FoundKind::File),
                    ("t/b".to_owned(), FoundKind::Folder),
                    ("t/b/c.txt".to_owned(), FoundKind::File),
                ]
            );
            assert_eq!(found.iter().map(|entry| entry.size).sum::<u64>(), 6);
        }

        #[test]
        fn a_walk_with_sidecars_leaves_out_the_marks_and_puts_a_file_of_its_own_first() {
            let tree = FixtureTree::build(&[
                Node::File("t/-a", 1),
                Node::File("t/._-a", 1),
                Node::File("t/b", 1),
                Node::File("t/._c", 1),
            ])
            .unwrap();
            fs::write(tree.root().join("t/._b"), b"\x00\x05\x16\x07 marks").unwrap();

            let found = walk(&tree.root().join("t"), &FakeVolumes::new(), true, &CancelToken::new()).unwrap();
            let unlike = walk(&tree.root().join("t"), &FakeVolumes::new(), false, &CancelToken::new()).unwrap();

            let names = |found: &[Found]| relative(&tree, found).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
            assert_eq!(names(&found), ["t", "t/._-a", "t/-a", "t/._c", "t/b"]);
            assert_eq!(names(&unlike), ["t", "t/-a", "t/._-a", "t/._b", "t/._c", "t/b"]);
        }

        #[test]
        fn an_empty_file_with_another_inode_is_the_one_renamed() {
            let tree = FixtureTree::build(&[Node::File("empty", 0)]).unwrap();
            let before = Itself::at(&tree.root().join("empty")).unwrap();

            assert!(Itself { inode: before.inode + 1, ..before }.is_renamed_from(&before));
        }

        #[test]
        fn a_folder_is_still_itself_though_its_date_changed() {
            let tree = FixtureTree::build(&[Node::Folder("t")]).unwrap();
            let now = look(&tree.root().join("t")).unwrap();
            let before = Found { modified: (1, 0), ..now.clone() };

            assert!(now.is_still(&before) && now.itself().is_renamed_from(&before.itself()));
            assert!(!now.is_still(&Found { inode: now.inode + 1, ..before }));
        }

        #[test]
        fn an_entry_on_the_device_of_its_items_folder_never_crosses() {
            let tree = FixtureTree::build(&[Node::File("t/a.txt", 1)]).unwrap();
            let entry = look(&tree.root().join("t/a.txt")).unwrap();

            assert!(!crosses(entry.device, device_above(&tree.root().join("t"))));
        }

        #[test]
        fn an_untouched_item_is_unchanged() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();

            assert!(unchanged(&look(&tree.root().join("a.txt")).unwrap()));
        }
    }
}
