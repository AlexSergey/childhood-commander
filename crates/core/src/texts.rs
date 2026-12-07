//! The core's texts: the catalog of every key the core and the engine emit, the English dictionary, and the check a
//! translation must pass.

use std::collections::BTreeSet;

use crate::dictionary::{Dictionary, DictionaryError, PLURAL_FORMS};
use crate::locale::Locale;
use crate::settings::{SettingKind, core_settings};
use crate::text::{Text, TextKey};

/// A key of the core's catalog. Only the constants below exist, so only they can be emitted outside this crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreKey(&'static str);

impl CoreKey {
    /// The key as text.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// Declares each catalog constant and `FIXED_KEYS`, the list of all of them, from one place.
macro_rules! catalog {
    ($($(#[$doc:meta])* $name:ident = $key:literal;)*) => {
        $($(#[$doc])* pub const $name: CoreKey = CoreKey($key);)*
        const FIXED_KEYS: &[CoreKey] = &[$($name),*];
    };
}

catalog! {
    /// Shown while a folder is being listed.
    PANEL_LOADING = "core.panel.loading";
    /// The panel's status line: `{count}` items, `{selected}` selected (plural on `count`).
    PANEL_SUMMARY = "core.panel.summary";
    /// A panel was moved to the home folder because its place is gone.
    PANEL_ZONE_GONE = "core.panel.zone-gone";
    /// A module's action failed.
    MODULE_FAILED = "core.module.failed";
    /// The operation is not available yet.
    OPERATION_UNAVAILABLE = "core.operation.unavailable";
    /// An operation's place is gone.
    OPERATION_ZONE_GONE = "core.operation.zone-gone";
    /// The reach refused a path that is not plain; argument `path`.
    OPERATION_REFUSED_NOT_PLAIN = "core.operation.refused.not-plain";
    /// The reach refused a path outside the sandbox; argument `path`.
    OPERATION_REFUSED_OUTSIDE_SANDBOX = "core.operation.refused.outside-sandbox";
    /// The reach refused one of the sandbox's own paths; argument `path`.
    OPERATION_REFUSED_SANDBOX_OWN = "core.operation.refused.sandbox-own";
    /// The reach refused a path reached through a link; argument `path`.
    OPERATION_REFUSED_THROUGH_LINK = "core.operation.refused.through-link";
    /// The reach refused a path that is not there; argument `path`.
    OPERATION_REFUSED_MISSING = "core.operation.refused.missing";
    /// The reach refused a path it could not check; argument `path`.
    OPERATION_REFUSED_UNREADABLE = "core.operation.refused.unreadable";
    /// The reach refused every act: the sandbox's marker is missing or damaged.
    OPERATION_REFUSED_SANDBOX_MARKER = "core.operation.refused.sandbox-marker";
    /// A dry run: everything was checked and nothing was changed.
    OPERATION_DRY_RUN = "core.operation.dry-run";
    /// `CommandError::UnknownEntry`; argument `entry`.
    ERROR_UNKNOWN_ENTRY = "core.error.unknown-entry";
    /// `CommandError::UnknownZone`; argument `zone`.
    ERROR_UNKNOWN_ZONE = "core.error.unknown-zone";
    /// `CommandError::UnknownAction`; argument `action`.
    ERROR_UNKNOWN_ACTION = "core.error.unknown-action";
    /// `CommandError::UnknownView`; argument `view`.
    ERROR_UNKNOWN_VIEW = "core.error.unknown-view";
    /// `CommandError::UnknownLocale`; argument `locale`.
    ERROR_UNKNOWN_LOCALE = "core.error.unknown-locale";
    /// `CommandError::NotApplicable`; argument `action`.
    ERROR_NOT_APPLICABLE = "core.error.not-applicable";
    /// `CommandError::NotAFolder`.
    ERROR_NOT_A_FOLDER = "core.error.not-a-folder";
    /// `CommandError::ActionRunning`.
    ERROR_ACTION_RUNNING = "core.error.action-running";
    /// `CommandError::Busy`; argument `operation`.
    ERROR_BUSY = "core.error.busy";
    /// `CommandError::NotRunning`; argument `operation`.
    ERROR_NOT_RUNNING = "core.error.not-running";
    /// `CommandError::NotListed`.
    ERROR_NOT_LISTED = "core.error.not-listed";
    /// `CommandError::SettingsReadOnly`.
    ERROR_SETTINGS_READ_ONLY = "core.error.settings-read-only";
    /// `CommandError::Internal`; also the reason of an action that failed inside the engine.
    ERROR_INTERNAL = "core.error.internal";
    /// `SourceError::NotFound`.
    SOURCE_NOT_FOUND = "core.source.not-found";
    /// `SourceError::NotAFolder`.
    SOURCE_NOT_A_FOLDER = "core.source.not-a-folder";
    /// `SourceError::PermissionDenied`.
    SOURCE_PERMISSION_DENIED = "core.source.permission-denied";
    /// `SourceError::Gone`.
    SOURCE_GONE = "core.source.gone";
    /// `SourceError::Cancelled`.
    SOURCE_CANCELLED = "core.source.cancelled";
    /// `SourceError::Failed`.
    SOURCE_FAILED = "core.source.failed";
    /// `SettingProblem::UnknownKey`.
    SETTING_PROBLEM_UNKNOWN_KEY = "core.setting.problem.unknown-key";
    /// `SettingProblem::WrongType`.
    SETTING_PROBLEM_WRONG_TYPE = "core.setting.problem.wrong-type";
    /// `SettingProblem::NotAnOption`.
    SETTING_PROBLEM_NOT_AN_OPTION = "core.setting.problem.not-an-option";
    /// `SettingProblem::OutOfRange`.
    SETTING_PROBLEM_OUT_OF_RANGE = "core.setting.problem.out-of-range";
    /// The title of the `General` settings section.
    SETTING_SECTION_GENERAL_TITLE = "core.setting.section.general.title";
    /// The description of the `General` settings section.
    SETTING_SECTION_GENERAL_DESCRIPTION = "core.setting.section.general.description";
    /// The title of the `Panels` settings section.
    SETTING_SECTION_PANELS_TITLE = "core.setting.section.panels.title";
    /// The description of the `Panels` settings section.
    SETTING_SECTION_PANELS_DESCRIPTION = "core.setting.section.panels.description";
    /// The title of the notice for `SettingsFile::Broken`.
    SETTING_FILE_BROKEN_TITLE = "core.setting.file.broken.title";
    /// The text of the notice for `SettingsFile::Broken`.
    SETTING_FILE_BROKEN_TEXT = "core.setting.file.broken.text";
    /// The title of the notice for `SettingsFile::NewerVersion`.
    SETTING_FILE_NEWER_VERSION_TITLE = "core.setting.file.newer-version.title";
    /// The title of the notice for `SettingsFile::Unreadable`.
    SETTING_FILE_UNREADABLE_TITLE = "core.setting.file.unreadable.title";
    /// The text of the notice for a read-only settings file.
    SETTING_FILE_READ_ONLY_TEXT = "core.setting.file.read-only.text";
    /// The name of `ZoneKind::StartupDisk`.
    ZONE_KIND_STARTUP_DISK = "core.zone.kind.startup-disk";
    /// The name of `ZoneKind::Volume`.
    ZONE_KIND_VOLUME = "core.zone.kind.volume";
    /// The name of `ZoneKind::Phone`.
    ZONE_KIND_PHONE = "core.zone.kind.phone";
    /// The name of `ZoneKind::Remote`.
    ZONE_KIND_REMOTE = "core.zone.kind.remote";
}

/// A text with no arguments under a catalog key; add arguments with `Text::with`.
pub fn core_text(key: CoreKey) -> Text {
    Text::new(TextKey::core(key.0))
}

/// The label, the description and the options of every core setting, as text keys in the form the settings screen
/// asks for.
fn setting_keys() -> Vec<String> {
    let mut keys = Vec::new();
    for setting in core_settings() {
        keys.push(setting.label_key().as_str().to_owned());
        keys.push(setting.description_key().as_str().to_owned());
        if let SettingKind::Choice { options } = setting.kind() {
            keys.extend(options.iter().map(|option| format!("{}.option.{option}", setting.key().as_str())));
        }
    }
    keys
}

/// Every text key the core and the engine can emit: the catalog's keys and the label and options of every core
/// setting. English must hold exactly these. A key that is not well formed is skipped here, and a test refuses that.
pub fn core_keys() -> Vec<TextKey> {
    let keys = FIXED_KEYS.iter().map(|key| key.as_str().to_owned()).chain(setting_keys());
    keys.collect::<BTreeSet<String>>().into_iter().filter_map(|key| TextKey::new(&key).ok()).collect()
}

/// The core's dictionary for `locale`; `None` when the core ships none for it.
pub fn core_dictionary(locale: &Locale) -> Result<Option<Dictionary>, DictionaryError> {
    let json = match String::from(locale.clone()).as_str() {
        "en" => include_str!("../locales/en.json"),
        _ => return Ok(None),
    };
    Dictionary::parse("core", json).map(Some)
}

/// What a translation may not do: hold a key English does not have, or change a key's placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslationProblem {
    /// The translation has a key English does not.
    UnknownKey {
        /// The key.
        key: String,
    },
    /// The translation's placeholders of a key differ from English's.
    Placeholders {
        /// The key.
        key: String,
    },
}

/// The placeholders of a key over all its plural forms (a form may leave one out, the key as a whole may not).
fn placeholders_of(dictionary: &Dictionary, key: &str) -> BTreeSet<String> {
    let forms = std::iter::once(key.to_owned()).chain(PLURAL_FORMS.iter().map(|form| format!("{key}.{form}")));
    forms.filter_map(|form| dictionary.get(&form).map(Dictionary::placeholders)).flatten().collect()
}

/// Checks a translation against English: every key must exist in English with the same placeholders. A missing key is
/// allowed (it falls back to English), and plural forms may differ (`.few` where English has `.one` and `.other`).
pub fn check_translation(english: &Dictionary, translation: &Dictionary) -> Vec<TranslationProblem> {
    let known = english.text_keys();
    let mut problems = Vec::new();
    for key in translation.text_keys() {
        if !known.contains(&key) {
            problems.push(TranslationProblem::UnknownKey { key });
        } else if placeholders_of(english, &key) != placeholders_of(translation, &key) {
            problems.push(TranslationProblem::Placeholders { key });
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::CommandError;
    use crate::locale::shipped_locales;
    use crate::settings::SettingProblem;
    use crate::source::SourceError;

    /// The two error codes that delegate their text (to `core.source.*` and `core.setting.problem.*`).
    const DELEGATING_CODES: [&str; 2] = ["source", "setting"];

    fn english() -> Dictionary {
        core_dictionary(&Locale::english()).unwrap().unwrap()
    }

    fn parse(json: &str) -> Dictionary {
        Dictionary::parse("core", json).unwrap()
    }

    fn source_errors() -> [SourceError; 6] {
        [
            SourceError::NotFound,
            SourceError::NotAFolder,
            SourceError::PermissionDenied,
            SourceError::Gone,
            SourceError::Cancelled,
            SourceError::Failed,
        ]
    }

    mod negative {
        use super::*;

        #[test]
        fn every_key_the_core_emits_is_in_english() {
            let english = english();
            for key in core_keys() {
                assert!(english.has(&key), "{} is missing in English", key.as_str());
            }
        }

        #[test]
        fn english_has_no_key_the_core_never_emits() {
            let emitted: BTreeSet<String> = core_keys().iter().map(|key| key.as_str().to_owned()).collect();
            for key in english().text_keys() {
                assert!(emitted.contains(&key), "{key} is in English but never emitted");
            }
        }

        #[test]
        fn every_error_code_has_its_text() {
            let english = english();
            let catalog: BTreeSet<&str> = FIXED_KEYS.iter().map(|key| key.as_str()).collect();
            for code in CommandError::CODES.iter().filter(|code| !DELEGATING_CODES.contains(code)) {
                let key = format!("core.error.{code}");
                assert!(catalog.contains(key.as_str()), "{key} is not in the catalog");
                assert!(english.text_keys().contains(&key), "{key} is missing in English");
            }
            let catalog_errors = catalog.iter().filter(|key| key.starts_with("core.error.")).count();
            assert_eq!(catalog_errors, CommandError::CODES.len() - DELEGATING_CODES.len());
        }

        #[test]
        fn every_source_error_has_its_text() {
            let english = english();
            for error in source_errors() {
                assert!(english.has(&error.text()), "{} is missing", error.text().as_str());
                assert!(english.has(CommandError::Source(error).text().key()));
            }
        }

        #[test]
        fn every_setting_problem_has_its_text() {
            let english = english();
            let problems = [
                SettingProblem::UnknownKey { key: String::new() },
                SettingProblem::WrongType { key: String::new() },
                SettingProblem::NotAnOption { key: String::new(), value: String::new() },
                SettingProblem::OutOfRange { key: String::new() },
            ];
            for problem in problems {
                assert!(english.has(&problem.text()));
                assert!(english.has(CommandError::Setting(problem).text().key()));
            }
        }

        #[test]
        fn every_core_setting_has_its_label_and_options() {
            let english = english();
            for setting in core_settings() {
                assert!(english.has(&setting.label_key()), "{} has no label", setting.key().as_str());
                if let SettingKind::Choice { options } = setting.kind() {
                    for option in options {
                        let key = format!("{}.option.{option}", setting.key().as_str());
                        assert!(english.text_keys().contains(&key), "{key} is missing in English");
                    }
                }
            }
        }

        #[test]
        fn english_holds_every_core_settings_description() {
            let english = english();
            for setting in core_settings() {
                assert!(english.has(&setting.description_key()), "{} has no description", setting.key().as_str());
            }
        }

        #[test]
        fn no_catalog_or_setting_key_is_malformed_or_repeated() {
            let all: Vec<String> = FIXED_KEYS.iter().map(|key| key.as_str().to_owned()).chain(setting_keys()).collect();
            let distinct: BTreeSet<&String> = all.iter().collect();
            assert_eq!(distinct.len(), all.len());
            assert!(all.iter().all(|key| TextKey::new(key).is_ok()));
            assert_eq!(core_keys().len(), all.len());
        }

        #[test]
        fn a_translation_with_an_unknown_key_is_refused() {
            let translation = parse(r#"{"core.panel.loading": "x", "core.panel.nothing": "y"}"#);
            assert_eq!(
                check_translation(&english(), &translation),
                [TranslationProblem::UnknownKey { key: "core.panel.nothing".to_owned() }]
            );
        }

        #[test]
        fn a_translation_that_changes_placeholders_is_refused() {
            let translation = parse(r#"{"core.error.busy": "{running}", "core.error.not-running": "none"}"#);
            assert_eq!(
                check_translation(&english(), &translation),
                [
                    TranslationProblem::Placeholders { key: "core.error.busy".to_owned() },
                    TranslationProblem::Placeholders { key: "core.error.not-running".to_owned() },
                ]
            );
        }

        #[test]
        fn every_shipped_translation_passes_the_check() {
            let english = english();
            for locale in shipped_locales() {
                let translation = core_dictionary(&locale).unwrap().unwrap();
                assert_eq!(check_translation(&english, &translation), [], "{}", String::from(locale));
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_english_dictionary_parses_in_the_core_namespace() {
            assert!(Dictionary::parse("core", include_str!("../locales/en.json")).is_ok());
            assert_eq!(core_dictionary(&Locale::parse("xx").unwrap()), Ok(None));
        }

        #[test]
        fn the_out_of_range_text_is_in_the_catalog() {
            let dictionary = Dictionary::parse("core", include_str!("../locales/en.json")).unwrap();
            assert!(dictionary.has(&core_text(SETTING_PROBLEM_OUT_OF_RANGE).key().clone()));
            assert!(core_keys().iter().any(|key| key.as_str() == "core.ui.divider.label"));
        }

        #[test]
        fn a_catalog_key_makes_a_text_under_its_own_key() {
            assert_eq!(core_text(PANEL_LOADING).key().as_str(), "core.panel.loading");
        }

        #[test]
        fn a_translation_missing_keys_is_allowed() {
            let translation = parse(r#"{"core.panel.loading": "Загрузка..."}"#);
            assert_eq!(check_translation(&english(), &translation), []);
        }

        #[test]
        fn a_translation_may_use_other_plural_forms() {
            let translation = parse(
                r#"{"core.panel.summary.one": "{count}, {selected}", "core.panel.summary.few": "{count}, {selected}",
                    "core.panel.summary.other": "{count}, {selected}"}"#,
            );
            assert_eq!(check_translation(&english(), &translation), []);
        }
    }
}
