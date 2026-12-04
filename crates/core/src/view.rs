//! The closed set of views a module may show; every theme draws every one.

use serde::Serialize;
use ts_rs::TS;

use crate::ids::PanelId;
use crate::location::Location;
use crate::operation::Operation;
use crate::text::Text;

/// A typed view from a closed set: every theme draws every one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModuleView {
    /// The view's title.
    pub title: Text,
    /// What the view shows.
    pub body: ViewBody,
}

/// What a view shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum ViewBody {
    /// A passage of text.
    Text {
        /// The text.
        text: Text,
    },
    /// A list of lines.
    List {
        /// The lines, in order.
        items: Vec<ListItem>,
    },
    /// A progress bar.
    Progress(ProgressView),
    /// A question the user answers.
    Confirm(ConfirmView),
}

/// One line of a list view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ListItem {
    /// The line.
    pub text: Text,
}

/// A progress bar with a label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProgressView {
    /// What is in progress.
    pub label: Text,
    /// How much is done.
    #[ts(type = "number")]
    pub done: u64,
    /// How much there is in all, when known.
    #[ts(type = "number | null")]
    pub total: Option<u64>,
}

/// Drawn by every kit; its answers are plan 006's questions, until then both buttons close the view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmView {
    /// The question.
    pub question: Text,
    /// The items the question is about, by name.
    pub items: Vec<Text>,
    /// The label of the confirming button.
    pub confirm: Text,
    /// How the confirmation is drawn.
    pub tone: Tone,
}

/// How a confirmation is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Tone {
    /// An ordinary question.
    Normal,
    /// A question about something destructive.
    Danger,
}

/// What a module may produce; never IO on the user's files.
pub trait Outcomes {
    /// Shows a view.
    fn show(&mut self, view: ModuleView);
    /// Asks the engine to run an operation.
    fn request(&mut self, operation: Operation);
    /// Asks the engine to open `to` in `panel`.
    fn navigate(&mut self, panel: PanelId, to: Location);
}

/// The recorded form of an outcome, for the engine and the module harness.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A view to show.
    Show(ModuleView),
    /// An operation to run.
    Request(Operation),
    /// A navigation.
    Navigate {
        /// The panel to navigate.
        panel: PanelId,
        /// Where to go.
        to: Location,
    },
}

impl Outcomes for Vec<Outcome> {
    fn show(&mut self, view: ModuleView) {
        self.push(Outcome::Show(view));
    }

    fn request(&mut self, operation: Operation) {
        self.push(Outcome::Request(operation));
    }

    fn navigate(&mut self, panel: PanelId, to: Location) {
        self.push(Outcome::Navigate { panel, to });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ZoneId;
    use crate::operation::DeleteMode;
    use crate::text::TextKey;

    fn text(key: &str) -> Text {
        Text::new(TextKey::new(key).unwrap())
    }

    mod positive {
        use super::*;

        #[test]
        fn a_vec_records_outcomes_in_order() {
            let place = Location { zone: ZoneId::new(1), path: "/tmp".into() };
            let view =
                ModuleView { title: text("demo.view.title"), body: ViewBody::Text { text: text("demo.view.body") } };
            let operation = Operation::Delete { items: vec![place.clone()], mode: DeleteMode::Trash };
            let mut out: Vec<Outcome> = Vec::new();
            out.show(view.clone());
            out.request(operation.clone());
            out.navigate(PanelId::Right, place.clone());
            assert_eq!(
                out,
                vec![
                    Outcome::Show(view),
                    Outcome::Request(operation),
                    Outcome::Navigate { panel: PanelId::Right, to: place },
                ]
            );
        }

        #[test]
        fn text_and_list_bodies_serialize_tagged() {
            let body = ViewBody::Text { text: text("demo.view.body") };
            let json = serde_json::to_value(&body).unwrap();
            assert_eq!(json["kind"], "text");
            assert_eq!(json["text"]["key"], "demo.view.body");

            let body = ViewBody::List { items: vec![ListItem { text: text("demo.view.one") }] };
            let json = serde_json::to_value(&body).unwrap();
            assert_eq!(json["kind"], "list");
            assert_eq!(json["items"][0]["text"]["key"], "demo.view.one");
        }

        #[test]
        fn module_view_serializes_tagged() {
            let view = ModuleView {
                title: text("demo.view.title"),
                body: ViewBody::Progress(ProgressView { label: text("demo.view.label"), done: 2, total: None }),
            };
            let json = serde_json::to_value(&view).unwrap();
            assert_eq!(json["body"]["kind"], "progress");
            assert_eq!(json["body"]["done"], 2);
            assert!(json["body"]["total"].is_null());
            assert_eq!(json["title"]["key"], "demo.view.title");

            let confirm = ViewBody::Confirm(ConfirmView {
                question: text("demo.view.question"),
                items: vec![],
                confirm: text("demo.view.confirm"),
                tone: Tone::Danger,
            });
            let json = serde_json::to_value(&confirm).unwrap();
            assert_eq!(json["kind"], "confirm");
            assert_eq!(json["tone"], "danger");
        }
    }
}
