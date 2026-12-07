//! The settings file end to end: it survives a restart, and a newer one is never overwritten.

#![cfg(test)]

#[expect(dead_code, reason = "a shared test module; this crate uses part of it")]
mod support;

use commander_core::{CommandError, DIVIDER_SETTING, LOCALE_SETTING, SettingUpdate, SettingValue, SettingsFile};
use commander_testing::{FixtureTree, Node};
use support::engine;

const NEWER: &str =
    "{\n  \"format\": \"settings\",\n  \"version\": 99,\n  \"values\": { \"core.ui.theme\": \"future\" }\n}\n";

fn locale_value(engine: &commander_engine::Engine) -> SettingValue {
    let view = engine.settings().unwrap();
    view.settings.into_iter().find(|setting| setting.key == LOCALE_SETTING).unwrap().value
}

mod negative {
    use super::*;

    #[test]
    fn a_newer_settings_file_is_never_overwritten() {
        let home = FixtureTree::build(&[Node::Folder("photos")]).unwrap();
        let data = FixtureTree::build(&[]).unwrap();
        let data = data.root().join("data");
        std::fs::create_dir(&data).unwrap();
        std::fs::write(data.join("settings.json"), NEWER).unwrap();
        let engine = engine(home.root(), &data);

        assert_eq!(engine.settings().unwrap().file, SettingsFile::NewerVersion);
        let update = SettingUpdate { key: LOCALE_SETTING.to_owned(), value: SettingValue::Text("en".to_owned()) };
        assert_eq!(engine.update_setting(update), Err(CommandError::SettingsReadOnly));

        drop(engine);
        assert_eq!(std::fs::read_to_string(data.join("settings.json")).unwrap(), NEWER);
        let entries: Vec<_> = std::fs::read_dir(&data).unwrap().collect();
        assert_eq!(entries.len(), 1, "nothing else is written next to a newer file");
    }
}

mod positive {
    use super::*;

    #[test]
    fn settings_survive_a_restart() {
        let home = FixtureTree::build(&[Node::Folder("photos")]).unwrap();
        let data = FixtureTree::build(&[]).unwrap();
        let data = data.root().join("data");
        let first = engine(home.root(), &data);
        assert_eq!(locale_value(&first), SettingValue::Text("system".to_owned()));
        let update = SettingUpdate { key: LOCALE_SETTING.to_owned(), value: SettingValue::Text("en".to_owned()) };
        first.update_setting(update).unwrap();
        drop(first);

        let second = engine(home.root(), &data);

        assert_eq!(second.settings().unwrap().file, SettingsFile::Loaded);
        assert_eq!(locale_value(&second), SettingValue::Text("en".to_owned()));
    }

    #[test]
    fn the_divider_survives_a_restart() {
        let home = FixtureTree::build(&[Node::Folder("photos")]).unwrap();
        let data = FixtureTree::build(&[]).unwrap();
        let data = data.root().join("data");
        let first = engine(home.root(), &data);
        first
            .update_setting(SettingUpdate { key: DIVIDER_SETTING.to_owned(), value: SettingValue::Number(650) })
            .unwrap();
        drop(first);

        let second = engine(home.root(), &data);

        let view = second.settings().unwrap();
        let divider = view.settings.into_iter().find(|setting| setting.key == DIVIDER_SETTING).unwrap();
        assert_eq!(divider.value, SettingValue::Number(650));
    }
}
