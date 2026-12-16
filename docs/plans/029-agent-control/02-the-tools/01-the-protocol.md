# 029/02/01 — The protocol

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core, control, e2e, docs

The messages of the Model Context Protocol (MCP) as the tools need them: JSON-RPC 2.0, one JSON object a line, read with
a limit; `initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call`; the fifteen tools with their
schemas, checked before anything reaches the engine; the session that opens on the engine and ends with its stream.
Every tool answers `not-exposed` in this step; 02/02 and 02/03 build them. The design:
[`../00-design.md`](../00-design.md), "Implementation", "The control crate": "The protocol", "The tools" (the table and
its schemas), "The session"; "Limits"; "Test doubles and fixtures"; "Tests by plan" 2; decision 3; agent's calls 12, 27,
28.

**After this step** `commander_control::serve(engine, place, input, output)` answers a client's `initialize`, lists the
tools and refuses each call with `not-exposed`; the session is open on the engine while it runs.

## Consumes

- 01/01: `AgentPlace`, `AgentSessionId`, `CommandError`, `Refusal`. 01/02: `Engine::agent_connected`,
  `Engine::agent_disconnected`, `Engine::set_agent_listening` (the tests), `Snapshot.agent`, `Engine::dictionary`,
  `Snapshot.locale`. 01/03: the crate `commander-control` (the player is taken by 02/02).
- As built: `Dictionary::words`, the `catalog!` of `crates/core/src/texts.rs`, `crates/core/locales/en.json`,
  `crates/e2e/tests/it/support/mod.rs` (`engine`, `settle`, `GUARD`), `assert_golden`'s way of `UPDATE_GOLDEN`.

## Files

- `crates/control/Cargo.toml`: `serde_json` (workspace). `Cargo.lock`.
- `crates/control/src/lib.rs`: `mod protocol; mod session; mod tools;` and their `pub use`.
- `crates/control/src/protocol.rs` (new), `protocol/schema.rs` (new), `protocol/tests.rs` (new).
- `crates/control/src/tools.rs` (new): the tools, their order, descriptions and fields; every call refused
  `not-exposed`.
- `crates/control/src/session.rs` (new): `Session`, `serve`, `ControlError`.
- `fixtures/control/tools.json` (new, written by the test with `UPDATE_GOLDEN=1`); `.prettierignore`:
  `fixtures/control`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json`: the control's own refusals.
- `crates/e2e/tests/it/agent/session.rs` (new), `agent/mod.rs`.
- `docs/architecture/README.md`, `docs/dependencies.md`.

## Produces

```rust
// crates/control/src/protocol.rs
/// The longest message read: 1 MiB, its `\n` not counted.
pub const MESSAGE_LIMIT: usize = 1 << 20;
/// The protocol's versions answered, the newest first.
pub const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// One line of the stream.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Line { Message(Vec<u8>), TooLong, End }
/// Reads up to the next `\n`, keeping at most `limit` bytes: a longer line is read to its end and dropped
/// (`TooLong`). A last line without `\n` is a `Message`; then `End`.
pub(crate) fn read_line(reader: &mut impl BufRead, limit: usize) -> io::Result<Line>;

/// What a line asks for.
pub(crate) enum Handled {
    /// Written back as it is: a result or a JSON-RPC error.
    Reply(Vec<u8>),
    /// A `tools/call` whose arguments fit the tool's schema: the session answers it with `tool_result`.
    Call { id: Value, tool: Tool, arguments: Map<String, Value> },
    /// A notification: nothing is written.
    Silent,
}
/// The state of one connection's protocol: whether `initialize` was answered.
#[derive(Debug, Default)]
pub(crate) struct Protocol { initialized: bool }
impl Protocol { pub(crate) fn handle(&mut self, line: &[u8]) -> Handled; }

/// The answer to a tool's call: its JSON as text and as structured content.
pub(crate) fn tool_result(id: &Value, structured: &Value, is_error: bool) -> Vec<u8>;
/// The answer to a line over `MESSAGE_LIMIT`: `-32600`, `id` null.
pub(crate) fn too_long() -> Vec<u8>;
/// The one line a second connection gets before it is closed: `-32001`, "Another agent is connected to this window.",
/// `id` null, `\n` ended.
pub fn another_agent() -> Vec<u8>;

// crates/control/src/tools.rs
/// The tools, in the order `tools/list` gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool { ReadWindow, ReadReport, ReadLog, ReadTrace, ListCommands, RunCommand, OpenZone, Open,
    OpenParent, ActivatePanel, PutCursor, Select, Answer, CancelOperation, WaitUntil }
impl Tool {
    pub(crate) const ALL: [Tool; 15];
    /// `read_window` …: the protocol's name.
    pub(crate) fn name(self) -> &'static str;
    pub(crate) fn description(self) -> &'static str;
    pub(crate) fn fields(self) -> &'static [Field];
    pub(crate) fn by_name(name: &str) -> Option<Tool>;
}

// crates/control/src/protocol/schema.rs
pub(crate) struct Field { pub(crate) name: &'static str, pub(crate) kind: Kind, pub(crate) required: bool }
pub(crate) enum Kind { Panel, Text, Integer { min: u64, max: u64 }, Flag, Answer, Names, Values, What }
/// `{ type: "object", properties, required, additionalProperties: false }`.
pub(crate) fn input_schema(fields: &[Field]) -> Value;
/// The arguments, checked: an object (absent is `{}`) whose every member is a field, of its kind, in its range, every
/// required one there. `Err` holds `"<field>: <why>"`, the `data` of the `-32602`.
pub(crate) fn check(arguments: Option<&Value>, fields: &[Field]) -> Result<Map<String, Value>, String>;

// crates/control/src/session.rs
/// How long a command's own end is waited for in a session before it answers `running`.
pub const SESSION_GUARD: Duration = Duration::from_secs(60);

/// The answer to one line: `None` for a notification. `serve` loops it; the tests call it.
pub struct Session<'e> { engine: &'e Engine, id: AgentSessionId, protocol: Protocol }
impl<'e> Session<'e> {
    /// `agent_connected(place)`: `Refused` with the engine's refusal (`control-off`, `agent-connected`).
    pub fn open(engine: &'e Engine, place: AgentPlace) -> Result<Self, ControlError>;
    pub fn id(&self) -> AgentSessionId;
    /// Whether the engine still has this session open (`Snapshot.agent`): Disconnect and the switch end it there.
    pub fn is_open(&self) -> bool;
    pub fn answer(&mut self, line: &[u8]) -> Option<Vec<u8>>;
}
/// Dropping a session ends it: `agent_disconnected` (nothing when the engine ended it already).
impl Drop for Session<'_> { fn drop(&mut self); }

/// One agent's session on `engine`: `agent_connected` first, `agent_disconnected` when the input ends, the output
/// fails, or the engine says the session ended (Disconnect, the switch).
pub fn serve(engine: &Engine, place: AgentPlace, input: impl BufRead, output: impl Write) -> Result<(), ControlError>;

#[derive(Debug, thiserror::Error)]
pub enum ControlError {
    #[error("the engine refused the session: {}", .0.code)] Refused(Refusal),
    #[error(transparent)] Io(#[from] std::io::Error),
}
```

`lib.rs` re-exports `ControlError`, `MESSAGE_LIMIT`, `SESSION_GUARD`, `Session`, `VERSIONS`, `another_agent`, `serve`.

**`Protocol::handle`, in this order** (each error is `{"jsonrpc":"2.0","id":…,"error":{"code":…,"message":…}}`, with
`"data":"<why>"` for `-32602`; the messages are JSON-RPC's own: "Parse error", "Invalid Request", "Method not found",
"Invalid params"):

1. A line of whitespace alone: `Silent` (nothing to answer).
2. Not JSON: `-32700`, `id` null.
3. An array (a batch), not an object, no `"jsonrpc":"2.0"`, a `method` that is not a string, an `id` that is neither a
   string nor an integer: `-32600`, `id` the line's when it is a string or an integer, else null.
4. No `id`: a notification. `notifications/initialized` and any other: `Silent`.
5. Before `initialize` was answered, any method but `initialize` and `ping`: `-32600`.
6. `initialize`: `params.protocolVersion` one of `VERSIONS` → that one, else `VERSIONS[0]`; the result
   `{ protocolVersion, capabilities: { tools: { listChanged: false } }, serverInfo: { name: "childhood-commander",
   version: env!("CARGO_PKG_VERSION") }, instructions }`; `initialized` set. A second `initialize` is answered the same.
   `instructions`: "This is the window of Childhood Commander, a two-panel file manager for macOS: read it with
   read_window and act with the other tools, as a person would with the keyboard and the menus. An answer that only the
   user may give is refused with needs-the-user, and the question stays in the window for the user to answer."
7. `ping`: `{}`.
8. `tools/list` (`params.cursor` ignored, one page): `{ tools: [{ name, description, inputSchema }] }`, in
   `Tool::ALL`'s order.
9. `tools/call`: `params.name` not a tool → `-32602` (`data` "name: no such tool"); `check(params.arguments)` refused
   → `-32602` with its `data`; else `Call`.
10. Any other method: `-32601`.

`tool_result`: `{"jsonrpc":"2.0","id":…,"result":{"content":[{"type":"text","text":<structured, written as compact
JSON>}],"structuredContent":<structured>,"isError":<is_error>}}`. Every line written is compact JSON and `\n`.

**The tools** (`tools/list` in this order; the design's table): their `inputSchema`s from these fields, every schema
`additionalProperties: false`. A field's kind gives its JSON Schema: `Panel`
`{"type":"string","enum":["left","right"]}`; `Text` `{"type":"string","minLength":1}`; `Integer`
`{"type":"integer","minimum":min,"maximum":max}`; `Flag` `{"type":"boolean"}`; `Answer` the 12 `AnswerKey`s kebab-case
as an `enum`; `Names` an array of 1 to 1 000 items, each a `Text` or `{ name: Text, row: Integer ≥ 0 }` (both required);
`Values` an object whose values are a string or a boolean; `What` the `enum` `operation-ended`, `question-asked`,
`panel-listed`, `zones-changed`.

| Tool | Fields (`?` optional) | Description |
| --- | --- | --- |
| `read_window` | `panel?` Panel, `first?` Integer 0–4 294 967 295, `count?` Integer 1–256 | Reads what the window shows: both panels (place, folder, rows, cursor, selection, status), the tabs of the places, the open question with the answers you may give, the running operation and this session, in the window's words. |
| `read_report` | — | Reads the report of the last operation that ended: how it ended, its summary and its lines. |
| `read_log` | `from?` Integer 1–4 294 967 295 | Reads this session's commands and their outcomes, as the window lists them. |
| `read_trace` | `run?` Integer 0–max, `from?` Integer 0–max, `limit?` Integer 1–500 | Reads the debug journal of the operations, when the user turned it on in the Help menu. |
| `list_commands` | `query?` Text | Lists the commands run_command may run: id, title, keys, menu place, and whether it applies now; query filters by title. |
| `run_command` | `panel` Panel, `command` Text | Runs a command on a panel by its id: a module's action (with a dot, such as file-operations.copy) or a core command (such as select-all, sort-by-size, eject-zone). |
| `open_zone` | `panel` Panel, `zone` Text | Opens in a panel the place whose tab shows this name. |
| `open` | `panel` Panel, `name` Text, `row?` Integer 0–max | Opens the folder of this name in a panel; row tells apart two rows that show the same name. |
| `open_parent` | `panel` Panel | Opens the folder above the panel's folder. |
| `activate_panel` | `panel` Panel | Makes a panel the active one. |
| `put_cursor` | `panel` Panel, `name` Text, `row?` Integer 0–max | Puts a panel's cursor on the entry of this name; row tells apart two rows that show the same name. |
| `select` | `panel` Panel, `names` Names | Toggles the selection of each named entry, as a click does. |
| `answer` | `question` Integer 1–max, `answer` Answer, `forAll?` Flag, `values?` Values | Answers the question the window shows with one of its answers; one that only the user may give is refused and the question stays for the user. |
| `cancel_operation` | — | Cancels the running operation; what it did so far stays. |
| `wait_until` | `what` What, `panel?` Panel, `limitMs?` Integer 1–60 000 | Waits until an operation ends, a question is asked, a panel has listed its folder, or the places change; at most limitMs (10 000 unless given). |

`max` is `u32::MAX` (4 294 967 295). `check` adds one rule the schema cannot say: `wait_until` with `what`
`panel-listed` and no `panel` → `"panel: needed by panel-listed"`.

**The session.** `answer`: `Handled::Reply` as it is; `Silent` → `None`; `Call` → `tools::call(self, tool, arguments)` →
`tool_result`. The session holds no `Player` yet: 02/02 adds it (with `place`, `answer_with` and its witness), 02/03
`open_with_guard`; each is added where it is first read, so no field or parameter is dead in between. In this step
`tools::call` refuses every tool: `{ code: "not-exposed", message }`, `isError: true`, and calls nothing of the engine;
the session's `agent_note` comes with 02/02. The message is `core.agent.refused.not-exposed` worded by
`Dictionary::words` in the snapshot's locale (`Engine::dictionary`).

`serve`: `Session::open`; then `read_line(&mut input, MESSAGE_LIMIT)` in a loop: `End` → the end; `TooLong` →
`too_long()` written; `Message` → `answer`, its bytes written and flushed; after each line, `!is_open()` → the end. A
write that fails is `Io`. The session is dropped at every end, so `agent_disconnected` runs once.

**The control's own refusals**, catalog constants and English, used from 02/02 and 02/03 (all here, so the core's key
tests hold in every step):

| Constant | Key | English |
| --- | --- | --- |
| `AGENT_REFUSED_NOT_LISTED` | `core.agent.refused.not-listed` | “{name}” is not listed in that panel. |
| `AGENT_REFUSED_AMBIGUOUS_NAME` | `core.agent.refused.ambiguous-name` | Two or more rows show “{name}”: give its row. |
| `AGENT_REFUSED_NO_SUCH_ZONE` | `core.agent.refused.no-such-zone` | No tab shows “{name}”. |
| `AGENT_REFUSED_AMBIGUOUS_ZONE` | `core.agent.refused.ambiguous-zone` | Two or more tabs show “{name}”. |
| `AGENT_REFUSED_NOT_EXPOSED` | `core.agent.refused.not-exposed` | An agent cannot run this. You can, in the window. |
| `AGENT_REFUSED_UNKNOWN_COMMAND` | `core.agent.refused.unknown-command` | There is no command “{command}”. |
| `AGENT_REFUSED_NO_QUESTION` | `core.agent.refused.no-question` | No question is shown. |
| `AGENT_REFUSED_NO_OPERATION` | `core.agent.refused.no-operation` | No operation is running. |
| `AGENT_REFUSED_DISCONNECTED` | `core.agent.refused.disconnected` | The agent's session has ended. |

## Tests

`crates/control/src/protocol/tests.rs` (pure: byte strings, a `Cursor` as the reader), `mod negative`:

- `a_line_that_is_not_json_is_a_parse_error` — `-32700`, `id` null.
- `a_batch_is_refused` — `[{…}]`: `-32600`.
- `a_line_over_one_mebibyte_is_refused_and_the_session_goes_on` — 1 MiB + 1 bytes then `\n` then a `ping`:
  `read_line` gives `TooLong`, then the ping's `Message`; `too_long()` is `-32600`; the ping is answered.
- `a_request_before_initialize_is_refused` — `tools/list` first: `-32600`; `ping` first: `{}`.
- `an_unknown_method_is_not_found` — `-32601`, the request's `id`.
- `an_unknown_tool_is_invalid_params` — `-32602`, `data` "name: no such tool".
- `arguments_outside_the_schema_are_refused` — a missing `panel`, `panel: "middle"`, `count: 257`, `count: "5"`, a
  member `path`, `names: []`, `wait_until` `panel-listed` without `panel`: each `-32602` with its `data`.
- `a_notification_gets_no_answer` — `notifications/initialized` and an unknown notification: `Silent`.

`mod positive`:

- `initialize_answers_the_version_asked_when_known` — each of `VERSIONS`.
- `initialize_answers_the_newest_version_otherwise` — `1999-01-01`: `2025-06-18`.
- `tools_list_is_its_golden` — `tools/list`'s result, pretty JSON with a final `\n`, equals
  `fixtures/control/tools.json` (`UPDATE_GOLDEN=1` rewrites it); and every schema has `additionalProperties: false`.
- `ping_answers_an_empty_result`.
- `a_result_has_its_text_and_its_structured_content` — `tool_result`: `content[0].text` parses to `structuredContent`.
- `a_last_line_without_its_newline_is_read` — `read_line` gives it, then `End`.

`crates/e2e/tests/it/agent/session.rs`, on `support::engine` (no module needed), `mod negative`:

- `a_session_cannot_open_while_control_is_off` — `Session::open`: `Refused`, code `control-off`.
- `a_second_session_cannot_open_beside_one` — code `agent-connected`.
- `a_tool_not_built_yet_is_not_exposed` — `read_trace`: `isError`, `not-exposed`, the message in English. (05/04
  replaces it by its own.)

`mod positive`:

- `serve_answers_line_by_line_and_ends_the_session_with_its_input` — `initialize`, `ping`, `tools/list` through a
  `Cursor` into a `Vec<u8>`: three answer lines in order; `AgentConnected` then `AgentDisconnected` seen;
  `snapshot().agent` is `None` after.
- `serve_ends_when_the_engine_ends_the_session` — `serve` on `std::io::pipe()`'s reader on a thread; the test
  initializes, calls `set_agent_listening(false)`, sends a `ping`: `serve` returns `Ok` after answering it.

## Checks

- `cargo nextest run -p commander-control --locked`, `cargo nextest run -p commander-e2e --locked agent`,
  `npm run test:e2e:core`
- `cargo nextest run -p commander-core --locked` (the new keys)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run
  check:crate-deps`, `npm run check:machete`, `npm run check:deny`

## Docs

- `docs/architecture/README.md`: `commander-control`'s row gains "the Model Context Protocol (MCP)'s messages, JSON-RPC
  2.0 one per line (`protocol.rs`), the tools and their schemas (`tools.rs`), `Session` and `serve` on a stream it is
  given". MCP is named once per doc as a standard (ruling C3), as MTP is.
- `docs/dependencies.md`: `serde_json`'s row gains `control`.

## Commit

`feat(control): the protocol's messages, the tools' list and the session on a stream`

## Pre-flight

- `serde` is not added yet: this step builds its JSON as `serde_json::Value`; 02/02 adds `serde` with its first
  `#[derive(Serialize)]`, so `cargo machete` holds.
- `read_line` keeps no byte of a line past the limit: it counts and drops (`fill_buf`, `consume`) up to the `\n`.
- The protocol's own words (the JSON-RPC messages, `data`, `instructions`, the tools' descriptions) are English written
  in the binary, as the bridge's line is: they are no text of the window. A tool's refusal is the window's words.
- The design's `Session { engine, id, player, initialized }` is built in three steps: here `engine`, `id` and its
  `Protocol` (which holds `initialized`); `player` and `place` in 02/02. `id`, `is_open`, `answer_with` (02/02) and
  `open_with_guard` (02/03) are added to the design's "The session" in the step that makes each.
