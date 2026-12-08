//! A Trash that records what it is given and touches no file.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use commander_core::{Trash, TrashError};

use crate::lock::locked;

/// The core's `Trash` for tests: records each item and answers `/fake-trash/<file name>`; touches no file. Items set
/// by `unavailable_for` answer `Unavailable` instead.
#[derive(Debug, Default)]
pub struct FakeTrash {
    unavailable: Vec<(PathBuf, String)>,
    trashed: Mutex<Vec<PathBuf>>,
}

impl FakeTrash {
    /// A Trash that takes every item.
    pub fn new() -> FakeTrash {
        FakeTrash::default()
    }

    /// These items answer `Unavailable { detail }` and are not recorded.
    #[must_use]
    pub fn unavailable_for(mut self, items: &[&Path], detail: &str) -> FakeTrash {
        self.unavailable.extend(items.iter().map(|item| (item.to_path_buf(), detail.to_owned())));
        self
    }

    /// Every item given and taken, in order.
    pub fn trashed(&self) -> Vec<PathBuf> {
        locked(&self.trashed).clone()
    }
}

impl Trash for FakeTrash {
    fn trash(&self, item: &Path) -> Result<PathBuf, TrashError> {
        if let Some((_, detail)) = self.unavailable.iter().find(|(unavailable, _)| unavailable == item) {
            return Err(TrashError::Unavailable { detail: detail.clone() });
        }
        locked(&self.trashed).push(item.to_path_buf());
        let name = item.file_name().unwrap_or(item.as_os_str());
        Ok(Path::new("/fake-trash").join(name))
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use commander_core::{Trash, TrashError};

    use crate::{FakeTrash, FixtureTree, Node};

    mod negative {
        use super::*;

        #[test]
        fn an_unavailable_item_is_not_recorded() {
            let trash = FakeTrash::new().unavailable_for(&[Path::new("/volume/a.txt")], "no Trash here");

            let error = trash.trash(Path::new("/volume/a.txt")).unwrap_err();

            assert_eq!(error, TrashError::Unavailable { detail: "no Trash here".to_owned() });
            assert_eq!(trash.trashed(), Vec::<PathBuf>::new());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn records_each_item_in_order() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1), Node::Folder("docs")]).unwrap();
            let trash = FakeTrash::new();

            let first = trash.trash(&tree.root().join("a.txt")).unwrap();
            let second = trash.trash(&tree.root().join("docs")).unwrap();

            assert_eq!(first, Path::new("/fake-trash/a.txt"));
            assert_eq!(second, Path::new("/fake-trash/docs"));
            assert_eq!(trash.trashed(), [tree.root().join("a.txt"), tree.root().join("docs")]);
            assert!(tree.root().join("a.txt").exists());
            assert!(tree.root().join("docs").exists());
        }
    }
}
