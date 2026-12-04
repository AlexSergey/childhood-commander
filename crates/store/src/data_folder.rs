use std::fs::{self, DirBuilder, Permissions};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The app's own folder (`~/Library/Application Support/<app id>/`, given by the app; a temporary folder in tests).
#[derive(Debug, Clone)]
pub struct DataFolder {
    path: PathBuf,
}

/// Why a data folder or a file name in it was refused.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum DataFolderError {
    /// The path is not absolute.
    #[error("the data folder path is relative")]
    Relative,
    /// The path is a symbolic link.
    #[error("the data folder is a symbolic link")]
    Symlink,
    /// The path exists and is not a folder.
    #[error("the data folder is not a folder")]
    NotAFolder,
    /// The file name is not a plain name.
    #[error("not a plain file name: {name:?}")]
    BadFileName {
        /// The refused name.
        name: String,
    },
    /// The file system failed.
    #[error("the data folder could not be opened: {kind}")]
    Io {
        /// What failed.
        kind: ErrorKind,
    },
}

const PRIVATE_FOLDER: u32 = 0o700;

impl DataFolder {
    /// Refuses a relative path, a path that is a symbolic link or not a folder; creates a missing folder with mode
    /// `0700` whatever the umask; opens an existing one as it is.
    pub fn open(path: PathBuf) -> Result<Self, DataFolderError> {
        if !path.is_absolute() {
            return Err(DataFolderError::Relative);
        }
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => return Err(DataFolderError::Symlink),
            Ok(meta) if !meta.is_dir() => return Err(DataFolderError::NotAFolder),
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => create_private(&path)?,
            Err(error) => return Err(io(&error)),
        }
        Ok(Self { path })
    }

    /// The folder's path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Joins a plain file name only: no separator, not `.` or `..`, not empty.
    pub(crate) fn file(&self, name: &str) -> Result<PathBuf, DataFolderError> {
        let plain = !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\0']);
        if plain { Ok(self.path.join(name)) } else { Err(DataFolderError::BadFileName { name: name.to_owned() }) }
    }
}

fn create_private(path: &Path) -> Result<(), DataFolderError> {
    DirBuilder::new().recursive(true).mode(PRIVATE_FOLDER).create(path).map_err(|error| io(&error))?;
    // The umask can clear bits of the creation mode; an existing parent is left as it is.
    fs::set_permissions(path, Permissions::from_mode(PRIVATE_FOLDER)).map_err(|error| io(&error))
}

fn io(error: &std::io::Error) -> DataFolderError {
    DataFolderError::Io { kind: error.kind() }
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;
        use commander_testing::{FixtureTree, Node};

        #[test]
        fn refuses_a_relative_data_folder() {
            assert_eq!(DataFolder::open(PathBuf::from("data")).unwrap_err(), DataFolderError::Relative);
        }

        #[test]
        fn refuses_a_data_folder_that_is_a_symlink() {
            let tree = FixtureTree::build(&[Node::Folder("real")]).unwrap();
            let link = tree.root().join("link");
            std::os::unix::fs::symlink(tree.root().join("real"), &link).unwrap();
            assert_eq!(DataFolder::open(link).unwrap_err(), DataFolderError::Symlink);
        }

        #[test]
        fn refuses_a_data_folder_that_is_a_file() {
            let tree = FixtureTree::build(&[Node::File("file", 1)]).unwrap();
            assert_eq!(DataFolder::open(tree.root().join("file")).unwrap_err(), DataFolderError::NotAFolder);
        }

        #[test]
        fn refuses_a_file_name_with_a_separator() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = DataFolder::open(tree.root().to_path_buf()).unwrap();
            assert!(matches!(folder.file("a/b"), Err(DataFolderError::BadFileName { .. })));
        }

        #[test]
        fn refuses_dot_dot_as_a_file_name() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = DataFolder::open(tree.root().to_path_buf()).unwrap();
            for name in ["..", ".", ""] {
                assert!(matches!(folder.file(name), Err(DataFolderError::BadFileName { .. })));
            }
        }
    }

    mod positive {
        use super::super::*;
        use commander_testing::FixtureTree;

        #[test]
        fn creates_the_folder_private_to_the_user() {
            let tree = FixtureTree::build(&[]).unwrap();
            let path = tree.root().join("app");
            let folder = DataFolder::open(path.clone()).unwrap();
            let mode = fs::metadata(folder.path()).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700);
        }

        #[test]
        fn opens_an_existing_folder_as_it_is() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::set_permissions(tree.root(), Permissions::from_mode(0o755)).unwrap();
            DataFolder::open(tree.root().to_path_buf()).unwrap();
            let mode = fs::metadata(tree.root()).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o755);
        }
    }
}
