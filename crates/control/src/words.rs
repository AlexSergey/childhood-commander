//! What the reads give the agent: the window's texts in its words, and the shapes of the reads.

#[cfg(test)]
mod tests;

use commander_core::{
    AgentPlace, AgentSessionId, AnswerKey, CommandError, Dictionary, EntryKind, FavouriteKind, FieldId, LineKind,
    OperationId, PanelId, Phase, PickerItemKind, PickerKind, PlaceState, QuestionId, Text, TextArg, TextKey,
    ViewerMode, ZoneKind,
};
use commander_engine::Engine;
use serde::Serialize;
use serde_json::{Map, Value};

/// The window's dictionary of the snapshot's locale.
#[derive(Debug)]
pub(crate) struct Words {
    dictionary: Dictionary,
}

impl Words {
    pub(crate) fn of(engine: &Engine) -> Result<Words, CommandError> {
        let locale = String::from(engine.peek()?.locale);
        Ok(Self { dictionary: engine.dictionary(&locale)? })
    }

    /// The words of a dictionary given as JSON.
    #[cfg(test)]
    pub(crate) fn of_english(json: &str) -> Words {
        Words { dictionary: Dictionary::parse("core", json).unwrap() }
    }

    /// `text` in words: `Dictionary::words`, and for a key the dictionary has only as plural forms, the form its
    /// `count` argument picks (`.one` for 1, else `.other`, the English rule; the only locale shipped), the texts of a
    /// list argument picked the same way.
    pub(crate) fn text(&self, text: &Text) -> String {
        self.dictionary.words(&self.picked(text))
    }

    /// `text` with its plural form picked, and that of every text in a list argument.
    fn picked(&self, text: &Text) -> Text {
        let key = self.form(text).unwrap_or_else(|| text.key().clone());
        text.args().iter().fold(Text::new(key), |picked, (name, arg)| {
            let arg = match arg {
                TextArg::List(items) => TextArg::List(items.iter().map(|item| self.picked(item)).collect()),
                other => other.clone(),
            };
            picked.with(name, arg)
        })
    }

    /// The plural key `text`'s `count` picks, when the dictionary has its key only as plural forms.
    fn form(&self, text: &Text) -> Option<TextKey> {
        let key = text.key().as_str();
        if self.dictionary.get(key).is_some() {
            return None;
        }
        let form = match text.args().get("count")? {
            TextArg::Count(1) => "one",
            TextArg::Count(_) => "other",
            _ => return None,
        };
        [format!("{key}.{form}"), format!("{key}.other")]
            .into_iter()
            .find(|plural| self.dictionary.get(plural).is_some())
            .and_then(|plural| TextKey::new(&plural).ok())
    }

    /// `value` with every `Text` in it worded: each JSON object whose members are exactly `key` (a string) and `args`
    /// (an object), parsed back to a `Text`, becomes its words. For a question's body.
    pub(crate) fn value(&self, value: Value) -> Value {
        match value {
            Value::Object(object) => match as_text(&object) {
                Some(text) => Value::String(self.text(&text)),
                None => Value::Object(object.into_iter().map(|(name, member)| (name, self.value(member))).collect()),
            },
            Value::Array(items) => Value::Array(items.into_iter().map(|item| self.value(item)).collect()),
            other => other,
        }
    }
}

/// The `Text` an object is, when it is one.
fn as_text(object: &Map<String, Value>) -> Option<Text> {
    let is_text = object.len() == 2
        && object.get("key").is_some_and(Value::is_string)
        && object.get("args").is_some_and(Value::is_object);
    is_text.then(|| serde_json::from_value(Value::Object(object.clone())).ok()).flatten()
}

/// `read_window`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WindowRead {
    pub(crate) active: PanelId,
    pub(crate) panels: PanelsRead,
    pub(crate) zones: Vec<ZoneRead>,
    /// The favourites' tabs, in order.
    pub(crate) favourites: Vec<FavouriteRead>,
    pub(crate) question: Option<QuestionRead>,
    /// The picker open now, worded; `null` without one.
    pub(crate) picker: Option<PickerRead>,
    /// The full viewer; `null` while no file is shown.
    pub(crate) viewer: Option<ViewerRead>,
    /// The quick view; `null` while it is off.
    pub(crate) quick_view: Option<ViewerRead>,
    pub(crate) operation: Option<OperationRead>,
    pub(crate) agent: Option<AgentRead>,
    pub(crate) linked: bool,
}

/// A viewer as an agent reads it: what is shown and how, never what is in it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ViewerRead {
    pub(crate) name: String,
    pub(crate) mode: ViewerMode,
    pub(crate) modes: Vec<ViewerMode>,
    /// The viewer's notes, worded.
    pub(crate) notes: Vec<String>,
    /// Why nothing is shown, worded; `null` when something is.
    pub(crate) failed: Option<String>,
    /// The place among the folder's pictures, from 1, and their number; `null` for what is not browsed.
    pub(crate) at: Option<u32>,
    pub(crate) of: Option<u32>,
}

/// Both panels; with `panel` given, the other is `None`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PanelsRead {
    pub(crate) left: Option<PanelRead>,
    pub(crate) right: Option<PanelRead>,
}

/// One panel: its tab's name, its folder, a window of its rows, its cursor and its lines.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PanelRead {
    pub(crate) zone: String,
    pub(crate) folder: Vec<String>,
    pub(crate) rows: RowsRead,
    pub(crate) cursor: Option<CursorRead>,
    pub(crate) selected: u32,
    pub(crate) status: String,
    pub(crate) notice: Option<String>,
    pub(crate) stale: bool,
    pub(crate) filter: FilterRead,
}

/// A panel's filter as the window shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FilterRead {
    pub(crate) quick: Option<String>,
    pub(crate) mask: Option<String>,
    pub(crate) left_out: u32,
}

/// The rows read from `first`, of `total`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RowsRead {
    pub(crate) first: u32,
    pub(crate) total: u32,
    pub(crate) entries: Vec<RowRead>,
}

/// One row: a size in bytes and a date in seconds since 1970, when known.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RowRead {
    pub(crate) name: String,
    pub(crate) row: u32,
    pub(crate) kind: EntryKind,
    pub(crate) size: Option<u64>,
    pub(crate) modified: Option<u64>,
    pub(crate) selected: bool,
    pub(crate) hidden: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CursorRead {
    pub(crate) name: String,
    pub(crate) row: u32,
}

/// One tab of the places.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ZoneRead {
    pub(crate) name: String,
    pub(crate) kind: ZoneKind,
    pub(crate) space: Option<SpaceRead>,
    pub(crate) notice: Option<String>,
    pub(crate) read_only: bool,
    pub(crate) mounted: bool,
}

/// One favourite's tab: the agent reads the list and never edits it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FavouriteRead {
    pub(crate) name: String,
    pub(crate) kind: FavouriteKind,
    pub(crate) available: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SpaceRead {
    pub(crate) free: u64,
    pub(crate) total: u64,
}

/// The question shown, with what the agent may answer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QuestionRead {
    pub(crate) id: QuestionId,
    pub(crate) title: String,
    pub(crate) message: Option<String>,
    pub(crate) danger: Option<String>,
    pub(crate) body: Value,
    pub(crate) answers: Vec<AnswerRead>,
    pub(crate) for_all: Option<String>,
    pub(crate) fields: Vec<FieldRead>,
    pub(crate) problems: Vec<ProblemRead>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnswerRead {
    pub(crate) key: AnswerKey,
    pub(crate) label: String,
    pub(crate) agent_may: bool,
}

/// A field: a secret's value is always `null`; `options` only for a choice.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FieldRead {
    pub(crate) id: FieldId,
    pub(crate) kind: &'static str,
    pub(crate) label: String,
    pub(crate) value: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) options: Option<Vec<OptionRead>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OptionRead {
    pub(crate) value: String,
    pub(crate) label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProblemRead {
    pub(crate) field: FieldId,
    pub(crate) text: String,
}

/// The open picker: its list, its panel, its title and group in words, the text typed and the items it shows.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PickerRead {
    pub(crate) kind: PickerKind,
    pub(crate) panel: PanelId,
    pub(crate) title: String,
    pub(crate) group: Option<String>,
    pub(crate) typed: String,
    pub(crate) items: Vec<PickerItemRead>,
}

/// One item of the open picker; `label` is what `pick` is given.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PickerItemRead {
    pub(crate) label: String,
    pub(crate) detail: Option<String>,
    pub(crate) letter: Option<char>,
    pub(crate) state: PlaceState,
    pub(crate) kind: PickerItemKind,
    pub(crate) current: bool,
}

/// The running operation; `phase` is `None` before its first progress.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OperationRead {
    pub(crate) id: OperationId,
    pub(crate) title: String,
    pub(crate) phase: Option<Phase>,
    pub(crate) items: CountRead,
    pub(crate) bytes: CountRead,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CountRead {
    pub(crate) done: u64,
    pub(crate) total: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentRead {
    pub(crate) session: AgentSessionId,
    pub(crate) place: AgentPlace,
}

/// `read_report`: `reason` for `failed` and `refused` only.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReportRead {
    pub(crate) operation: OperationId,
    pub(crate) outcome: &'static str,
    pub(crate) summary: String,
    pub(crate) lines: Vec<LineRead>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reason: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LineRead {
    pub(crate) kind: LineKind,
    pub(crate) text: String,
}

/// `read_log`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LogRead {
    pub(crate) lines: Vec<LogLineRead>,
    pub(crate) dropped: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LogLineRead {
    pub(crate) number: u32,
    pub(crate) tool: String,
    pub(crate) details: Vec<String>,
    pub(crate) outcome: OutcomeRead,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum OutcomeRead {
    Done,
    Refused { reason: String },
    Running,
    NotReached,
}

/// `list_commands`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CommandsRead {
    pub(crate) commands: Vec<CommandRead>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CommandRead {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) keys: Vec<String>,
    pub(crate) menu: Vec<String>,
    pub(crate) enabled: bool,
}
