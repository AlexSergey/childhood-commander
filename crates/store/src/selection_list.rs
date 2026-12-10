//! The list file of `SelectedListFile`: the selection's paths, one per line, in the app's data folder.

use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use commander_core::{SelectionList, StoreError};

use crate::atomic::write_atomic;
use crate::data_folder::DataFolder;

/// The list file's name in the data folder.
pub const SELECTION_FILE: &str = "selection.txt";

/// `SelectedListFile`'s list: `<data folder>/selection.txt`, written atomically (`0600`), one path per line as its
/// exact bytes, each followed by `\n`; `clear` writes it empty. Nothing is ever removed: the single deletion point
/// stays the only code that removes a file.
#[derive(Clone, Debug)]
pub struct FileSelectionList {
    folder: DataFolder,
}

impl FileSelectionList {
    /// The list file in `folder`.
    pub fn new(folder: DataFolder) -> FileSelectionList {
        FileSelectionList { folder }
    }
}

impl SelectionList for FileSelectionList {
    fn write(&self, paths: &[PathBuf]) -> Result<PathBuf, StoreError> {
        let mut bytes = Vec::new();
        for path in paths {
            bytes.extend_from_slice(path.as_os_str().as_bytes());
            bytes.push(b'\n');
        }
        write_atomic(&self.folder, SELECTION_FILE, &bytes)?;
        Ok(self.folder.path().join(SELECTION_FILE))
    }

    fn clear(&self) -> Result<(), StoreError> {
        write_atomic(&self.folder, SELECTION_FILE, &[])
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use commander_testing::FixtureTree;

    use super::*;

    fn list(tree: &FixtureTree) -> FileSelectionList {
        FileSelectionList::new(DataFolder::open(tree.root().join("data")).unwrap())
    }

    fn file(tree: &FixtureTree) -> PathBuf {
        tree.root().join("data").join(SELECTION_FILE)
    }

    mod negative {
        use super::*;

        #[test]
        fn clearing_never_removes_the_file() {
            let tree = FixtureTree::build(&[]).unwrap();
            let list = list(&tree);
            list.write(&[PathBuf::from("/a")]).unwrap();

            list.clear().unwrap();

            assert_eq!(fs::read(file(&tree)).unwrap(), Vec::<u8>::new());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_paths_are_written_one_per_line_as_their_bytes() {
            let tree = FixtureTree::build(&[]).unwrap();
            let odd = PathBuf::from(OsStr::from_bytes(b"/b/line\nbreak\xff"));

            list(&tree).write(&[PathBuf::from("/a b"), odd]).unwrap();

            assert_eq!(fs::read(file(&tree)).unwrap(), b"/a b\n/b/line\nbreak\xff\n".to_vec());
        }

        #[test]
        fn a_second_write_replaces_the_first() {
            let tree = FixtureTree::build(&[]).unwrap();
            let list = list(&tree);

            list.write(&[PathBuf::from("/first"), PathBuf::from("/second")]).unwrap();
            list.write(&[PathBuf::from("/third")]).unwrap();

            assert_eq!(fs::read_to_string(file(&tree)).unwrap(), "/third\n");
        }

        #[test]
        fn the_file_is_private() {
            let tree = FixtureTree::build(&[]).unwrap();

            list(&tree).write(&[PathBuf::from("/a")]).unwrap();

            assert_eq!(fs::metadata(file(&tree)).unwrap().permissions().mode() & 0o777, 0o600);
        }

        #[test]
        fn the_answer_is_the_files_path() {
            let tree = FixtureTree::build(&[]).unwrap();

            assert_eq!(list(&tree).write(&[PathBuf::from("/a")]).unwrap(), file(&tree));
        }
    }
}
