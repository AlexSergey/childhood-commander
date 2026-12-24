//! A tree as it is on disk, to say "byte for byte unchanged" after a test.

use std::collections::BTreeMap;
use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::ReportError;

/// The largest file whose bytes are recorded.
const BYTES_LIMIT: u64 = 64 * 1024;

/// A tree as it is on disk: each entry's kind, size, mode, modification time, link target and, for a file of at most
/// 64 KiB that may be read, its bytes; never follows a link; a folder it cannot read is recorded as such; a FIFO, a
/// socket or a device is recorded by its mode and date only and never opened (reading a FIFO would block).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeSnapshot(BTreeMap<PathBuf, EntryState>);

/// One entry, every value read with `symlink_metadata`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum EntryState {
    Folder {
        mode: u32,
        modified: SystemTime,
    },
    Unreadable {
        mode: u32,
        modified: SystemTime,
    },
    /// `bytes` is `None` for one too large to record.
    File {
        size: u64,
        mode: u32,
        modified: SystemTime,
        bytes: Option<Vec<u8>>,
    },
    /// A file that may not be read.
    Locked {
        size: u64,
        mode: u32,
        modified: SystemTime,
    },
    Link {
        target: PathBuf,
        mode: u32,
        modified: SystemTime,
    },
    Special {
        mode: u32,
        modified: SystemTime,
    },
}

impl TreeSnapshot {
    /// Records the tree under `root`; paths are relative to it, the root itself is "".
    pub fn take(root: &Path) -> Result<TreeSnapshot, ReportError> {
        let mut entries = BTreeMap::new();
        record(root, PathBuf::new(), None, &mut entries)?;
        Ok(TreeSnapshot(entries))
    }

    /// `take`, but `skipped` (relative to `root`) and everything under it are never looked at: neither recorded nor
    /// walked, so what another thread writes there meanwhile (the app's own data folder) cannot fail the walk.
    pub fn take_without(root: &Path, skipped: &Path) -> Result<TreeSnapshot, ReportError> {
        let mut entries = BTreeMap::new();
        record(root, PathBuf::new(), Some(skipped), &mut entries)?;
        Ok(TreeSnapshot(entries))
    }

    /// The paths that differ, one per line, `+`, `-` or `~` first, a space, the path; sorted; empty when equal.
    pub fn diff(&self, other: &TreeSnapshot) -> String {
        let mut paths: Vec<&PathBuf> = self.0.keys().chain(other.0.keys()).collect();
        paths.sort();
        paths.dedup();
        let lines: Vec<String> = paths
            .into_iter()
            .filter_map(|path| {
                let sign = match (self.0.get(path), other.0.get(path)) {
                    (None, Some(_)) => '+',
                    (Some(_), None) => '-',
                    (Some(before), Some(after)) if before != after => '~',
                    _ => return None,
                };
                Some(format!("{sign} {}", path.display()))
            })
            .collect();
        lines.join("\n")
    }
}

/// Records the entry at `root/relative` and, for a folder it can read, everything below it; nothing at `skipped`.
fn record(
    root: &Path,
    relative: PathBuf,
    skipped: Option<&Path>,
    entries: &mut BTreeMap<PathBuf, EntryState>,
) -> Result<(), ReportError> {
    if skipped.is_some_and(|skipped| relative == skipped) {
        return Ok(());
    }
    let path = root.join(&relative);
    let read = |source| ReportError::Read { path: path.clone(), source };
    let metadata = fs::symlink_metadata(&path).map_err(read)?;
    let mode = metadata.permissions().mode() & 0o7777;
    let modified = metadata.modified().map_err(read)?;
    let state = if metadata.is_symlink() {
        EntryState::Link { target: fs::read_link(&path).map_err(read)?, mode, modified }
    } else if metadata.is_dir() {
        match fs::read_dir(&path) {
            Ok(children) => {
                for child in children {
                    record(root, relative.join(child.map_err(read)?.file_name()), skipped, entries)?;
                }
                EntryState::Folder { mode, modified }
            }
            Err(_) => EntryState::Unreadable { mode, modified },
        }
    } else if !metadata.is_file() {
        EntryState::Special { mode, modified }
    } else {
        let size = metadata.len();
        match bytes(&path, &metadata)? {
            Recorded::Bytes(bytes) => EntryState::File { size, mode, modified, bytes: Some(bytes) },
            Recorded::TooLarge => EntryState::File { size, mode, modified, bytes: None },
            Recorded::Locked => EntryState::Locked { size, mode, modified },
        }
    };
    entries.insert(relative, state);
    Ok(())
}

/// What is recorded of a file's content.
enum Recorded {
    Bytes(Vec<u8>),
    TooLarge,
    Locked,
}

/// The bytes of a file of at most `BYTES_LIMIT` that may be read.
fn bytes(path: &Path, metadata: &Metadata) -> Result<Recorded, ReportError> {
    if metadata.len() > BYTES_LIMIT {
        return Ok(Recorded::TooLarge);
    }
    match fs::read(path) {
        Ok(bytes) => Ok(Recorded::Bytes(bytes)),
        Err(source) if source.kind() == ErrorKind::PermissionDenied => Ok(Recorded::Locked),
        Err(source) => Err(ReportError::Read { path: path.to_path_buf(), source }),
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File, FileTimes, Permissions};
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    use crate::{FixtureTree, Node, TreeSnapshot};

    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn set_time(path: &Path, secs: u64) {
        File::options().write(true).open(path).unwrap().set_times(FileTimes::new().set_modified(at(secs))).unwrap();
    }

    /// A tree with `a.txt` of three bytes at a fixed time.
    fn tree() -> FixtureTree {
        let tree = FixtureTree::build(&[Node::Folder("inner")]).unwrap();
        fs::write(tree.root().join("a.txt"), b"abc").unwrap();
        set_time(&tree.root().join("a.txt"), 1_700_000_000);
        tree
    }

    fn take(root: &Path) -> TreeSnapshot {
        TreeSnapshot::take(root).unwrap()
    }

    /// Gives a folder its mode back when dropped, so the tree can always be removed.
    struct Restore(PathBuf);

    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, Permissions::from_mode(0o700));
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_fifo_is_recorded_never_opened() {
            let tree = tree();
            tree.fifo("pipe").unwrap();

            let snapshot = take(tree.root());

            assert!(format!("{snapshot:?}").contains("Special { mode: "), "{snapshot:?}");
            assert_eq!(snapshot.diff(&take(tree.root())), "");
        }

        #[test]
        fn a_changed_byte_differs() {
            let tree = tree();
            let before = take(tree.root());

            fs::write(tree.root().join("a.txt"), b"abx").unwrap();
            set_time(&tree.root().join("a.txt"), 1_700_000_000);

            assert_eq!(before.diff(&take(tree.root())), "~ a.txt");
        }

        #[test]
        fn a_changed_mode_differs() {
            let tree = tree();
            fs::set_permissions(tree.root().join("a.txt"), Permissions::from_mode(0o600)).unwrap();
            let before = take(tree.root());

            fs::set_permissions(tree.root().join("a.txt"), Permissions::from_mode(0o644)).unwrap();

            assert_eq!(before.diff(&take(tree.root())), "~ a.txt");
        }

        #[test]
        fn a_changed_time_differs() {
            let tree = tree();
            let before = take(tree.root());

            set_time(&tree.root().join("a.txt"), 1_700_000_001);

            assert_eq!(before.diff(&take(tree.root())), "~ a.txt");
        }

        #[test]
        fn a_new_entry_differs() {
            let tree = tree();
            let before = take(tree.root());

            fs::write(tree.root().join("inner/b.txt"), b"b").unwrap();
            let after = take(tree.root());

            assert_eq!(before.diff(&after), "~ inner\n+ inner/b.txt");
            assert_eq!(after.diff(&before), "~ inner\n- inner/b.txt");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_untouched_tree_is_equal() {
            let tree = tree();

            let (first, second) = (take(tree.root()), take(tree.root()));

            assert_eq!(first.diff(&second), "");
            assert_eq!(first, second);
        }

        #[test]
        fn take_without_never_looks_into_the_folder_skipped() {
            let tree = tree();
            let skipped = Path::new("inner");
            let before = TreeSnapshot::take_without(tree.root(), skipped).unwrap();

            fs::write(tree.root().join("inner/b.txt"), b"b").unwrap();
            let after = TreeSnapshot::take_without(tree.root(), skipped).unwrap();

            assert_eq!(before.diff(&after), "");
            assert!(!format!("{after:?}").contains("inner"), "{after:?}");
            assert!(format!("{after:?}").contains("a.txt"), "{after:?}");
        }

        #[test]
        fn a_link_is_recorded_not_followed() {
            let tree = tree();
            let outside = FixtureTree::build(&[Node::File("target.txt", 3)]).unwrap();
            let target = outside.root().join("target.txt");
            symlink(&target, tree.root().join("inner/link")).unwrap();
            let before = take(tree.root());

            fs::write(&target, b"changed outside").unwrap();
            let after = take(tree.root());

            assert_eq!(before.diff(&after), "");
            assert!(format!("{after:?}").contains(&format!("target: {target:?}")), "{after:?}");
        }

        #[test]
        fn an_unreadable_file_is_recorded_without_its_bytes() {
            let tree = tree();
            let locked = tree.root().join("a.txt");
            let readable = take(tree.root());
            fs::set_permissions(&locked, Permissions::from_mode(0o000)).unwrap();
            if fs::read(&locked).is_ok() {
                println!("skipped: root reads a file of mode 000");
                return;
            }

            let snapshot = take(tree.root());

            assert!(format!("{snapshot:?}").contains("Locked { size: 3, mode: 0"), "{snapshot:?}");
            assert_eq!(snapshot.diff(&take(tree.root())), "");
            assert_eq!(readable.diff(&snapshot), "~ a.txt");
        }

        #[test]
        fn an_unreadable_folder_is_recorded() {
            let tree = tree();
            let locked = tree.root().join("inner");
            fs::set_permissions(&locked, Permissions::from_mode(0o000)).unwrap();
            let _restore = Restore(locked.clone());
            if fs::read_dir(&locked).is_ok() {
                println!("skipped: root reads a folder of mode 000");
                return;
            }

            let snapshot = take(tree.root());

            assert!(format!("{snapshot:?}").contains("Unreadable { mode: 0"), "{snapshot:?}");
            assert_eq!(snapshot.diff(&take(tree.root())), "");
        }
    }
}
