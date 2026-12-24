//! The seventeen tools an agent calls: their names, descriptions and fields, in the order `tools/list` gives them; the
//! answer to a call and its line in the window.

mod acts;
mod answer;
mod reads;
mod refused;
mod wait;

use commander_core::{
    AGENT_TOOL_ACTIVATE_PANEL, AGENT_TOOL_ANSWER, AGENT_TOOL_CANCEL_OPERATION, AGENT_TOOL_FILTER,
    AGENT_TOOL_LIST_COMMANDS, AGENT_TOOL_OPEN, AGENT_TOOL_OPEN_PARENT, AGENT_TOOL_OPEN_ZONE, AGENT_TOOL_PICK,
    AGENT_TOOL_PUT_CURSOR, AGENT_TOOL_READ_LOG, AGENT_TOOL_READ_REPORT, AGENT_TOOL_READ_TRACE, AGENT_TOOL_READ_WINDOW,
    AGENT_TOOL_RUN_COMMAND, AGENT_TOOL_SELECT, AGENT_TOOL_WAIT_UNTIL, AgentOutcome, CoreKey, JournalRead, PanelId,
    Refusal, core_text,
};
use commander_engine::Engine;
use serde_json::{Map, Value, json};

use crate::player::{Call, Witness};
use crate::protocol::{Field, Kind, ROW as A_ROW};
use crate::session::Session;
use crate::words::Words;
use refused::ToolRefusal;

/// The core commands an agent never runs: the window's own, the stored settings, the quit, and (added by the steps
/// that make them, ruling C8) the two switches, and the user's own state (the history, the favourites). Looked at
/// before any id is looked up.
pub const NOT_EXPOSED: &[&str] = &[
    "open-settings",
    "show-keys",
    "toggle-agent-control",
    "toggle-debug-journal",
    "user-menu",
    "show-menu",
    "context-menu",
    "open-palette",
    "toggle-button-bar",
    "toggle-folders-first",
    "toggle-hidden",
    "clear-history",
    "add-favourite",
    "add-favourite-both",
    "quit",
    "viewer-zoom-in",
    "viewer-zoom-out",
    "viewer-actual-size",
    "viewer-fit",
    "viewer-rotate-right",
    "viewer-rotate-left",
    "viewer-slideshow",
    "viewer-wrap",
    "viewer-encoding",
    "viewer-find",
    "viewer-find-next",
    "viewer-find-previous",
    "viewer-go-to",
    "viewer-select-all",
    "viewer-copy",
    "viewer-outline",
    // Opens a panel of macOS in front of the user.
    "viewer-quick-look",
];

/// What a tool answers and its outcome in the session's list, or its refusal.
type Answered = Result<(Value, AgentOutcome), ToolRefusal>;

const MAX: u64 = u32::MAX as u64;

const PANEL: Field = Field::required("panel", Kind::Panel);
const ROW: Field = Field::optional("row", A_ROW);

const READ_WINDOW: [Field; 3] = [
    Field::optional("panel", Kind::Panel),
    Field::optional("first", Kind::Integer { min: 0, max: MAX }),
    Field::optional("count", Kind::Integer { min: 1, max: 256 }),
];
const READ_LOG: [Field; 1] = [Field::optional("from", Kind::Integer { min: 1, max: MAX })];
const READ_TRACE: [Field; 3] = [
    Field::optional("run", Kind::Integer { min: 0, max: MAX }),
    Field::optional("from", Kind::Integer { min: 0, max: MAX }),
    Field::optional("limit", Kind::Integer { min: 1, max: 500 }),
];
const LIST_COMMANDS: [Field; 1] = [Field::optional("query", Kind::Text)];
const RUN_COMMAND: [Field; 2] = [PANEL, Field::required("command", Kind::Text)];
const OPEN_ZONE: [Field; 2] = [PANEL, Field::required("zone", Kind::Text)];
const OPEN: [Field; 3] = [PANEL, Field::required("name", Kind::Text), ROW];
const PANEL_ONLY: [Field; 1] = [PANEL];
const PUT_CURSOR: [Field; 3] = [PANEL, Field::required("name", Kind::Text), ROW];
const SELECT: [Field; 2] = [PANEL, Field::required("names", Kind::Names)];
const PICK: [Field; 2] = [Field::required("item", Kind::Text), Field::optional("other", Kind::Flag)];
const FILTER: [Field; 2] = [PANEL, Field::required("text", Kind::Typed)];
const ANSWER: [Field; 4] = [
    Field::required("question", Kind::Integer { min: 1, max: MAX }),
    Field::required("answer", Kind::Answer),
    Field::optional("forAll", Kind::Flag),
    Field::optional("values", Kind::Values),
];
const NO_FIELDS: [Field; 0] = [];
const WAIT_UNTIL: [Field; 3] = [
    Field::required("what", Kind::What),
    Field::optional("panel", Kind::Panel),
    Field::optional("limitMs", Kind::Integer { min: 1, max: 60_000 }),
];

/// The tools, in the order `tools/list` gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    ReadWindow,
    ReadReport,
    ReadLog,
    ReadTrace,
    ListCommands,
    RunCommand,
    OpenZone,
    Open,
    OpenParent,
    ActivatePanel,
    PutCursor,
    Select,
    Pick,
    Filter,
    Answer,
    CancelOperation,
    WaitUntil,
}

impl Tool {
    pub(crate) const ALL: [Tool; 17] = [
        Self::ReadWindow,
        Self::ReadReport,
        Self::ReadLog,
        Self::ReadTrace,
        Self::ListCommands,
        Self::RunCommand,
        Self::OpenZone,
        Self::Open,
        Self::OpenParent,
        Self::ActivatePanel,
        Self::PutCursor,
        Self::Select,
        Self::Pick,
        Self::Filter,
        Self::Answer,
        Self::CancelOperation,
        Self::WaitUntil,
    ];

    /// The protocol's name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::ReadWindow => "read_window",
            Self::ReadReport => "read_report",
            Self::ReadLog => "read_log",
            Self::ReadTrace => "read_trace",
            Self::ListCommands => "list_commands",
            Self::RunCommand => "run_command",
            Self::OpenZone => "open_zone",
            Self::Open => "open",
            Self::OpenParent => "open_parent",
            Self::ActivatePanel => "activate_panel",
            Self::PutCursor => "put_cursor",
            Self::Select => "select",
            Self::Pick => "pick",
            Self::Filter => "filter",
            Self::Answer => "answer",
            Self::CancelOperation => "cancel_operation",
            Self::WaitUntil => "wait_until",
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::ReadWindow => {
                "Reads what the window shows: both panels (place, folder, rows, cursor, selection, status), the tabs of the places, the open question with the answers you may give, the running operation and this session, in the window's words. A shown file is told by its name, its mode, the viewer's notes and, when it cannot be shown, why, never by its content."
            }
            Self::ReadReport => {
                "Reads the report of the last operation that ended: how it ended, its summary and its lines."
            }
            Self::ReadLog => "Reads this session's commands and their outcomes, as the window lists them.",
            Self::ReadTrace => {
                "Reads the debug journal of the operations, when the user turned it on in the Help menu."
            }
            Self::ListCommands => {
                "Lists the commands run_command may run: id, title, keys, menu place, and whether it applies now; query filters by title."
            }
            Self::RunCommand => {
                "Runs a command on a panel by its id: a module's action (with a dot, such as file-operations.copy) or a core command (such as select-all, sort-by-size, eject-zone)."
            }
            Self::OpenZone => "Opens in a panel the place whose tab shows this name.",
            Self::Open => "Opens the folder of this name in a panel; row tells apart two rows that show the same name.",
            Self::OpenParent => "Opens the folder above the panel's folder.",
            Self::ActivatePanel => "Makes a panel the active one.",
            Self::PutCursor => {
                "Puts a panel's cursor on the entry of this name; row tells apart two rows that show the same name."
            }
            Self::Select => "Toggles the selection of each named entry, as a click does.",
            Self::Pick => {
                "Picks an item of the open list (history, recent folders, places, favourites) by its label as read_window words it, or by its detail when two share a label; other opens it in the other panel; a group of favourites is entered."
            }
            Self::Filter => {
                "Filters a panel's rows as its quick filter does: the names holding the text, or those a mask matches when it has * or ?; folders are filtered too. An empty text clears it."
            }
            Self::Answer => {
                "Answers the question the window shows with one of its answers; one that only the user may give is refused and the question stays for the user."
            }
            Self::CancelOperation => "Cancels the running operation; what it did so far stays.",
            Self::WaitUntil => {
                "Waits until an operation ends, a question is asked, a panel has listed its folder, or the places change; at most limitMs (10 000 unless given)."
            }
        }
    }

    pub(crate) fn fields(self) -> &'static [Field] {
        match self {
            Self::ReadWindow => &READ_WINDOW,
            Self::ReadReport | Self::CancelOperation => &NO_FIELDS,
            Self::ReadLog => &READ_LOG,
            Self::ReadTrace => &READ_TRACE,
            Self::ListCommands => &LIST_COMMANDS,
            Self::RunCommand => &RUN_COMMAND,
            Self::OpenZone => &OPEN_ZONE,
            Self::Open => &OPEN,
            Self::OpenParent | Self::ActivatePanel => &PANEL_ONLY,
            Self::PutCursor => &PUT_CURSOR,
            Self::Select => &SELECT,
            Self::Pick => &PICK,
            Self::Filter => &FILTER,
            Self::Answer => &ANSWER,
            Self::WaitUntil => &WAIT_UNTIL,
        }
    }

    pub(crate) fn by_name(name: &str) -> Option<Tool> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    /// `core.agent.tool.read-window` …: its words in the window's list (`AGENT_TOOL_*`).
    pub(crate) fn words(self) -> CoreKey {
        match self {
            Self::ReadWindow => AGENT_TOOL_READ_WINDOW,
            Self::ReadReport => AGENT_TOOL_READ_REPORT,
            Self::ReadLog => AGENT_TOOL_READ_LOG,
            Self::ReadTrace => AGENT_TOOL_READ_TRACE,
            Self::ListCommands => AGENT_TOOL_LIST_COMMANDS,
            Self::RunCommand => AGENT_TOOL_RUN_COMMAND,
            Self::OpenZone => AGENT_TOOL_OPEN_ZONE,
            Self::Open => AGENT_TOOL_OPEN,
            Self::OpenParent => AGENT_TOOL_OPEN_PARENT,
            Self::ActivatePanel => AGENT_TOOL_ACTIVATE_PANEL,
            Self::PutCursor => AGENT_TOOL_PUT_CURSOR,
            Self::Select => AGENT_TOOL_SELECT,
            Self::Pick => AGENT_TOOL_PICK,
            Self::Filter => AGENT_TOOL_FILTER,
            Self::Answer => AGENT_TOOL_ANSWER,
            Self::CancelOperation => AGENT_TOOL_CANCEL_OPERATION,
            Self::WaitUntil => AGENT_TOOL_WAIT_UNTIL,
        }
    }
}

/// What a call answers, and whether it failed. A session the engine ended (Disconnect, the switch, a listening that
/// ended) is refused `disconnected` before anything is read or played. The events received before it are told
/// `witness` first, so a read sees them; then the call is a line of the session in the window, refused or not. A note
/// the engine refuses (the session ended meanwhile) leaves the answer as it is.
pub(crate) fn call(
    session: &mut Session<'_>,
    tool: Tool,
    arguments: &Map<String, Value>,
    witness: &mut dyn Witness,
) -> (Value, bool) {
    if !session.is_open() {
        return refusal(session.engine(), &refused::disconnected());
    }
    session.catch_up(witness);
    let details = details(session, tool, arguments);
    let answered = answered(session, tool, arguments, witness);
    let outcome = match &answered {
        Ok((_, outcome)) => outcome.clone(),
        Err(refusal) => AgentOutcome::Refused { reason: refusal.text.clone() },
    };
    let engine = session.engine();
    // `NoAgent`: the engine ended the session; `serve` ends after this answer.
    let _ = engine.agent_note(session.id(), core_text(tool.words()), details, outcome);
    match answered {
        Ok((structured, _)) => (structured, false),
        Err(refused) => refusal(engine, &refused),
    }
}

/// A refusal as a call answers it: its code and its words.
fn refusal(engine: &Engine, refusal: &ToolRefusal) -> (Value, bool) {
    let message =
        Words::of(engine).map_or_else(|_| refusal.text.key().as_str().to_owned(), |words| words.text(&refusal.text));
    (json!({ "code": refusal.code, "message": message }), true)
}

/// What `tool` answers. The schema checked the arguments' presence and shapes before (`-32602`).
fn answered(
    session: &mut Session<'_>,
    tool: Tool,
    arguments: &Map<String, Value>,
    witness: &mut dyn Witness,
) -> Answered {
    let read =
        |read: Result<Value, Refusal>| read.map(|value| (value, AgentOutcome::Done)).map_err(ToolRefusal::of_refusal);
    let row = number(arguments, "row");
    match tool {
        Tool::ReadWindow => read(reads::window(
            session,
            panel(arguments),
            number(arguments, "first").unwrap_or(0),
            number(arguments, "count").unwrap_or(reads::ROWS),
        )),
        Tool::ReadReport => read(reads::report(session)),
        Tool::ReadLog => read(reads::log(session.engine(), number(arguments, "from").unwrap_or(1))),
        Tool::ListCommands => read(reads::commands(session.engine(), text(arguments, "query").unwrap_or(""))),
        Tool::ReadTrace => read(reads::trace(
            session.engine(),
            JournalRead {
                run: number(arguments, "run").map(u64::from),
                from: number(arguments, "from").map_or(0, u64::from),
                limit: number(arguments, "limit").unwrap_or(reads::TRACE_LINES),
            },
        )),
        Tool::RunCommand => {
            acts::run_command(session, given_panel(arguments)?, given_text(arguments, "command")?, witness)
        }
        Tool::OpenZone => acts::open_zone(session, given_panel(arguments)?, given_text(arguments, "zone")?, witness),
        Tool::Open => acts::open(session, given_panel(arguments)?, given_text(arguments, "name")?, row, witness),
        Tool::OpenParent => acts::play(session, Call::Parent { panel: given_panel(arguments)? }, witness),
        Tool::ActivatePanel => acts::play(session, Call::Activate { panel: given_panel(arguments)? }, witness),
        Tool::PutCursor => {
            acts::put_cursor(session, given_panel(arguments)?, given_text(arguments, "name")?, row, witness)
        }
        Tool::Select => acts::select(session, given_panel(arguments)?, &acts::names(arguments.get("names")), witness),
        Tool::Pick => acts::pick(session, given_text(arguments, "item")?, flag(arguments, "other"), witness),
        Tool::Filter => acts::filter(session, given_panel(arguments)?, given_text(arguments, "text")?, witness),
        Tool::Answer => answer::answer(session, arguments, witness),
        Tool::CancelOperation => acts::cancel_operation(session, witness),
        Tool::WaitUntil => wait::wait_until(
            session,
            given_text(arguments, "what")?,
            panel(arguments),
            number(arguments, "limitMs"),
            witness,
        ),
    }
}

/// The call's arguments as the agent gave them, in its tool's field order: a text as it is, a number in digits; a
/// selection's names (`name#row` with a row) and an answer's values (`answer::details`) by their own rule.
fn details(session: &Session<'_>, tool: Tool, arguments: &Map<String, Value>) -> Vec<String> {
    match tool {
        Tool::Answer => {
            let shown = session.engine().peek().ok().and_then(|snapshot| snapshot.question);
            answer::details(arguments, shown.as_ref())
        }
        Tool::Select => {
            let names = acts::names(arguments.get("names")).into_iter().map(|(name, row)| match row {
                Some(row) => format!("{name}#{row}"),
                None => name,
            });
            text(arguments, "panel").map(str::to_owned).into_iter().chain(names).collect()
        }
        _ => tool
            .fields()
            .iter()
            .filter_map(|field| match arguments.get(field.name)? {
                Value::String(text) => Some(text.clone()),
                Value::Number(number) => Some(number.to_string()),
                Value::Bool(true) => Some(field.name.to_owned()),
                _ => None,
            })
            .collect(),
    }
}

/// The `panel` argument, when given.
fn panel(arguments: &Map<String, Value>) -> Option<PanelId> {
    match arguments.get("panel")?.as_str()? {
        "left" => Some(PanelId::Left),
        "right" => Some(PanelId::Right),
        _ => None,
    }
}

/// The `panel` a tool needs; the schema made it given.
fn given_panel(arguments: &Map<String, Value>) -> Result<PanelId, ToolRefusal> {
    panel(arguments).ok_or_else(missing)
}

/// A text argument, when given.
fn text<'a>(arguments: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    arguments.get(name)?.as_str()
}

/// A text a tool needs; the schema made it given.
fn given_text<'a>(arguments: &'a Map<String, Value>, name: &str) -> Result<&'a str, ToolRefusal> {
    text(arguments, name).ok_or_else(missing)
}

/// An argument the schema requires is missing: never, since the protocol checks it first.
fn missing() -> ToolRefusal {
    ToolRefusal::of_error(&commander_core::CommandError::Internal)
}

/// A flag argument: `false` unless given `true`.
fn flag(arguments: &Map<String, Value>, name: &str) -> bool {
    arguments.get(name).and_then(Value::as_bool).unwrap_or(false)
}

/// A whole-number argument, when given; the schema keeps it within `u32`.
fn number(arguments: &Map<String, Value>, name: &str) -> Option<u32> {
    arguments.get(name)?.as_u64().and_then(|number| u32::try_from(number).ok())
}
