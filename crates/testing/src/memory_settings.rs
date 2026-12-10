//! A settings store in memory: it keeps what is saved and fails on request.

use std::sync::Mutex;

use commander_core::{SettingsStore, StoreError, StoredSettings};

use crate::lock::locked;

#[derive(Debug, Default)]
struct Held {
    stored: StoredSettings,
    load_error: Option<StoreError>,
    save_error: Option<StoreError>,
    saved: Vec<StoredSettings>,
}

/// A `SettingsStore` that holds the settings in memory and records every successful save.
#[derive(Debug, Default)]
pub struct MemorySettingsStore(Mutex<Held>);

impl MemorySettingsStore {
    /// An empty store: loads empty settings, saves succeed.
    pub fn new() -> Self {
        Self::default()
    }

    /// A store that already holds `settings`.
    pub fn with(settings: StoredSettings) -> Self {
        Self(Mutex::new(Held { stored: settings, ..Held::default() }))
    }

    /// A store whose `load` always fails with `error`.
    pub fn failing_load(error: StoreError) -> Self {
        Self(Mutex::new(Held { load_error: Some(error), ..Held::default() }))
    }

    /// A store that loads empty settings and whose `save` always fails with `error`.
    pub fn failing_save(error: StoreError) -> Self {
        Self(Mutex::new(Held { save_error: Some(error), ..Held::default() }))
    }

    /// This store, whose `save` from now on always fails with `error`; what it holds is kept.
    #[must_use]
    pub fn with_failing_save(self, error: StoreError) -> Self {
        locked(&self.0).save_error = Some(error);
        self
    }

    /// Every successful save, in order.
    pub fn saved(&self) -> Vec<StoredSettings> {
        locked(&self.0).saved.clone()
    }
}

impl SettingsStore for MemorySettingsStore {
    fn load(&self) -> Result<StoredSettings, StoreError> {
        let held = locked(&self.0);
        match &held.load_error {
            Some(error) => Err(error.clone()),
            None => Ok(held.stored.clone()),
        }
    }

    fn save(&self, settings: &StoredSettings) -> Result<(), StoreError> {
        let mut held = locked(&self.0);
        if let Some(error) = &held.save_error {
            return Err(error.clone());
        }
        held.stored = settings.clone();
        held.saved.push(settings.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use commander_core::SettingValue;

    use super::*;

    fn one(value: bool) -> StoredSettings {
        StoredSettings { values: [("demo.flag".to_owned(), SettingValue::Toggle(value))].into() }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_failing_load_returns_its_error() {
            let store = MemorySettingsStore::failing_load(StoreError::Broken);
            assert_eq!(store.load(), Err(StoreError::Broken));
        }

        #[test]
        fn a_failing_save_returns_its_error_and_records_nothing() {
            let store = MemorySettingsStore::failing_save(StoreError::Broken);
            assert_eq!(store.save(&one(true)), Err(StoreError::Broken));
            assert_eq!(store.saved(), []);
            assert_eq!(store.load(), Ok(StoredSettings::default()));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_new_store_loads_empty_settings() {
            assert_eq!(MemorySettingsStore::new().load(), Ok(StoredSettings::default()));
        }

        #[test]
        fn a_store_with_settings_loads_them() {
            assert_eq!(MemorySettingsStore::with(one(true)).load(), Ok(one(true)));
        }

        #[test]
        fn saves_are_recorded_in_order_and_loaded_back() {
            let store = MemorySettingsStore::new();
            store.save(&one(true)).unwrap();
            store.save(&one(false)).unwrap();
            assert_eq!(store.saved(), [one(true), one(false)]);
            assert_eq!(store.load(), Ok(one(false)));
        }
    }
}
