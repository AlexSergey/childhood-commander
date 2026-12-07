//! `Event`: everything that goes up to the UI, through one channel.

use serde::Serialize;
use ts_rs::TS;

use crate::ids::{ActionId, ModuleId, OperationId, PanelId, QuestionId, ViewId};
use crate::locale::Locale;
use crate::operation::{OperationOutcome, OperationProgress};
use crate::panel::PanelView;
use crate::question::QuestionView;
use crate::settings::SettingValue;
use crate::text::Text;
use crate::view::ModuleView;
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
    /// A folder could not be opened: the panel stayed where it was.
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
}

#[cfg(test)]
mod tests {
    mod positive {
        use super::super::*;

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
        fn event_fields_are_camel_case_whatever_the_payload() {
            let progress = OperationProgress {
                items_done: 1,
                items_total: Some(2),
                bytes_done: crate::size::ByteSize::new(10),
                bytes_total: None,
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
    }
}
