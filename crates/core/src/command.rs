//! What the UI asks for and gets back: the first snapshot, the action bar and the settings page.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::agent::AgentView;
use crate::breakdown::BreakdownView;
use crate::commands::Described;
use crate::confirmations::AlwaysAskedView;
use crate::favourites::FavouritesView;
use crate::ids::{ActionId, OperationId, PanelId};
use crate::keymap::{KeyBinding, KeyChord, KeyCommand};
use crate::keymaps::{FunctionKeys, KeyContext};
use crate::locale::Locale;
use crate::menu::{Availability, MenuBar};
use crate::module::Applies;
use crate::operation::{OperationKind, OperationProgress};
use crate::panel::PanelView;
use crate::picker::PickerView;
use crate::question::QuestionView;
use crate::settings::{SettingKind, SettingValue};
use crate::text::Text;
use crate::texts::{
    ERROR_UNKNOWN_COMMAND, SETTING_FILE_BROKEN_TEXT, SETTING_FILE_BROKEN_TITLE, SETTING_FILE_NEWER_VERSION_TITLE,
    SETTING_FILE_READ_ONLY_TEXT, SETTING_FILE_UNREADABLE_TITLE, core_text,
};
use crate::user_command::{Button, ButtonId, ButtonSymbol, UserCommand, runnable_title};
use crate::viewer::ViewerView;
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
    /// Whether F1 to F12 reach the app or control the Mac.
    pub function_keys: FunctionKeys,
    /// The menu bar, and the user menu.
    pub menu: MenuBar,
    /// The button bar: shown or not, its buttons and what they can run now.
    pub buttons: ButtonBarView,
    /// The breakdown open now, if any.
    pub breakdown: Option<BreakdownView>,
    /// The picker open now, if any.
    pub picker: Option<PickerView>,
    /// The viewer open now, if any.
    pub viewer: Option<ViewerView>,
    /// The quick view, drawn over the panel other than its `panel`; `None` while it is off.
    pub quick_view: Option<ViewerView>,
    /// The keys that count while the viewer is open.
    pub viewer_keymap: Vec<KeyBinding>,
    /// The `kind`s of the commands that start, or ask for, an operation on the files (`KeyCommand::works_on_files`).
    #[ts(type = "Array<KeyCommand[\"kind\"]>")]
    pub file_command_kinds: Vec<String>,
    /// Whether the panels are linked.
    pub linked: bool,
    /// The agent's session, while one is open.
    pub agent: Option<AgentView>,
    /// The favourites' tabs, and whether the list may be changed.
    pub favourites: FavouritesView,
}

/// The button bar as the UI draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ButtonBarView {
    /// Whether the bar is shown (`commands.button-bar`).
    pub shown: bool,
    /// The toggle's key, which `toggle-button-bar` updates; empty without a user-commands provider.
    pub setting: String,
    /// The buttons in the user's order.
    pub buttons: Vec<ButtonView>,
}

/// One button.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ButtonView {
    /// The button's id.
    pub id: ButtonId,
    /// The user's label, as typed; empty when the button shows its command's title.
    pub label: String,
    /// The icon it shows, if any.
    pub symbol: Option<ButtonSymbol>,
    /// `RunAction`, `RunUserCommand` or `UserMenu`.
    pub runs: KeyCommand,
    /// The command's title, for the tooltip and a button without a label; `core.error.unknown-command` when the
    /// action or the user command is gone.
    pub title: Text,
    /// Whether it can run now: the action's or the user command's `applies` met by the active panel; the user menu
    /// always; a gone command never.
    pub enabled: bool,
}

impl ButtonBarView {
    /// Pure: the bar from the stored buttons, the toggle, the described commands, the user commands and the active
    /// panel's availability. A button whose `runs` is any other command (a hand-edited file) is left out.
    pub fn of(
        shown: bool,
        setting: &str,
        buttons: &[Button],
        commands: &[Described],
        user: &[UserCommand],
        at: Availability,
    ) -> ButtonBarView {
        let buttons = buttons
            .iter()
            .filter(|button| {
                matches!(
                    button.runs,
                    KeyCommand::RunAction { .. } | KeyCommand::RunUserCommand { .. } | KeyCommand::UserMenu
                )
            })
            .map(|button| {
                let (title, enabled) = runnable_title(&button.runs, commands, user).map_or_else(
                    || (core_text(ERROR_UNKNOWN_COMMAND), false),
                    |(title, applies)| (title, at.allows(applies)),
                );
                ButtonView {
                    id: button.id,
                    label: button.label.clone(),
                    symbol: button.symbol,
                    runs: button.runs.clone(),
                    title,
                    enabled,
                }
            })
            .collect();
        ButtonBarView { shown, setting: setting.to_owned(), buttons }
    }

    /// No provider: hidden, no key, no button.
    pub fn none() -> ButtonBarView {
        ButtonBarView { shown: false, setting: String::new(), buttons: Vec::new() }
    }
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
    /// The editor the section shows after its settings.
    pub editor: Option<SectionEditor>,
}

/// The editor a settings section shows after its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SectionEditor {
    /// The key editor.
    Keys,
    /// The commands' editor.
    Commands,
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

/// The key editor's page (`get_key_editor`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyEditorView {
    /// The preset in use (`classic`, `mac`).
    pub preset: String,
    /// A row per command.
    pub rows: Vec<KeyRow>,
    /// The dropped bindings, in the core's words (`core.keys.dropped.*`).
    pub dropped: Vec<Text>,
    /// `core.keys.function-keys.text` when the preference sends the media keys.
    pub notice: Option<Text>,
}

/// A command of the key editor with its chords.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyRow {
    /// The command.
    pub command: KeyCommand,
    /// Where its chords apply.
    pub context: KeyContext,
    /// Its name.
    pub title: Text,
    /// What it does.
    pub description: Text,
    /// The chords the merged keymap binds to the command, in keymap order.
    pub chords: Vec<ChordView>,
    /// Whether a stored change binds the command, or frees a chord the preset binds to it.
    pub changed: bool,
}

/// A chord of a row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChordView {
    /// The chord.
    pub chord: KeyChord,
    /// `core.keys.reserved` (`chord` = its label) when the provider lists the chord as reserved.
    pub warning: Option<Text>,
}

/// A change of the keymap (`edit_keymap`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum KeymapEdit {
    /// Binds the chord to the command.
    Bind {
        /// Where the chord applies.
        context: KeyContext,
        /// The chord.
        chord: KeyChord,
        /// What it runs.
        command: KeyCommand,
    },
    /// Frees the chord.
    Unbind {
        /// Where the chord applies.
        context: KeyContext,
        /// The chord.
        chord: KeyChord,
    },
    /// Brings the preset's keys back.
    Reset,
}

#[cfg(test)]
mod tests {
    use crate::commands::Described;
    use crate::ids::ActionId;
    use crate::menu::Availability;
    use crate::module::Applies;
    use crate::text::Text;
    use crate::user_command::{Arg, Button, ButtonId, FolderArg, Output, Placeholder, UserCommand, UserCommandId};

    use super::{ButtonBarView, KeyCommand};

    const NOTHING: Availability = Availability { cursor: false, selection: false };
    const CURSOR: Availability = Availability { cursor: true, selection: false };

    fn user_command(id: u32, args: Vec<Arg>) -> UserCommand {
        UserCommand {
            id: UserCommandId::new(id),
            name: format!("Tool {id}"),
            program: "/bin/tool".into(),
            args,
            folder: FolderArg::ActiveFolder,
            output: Output::Hidden,
            group: None,
        }
    }

    fn cursor_arg() -> Vec<Arg> {
        vec![Arg::Placeholder { placeholder: Placeholder::CursorPath }]
    }

    fn button(id: u32, runs: KeyCommand) -> Button {
        Button { id: ButtonId::new(id), label: String::new(), symbol: None, runs }
    }

    fn run_action(id: &str) -> KeyCommand {
        KeyCommand::RunAction { action: ActionId::parse(id).unwrap() }
    }

    fn described(id: &str, applies: Applies) -> Described {
        let text = |key: &str| Text::new(crate::TextKey::new(key).unwrap());
        Described {
            command: run_action(id),
            title: text("demo.action.peek.name"),
            description: text("demo.action.peek.description"),
            applies,
            menu: None,
            context: Vec::new(),
            at: crate::KeyContext::Panels,
        }
    }

    fn bar(buttons: &[Button], commands: &[Described], user: &[UserCommand], at: Availability) -> ButtonBarView {
        ButtonBarView::of(false, "commands.button-bar", buttons, commands, user, at)
    }

    fn ids(view: &ButtonBarView) -> Vec<u32> {
        view.buttons.iter().map(|button| button.id.get()).collect()
    }
    mod negative {
        use super::super::*;
        use super::*;

        #[test]
        fn a_button_of_a_gone_action_is_greyed_with_the_gone_title() {
            let view = bar(&[button(1, run_action("demo.gone"))], &[], &[], CURSOR);
            assert!(!view.buttons[0].enabled);
            assert_eq!(view.buttons[0].title.key().as_str(), "core.error.unknown-command");
        }

        #[test]
        fn a_button_of_a_gone_user_command_is_greyed() {
            let runs = KeyCommand::RunUserCommand { command: UserCommandId::new(4) };
            let view = bar(&[button(1, runs)], &[], &[], CURSOR);
            assert!(!view.buttons[0].enabled);
            assert_eq!(view.buttons[0].title.key().as_str(), "core.error.unknown-command");
        }

        #[test]
        fn an_entry_action_button_is_greyed_without_a_cursor() {
            let commands = [described("demo.peek", Applies::Entry)];
            let view = bar(&[button(1, run_action("demo.peek"))], &commands, &[], NOTHING);
            assert!(!view.buttons[0].enabled);
        }

        #[test]
        fn a_button_running_open_settings_is_left_out() {
            let view = bar(&[button(1, KeyCommand::OpenSettings), button(2, KeyCommand::UserMenu)], &[], &[], CURSOR);
            assert_eq!(ids(&view), [2]);
        }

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
        use super::*;

        #[test]
        fn the_user_menu_button_is_always_enabled() {
            let view = bar(&[button(1, KeyCommand::UserMenu)], &[], &[], NOTHING);
            assert!(view.buttons[0].enabled);
            assert_eq!(view.buttons[0].title.key().as_str(), "core.command.user-menu.name");
        }

        #[test]
        fn a_user_command_button_follows_its_applies() {
            let user = [user_command(3, cursor_arg())];
            let runs = KeyCommand::RunUserCommand { command: UserCommandId::new(3) };
            assert!(!bar(&[button(1, runs.clone())], &[], &user, NOTHING).buttons[0].enabled);
            let view = bar(&[button(1, runs)], &[], &user, CURSOR);
            assert!(view.buttons[0].enabled);
            assert_eq!(view.buttons[0].title.key().as_str(), "core.command.user.name");
        }

        #[test]
        fn a_selection_action_button_is_enabled_with_a_cursor() {
            let commands = [described("demo.peek", Applies::Selection)];
            let view = bar(&[button(1, run_action("demo.peek"))], &commands, &[], CURSOR);
            assert!(view.buttons[0].enabled);
            assert_eq!(view.buttons[0].title.key().as_str(), "demo.action.peek.name");
        }

        #[test]
        fn the_buttons_keep_the_users_order() {
            let buttons = [button(5, KeyCommand::UserMenu), button(2, KeyCommand::UserMenu)];
            assert_eq!(ids(&bar(&buttons, &[], &[], CURSOR)), [5, 2]);
        }

        #[test]
        fn the_bar_is_camel_case_on_the_wire() {
            let view = bar(&[button(1, KeyCommand::UserMenu)], &[], &[], CURSOR);
            let json = serde_json::to_value(&view).unwrap();
            assert_eq!(json["shown"], false);
            assert_eq!(json["setting"], "commands.button-bar");
            assert_eq!(json["buttons"][0]["id"], 1);
            assert_eq!(json["buttons"][0]["runs"], serde_json::json!({"kind": "user-menu"}));
            assert_eq!(json["buttons"][0]["title"]["key"], "core.command.user-menu.name");
            assert_eq!(json["buttons"][0]["enabled"], true);
        }

        #[test]
        fn no_provider_gives_a_hidden_empty_bar() {
            let none = ButtonBarView::none();
            assert_eq!((none.shown, none.setting.as_str(), none.buttons.len()), (false, "", 0));
        }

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
                stale: false,
                filter: crate::FilterView::default(),
                favourite: None,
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
                function_keys: FunctionKeys::Standard,
                menu: MenuBar::default(),
                buttons: ButtonBarView::none(),
                breakdown: None,
                picker: None,
                viewer: None,
                quick_view: None,
                viewer_keymap: Vec::new(),
                file_command_kinds: Vec::new(),
                linked: false,
                agent: None,
                favourites: FavouritesView::default(),
            };
            let json = serde_json::to_value(&snapshot).unwrap();
            assert_eq!(json["functionKeys"], "standard");
            assert!(json["question"].is_null());
            assert!(json["operation"].is_null());
            assert_eq!(json.get("quickView"), Some(&serde_json::Value::Null));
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
                    editor: None,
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
