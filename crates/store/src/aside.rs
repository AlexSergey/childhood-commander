//! The one place the store moves a broken file of its own aside, never writing over it silently.

use std::fs;
use std::io::ErrorKind;

use commander_core::StoreError;

use crate::data_folder::DataFolder;

/// How many names a broken file may be kept aside under: `.broken`, then `-2` … `-9`.
const ASIDE_NAMES: u32 = 9;

/// Renames `name` in `folder` to `aside`, over an older `aside` (the settings' way, unchanged). The data folder only,
/// never a user file; the one `fs::rename` of the allowlist's row.
pub(crate) fn keep_aside(folder: &DataFolder, name: &str, aside: &str) -> Result<(), StoreError> {
    let from = folder.file(name).map_err(|_| StoreError::Io { kind: ErrorKind::InvalidInput })?;
    let to = folder.file(aside).map_err(|_| StoreError::Io { kind: ErrorKind::InvalidInput })?;
    #[expect(clippy::disallowed_methods, reason = "the app's own data folder, never a user file")]
    let moved = fs::rename(from, to);
    moved.map_err(|error| StoreError::Io { kind: error.kind() })
}

/// The first of `<stem>.broken.json`, `<stem>.broken-2.json` … `<stem>.broken-9.json` that is not in `folder`
/// (looked at without following a link); `None` when all nine are there. Callers must be serial from this look to their
/// `keep_aside` and their write: two saves that found the same free name would move the second file over the first.
pub(crate) fn free_aside(folder: &DataFolder, stem: &str) -> Option<String> {
    (1..=ASIDE_NAMES).map(|number| aside_name(stem, number)).find(|name| is_free(folder, name))
}

/// `<stem>.broken.json` for the first, `<stem>.broken-<number>.json` for the others.
fn aside_name(stem: &str, number: u32) -> String {
    match number {
        1 => format!("{stem}.broken.json"),
        _ => format!("{stem}.broken-{number}.json"),
    }
}

/// Nothing at all is at `name`, not even a link; a name that cannot be looked at is not free.
fn is_free(folder: &DataFolder, name: &str) -> bool {
    let Ok(path) = folder.file(name) else {
        return false;
    };
    matches!(fs::symlink_metadata(path), Err(error) if error.kind() == ErrorKind::NotFound)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use commander_testing::FixtureTree;

    use super::*;

    fn folder(tree: &FixtureTree) -> DataFolder {
        DataFolder::open(tree.root().join("data")).unwrap()
    }

    fn put(folder: &DataFolder, name: &str) {
        fs::write(folder.path().join(name), "taken").unwrap();
    }

    mod negative {
        use super::*;

        #[test]
        fn no_free_name_past_nine() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            put(&folder, "session.broken.json");
            for number in 2..=9 {
                put(&folder, &format!("session.broken-{number}.json"));
            }
            assert_eq!(free_aside(&folder, "session"), None);
        }

        #[test]
        fn a_link_at_a_name_is_not_free() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            symlink(folder.path().join("nowhere"), folder.path().join("session.broken.json")).unwrap();
            assert_eq!(free_aside(&folder, "session").as_deref(), Some("session.broken-2.json"));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_first_free_name_is_given() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            assert_eq!(free_aside(&folder, "session").as_deref(), Some("session.broken.json"));
            put(&folder, "session.broken.json");
            put(&folder, "session.broken-3.json");
            assert_eq!(free_aside(&folder, "session").as_deref(), Some("session.broken-2.json"));
            put(&folder, "favourites.broken.json");
            assert_eq!(free_aside(&folder, "favourites").as_deref(), Some("favourites.broken-2.json"));
        }
    }
}
