//! What the UI asks for and gets back: the first snapshot, the action bar and the settings page.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::confirmations::AlwaysAskedView;
use crate::ids::{ActionId, OperationId, PanelId};
use crate::keymap::{KeyBinding, KeyChord};
use crate::locale::Locale;
use crate::module::Applies;
use crate::operation::{OperationKind, OperationProgress};
use crate::panel::PanelView;
use crate::question::QuestionView;
use crate::settings::{SettingKind, SettingValue};
use crate::text::Text;
use crate::texts::{
    SETTING_FILE_BROKEN_TEXT, SETTING_FILE_BROKEN_TITLE, SETTING_FILE_NEWER_VERSION_TITLE, SETTING_FILE_READ_ONLY_TEXT,
    SETTING_FILE_UNREADABLE_TITLE, core_text,
};
use crate::zone::ZoneView;

/// The UI's first answer: the whole state it draws, after which events keep it current.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// The left panel.
    pub left: PanelView,
    /// The right panel.
    pub right: PanelView,
    /// The active panel.
    pub active: PanelId,
    /// The places.
    pub zones: Vec<ZoneView>,
    /// The keymap.
    pub keymap: Vec<KeyBinding>,
    /// Every action.
    pub actions: Vec<ActionView>,
    /// The current locale.
    pub locale: Locale,
    /// The current theme.
    pub theme: String,
    /// The question shown now, if any.
    pub question: Option<QuestionView>,
    /// The operation running now, if any.
    pub operation: Option<OperationView>,
}

/// The running operation, as a UI that connects mid-run draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OperationView {
    /// The operation.
    pub id: OperationId,
    /// What it is.
    pub kind: OperationKind,
    /// Its title, in the core's words.
    pub title: Text,
    /// The last progress sent; `None` right after the start.
    pub progress: Option<OperationProgress>,
}

/// An action as the action bar shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ActionView {
    /// The action's id.
    pub id: ActionId,
    /// Where it applies.
    pub applies: Applies,
    /// The keys bound to it, in order; empty when none.
    pub keys: Vec<KeyChord>,
    /// Its name.
    pub name: Text,
    /// Its description.
    pub description: Text,
}

/// What became of the settings file at start; a missing file is `Loaded` (empty).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SettingsFile {
    /// Read and understood.
    Loaded,
    /// Damaged; set aside and replaced by defaults.
    Broken,
    /// Written by a newer version of the app; left untouched.
    NewerVersion,
    /// Could not be read.
    Unreadable,
}

impl SettingsFile {
    /// True when settings must not be written: a newer file is left alone, an unreadable one is not overwritten.
    pub fn is_read_only(self) -> bool {
        matches!(self, Self::NewerVersion | Self::Unreadable)
    }

    /// What the settings screen says about the file: nothing when it was loaded.
    pub fn notice(self) -> Option<SettingsNotice> {
        let (title, text) = match self {
            Self::Loaded => return None,
            Self::Broken => (SETTING_FILE_BROKEN_TITLE, SETTING_FILE_BROKEN_TEXT),
            Self::NewerVersion => (SETTING_FILE_NEWER_VERSION_TITLE, SETTING_FILE_READ_ONLY_TEXT),
            Self::Unreadable => (SETTING_FILE_UNREADABLE_TITLE, SETTING_FILE_READ_ONLY_TEXT),
        };
        Some(SettingsNotice { title: core_text(title), text: core_text(text) })
    }
}

/// What the settings screen says about a file that was not loaded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SettingsNotice {
    /// Its title.
    pub title: Text,
    /// Its text.
    pub text: Text,
}

/// Whose section it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SettingSectionKind {
    /// A section of the core.
    Core,
    /// The section of a module.
    Module,
}

/// A section of the settings screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SettingSectionView {
    /// The section's id (`SettingSection::id`).
    pub id: String,
    /// Whose section it is.
    pub kind: SettingSectionKind,
    /// Its title.
    pub title: Text,
    /// Its description.
    pub description: Text,
}

/// A setting as the settings page shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SettingView {
    /// The setting's key.
    pub key: String,
    /// What it holds.
    pub kind: SettingKind,
    /// Its current value.
    pub value: SettingValue,
    /// Its label.
    pub label: Text,
    /// Its description: `<key>.description`.
    pub description: Text,
    /// The id of its section (`SettingSection::id`).
    pub section: String,
    /// A choice's options in the kind's order; empty for a toggle and a number.
    pub options: Vec<SettingOption>,
    /// What is wrong with the stored value, if anything.
    pub problem: Option<SettingProblemView>,
    /// Whether the settings screen lists the setting.
    pub shown: bool,
}

/// One option of a choice, with its label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SettingOption {
    /// The option's value.
    pub value: String,
    /// Its label.
    pub label: Text,
}

/// What was wrong with a stored value: the kebab-case code and its text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SettingProblemView {
    /// The problem's kebab-case code, as `SettingProblem::code` gives it.
    pub code: String,
    /// Its text: `core.setting.problem.<code>`.
    pub text: Text,
}

/// The settings page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    /// What became of the file.
    pub file: SettingsFile,
    /// `file.is_read_only()`: every control is disabled and nothing is sent.
    pub read_only: bool,
    /// `file.notice()`.
    pub notice: Option<SettingsNotice>,
    /// `SettingsSchema::sections`.
    pub sections: Vec<SettingSectionView>,
    /// Every setting.
    pub settings: Vec<SettingView>,
    /// The questions no setting may skip, after the Confirmations section's settings.
    pub always_asked: Vec<AlwaysAskedView>,
}

/// What the UI sends to change a setting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SettingUpdate {
    /// The setting's key.
    pub key: String,
    /// The new value.
    pub value: SettingValue,
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn settings_file_newer_version_is_read_only() {
            assert!(SettingsFile::NewerVersion.is_read_only());
            assert!(SettingsFile::Unreadable.is_read_only());
            assert!(!SettingsFile::Broken.is_read_only());
        }

        #[test]
        fn a_loaded_file_has_no_notice() {
            assert_eq!(SettingsFile::Loaded.notice(), None);
        }
    }

    mod positive {
        use super::super::*;

        #[test]
        fn a_loaded_settings_file_is_writable() {
            assert!(!SettingsFile::Loaded.is_read_only());
        }

        fn notice_keys(file: SettingsFile) -> (String, String) {
            let notice = file.notice().unwrap();
            (notice.title.key().as_str().to_owned(), notice.text.key().as_str().to_owned())
        }

        #[test]
        fn a_broken_file_says_the_defaults_are_used() {
            assert_eq!(
                notice_keys(SettingsFile::Broken),
                ("core.setting.file.broken.title".to_owned(), "core.setting.file.broken.text".to_owned())
            );
        }

        #[test]
        fn a_newer_or_unreadable_file_says_it_cannot_be_changed() {
            assert_eq!(
                notice_keys(SettingsFile::NewerVersion),
                ("core.setting.file.newer-version.title".to_owned(), "core.setting.file.read-only.text".to_owned())
            );
            assert_eq!(
                notice_keys(SettingsFile::Unreadable),
                ("core.setting.file.unreadable.title".to_owned(), "core.setting.file.read-only.text".to_owned())
            );
        }

        #[test]
        fn snapshot_serializes_camel_case() {
            use crate::{ListingState, PathView, RowWindow, Sort, ZoneId};
            let panel = || PanelView {
                zone: ZoneId::new(1),
                space: None,
                folder: PathView::default(),
                total: 0,
                rows: RowWindow::default(),
                cursor: None,
                selected: 0,
                sort: Sort::default(),
                listing: ListingState::Ready,
                status: Text::new(crate::TextKey::new("core.status.empty").unwrap()),
            };
            let snapshot = Snapshot {
                left: panel(),
                right: panel(),
                active: PanelId::Left,
                zones: Vec::new(),
                keymap: Vec::new(),
                actions: Vec::new(),
                locale: Locale::parse("en").unwrap(),
                theme: "classic".to_owned(),
                question: None,
                operation: None,
            };
            let json = serde_json::to_value(&snapshot).unwrap();
            assert!(json["question"].is_null());
            assert!(json["operation"].is_null());
            assert_eq!(json["active"], "left");
            assert_eq!(json["left"]["zone"], 1);
            assert_eq!(json["theme"], "classic");
            assert!(json["keymap"].is_array() && json["actions"].is_array() && json["zones"].is_array());
        }

        #[test]
        fn settings_view_serializes_camel_case_with_a_kebab_file_state() {
            use crate::TextKey;
            let kind = SettingKind::Choice { options: vec!["modern".to_owned(), "classic".to_owned()] };
            let text = |key: &str| Text::new(TextKey::new(key).unwrap());
            let view = SettingsView {
                file: SettingsFile::NewerVersion,
                read_only: SettingsFile::NewerVersion.is_read_only(),
                notice: SettingsFile::NewerVersion.notice(),
                sections: vec![SettingSectionView {
                    id: "general".to_owned(),
                    kind: SettingSectionKind::Core,
                    title: text("core.setting.section.general.title"),
                    description: text("core.setting.section.general.description"),
                }],
                settings: vec![
                    SettingView {
                        key: "core.ui.theme".to_owned(),
                        kind,
                        value: SettingValue::Text("modern".into()),
                        label: Text::new(TextKey::new("core.ui.theme.label").unwrap()),
                        description: text("core.ui.theme.description"),
                        section: "general".to_owned(),
                        options: Vec::new(),
                        problem: None,
                        shown: true,
                    },
                    SettingView {
                        key: "demo.flag".to_owned(),
                        kind: SettingKind::Toggle,
                        value: SettingValue::Toggle(true),
                        label: Text::new(TextKey::new("demo.flag.label").unwrap()),
                        description: text("demo.flag.description"),
                        section: "module.demo".to_owned(),
                        options: Vec::new(),
                        problem: Some(SettingProblemView {
                            code: "wrong-type".to_owned(),
                            text: Text::new(TextKey::new("core.setting.problem.wrong-type").unwrap()),
                        }),
                        shown: true,
                    },
                ],
                always_asked: crate::always_asked_views(),
            };
            let json = serde_json::to_value(&view).unwrap();
            assert_eq!(json["file"], "newer-version");
            assert_eq!(json["readOnly"], true);
            assert_eq!(json["notice"]["title"]["key"], "core.setting.file.newer-version.title");
            assert_eq!(json["sections"][0]["kind"], "core");
            let theme = &json["settings"][0];
            assert_eq!(theme["kind"], serde_json::json!({ "kind": "choice", "options": ["modern", "classic"] }));
            assert_eq!(theme["value"], "modern");
            assert_eq!(theme["label"]["key"], "core.ui.theme.label");
            assert!(theme["problem"].is_null());
            let flag = &json["settings"][1];
            assert_eq!(flag["kind"], serde_json::json!({ "kind": "toggle" }));
            assert_eq!(flag["value"], true);
            assert_eq!(flag["problem"]["code"], "wrong-type");
            assert_eq!(flag["description"]["key"], "demo.flag.description");
            assert_eq!(flag["section"], "module.demo");
            assert_eq!(json["alwaysAsked"][0]["id"], "permanent-delete");
        }

        #[test]
        fn setting_update_reads_camel_case_json() {
            let update: SettingUpdate = serde_json::from_str(r#"{"key":"core.theme","value":"classic"}"#).unwrap();
            assert_eq!(
                update,
                SettingUpdate { key: "core.theme".to_owned(), value: SettingValue::Text("classic".into()) }
            );
        }
    }
}
