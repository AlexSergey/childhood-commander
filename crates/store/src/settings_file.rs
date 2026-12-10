use std::fs;
use std::io::ErrorKind;

use commander_core::{SettingValue, SettingsStore, StoreError, StoredSettings};
use serde_json::{Map, Value};

use crate::atomic::{read_file, write_atomic};
use crate::data_folder::DataFolder;
use crate::migrate::{Step, migrate};
use crate::versioned::{Versioned, read_versioned, write_versioned};

const FILE: &str = "settings.json";
const BROKEN_FILE: &str = "settings.broken.json";
const FORMAT: &str = "settings";
const VERSION: u32 = 1;
const VALUES: &str = "values";

/// The migration chain of the settings file; version 1 is the first, so it is empty.
const STEPS: &[Step] = &[];

/// `settings.json` in the data folder: format `settings`, body `{ "values": { <key>: <value>, … } }`.
#[derive(Debug, Clone)]
pub struct FileSettingsStore {
    folder: DataFolder,
}

impl FileSettingsStore {
    /// A store of the settings file in `folder`; nothing is read or written yet.
    pub fn new(folder: DataFolder) -> Self {
        Self { folder }
    }
}

impl SettingsStore for FileSettingsStore {
    /// Never writes: an older file is migrated in memory only, a broken one stays as it is.
    fn load(&self) -> Result<StoredSettings, StoreError> {
        load_with(&self.folder, VERSION, STEPS)
    }

    /// Refuses to replace a file from a newer version; a broken file is kept aside as `settings.broken.json`.
    fn save(&self, settings: &StoredSettings) -> Result<(), StoreError> {
        save_with(&self.folder, settings, VERSION)
    }
}

fn decode(bytes: &[u8], current: u32, steps: &[Step]) -> Result<StoredSettings, StoreError> {
    let mut body = match read_versioned(bytes, FORMAT, current)? {
        Versioned::Current(body) => body,
        Versioned::Older { version, body } => migrate(body, version, current, steps)?,
    };
    let Some(Value::Object(values)) = body.remove(VALUES) else {
        return Err(StoreError::Broken);
    };
    let mut settings = StoredSettings::default();
    for (key, value) in values {
        // Any JSON value is at worst a structured one, so none is skipped.
        let value = serde_json::from_value::<SettingValue>(value).map_err(|_| StoreError::Broken)?;
        settings.values.insert(key, value);
    }
    Ok(settings)
}

fn load_with(folder: &DataFolder, current: u32, steps: &[Step]) -> Result<StoredSettings, StoreError> {
    match read_file(folder, FILE)? {
        Some(bytes) => decode(&bytes, current, steps),
        None => Ok(StoredSettings::default()),
    }
}

fn save_with(folder: &DataFolder, settings: &StoredSettings, current: u32) -> Result<(), StoreError> {
    if let Some(bytes) = read_file(folder, FILE)? {
        match decode(&bytes, current, STEPS) {
            Ok(_) => {}
            Err(StoreError::Broken) => keep_aside(folder)?,
            Err(error) => return Err(error),
        }
    }
    let mut values = Map::new();
    for (key, value) in &settings.values {
        let value = serde_json::to_value(value).map_err(|_| StoreError::Io { kind: ErrorKind::InvalidData })?;
        values.insert(key.clone(), value);
    }
    let mut body = Map::new();
    body.insert(VALUES.to_owned(), Value::Object(values));
    write_atomic(folder, FILE, &write_versioned(FORMAT, current, &body)?)
}

fn keep_aside(folder: &DataFolder) -> Result<(), StoreError> {
    let from = folder.file(FILE).map_err(|_| StoreError::Io { kind: ErrorKind::InvalidInput })?;
    let to = folder.file(BROKEN_FILE).map_err(|_| StoreError::Io { kind: ErrorKind::InvalidInput })?;
    #[expect(clippy::disallowed_methods, reason = "the app's own data folder, never a user file")]
    let moved = fs::rename(from, to);
    moved.map_err(|error| StoreError::Io { kind: error.kind() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use commander_core::Structured;
    use commander_testing::FixtureTree;
    use serde_json::json;

    fn folder(tree: &FixtureTree) -> DataFolder {
        DataFolder::open(tree.root().join("data")).unwrap()
    }

    fn put(folder: &DataFolder, text: &str) {
        fs::write(folder.path().join(FILE), text).unwrap();
    }

    fn text(folder: &DataFolder, name: &str) -> String {
        fs::read_to_string(folder.path().join(name)).unwrap()
    }

    const WITH_LIST_VALUE: &str =
        "{\"format\":\"settings\",\"version\":1,\"values\":{\"a.list\":[12],\"b.good\":true}}";

    fn sample() -> StoredSettings {
        let mut settings = StoredSettings::default();
        settings.values.insert("core.ui.theme".to_owned(), SettingValue::Text("modern".to_owned()));
        settings.values.insert("demo.flag".to_owned(), SettingValue::Toggle(true));
        settings
    }

    mod negative {
        use super::*;

        #[test]
        fn a_list_value_is_loaded_not_skipped() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            put(&folder, WITH_LIST_VALUE);
            let mut expected = StoredSettings::default();
            expected.values.insert("a.list".to_owned(), SettingValue::Structured(Structured::new(json!([12]))));
            expected.values.insert("b.good".to_owned(), SettingValue::Toggle(true));
            assert_eq!(FileSettingsStore::new(folder.clone()).load(), Ok(expected));
            assert_eq!(text(&folder, FILE), WITH_LIST_VALUE);
        }

        #[test]
        fn never_overwrites_a_file_from_a_newer_version() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            let newer = "{\"format\":\"settings\",\"version\":9,\"values\":{}}";
            put(&folder, newer);
            let store = FileSettingsStore::new(folder.clone());
            assert_eq!(store.load(), Err(StoreError::NewerVersion { found: 9 }));
            assert_eq!(store.save(&sample()), Err(StoreError::NewerVersion { found: 9 }));
            assert_eq!(text(&folder, FILE), newer);
            assert!(!folder.path().join(BROKEN_FILE).exists());
        }

        #[test]
        fn a_broken_file_is_an_error_and_stays_untouched() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            put(&folder, "{ not json");
            let store = FileSettingsStore::new(folder.clone());
            assert_eq!(store.load(), Err(StoreError::Broken));
            assert_eq!(text(&folder, FILE), "{ not json");
            assert!(!folder.path().join(BROKEN_FILE).exists());
        }

        #[test]
        fn saving_over_a_file_without_values_keeps_it_aside() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            let original = "{\"format\":\"settings\",\"version\":1}";
            put(&folder, original);
            FileSettingsStore::new(folder.clone()).save(&sample()).unwrap();
            assert_eq!(text(&folder, BROKEN_FILE), original);
        }

        #[test]
        fn a_file_without_values_is_broken() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            put(&folder, "{\"format\":\"settings\",\"version\":1}");
            assert_eq!(FileSettingsStore::new(folder).load(), Err(StoreError::Broken));
        }

        #[test]
        fn keeps_the_broken_file_aside_before_the_first_save() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            fs::write(folder.path().join(BROKEN_FILE), "older broken").unwrap();
            put(&folder, "{ not json");
            let store = FileSettingsStore::new(folder.clone());
            store.save(&sample()).unwrap();
            assert_eq!(text(&folder, BROKEN_FILE), "{ not json");
            assert_eq!(store.load(), Ok(sample()));
        }

        #[test]
        fn a_failing_migration_leaves_the_old_file() {
            fn fail(_: Map<String, Value>) -> Result<Map<String, Value>, StoreError> {
                Err(StoreError::Broken)
            }
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            let old = "{\"format\":\"settings\",\"version\":1,\"values\":{}}";
            put(&folder, old);
            assert_eq!(load_with(&folder, 2, &[fail]), Err(StoreError::Broken));
            assert_eq!(text(&folder, FILE), old);
        }

        #[test]
        fn a_chain_that_does_not_reach_the_version_is_broken() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            put(&folder, "{\"format\":\"settings\",\"version\":1,\"values\":{}}");
            assert_eq!(load_with(&folder, 2, &[]), Err(StoreError::Broken));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn saving_over_a_file_with_a_list_value_keeps_no_copy_aside() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            put(&folder, WITH_LIST_VALUE);
            let store = FileSettingsStore::new(folder.clone());
            store.save(&sample()).unwrap();
            assert!(!folder.path().join(BROKEN_FILE).exists());
            assert_eq!(store.load(), Ok(sample()));
        }

        #[test]
        fn a_structured_value_survives_a_save_and_a_load() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = FileSettingsStore::new(folder(&tree));
            let mut settings = sample();
            let list = SettingValue::Structured(Structured::new(json!([{"context": "panels", "keys": ["F5"]}])));
            settings.values.insert("core.keys.changes".to_owned(), list);
            store.save(&settings).unwrap();
            assert_eq!(store.load(), Ok(settings));
        }

        #[test]
        fn a_missing_file_gives_empty_settings() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = FileSettingsStore::new(folder(&tree));
            assert_eq!(store.load(), Ok(StoredSettings::default()));
        }

        #[test]
        fn round_trips_settings() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = FileSettingsStore::new(folder(&tree));
            store.save(&sample()).unwrap();
            assert_eq!(store.load(), Ok(sample()));
        }

        #[test]
        fn a_number_survives_a_save_and_a_load() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = FileSettingsStore::new(folder(&tree));
            let mut settings = sample();
            settings.values.insert("core.ui.divider".to_owned(), SettingValue::Number(650));
            store.save(&settings).unwrap();
            assert_eq!(store.load(), Ok(settings));
        }

        #[test]
        fn writes_keys_in_sorted_order() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            let mut settings = StoredSettings::default();
            for key in ["z.last", "a.first", "m.middle"] {
                settings.values.insert(key.to_owned(), SettingValue::Toggle(false));
            }
            FileSettingsStore::new(folder.clone()).save(&settings).unwrap();
            let written = text(&folder, FILE);
            let positions: Vec<usize> =
                ["a.first", "m.middle", "z.last"].iter().filter_map(|k| written.find(k)).collect();
            assert_eq!(positions.len(), 3);
            assert!(positions.is_sorted());
            assert!(written.starts_with("{\n  \"format\": \"settings\",\n  \"version\": 1,"));
        }

        #[test]
        fn migrates_an_old_version_step_by_step() {
            fn first(mut body: Map<String, Value>) -> Result<Map<String, Value>, StoreError> {
                let old = body.remove("flags").ok_or(StoreError::Broken)?;
                body.insert(VALUES.to_owned(), old);
                Ok(body)
            }
            fn second(mut body: Map<String, Value>) -> Result<Map<String, Value>, StoreError> {
                body.get(VALUES).ok_or(StoreError::Broken)?;
                body.insert("extra".to_owned(), json!(true));
                Ok(body)
            }
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            put(&folder, "{\"format\":\"settings\",\"version\":1,\"flags\":{\"demo.flag\":true}}");
            let loaded = load_with(&folder, 3, &[first, second]).unwrap();
            let mut expected = StoredSettings::default();
            expected.values.insert("demo.flag".to_owned(), SettingValue::Toggle(true));
            assert_eq!(loaded, expected);
        }

        #[test]
        fn load_never_writes() {
            let tree = FixtureTree::build(&[]).unwrap();
            let folder = folder(&tree);
            let store = FileSettingsStore::new(folder.clone());
            store.load().unwrap();
            assert!(!folder.path().join(FILE).exists());
            let old = "{\"format\":\"settings\",\"version\":1,\"values\":{}}";
            put(&folder, old);
            load_with(&folder, 1, &[]).unwrap();
            assert_eq!(text(&folder, FILE), old);
            assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
        }

        #[test]
        fn the_settings_chain_matches_the_current_version() {
            assert_eq!(STEPS.len(), usize::try_from(VERSION - 1).unwrap());
        }
    }
}
