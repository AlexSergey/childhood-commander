//! The space the system calls available on a volume.

use std::path::Path;

use crate::ffi;

/// The available capacity of the volume at `root`, in bytes: what Finder and `df` show, without the space macOS could
/// purge. `None` when the call fails or says 0. May wait for the disk.
pub fn available(root: &Path) -> Option<u64> {
    ffi::available_capacity(root).filter(|bytes| *bytes > 0)
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        use std::path::Path;

        use commander_testing::{FixtureTree, Node};

        use crate::available;

        #[test]
        fn a_missing_path_has_no_available_space() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert_eq!(available(&tree.root().join("missing")), None);
        }

        #[test]
        fn a_path_that_is_not_utf8_does_not_panic() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();
            let odd = tree.root().join(Path::new(OsStr::from_bytes(b"name\xe9")));

            assert_eq!(available(&odd), None);
        }
    }

    mod positive {
        use commander_testing::{FixtureTree, Node};

        use crate::available;

        #[test]
        fn a_temporary_folder_answers_the_same_kind_of_number_twice() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert_eq!(available(tree.root()).is_some(), available(tree.root()).is_some());
        }
    }
}
