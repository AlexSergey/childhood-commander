//! The remembered lists: `recent.json` in the data folder.

use commander_core::{RecentLists, RecentStore, StoreError};
use serde_json::{Map, Value};

use crate::atomic::{read_file, write_atomic};
use crate::data_folder::DataFolder;
use crate::versioned::{Versioned, read_versioned, write_versioned};

/// The file's name in the data folder.
pub const RECENT_FILE: &str = "recent.json";

const FORMAT: &str = "recent";
const VERSION: u32 = 1;
const LISTS: &str = "lists";
const MASKS: &str = "masks";

/// `recent.json`: `{ "format": "recent", "version": 1, "lists": { "masks": [ … ] } }`, written atomically.
#[derive(Debug, Clone)]
pub struct FileRecentStore {
    folder: DataFolder,
}

impl FileRecentStore {
    /// The store of the file in `folder`; nothing is read or written yet.
    pub fn new(folder: DataFolder) -> Self {
        Self { folder }
    }
}

fn decode(bytes: &[u8]) -> Result<RecentLists, StoreError> {
    // Version 1 is the first, so no older body exists.
    let Versioned::Current(mut body) = read_versioned(bytes, FORMAT, VERSION)? else {
        return Err(StoreError::Broken);
    };
    let Some(Value::Object(mut lists)) = body.remove(LISTS) else {
        return Err(StoreError::Broken);
    };
    let Some(Value::Array(masks)) = lists.remove(MASKS) else {
        return Err(StoreError::Broken);
    };
    let masks = masks.into_iter().map(|mask| mask.as_str().map(str::to_owned)).collect::<Option<Vec<String>>>();
    masks.map(|masks| RecentLists { masks }).ok_or(StoreError::Broken)
}

impl RecentStore for FileRecentStore {
    fn load(&self) -> Result<RecentLists, StoreError> {
        match read_file(&self.folder, RECENT_FILE)? {
            Some(bytes) => decode(&bytes),
            None => Ok(RecentLists::default()),
        }
    }

    /// Refuses to replace a file from a newer version; a broken file is replaced.
    fn save(&self, lists: &RecentLists) -> Result<(), StoreError> {
        if let Some(bytes) = read_file(&self.folder, RECENT_FILE)?
            && let Err(error @ StoreError::NewerVersion { .. }) = read_versioned(&bytes, FORMAT, VERSION)
        {
            return Err(error);
        }
        let masks = lists.masks.iter().cloned().map(Value::String).collect();
        let mut kept = Map::new();
        kept.insert(MASKS.to_owned(), Value::Array(masks));
        let mut body = Map::new();
        body.insert(LISTS.to_owned(), Value::Object(kept));
        let bytes = write_versioned(FORMAT, VERSION, &body)?;
        write_atomic(&self.folder, RECENT_FILE, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use commander_testing::FixtureTree;

    use super::*;

    fn store(tree: &FixtureTree) -> FileRecentStore {
        FileRecentStore::new(DataFolder::open(tree.root().join("data")).unwrap())
    }

    fn file(tree: &FixtureTree) -> std::path::PathBuf {
        tree.root().join("data").join(RECENT_FILE)
    }

    fn lists(masks: &[&str]) -> RecentLists {
        RecentLists { masks: masks.iter().map(|mask| (*mask).to_owned()).collect() }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_broken_file_is_refused_broken() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            fs::write(file(&tree), "not json").unwrap();
            assert_eq!(store.load(), Err(StoreError::Broken));
            fs::write(file(&tree), r#"{"format":"settings","version":1,"lists":{"masks":[]}}"#).unwrap();
            assert_eq!(store.load(), Err(StoreError::Broken));
        }

        #[test]
        fn a_newer_file_is_refused_and_never_written_over() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let newer = r#"{"format":"recent","version":2,"lists":{"masks":["*.md"]}}"#;
            fs::write(file(&tree), newer).unwrap();
            assert_eq!(store.load(), Err(StoreError::NewerVersion { found: 2 }));
            assert_eq!(store.save(&lists(&["*.txt"])), Err(StoreError::NewerVersion { found: 2 }));
            assert_eq!(fs::read_to_string(file(&tree)).unwrap(), newer);
        }

        #[test]
        fn masks_that_are_not_strings_are_broken() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            for body in [
                r#"{"format":"recent","version":1,"lists":{"masks":["a",1]}}"#,
                r#"{"format":"recent","version":1,"lists":{"masks":"a"}}"#,
                r#"{"format":"recent","version":1,"lists":{}}"#,
                r#"{"format":"recent","version":1}"#,
            ] {
                fs::write(file(&tree), body).unwrap();
                assert_eq!(store.load(), Err(StoreError::Broken), "{body}");
            }
        }

        #[test]
        fn a_missing_file_is_empty_lists() {
            let tree = FixtureTree::build(&[]).unwrap();
            assert_eq!(store(&tree).load(), Ok(RecentLists::default()));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn saved_lists_load_back() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            store.save(&lists(&["*.md", "*.jpg"])).unwrap();
            assert_eq!(store.load(), Ok(lists(&["*.md", "*.jpg"])));
        }

        #[test]
        fn other_keys_of_the_lists_are_ignored() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            fs::write(file(&tree), r#"{"format":"recent","version":1,"lists":{"masks":["a"],"later":[1]}}"#).unwrap();
            assert_eq!(store.load(), Ok(lists(&["a"])));
        }

        #[test]
        fn the_file_is_the_documented_json() {
            let tree = FixtureTree::build(&[]).unwrap();
            store(&tree).save(&lists(&["*.md"])).unwrap();
            let text = fs::read_to_string(file(&tree)).unwrap();
            assert_eq!(
                text,
                "{\n  \"format\": \"recent\",\n  \"version\": 1,\n  \"lists\": {\n    \"masks\": [\n      \"*.md\"\n    ]\n  }\n}\n"
            );
        }

        #[test]
        fn a_broken_file_is_replaced_by_the_next_save() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            fs::write(file(&tree), "not json").unwrap();
            store.save(&lists(&["*.txt"])).unwrap();
            assert_eq!(store.load(), Ok(lists(&["*.txt"])));
        }
    }
}
