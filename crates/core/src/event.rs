//! `Event`: everything that goes up to the UI, through one channel.

use serde::Serialize;
use ts_rs::TS;

use crate::agent::{AgentLine, AgentSessionId, AgentView};
use crate::breakdown::BreakdownView;
use crate::command::{ActionView, ButtonBarView};
use crate::favourites::FavouritesView;
use crate::ids::{ActionId, ModuleId, OperationId, PanelId, QuestionId, ViewId, ZoneId};
use crate::keymap::KeyBinding;
use crate::keymaps::FunctionKeys;
use crate::locale::Locale;
use crate::menu::MenuBar;
use crate::operation::{OperationKind, OperationOutcome, OperationProgress, OutcomeDisplay};
use crate::panel::PanelView;
use crate::picker::PickerView;
use crate::question::QuestionView;
use crate::settings::SettingValue;
use crate::text::Text;
use crate::user_command::UserCommandId;
use crate::view::ModuleView;
use crate::viewer::ViewerView;
use crate::zone::ZoneView;

/// Everything that goes up, through one channel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    /// A panel's view changed.
    #[serde(rename_all = "camelCase")]
    PanelChanged {
        /// The panel.
        panel: PanelId,
        /// What it shows now.
        view: PanelView,
    },
    /// A folder could not be opened, or a list not be used: the panel stayed where it was, or shows the last listing
    /// of a network volume that does not answer, as the `PanelChanged` before this one says.
    #[serde(rename_all = "camelCase")]
    OpenFailed {
        /// The panel.
        panel: PanelId,
        /// Why, in the source's words.
        reason: Text,
    },
    /// The active panel changed.
    #[serde(rename_all = "camelCase")]
    ActivePanelChanged {
        /// The panel now active.
        panel: PanelId,
    },
    /// The places changed.
    #[serde(rename_all = "camelCase")]
    ZonesChanged {
        /// All places now.
        zones: Vec<ZoneView>,
    },
    /// A module shows a view.
    #[serde(rename_all = "camelCase")]
    ModuleShows {
        /// The view's session number.
        view: ViewId,
        /// The module showing it.
        module: ModuleId,
        /// What it shows.
        content: ModuleView,
    },
    /// A view was closed.
    #[serde(rename_all = "camelCase")]
    ViewClosed {
        /// The view.
        view: ViewId,
    },
    /// An action failed.
    #[serde(rename_all = "camelCase")]
    ActionFailed {
        /// The action.
        action: ActionId,
        /// Why, in the core's words.
        reason: Text,
    },
    /// A user command could not run or failed; `reason` in the core's words.
    #[serde(rename_all = "camelCase")]
    ProgramFailed {
        /// The command.
        command: UserCommandId,
        /// Why, in the core's words.
        reason: Text,
    },
    /// An operation was launched; its progress and its end follow.
    #[serde(rename_all = "camelCase")]
    OperationStarted {
        /// The operation.
        operation: OperationId,
        /// What it is.
        kind: OperationKind,
        /// Its title while it runs, in the core's words.
        title: Text,
    },
    /// A running operation advanced.
    #[serde(rename_all = "camelCase")]
    OperationProgress {
        /// The operation.
        operation: OperationId,
        /// How far it is.
        progress: OperationProgress,
    },
    /// An operation ended.
    #[serde(rename_all = "camelCase")]
    OperationFinished {
        /// The operation.
        operation: OperationId,
        /// How it ended.
        outcome: OperationOutcome,
        /// How it ended, in one sentence of the core's.
        summary: Text,
        /// Where the UI shows it: `OperationOutcome::display`.
        display: OutcomeDisplay,
    },
    /// A setting changed.
    #[serde(rename_all = "camelCase")]
    SettingChanged {
        /// The setting's key.
        key: String,
        /// Its new value.
        value: SettingValue,
    },
    /// The language changed.
    #[serde(rename_all = "camelCase")]
    LocaleChanged {
        /// The new locale.
        locale: Locale,
    },
    /// The theme changed.
    #[serde(rename_all = "camelCase")]
    ThemeChanged {
        /// The new theme.
        theme: String,
    },
    /// The keymap, the actions' keys or the commands changed (a preset, a change; plan 04: a user command).
    #[serde(rename_all = "camelCase")]
    KeymapChanged {
        /// The bindings now.
        keymap: Vec<KeyBinding>,
        /// The viewer's bindings now.
        viewer_keymap: Vec<KeyBinding>,
        /// The actions, with their keys now.
        actions: Vec<ActionView>,
        /// The bar with the keys now.
        menu: MenuBar,
    },
    /// What can run now changed: the bar with its items enabled anew.
    #[serde(rename_all = "camelCase")]
    MenuChanged {
        /// The bar now.
        menu: MenuBar,
    },
    /// The button bar changed: shown, its buttons or what they can run.
    #[serde(rename_all = "camelCase")]
    ButtonsChanged {
        /// The bar now.
        buttons: ButtonBarView,
    },
    /// A question is shown; it stays until `QuestionClosed`.
    #[serde(rename_all = "camelCase")]
    QuestionAsked {
        /// What the UI draws.
        // Boxed, so the shown question does not size every event; it serializes as the view itself.
        question: Box<QuestionView>,
    },
    /// The shown question was answered, cancelled or ended with its run.
    #[serde(rename_all = "camelCase")]
    QuestionClosed {
        /// The question.
        question: QuestionId,
    },
    /// The answer to `complete_folder` for `text` (a later text overtakes it: the UI drops one whose `text` is not
    /// the field's).
    #[serde(rename_all = "camelCase")]
    FolderCompletions {
        /// The question.
        question: QuestionId,
        /// The text the folders complete.
        text: String,
        /// The folders, each written whole with a `/`.
        items: Vec<String>,
        /// The longest start they share, when it is longer than the text.
        common: Option<String>,
    },
    /// The breakdown opened, changed or closed (`None`).
    #[serde(rename_all = "camelCase")]
    BreakdownChanged {
        /// The breakdown now.
        breakdown: Option<BreakdownView>,
    },
    /// The picker opened, changed or closed (`None`).
    #[serde(rename_all = "camelCase")]
    PickerChanged {
        /// The picker now.
        picker: Option<PickerView>,
    },
    /// The viewer opened, changed or closed (`None`).
    #[serde(rename_all = "camelCase")]
    ViewerChanged {
        /// The viewer now.
        viewer: Option<ViewerView>,
    },
    /// The quick view was turned on, changed or was turned off (`None`): the whole view.
    #[serde(rename_all = "camelCase")]
    QuickViewChanged {
        /// The quick view now.
        quick_view: Option<ViewerView>,
    },
    /// The panels were linked or unlinked; `reason` is `core.linked.off` when the link turned itself off.
    #[serde(rename_all = "camelCase")]
    LinkedChanged {
        /// Linked now.
        linked: bool,
        /// Why it turned off by itself.
        reason: Option<Text>,
    },
    /// The favourites changed; `removed`: a notice the UI shows (`core.favourites.removed`, `core.favourites.broken`).
    #[serde(rename_all = "camelCase")]
    FavouritesChanged {
        /// The tabs now.
        favourites: FavouritesView,
        /// The notice, when the change says something.
        removed: Option<Text>,
    },
    /// The function-key preference changed (read on activation).
    #[serde(rename_all = "camelCase")]
    FunctionKeysChanged {
        /// The preference now.
        function_keys: FunctionKeys,
    },
    /// A zone was not ejected, unmounted or mounted.
    #[serde(rename_all = "camelCase")]
    ZoneActFailed {
        /// The zone.
        zone: ZoneId,
        /// Why, in the core's words.
        reason: Text,
    },
    /// Quit was confirmed; the shell ends the app.
    QuitConfirmed,
    /// Sent by the shell only, never by the engine: a native menu item was chosen; `item` is the UI's id.
    #[serde(rename_all = "camelCase")]
    MenuActivated {
        /// The id the UI gave the item.
        item: String,
    },
    /// An agent's session began.
    #[serde(rename_all = "camelCase")]
    AgentConnected {
        /// The session as the window shows it.
        agent: AgentView,
    },
    /// One command of the agent, as the window lists it.
    #[serde(rename_all = "camelCase")]
    AgentCommand {
        /// The command's line.
        line: AgentLine,
    },
    /// The agent's session ended, whoever ended it.
    #[serde(rename_all = "camelCase")]
    AgentDisconnected {
        /// The session that ended.
        session: AgentSessionId,
    },
}

impl Event {
    /// The end of an operation of `kind`, its summary and where it is shown filled from the core's rules.
    pub fn operation_finished(operation: OperationId, kind: OperationKind, outcome: OperationOutcome) -> Self {
        let summary = crate::report::summary(kind, &outcome);
        let display = outcome.display();
        Self::OperationFinished { operation, outcome, summary, display }
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use super::super::*;
        use crate::menu::MenuItem;

        #[test]
        fn events_serialize_with_a_kebab_type_tag() {
            let json = serde_json::to_string(&Event::ActivePanelChanged { panel: PanelId::Left }).unwrap();
            assert_eq!(json, r#"{"type":"active-panel-changed","panel":"left"}"#);
            let reason = Text::new(crate::SourceError::PermissionDenied.text());
            let json = serde_json::to_value(Event::OpenFailed { panel: PanelId::Right, reason }).unwrap();
            assert_eq!(json["type"], "open-failed");
            assert_eq!(json["panel"], "right");
            assert_eq!(json["reason"]["key"], "core.source.permission-denied");
            let json = serde_json::to_string(&Event::ThemeChanged { theme: "classic".to_owned() }).unwrap();
            assert_eq!(json, r#"{"type":"theme-changed","theme":"classic"}"#);
        }

        #[test]
        fn a_failed_act_on_a_zone_is_tagged_with_its_zone_and_reason() {
            let reason = Text::new(crate::text::TextKey::new("core.disk.in-use").unwrap());
            let json = serde_json::to_value(Event::ZoneActFailed { zone: ZoneId::new(4), reason }).unwrap();
            assert_eq!(
                json,
                serde_json::json!({ "type": "zone-act-failed", "zone": 4, "reason": { "key": "core.disk.in-use", "args": {} } })
            );
        }

        #[test]
        fn function_keys_changed_is_tagged() {
            let json =
                serde_json::to_string(&Event::FunctionKeysChanged { function_keys: FunctionKeys::Media }).unwrap();
            assert_eq!(json, r#"{"type":"function-keys-changed","functionKeys":"media"}"#);
        }

        #[test]
        fn keymap_changed_is_tagged_with_its_fields() {
            let event = Event::KeymapChanged {
                keymap: Vec::new(),
                viewer_keymap: Vec::new(),
                actions: Vec::new(),
                menu: MenuBar::default(),
            };
            let json = serde_json::to_string(&event).unwrap();
            assert_eq!(
                json,
                r#"{"type":"keymap-changed","keymap":[],"viewerKeymap":[],"actions":[],"menu":{"menus":[],"user":[]}}"#
            );
        }

        #[test]
        fn menu_activated_is_tagged() {
            let json = serde_json::to_string(&Event::MenuActivated { item: "m12".to_owned() }).unwrap();
            assert_eq!(json, r#"{"type":"menu-activated","item":"m12"}"#);
        }

        #[test]
        fn agent_events_are_tagged_with_their_fields() {
            use crate::agent::{AgentOutcome, AgentPlace};
            use crate::text::TextArg;
            use crate::texts::{AGENT_TOOL_OPEN, ERROR_NEEDS_THE_USER, core_text};

            let session = AgentSessionId::new(1);
            let agent = AgentView { session, place: AgentPlace::RealDisk, lines: Vec::new(), dropped: 0 };
            assert_eq!(
                serde_json::to_value(Event::AgentConnected { agent }).unwrap(),
                serde_json::json!({
                    "type": "agent-connected",
                    "agent": {"session": 1, "place": "real-disk", "lines": [], "dropped": 0}
                })
            );
            let line = AgentLine {
                number: 3,
                tool: core_text(AGENT_TOOL_OPEN),
                details: vec!["left".to_owned(), "docs".to_owned()],
                outcome: AgentOutcome::Done,
            };
            assert_eq!(
                serde_json::to_value(Event::AgentCommand { line: line.clone() }).unwrap(),
                serde_json::json!({
                    "type": "agent-command",
                    "line": {
                        "number": 3,
                        "tool": {"key": "core.agent.tool.open", "args": {}},
                        "details": ["left", "docs"],
                        "outcome": {"kind": "done"}
                    }
                })
            );
            let reason = core_text(ERROR_NEEDS_THE_USER).with("question", TextArg::Count(4));
            let refused = AgentLine { outcome: AgentOutcome::Refused { reason }, ..line };
            assert_eq!(
                serde_json::to_value(Event::AgentCommand { line: refused }).unwrap()["line"]["outcome"],
                serde_json::json!({
                    "kind": "refused",
                    "reason": {"key": "core.error.needs-the-user", "args": {"question": {"kind": "count", "value": 4}}}
                })
            );
            assert_eq!(
                serde_json::to_value(Event::AgentDisconnected { session }).unwrap(),
                serde_json::json!({"type": "agent-disconnected", "session": 1})
            );
        }

        #[test]
        fn quit_confirmed_is_tagged() {
            assert_eq!(serde_json::to_string(&Event::QuitConfirmed).unwrap(), r#"{"type":"quit-confirmed"}"#);
        }

        #[test]
        fn menu_changed_is_tagged() {
            let json = serde_json::to_string(&Event::MenuChanged { menu: MenuBar::default() }).unwrap();
            assert_eq!(json, r#"{"type":"menu-changed","menu":{"menus":[],"user":[]}}"#);
        }

        #[test]
        fn buttons_changed_is_tagged_on_the_wire() {
            let buttons = ButtonBarView::none();
            let json = serde_json::to_string(&Event::ButtonsChanged { buttons }).unwrap();
            assert_eq!(json, r#"{"type":"buttons-changed","buttons":{"shown":false,"setting":"","buttons":[]}}"#);
        }

        #[test]
        fn keymap_changed_carries_the_menu() {
            let menu = MenuBar { menus: Vec::new(), user: vec![MenuItem::Separator] };
            let json = serde_json::to_value(Event::KeymapChanged {
                keymap: Vec::new(),
                viewer_keymap: Vec::new(),
                actions: Vec::new(),
                menu,
            })
            .unwrap();
            assert_eq!(json["menu"]["user"][0]["kind"], "separator");
        }

        #[test]
        fn event_fields_are_camel_case_whatever_the_payload() {
            let progress = OperationProgress {
                phase: crate::Phase::Acting,
                items_done: 1,
                items_total: Some(2),
                bytes_done: crate::size::ByteSize::new(10),
                bytes_total: None,
                current: None,
                seconds_left: None,
                written_to: None,
            };
            let event = Event::OperationProgress { operation: OperationId::new(7), progress };
            let json = serde_json::to_value(&event).unwrap();
            assert_eq!(json["type"], "operation-progress");
            assert_eq!(json["operation"], 7);
            assert_eq!(json["progress"]["itemsDone"], 1);
            assert_eq!(json["progress"]["itemsTotal"], 2);
            assert_eq!(json["progress"]["bytesDone"], 10);
            assert!(json["progress"]["bytesTotal"].is_null());

            let event = Event::ViewClosed { view: ViewId::new(3) };
            assert_eq!(serde_json::to_string(&event).unwrap(), r#"{"type":"view-closed","view":3}"#);

            let event = Event::SettingChanged { key: "demo.flag".to_owned(), value: SettingValue::Toggle(true) };
            assert_eq!(
                serde_json::to_string(&event).unwrap(),
                r#"{"type":"setting-changed","key":"demo.flag","value":true}"#
            );

            let action = ActionId::parse("demo.peek").unwrap();
            let reason = Text::new(crate::text::TextKey::new("core.error.internal").unwrap());
            let json = serde_json::to_value(Event::ActionFailed { action, reason }).unwrap();
            assert_eq!(json["type"], "action-failed");
            assert_eq!(json["action"], "demo.peek");
            assert_eq!(json["reason"]["key"], "core.error.internal");
        }

        #[test]
        fn operation_started_serializes_kebab_case() {
            let title = Text::new(crate::text::TextKey::new("core.operation.title.copy").unwrap());
            let event = Event::OperationStarted { operation: OperationId::new(2), kind: OperationKind::Copy, title };
            let json = serde_json::to_value(&event).unwrap();
            assert_eq!(json["type"], "operation-started");
            assert_eq!(json["operation"], 2);
            assert_eq!(json["kind"], "copy");
            assert_eq!(json["title"]["key"], "core.operation.title.copy");
        }

        #[test]
        fn operation_finished_carries_its_summary_and_display() {
            let outcome = OperationOutcome::Done { report: crate::OperationReport::default() };
            let event = Event::operation_finished(OperationId::new(2), OperationKind::Trash, outcome);
            let json = serde_json::to_value(&event).unwrap();
            assert_eq!(json["type"], "operation-finished");
            assert_eq!(json["outcome"]["kind"], "done");
            assert_eq!(json["display"], "strip");
            assert_eq!(json["summary"]["key"], "core.outcome.trash.done");
            assert_eq!(json["summary"]["args"]["count"], serde_json::json!({ "kind": "count", "value": 0 }));

            let reason = Text::new(crate::text::TextKey::new("core.operation.unavailable").unwrap());
            let refused = OperationOutcome::Refused { reason };
            let event = Event::operation_finished(OperationId::new(3), OperationKind::Copy, refused);
            let json = serde_json::to_value(&event).unwrap();
            assert_eq!(json["display"], "dialog");
            assert_eq!(json["summary"]["key"], "core.outcome.copy.refused");
        }

        #[test]
        fn question_events_serialize_tagged() {
            let question = crate::delete_question(crate::DeleteMode::Trash, 1, None, vec!["a".to_owned()]);
            let asked = Event::QuestionAsked { question: Box::new(question.view(QuestionId::new(4))) };
            let json = serde_json::to_value(&asked).unwrap();
            assert_eq!(json["type"], "question-asked");
            assert_eq!(json["question"]["id"], 4);
            assert_eq!(json["question"]["body"]["kind"], "delete");

            let closed = Event::QuestionClosed { question: QuestionId::new(4) };
            assert_eq!(serde_json::to_string(&closed).unwrap(), r#"{"type":"question-closed","question":4}"#);
        }

        #[test]
        fn folder_completions_serialize_tagged() {
            let event = Event::FolderCompletions {
                question: QuestionId::new(4),
                text: "~/Do".to_owned(),
                items: vec!["~/Documents/".to_owned(), "~/Downloads/".to_owned()],
                common: Some("~/Do".to_owned()),
            };
            assert_eq!(
                serde_json::to_string(&event).unwrap(),
                r#"{"type":"folder-completions","question":4,"text":"~/Do","items":["~/Documents/","~/Downloads/"],"common":"~/Do"}"#
            );
        }

        #[test]
        fn favourites_changed_is_tagged() {
            let favourites = FavouritesView { tabs: Vec::new(), read_only: false };
            let event = Event::FavouritesChanged { favourites, removed: None };
            assert_eq!(
                serde_json::to_string(&event).unwrap(),
                r#"{"type":"favourites-changed","favourites":{"tabs":[],"readOnly":false},"removed":null}"#
            );
        }

        #[test]
        fn linked_changed_is_tagged() {
            let event = Event::LinkedChanged { linked: false, reason: None };
            assert_eq!(
                serde_json::to_string(&event).unwrap(),
                r#"{"type":"linked-changed","linked":false,"reason":null}"#
            );
        }

        #[test]
        fn breakdown_changed_is_tagged() {
            let event = Event::BreakdownChanged { breakdown: None };
            assert_eq!(serde_json::to_string(&event).unwrap(), r#"{"type":"breakdown-changed","breakdown":null}"#);
        }

        fn a_view() -> ViewerView {
            use crate::{ViewerBody, ViewerId, ViewerMode};
            ViewerView {
                viewer: ViewerId::new(2),
                panel: PanelId::Right,
                name: "a.txt".to_owned(),
                modes: vec![ViewerMode::Info],
                mode: ViewerMode::Info,
                facts: Vec::new(),
                body: ViewerBody::Opening,
                notes: Vec::new(),
                browse: None,
                find: None,
                said: None,
                can_go_back: false,
                origin: ViewerId::new(2),
            }
        }

        #[test]
        fn quick_view_changed_is_tagged() {
            let on = Event::QuickViewChanged { quick_view: Some(a_view()) };
            let json = serde_json::to_value(&on).unwrap();
            assert_eq!(json["type"], "quick-view-changed");
            assert_eq!(json["quickView"], serde_json::to_value(a_view()).unwrap());
            let off = Event::QuickViewChanged { quick_view: None };
            assert_eq!(serde_json::to_string(&off).unwrap(), r#"{"type":"quick-view-changed","quickView":null}"#);
        }

        #[test]
        fn viewer_changed_has_its_wire_form() {
            let opened = Event::ViewerChanged { viewer: Some(a_view()) };
            assert_eq!(
                serde_json::to_string(&opened).unwrap(),
                r#"{"type":"viewer-changed","viewer":{"viewer":2,"panel":"right","name":"a.txt","modes":["info"],"mode":"info","facts":[],"body":{"kind":"opening"},"notes":[],"browse":null,"find":null,"said":null,"canGoBack":false,"origin":2}}"#
            );
            let closed = Event::ViewerChanged { viewer: None };
            assert_eq!(serde_json::to_string(&closed).unwrap(), r#"{"type":"viewer-changed","viewer":null}"#);
        }

        #[test]
        fn a_closed_picker_is_null_on_the_wire() {
            let event = Event::PickerChanged { picker: None };
            assert_eq!(serde_json::to_string(&event).unwrap(), r#"{"type":"picker-changed","picker":null}"#);
        }

        #[test]
        fn program_failed_is_tagged_on_the_wire() {
            let reason = crate::texts::core_text(crate::texts::PROGRAM_FAILED_NOT_FOUND);
            let event = Event::ProgramFailed { command: UserCommandId::new(1), reason };
            let json = serde_json::to_value(&event).unwrap();
            assert_eq!(json["type"], "program-failed");
            assert_eq!(json["command"], 1);
            assert_eq!(json["reason"]["key"], "core.program.failed.not-found");
        }
    }
}
