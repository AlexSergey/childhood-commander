//! Settings: the typed vocabulary of a setting and the port the store implements.

use std::collections::BTreeMap;

mod core_settings;
mod schema;

pub use core_settings::{THEMES, core_settings};
pub use schema::{ResolvedSettings, SchemaError, SettingsSchema};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{ModuleId, is_kebab_case};
use crate::text::TextKey;
use crate::texts;

/// The core setting that picks the theme.
pub const THEME_SETTING: &str = "core.ui.theme";
/// The core setting that picks the language: `SYSTEM_LOCALE` or a shipped locale.
pub const LOCALE_SETTING: &str = "core.ui.locale";
/// The core setting that keeps the divider's position, per mille of the window's width; not listed on the settings
/// screen.
pub const DIVIDER_SETTING: &str = "core.ui.divider";
/// The theme used until the user picks another.
pub const DEFAULT_THEME: &str = "modern";
/// The locale value meaning "follow the system".
pub const SYSTEM_LOCALE: &str = "system";

/// A setting key: `<module>.<name>[.<more>]`, kebab-case segments (`core.ui.theme`, `demo.show-hidden`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(type = "string")]
pub struct SettingKey(String);

impl SettingKey {
    /// Checks the key: at least two kebab-case segments.
    pub fn new(key: &str) -> Result<Self, SettingError> {
        let mut segments = key.split('.');
        let valid = key.split('.').count() >= 2 && segments.all(is_kebab_case);
        if valid { Ok(Self(key.to_owned())) } else { Err(SettingError::BadKey { key: key.to_owned() }) }
    }

    /// The first segment: the module (or `core`) that owns the setting. Not a `ModuleId`: `core` is reserved there.
    pub fn module(&self) -> &str {
        self.0.split('.').next().unwrap_or_default()
    }

    /// The whole key.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for SettingKey {
    type Error = SettingError;

    fn try_from(key: String) -> Result<Self, SettingError> {
        Self::new(&key)
    }
}

impl From<SettingKey> for String {
    fn from(key: SettingKey) -> Self {
        key.0
    }
}

/// What a setting holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum SettingKind {
    /// On or off.
    Toggle,
    /// One of a fixed set of kebab-case options.
    Choice {
        /// The allowed values.
        options: Vec<String>,
    },
    /// A whole number between `min` and `max`, both included.
    Number {
        /// The smallest allowed value.
        min: u32,
        /// The largest allowed value.
        max: u32,
    },
}

/// A setting's value: `boolean | string | number` in TypeScript.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum SettingValue {
    /// The value of a toggle.
    Toggle(bool),
    /// The value of a choice.
    Text(String),
    /// The value of a number.
    Number(u32),
}

/// The section of the settings screen a core setting is listed in. A module's settings are listed in the module's
/// own section. The settings screen lists the core's sections in the order of the variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoreSection {
    /// How the app looks and which language it speaks.
    General,
    /// How the two panels show folders.
    Panels,
    /// The questions the app asks before it acts.
    Confirmations,
}

/// The section of a listed setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingSection {
    /// A section of the core.
    Core(CoreSection),
    /// The section of a module.
    Module(ModuleId),
}

impl SettingSection {
    /// A `core.` key: its declared section, `None` without one; any other key: `Module` of the key's first segment,
    /// `None` when that is not a module id.
    pub fn of(descriptor: &SettingDescriptor) -> Option<SettingSection> {
        let module = descriptor.key().module();
        if module == "core" {
            return descriptor.section().map(SettingSection::Core);
        }
        ModuleId::new(module).ok().map(SettingSection::Module)
    }

    /// `general`, `panels` or `module.<id>`.
    pub fn id(&self) -> String {
        match self {
            SettingSection::Core(CoreSection::General) => "general".to_owned(),
            SettingSection::Core(CoreSection::Panels) => "panels".to_owned(),
            SettingSection::Core(CoreSection::Confirmations) => "confirmations".to_owned(),
            SettingSection::Module(module) => format!("module.{}", module.as_str()),
        }
    }

    /// The text key of the section's title: a catalog key for a core section, `<id>.module.name` for a module.
    pub fn title_key(&self) -> TextKey {
        match self {
            SettingSection::Core(CoreSection::General) => TextKey::core(texts::SETTING_SECTION_GENERAL_TITLE.as_str()),
            SettingSection::Core(CoreSection::Panels) => TextKey::core(texts::SETTING_SECTION_PANELS_TITLE.as_str()),
            SettingSection::Core(CoreSection::Confirmations) => {
                TextKey::core(texts::SETTING_SECTION_CONFIRMATIONS_TITLE.as_str())
            }
            SettingSection::Module(module) => TextKey::derived(format!("{}.module.name", module.as_str())),
        }
    }

    /// The text key of the section's description.
    pub fn description_key(&self) -> TextKey {
        match self {
            SettingSection::Core(CoreSection::General) => {
                TextKey::core(texts::SETTING_SECTION_GENERAL_DESCRIPTION.as_str())
            }
            SettingSection::Core(CoreSection::Panels) => {
                TextKey::core(texts::SETTING_SECTION_PANELS_DESCRIPTION.as_str())
            }
            SettingSection::Core(CoreSection::Confirmations) => {
                TextKey::core(texts::SETTING_SECTION_CONFIRMATIONS_DESCRIPTION.as_str())
            }
            SettingSection::Module(module) => TextKey::derived(format!("{}.module.description", module.as_str())),
        }
    }
}

/// A setting a module (or the core) declares. Its label is the text `<key>.label`, a choice's option
/// `<key>.option.<value>`, its description `<key>.description`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingDescriptor {
    key: SettingKey,
    kind: SettingKind,
    default: SettingValue,
    shown: bool,
    section: Option<CoreSection>,
}

impl SettingDescriptor {
    /// Refuses a default that does not fit the kind, an empty choice, an option that is not kebab-case or is listed
    /// twice, a number whose `min` is above its `max`.
    pub fn new(key: SettingKey, kind: SettingKind, default: SettingValue) -> Result<Self, SettingError> {
        if let SettingKind::Choice { options } = &kind {
            if options.is_empty() {
                return Err(SettingError::EmptyChoice { key: key.0 });
            }
            if let Some(option) = options.iter().find(|option| !is_kebab_case(option)) {
                return Err(SettingError::BadOption { key: key.0, option: option.clone() });
            }
            if let Some(option) =
                options.iter().enumerate().find_map(|(at, option)| options[..at].contains(option).then_some(option))
            {
                return Err(SettingError::DuplicateOption { key: key.0, option: option.clone() });
            }
        }
        if let SettingKind::Number { min, max } = &kind
            && min > max
        {
            return Err(SettingError::BadRange { key: key.0 });
        }
        let descriptor = Self { key, kind, default, shown: true, section: None };
        if descriptor.check(&descriptor.default).is_err() {
            return Err(SettingError::DefaultDoesNotFit { key: descriptor.key.0 });
        }
        Ok(descriptor)
    }

    /// Marks the setting as kept by the store but never listed on the settings screen.
    #[must_use]
    pub fn hidden(mut self) -> Self {
        self.shown = false;
        self
    }

    /// Places a core setting in a section of the settings screen.
    #[must_use]
    pub fn in_section(mut self, section: CoreSection) -> Self {
        self.section = Some(section);
        self
    }

    /// The core section the setting is placed in; `None` for a module's setting.
    pub fn section(&self) -> Option<CoreSection> {
        self.section
    }

    /// Whether the settings screen lists the setting: true unless `hidden` was called.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// The setting's key.
    pub fn key(&self) -> &SettingKey {
        &self.key
    }

    /// What the setting holds.
    pub fn kind(&self) -> &SettingKind {
        &self.kind
    }

    /// The value used until the user sets one.
    pub fn default(&self) -> &SettingValue {
        &self.default
    }

    /// The text key of the setting's label: `<key>.label`.
    pub fn label_key(&self) -> TextKey {
        // A setting key has two kebab-case segments at least, so `<key>.label` is a well-formed text key.
        TextKey::derived(format!("{}.label", self.key.0))
    }

    /// The text key of the setting's description: `<key>.description`.
    pub fn description_key(&self) -> TextKey {
        TextKey::derived(format!("{}.description", self.key.0))
    }

    /// The text key of a choice's option: `<key>.option.<value>`.
    pub fn option_key(&self, value: &str) -> TextKey {
        // A setting key is well formed and an option is kebab-case, so the derived key is well formed.
        TextKey::derived(format!("{}.option.{value}", self.key.0))
    }

    /// Checks a value against the kind: `WrongType`, `NotAnOption` or `OutOfRange`.
    pub fn check(&self, value: &SettingValue) -> Result<(), SettingProblem> {
        let key = || self.key.0.clone();
        match (&self.kind, value) {
            (SettingKind::Toggle, SettingValue::Toggle(_)) => Ok(()),
            (SettingKind::Choice { options }, SettingValue::Text(text)) => {
                if options.contains(text) {
                    Ok(())
                } else {
                    Err(SettingProblem::NotAnOption { key: key(), value: text.clone() })
                }
            }
            (SettingKind::Number { min, max }, SettingValue::Number(number)) => {
                if (min..=max).contains(&number) {
                    Ok(())
                } else {
                    Err(SettingProblem::OutOfRange { key: key() })
                }
            }
            _ => Err(SettingProblem::WrongType { key: key() }),
        }
    }
}

/// Why a setting descriptor was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SettingError {
    /// The key is not `<module>.<name>` in kebab-case.
    #[error("`{key}` is not a setting key `<module>.<name>` in kebab-case")]
    BadKey {
        /// The refused key.
        key: String,
    },
    /// The default does not fit the setting's kind.
    #[error("the default of `{key}` does not fit its kind")]
    DefaultDoesNotFit {
        /// The setting.
        key: String,
    },
    /// A choice with no options.
    #[error("the choice `{key}` has no options")]
    EmptyChoice {
        /// The setting.
        key: String,
    },
    /// An option that is not kebab-case.
    #[error("`{option}` is not a kebab-case option of `{key}`")]
    BadOption {
        /// The setting.
        key: String,
        /// The refused option.
        option: String,
    },
    /// An option listed twice.
    #[error("`{option}` is listed twice in `{key}`")]
    DuplicateOption {
        /// The setting.
        key: String,
        /// The repeated option.
        option: String,
    },
    /// A number whose smallest value is above its largest.
    #[error("the number `{key}` has a minimum above its maximum")]
    BadRange {
        /// The setting.
        key: String,
    },
}

/// Why a value was not taken; crosses the IPC.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum SettingProblem {
    /// No setting has this key.
    UnknownKey {
        /// The key.
        key: String,
    },
    /// The value is of the wrong type for the setting.
    WrongType {
        /// The setting.
        key: String,
    },
    /// The text is not one of the setting's options.
    NotAnOption {
        /// The setting.
        key: String,
        /// The refused text.
        value: String,
    },
    /// The number is below the setting's minimum or above its maximum.
    OutOfRange {
        /// The setting.
        key: String,
    },
}

impl SettingProblem {
    /// The kebab-case code of the problem.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownKey { .. } => "unknown-key",
            Self::WrongType { .. } => "wrong-type",
            Self::NotAnOption { .. } => "not-an-option",
            Self::OutOfRange { .. } => "out-of-range",
        }
    }

    /// The text key the UI translates: `core.setting.problem.<code>`.
    pub fn text(&self) -> TextKey {
        TextKey::core(match self {
            Self::UnknownKey { .. } => texts::SETTING_PROBLEM_UNKNOWN_KEY.as_str(),
            Self::WrongType { .. } => texts::SETTING_PROBLEM_WRONG_TYPE.as_str(),
            Self::NotAnOption { .. } => texts::SETTING_PROBLEM_NOT_AN_OPTION.as_str(),
            Self::OutOfRange { .. } => texts::SETTING_PROBLEM_OUT_OF_RANGE.as_str(),
        })
    }
}

/// What the store keeps: raw values by key, sorted; unknown keys are kept, so a newer module's setting survives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredSettings {
    /// The raw values by key.
    pub values: BTreeMap<String, SettingValue>,
}

/// The resolved values a module sees in its `ModuleContext`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModuleSettings {
    values: BTreeMap<String, SettingValue>,
}

impl ModuleSettings {
    /// Wraps the resolved values by key.
    pub fn new(values: BTreeMap<String, SettingValue>) -> Self {
        Self { values }
    }

    /// The toggle at `key`; `None` when absent or not a toggle.
    pub fn toggle(&self, key: &str) -> Option<bool> {
        match self.values.get(key) {
            Some(SettingValue::Toggle(on)) => Some(*on),
            _ => None,
        }
    }

    /// The text at `key`; `None` when absent or not a text.
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.values.get(key) {
            Some(SettingValue::Text(text)) => Some(text),
            _ => None,
        }
    }
}

/// The settings file; implemented by `commander-store`, faked in memory by `commander-testing`.
pub trait SettingsStore: Send + Sync {
    /// Reads the stored settings; a missing file is empty settings.
    fn load(&self) -> Result<StoredSettings, StoreError>;
    /// Writes the settings, replacing what was stored.
    fn save(&self, settings: &StoredSettings) -> Result<(), StoreError>;
}

/// Why the settings file could not be read or written.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// The file is not valid.
    #[error("the settings file is broken")]
    Broken,
    /// The file was written by a newer version of the app.
    #[error("the settings file is from a newer version ({found})")]
    NewerVersion {
        /// The version found.
        found: u32,
    },
    /// The file system failed.
    #[error("the settings file could not be read or written: {kind}")]
    Io {
        /// What failed.
        kind: std::io::ErrorKind,
    },
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        fn key(text: &str) -> SettingKey {
            SettingKey::new(text).unwrap()
        }

        fn choice(options: &[&str]) -> SettingKind {
            SettingKind::Choice { options: options.iter().map(|o| (*o).to_owned()).collect() }
        }

        #[test]
        fn rejects_a_setting_key_without_a_name() {
            for bad in ["", "core", "core.", ".name", "Core.name", "core.my_name", "core..name"] {
                assert_eq!(SettingKey::new(bad), Err(SettingError::BadKey { key: bad.to_owned() }), "{bad}");
            }
        }

        #[test]
        fn rejects_a_default_that_does_not_fit_the_kind() {
            let toggle = SettingDescriptor::new(key("demo.flag"), SettingKind::Toggle, SettingValue::Text("a".into()));
            assert_eq!(toggle, Err(SettingError::DefaultDoesNotFit { key: "demo.flag".to_owned() }));
            let outside = SettingDescriptor::new(key("demo.mode"), choice(&["a"]), SettingValue::Text("b".into()));
            assert_eq!(outside, Err(SettingError::DefaultDoesNotFit { key: "demo.mode".to_owned() }));
        }

        #[test]
        fn rejects_an_empty_choice() {
            let empty = SettingDescriptor::new(key("demo.mode"), choice(&[]), SettingValue::Text("a".into()));
            assert_eq!(empty, Err(SettingError::EmptyChoice { key: "demo.mode".to_owned() }));
        }

        #[test]
        fn rejects_an_option_that_is_not_kebab_case() {
            let bad = SettingDescriptor::new(key("demo.mode"), choice(&["Big"]), SettingValue::Text("Big".into()));
            assert_eq!(bad, Err(SettingError::BadOption { key: "demo.mode".to_owned(), option: "Big".to_owned() }));
        }

        #[test]
        fn rejects_an_option_listed_twice() {
            let twice =
                SettingDescriptor::new(key("demo.mode"), choice(&["a", "b", "a"]), SettingValue::Text("a".into()));
            assert_eq!(
                twice,
                Err(SettingError::DuplicateOption { key: "demo.mode".to_owned(), option: "a".to_owned() })
            );
        }

        #[test]
        fn check_refuses_a_text_for_a_toggle() {
            let descriptor =
                SettingDescriptor::new(key("demo.flag"), SettingKind::Toggle, SettingValue::Toggle(true)).unwrap();
            assert_eq!(
                descriptor.check(&SettingValue::Text("on".into())),
                Err(SettingProblem::WrongType { key: "demo.flag".to_owned() })
            );
        }

        #[test]
        fn check_refuses_a_toggle_for_a_choice() {
            let descriptor =
                SettingDescriptor::new(key("demo.mode"), choice(&["a"]), SettingValue::Text("a".into())).unwrap();
            assert_eq!(
                descriptor.check(&SettingValue::Toggle(true)),
                Err(SettingProblem::WrongType { key: "demo.mode".to_owned() })
            );
        }

        fn number(min: u32, max: u32, default: u32) -> Result<SettingDescriptor, SettingError> {
            SettingDescriptor::new(key("demo.size"), SettingKind::Number { min, max }, SettingValue::Number(default))
        }

        #[test]
        fn a_number_below_the_minimum_is_out_of_range() {
            let descriptor = number(200, 800, 500).unwrap();
            assert_eq!(
                descriptor.check(&SettingValue::Number(199)),
                Err(SettingProblem::OutOfRange { key: "demo.size".to_owned() })
            );
        }

        #[test]
        fn a_number_above_the_maximum_is_out_of_range() {
            let descriptor = number(200, 800, 500).unwrap();
            assert_eq!(
                descriptor.check(&SettingValue::Number(801)),
                Err(SettingProblem::OutOfRange { key: "demo.size".to_owned() })
            );
        }

        #[test]
        fn a_number_for_a_choice_is_the_wrong_type() {
            let descriptor =
                SettingDescriptor::new(key("demo.mode"), choice(&["a"]), SettingValue::Text("a".into())).unwrap();
            assert_eq!(
                descriptor.check(&SettingValue::Number(1)),
                Err(SettingProblem::WrongType { key: "demo.mode".to_owned() })
            );
        }

        #[test]
        fn a_text_for_a_number_is_the_wrong_type() {
            let descriptor = number(200, 800, 500).unwrap();
            assert_eq!(
                descriptor.check(&SettingValue::Text("500".into())),
                Err(SettingProblem::WrongType { key: "demo.size".to_owned() })
            );
        }

        #[test]
        fn a_range_with_min_above_max_is_refused() {
            assert_eq!(number(800, 200, 500), Err(SettingError::BadRange { key: "demo.size".to_owned() }));
        }

        #[test]
        fn check_refuses_a_value_outside_the_choice() {
            let descriptor =
                SettingDescriptor::new(key("demo.mode"), choice(&["a", "b"]), SettingValue::Text("a".into())).unwrap();
            assert_eq!(
                descriptor.check(&SettingValue::Text("c".into())),
                Err(SettingProblem::NotAnOption { key: "demo.mode".to_owned(), value: "c".to_owned() })
            );
        }

        #[test]
        fn a_core_key_without_a_section_has_no_section() {
            let extra =
                SettingDescriptor::new(key("core.ui.extra"), SettingKind::Toggle, SettingValue::Toggle(false)).unwrap();
            assert_eq!(SettingSection::of(&extra), None);
        }
    }

    mod positive {
        use std::sync::Mutex;

        use super::super::*;

        #[test]
        fn accepts_a_key_and_names_its_module() {
            let key = SettingKey::new("demo.show-hidden").unwrap();
            assert_eq!(key.module(), "demo");
            assert_eq!(key.as_str(), "demo.show-hidden");
            assert_eq!(SettingKey::new(THEME_SETTING).unwrap().module(), "core");
        }

        #[test]
        fn accepts_a_fitting_descriptor_and_checks_values() {
            let kind = SettingKind::Choice { options: vec!["a".to_owned(), "b".to_owned()] };
            let descriptor = SettingDescriptor::new(
                SettingKey::new("demo.mode").unwrap(),
                kind.clone(),
                SettingValue::Text("a".into()),
            )
            .unwrap();
            assert_eq!(descriptor.kind(), &kind);
            assert_eq!(descriptor.default(), &SettingValue::Text("a".into()));
            assert_eq!(descriptor.check(&SettingValue::Text("b".into())), Ok(()));
        }

        #[test]
        fn derives_the_label_key() {
            let descriptor = SettingDescriptor::new(
                SettingKey::new("demo.show-hidden").unwrap(),
                SettingKind::Toggle,
                SettingValue::Toggle(false),
            )
            .unwrap();
            assert_eq!(descriptor.label_key().as_str(), "demo.show-hidden.label");
            assert_eq!(descriptor.key().as_str(), "demo.show-hidden");
        }

        #[test]
        fn the_label_key_is_well_formed_for_every_valid_setting_key() {
            for key in ["demo.a", "demo.show-hidden", "core.ui.theme", "demo-two.group-1.long-name-2.more"] {
                let descriptor = SettingDescriptor::new(
                    SettingKey::new(key).unwrap(),
                    SettingKind::Toggle,
                    SettingValue::Toggle(true),
                )
                .unwrap();
                let label = descriptor.label_key();
                assert_eq!(label.as_str(), format!("{key}.label"));
                assert_eq!(TextKey::new(label.as_str()).as_ref(), Ok(&label));
            }
        }

        #[test]
        fn setting_value_serializes_untagged() {
            assert_eq!(serde_json::to_string(&SettingValue::Toggle(true)).unwrap(), "true");
            assert_eq!(serde_json::to_string(&SettingValue::Text("modern".into())).unwrap(), "\"modern\"");
            assert_eq!(serde_json::from_str::<SettingValue>("false").unwrap(), SettingValue::Toggle(false));
            assert_eq!(serde_json::from_str::<SettingValue>("\"x\"").unwrap(), SettingValue::Text("x".into()));
        }

        #[test]
        fn typescript_shapes_match_the_json() {
            let config = ts_rs::Config::default();
            assert_eq!(<SettingKey as TS>::inline(&config), "string");
            assert_eq!(<SettingValue as TS>::inline(&config), "boolean | string | number");
        }

        #[test]
        fn a_number_serializes_as_a_json_number() {
            assert_eq!(serde_json::to_string(&SettingValue::Number(650)).unwrap(), "650");
            assert_eq!(serde_json::from_str::<SettingValue>("650").unwrap(), SettingValue::Number(650));
        }

        #[test]
        fn a_number_in_range_is_accepted_and_a_descriptor_is_shown_until_hidden() {
            let descriptor = SettingDescriptor::new(
                SettingKey::new("demo.size").unwrap(),
                SettingKind::Number { min: 200, max: 800 },
                SettingValue::Number(500),
            )
            .unwrap();
            assert_eq!(descriptor.check(&SettingValue::Number(200)), Ok(()));
            assert_eq!(descriptor.check(&SettingValue::Number(800)), Ok(()));
            assert!(descriptor.shown());
            assert!(!descriptor.hidden().shown());
        }

        #[test]
        fn derives_the_option_key() {
            let descriptor = SettingDescriptor::new(
                SettingKey::new(THEME_SETTING).unwrap(),
                SettingKind::Choice { options: vec!["modern".to_owned()] },
                SettingValue::Text("modern".into()),
            )
            .unwrap();
            assert_eq!(descriptor.option_key("modern").as_str(), "core.ui.theme.option.modern");
        }

        #[test]
        fn setting_key_serializes_as_a_string() {
            let key = SettingKey::new("core.ui.theme").unwrap();
            assert_eq!(serde_json::to_string(&key).unwrap(), "\"core.ui.theme\"");
            assert!(serde_json::from_str::<SettingKey>("\"bad\"").is_err());
        }

        #[test]
        fn problems_serialize_tagged_and_have_text_keys() {
            let problem = SettingProblem::NotAnOption { key: "demo.mode".into(), value: "c".into() };
            assert_eq!(
                serde_json::to_string(&problem).unwrap(),
                r#"{"kind":"not-an-option","key":"demo.mode","value":"c"}"#
            );
            for (problem, text) in [
                (SettingProblem::UnknownKey { key: String::new() }, "core.setting.problem.unknown-key"),
                (SettingProblem::WrongType { key: String::new() }, "core.setting.problem.wrong-type"),
                (SettingProblem::OutOfRange { key: String::new() }, "core.setting.problem.out-of-range"),
                (problem, "core.setting.problem.not-an-option"),
            ] {
                assert_eq!(problem.text().as_str(), text);
                assert_eq!(TextKey::new(text).unwrap(), problem.text());
                assert!(text.ends_with(problem.code()));
            }
        }

        #[test]
        fn stored_settings_keep_keys_sorted() {
            let mut stored = StoredSettings::default();
            stored.values.insert("demo.b".to_owned(), SettingValue::Toggle(true));
            stored.values.insert("core.ui.theme".to_owned(), SettingValue::Text("modern".into()));
            stored.values.insert("demo.a".to_owned(), SettingValue::Toggle(false));
            let keys: Vec<&str> = stored.values.keys().map(String::as_str).collect();
            assert_eq!(keys, ["core.ui.theme", "demo.a", "demo.b"]);
        }

        #[test]
        fn module_settings_answer_by_type() {
            let settings = ModuleSettings::new(BTreeMap::from([
                ("demo.flag".to_owned(), SettingValue::Toggle(true)),
                ("demo.mode".to_owned(), SettingValue::Text("a".into())),
            ]));
            assert_eq!(settings.toggle("demo.flag"), Some(true));
            assert_eq!(settings.text("demo.mode"), Some("a"));
            assert_eq!(settings.toggle("demo.mode"), None);
            assert_eq!(settings.text("demo.flag"), None);
            assert_eq!(settings.toggle("demo.missing"), None);
        }

        struct MemoryStore(Mutex<StoredSettings>);

        impl SettingsStore for MemoryStore {
            fn load(&self) -> Result<StoredSettings, StoreError> {
                self.0.lock().map(|stored| stored.clone()).map_err(|_| StoreError::Broken)
            }

            fn save(&self, settings: &StoredSettings) -> Result<(), StoreError> {
                *self.0.lock().map_err(|_| StoreError::Broken)? = settings.clone();
                Ok(())
            }
        }

        #[test]
        fn the_store_port_is_object_safe() {
            let store: Box<dyn SettingsStore> = Box::new(MemoryStore(Mutex::new(StoredSettings::default())));
            let mut settings = StoredSettings::default();
            settings.values.insert("demo.flag".to_owned(), SettingValue::Toggle(true));
            store.save(&settings).unwrap();
            assert_eq!(store.load().unwrap(), settings);
        }

        fn flag() -> SettingDescriptor {
            SettingDescriptor::new(
                SettingKey::new("demo.flag").unwrap(),
                SettingKind::Toggle,
                SettingValue::Toggle(false),
            )
            .unwrap()
        }

        #[test]
        fn a_module_setting_is_in_its_module_section() {
            let demo = ModuleId::new("demo").unwrap();
            assert_eq!(SettingSection::of(&flag()), Some(SettingSection::Module(demo)));
        }

        #[test]
        fn section_ids_are_general_panels_confirmations_and_module_dot_id() {
            let demo = SettingSection::Module(ModuleId::new("demo").unwrap());
            assert_eq!(SettingSection::Core(CoreSection::General).id(), "general");
            assert_eq!(SettingSection::Core(CoreSection::Panels).id(), "panels");
            assert_eq!(SettingSection::Core(CoreSection::Confirmations).id(), "confirmations");
            assert_eq!(demo.id(), "module.demo");
        }

        #[test]
        fn section_texts_follow_the_convention() {
            let demo = SettingSection::Module(ModuleId::new("demo").unwrap());
            assert_eq!(
                SettingSection::Core(CoreSection::General).title_key().as_str(),
                "core.setting.section.general.title"
            );
            assert_eq!(
                SettingSection::Core(CoreSection::Panels).description_key().as_str(),
                "core.setting.section.panels.description"
            );
            let confirmations = SettingSection::Core(CoreSection::Confirmations);
            assert_eq!(confirmations.title_key().as_str(), "core.setting.section.confirmations.title");
            assert_eq!(confirmations.description_key().as_str(), "core.setting.section.confirmations.description");
            assert_eq!(demo.title_key().as_str(), "demo.module.name");
            assert_eq!(demo.description_key().as_str(), "demo.module.description");
        }

        #[test]
        fn the_description_key_is_the_key_dot_description() {
            let theme = SettingDescriptor::new(
                SettingKey::new("core.ui.theme").unwrap(),
                SettingKind::Toggle,
                SettingValue::Toggle(false),
            )
            .unwrap();
            assert_eq!(theme.description_key().as_str(), "core.ui.theme.description");
        }
    }
}
