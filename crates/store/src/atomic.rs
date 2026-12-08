use std::fs::{self, File, Permissions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::PermissionsExt;

use commander_core::StoreError;
use tempfile::Builder;

use crate::data_folder::{DataFolder, DataFolderError};

const PRIVATE_FILE: u32 = 0o600;

/// A temporary file `.<name>.<random>.tmp` in the folder, written, synced, renamed over `name`, then the folder
/// synced; on any failure before the rename the old file is untouched and the temporary file is gone. The written
/// file is `0600`.
pub(crate) fn write_atomic(folder: &DataFolder, name: &str, bytes: &[u8]) -> Result<(), StoreError> {
    let target = folder.file(name).map_err(refused)?;
    let mut temporary = Builder::new()
        .prefix(&format!(".{name}."))
        .suffix(".tmp")
        .permissions(Permissions::from_mode(PRIVATE_FILE))
        .tempfile_in(folder.path())
        .map_err(io)?;
    temporary.write_all(bytes).map_err(io)?;
    temporary.as_file().sync_all().map_err(io)?;
    #[expect(clippy::disallowed_methods, reason = "the app's own data folder, never a user file")]
    let persisted = temporary.persist(&target);
    persisted.map_err(|error| io(error.error))?;
    File::open(folder.path()).and_then(|handle| handle.sync_all()).map_err(io)
}

/// `None` for a missing file.
pub(crate) fn read_file(folder: &DataFolder, name: &str) -> Result<Option<Vec<u8>>, StoreError> {
    let path = folder.file(name).map_err(refused)?;
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io(error)),
    }
}

#[expect(clippy::needless_pass_by_value, reason = "used as a map_err function, which hands the error over")]
fn io(error: std::io::Error) -> StoreError {
    StoreError::Io { kind: error.kind() }
}

fn refused(_: DataFolderError) -> StoreError {
    StoreError::Io { kind: ErrorKind::InvalidInput }
}

#[cfg(test)]
mod tests {
    use super::*;
    use commander_testing::FixtureTree;

    fn folder(tree: &FixtureTree) -> DataFolder {
        DataFolder::open(tree.root().join("data")).unwrap()
    }

    fn names(folder: &DataFolder) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    mod negative {
        use super::*;

        #[test]
        fn refuses_a_file_name_with_a_separator() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            let result = write_atomic(&folder, "../escape", b"x");
            assert_eq!(result, Err(StoreError::Io { kind: ErrorKind::InvalidInput }));
            assert_eq!(names(&folder), Vec::<String>::new());
        }

        #[test]
        fn a_failed_write_leaves_the_old_file_intact() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            write_atomic(&folder, "settings.json", b"old").unwrap();
            fs::set_permissions(folder.path(), Permissions::from_mode(0o500)).unwrap();
            let result = write_atomic(&folder, "settings.json", b"new");
            fs::set_permissions(folder.path(), Permissions::from_mode(0o700)).unwrap();
            assert!(result.is_err());
            assert_eq!(read_file(&folder, "settings.json").unwrap(), Some(b"old".to_vec()));
            assert_eq!(names(&folder), ["settings.json"]);
        }

        #[test]
        fn leaves_no_temporary_file_behind() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            // A folder in the way makes the final rename fail after the temporary file was written.
            fs::create_dir(folder.path().join("settings.json")).unwrap();
            assert!(write_atomic(&folder, "settings.json", b"new").is_err());
            assert_eq!(names(&folder), ["settings.json"]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn writes_and_reads_back() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            write_atomic(&folder, "a.json", b"one").unwrap();
            write_atomic(&folder, "a.json", b"two").unwrap();
            assert_eq!(read_file(&folder, "a.json").unwrap(), Some(b"two".to_vec()));
            assert_eq!(names(&folder), ["a.json"]);
        }

        #[test]
        fn a_missing_file_reads_as_none() {
            let tree = FixtureTree::build(&[]).unwrap();
            assert_eq!(read_file(&folder(&tree), "none.json").unwrap(), None);
        }

        #[test]
        fn the_written_file_is_private_to_the_user() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            write_atomic(&folder, "a.json", b"x").unwrap();
            let mode = fs::metadata(folder.path().join("a.json")).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }
}
