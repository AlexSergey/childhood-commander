//! The plan's walk: what is at a path and below it, read without following a link and without opening a special.

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use commander_core::{CancelToken, EntryKind};

use crate::deletion::Removal;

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
}

/// What makes an item itself: its kind, device and inode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    kind: FoundKind,
    device: u64,
    inode: u64,
}

impl Found {
    /// What makes this item itself.
    pub(crate) fn identity(&self) -> Identity {
        Identity { kind: self.kind, device: self.device, inode: self.inode }
    }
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
}

impl FoundKind {
    /// How the deletion point removes a file or a link of this kind: a link as itself, anything else as a file.
    pub(crate) fn removal(self) -> Removal {
        if self == FoundKind::Link { Removal::Link } else { Removal::File }
    }

    /// The kind a question shows: a special file is shown as a file.
    pub(crate) fn entry_kind(self) -> EntryKind {
        match self {
            FoundKind::Folder => EntryKind::Folder,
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
    let metadata = fs::symlink_metadata(path)?;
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
    let size = if kind == FoundKind::File { metadata.len() } else { 0 };
    Ok(Found { path: path.to_path_buf(), kind, size, device: metadata.dev(), inode: metadata.ino() })
}

/// `root` and, for a folder, everything below it depth first (a folder before its content, names in byte order),
/// no link followed, a special never opened; `cancel` checked between entries.
pub(crate) fn walk(root: &Path, cancel: &CancelToken) -> Result<Vec<Found>, WalkError> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(path) = stack.pop() {
        if cancel.is_cancelled() {
            return Err(WalkError::Cancelled);
        }
        let entry = look(&path).map_err(|error| WalkError::Io { path: path.clone(), error })?;
        if entry.kind == FoundKind::Folder {
            let mut names = children(&path).map_err(|error| WalkError::Io { path: path.clone(), error })?;
            names.sort();
            stack.extend(names.into_iter().rev().map(|name| path.join(name)));
        }
        found.push(entry);
    }
    Ok(found)
}

/// `found` is still what the plan saw: the same kind, device and inode.
pub(crate) fn unchanged(found: &Found) -> bool {
    look(&found.path).is_ok_and(|now| same_item(&now, found))
}

/// `now` is the item the plan saw: the same kind, device and inode.
pub(crate) fn same_item(now: &Found, planned: &Found) -> bool {
    now.identity() == planned.identity()
}

/// The names in a folder.
fn children(folder: &Path) -> io::Result<Vec<std::ffi::OsString>> {
    fs::read_dir(folder)?.map(|entry| Ok(entry?.file_name())).collect()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use commander_testing::{FixtureTree, Node};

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

            let found = walk(&tree.root().join("t"), &CancelToken::new()).unwrap();

            assert_eq!(
                relative(&tree, &found),
                [("t".to_owned(), FoundKind::Folder), ("t/out".to_owned(), FoundKind::Link)]
            );
        }

        #[test]
        fn a_cancelled_walk_stops() {
            let tree = FixtureTree::build(&[Node::File("t/a.txt", 1)]).unwrap();
            let cancel = CancelToken::new();
            cancel.cancel();

            assert!(matches!(walk(&tree.root().join("t"), &cancel), Err(WalkError::Cancelled)));
        }

        #[test]
        fn a_fifo_is_special() {
            let tree = FixtureTree::build(&[]).unwrap();
            let pipe = tree.fifo("pipe").unwrap();

            assert_eq!(look(&pipe).unwrap().kind, FoundKind::Special);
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

            let found = walk(&tree.root().join("t"), &CancelToken::new()).unwrap();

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
        fn an_untouched_item_is_unchanged() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();

            assert!(unchanged(&look(&tree.root().join("a.txt")).unwrap()));
        }
    }
}
