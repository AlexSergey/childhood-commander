# 029/02/02 — The reads

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** engine, control, e2e, docs

The agent reads what the window says, in its words, without a screenshot: `read_window`, `read_report`, `read_log` and
`list_commands`. Every call of a tool, refused or not, becomes a line of the session in the window (`agent_note`). The
acts still answer `not-exposed` (02/03), and so does `read_trace` (05/04). The design:
[`../00-design.md`](../00-design.md), "What the agent can read", "Implementation", "The control crate": "The tools"
(`read_window`'s words, `list_commands`, "Not exposed"), "Limits", "Tests by plan" 2; agent's calls 1, 11, 20, 27, 29,
34.

**After this step** an agent connected through `serve` reads both panels, the tabs, the question with what it may
answer, the running operation, the last report and its own list, and lists the commands it may run.

## Consumes

- 02/01: `Session` (`engine`, `id`, `protocol`), `Tool`, `tools::call`, `tool_result`, the `core.agent.refused.*` keys.
- 01/03: `Player::new`, `Player::of_session`, `Player::last_report`, `Witness`, `plays`. 01/02: `Engine::rows`,
  `Engine::agent_note`, `Snapshot.agent`, `AgentOutcome`. 01/01: `agent_may_answer`, `AGENT_TOOL_*`, `AgentPlace`.
- As built: `Engine::snapshot`, `Engine::dictionary`, `Engine::find_commands` (`PaletteEntry`), `core_commands()`
  (`CoreCommand.id`, `.command`), `KeyChord::label`, `ActionId` (`String::from`), `Dictionary::words`, `PanelView`,
  `EntryView`, `SizeView`, `CursorAt`, `ZoneView` (`VolumeView`), `QuestionView` (`FieldView`, `FieldViewKind`,
  `ChoiceOption`, `ForAll`), `OperationView` (`OperationProgress`), `OperationOutcome`, `ReportLine`; `Asker`'s
  `asked_by` is the engine's, so the session reads who asked from the question shown (below).

## Files

- `crates/control/Cargo.toml`: `serde` (workspace, `derive`). `Cargo.lock`.
- `crates/control/src/words.rs` (new), `words/tests.rs` (new): a text in the window's words; the reads' shapes.
- `crates/control/src/tools.rs`: `Tool::words`, the dispatch of the reads, the note of every call, the list of what is
  not exposed. `crates/control/src/tools/reads.rs` (new).
- `crates/control/src/session.rs`: `player`, `place`, `answer_with`, the session's witness.
- `crates/control/src/player.rs`: `Player::catch_up`.
- `crates/engine/src/engine.rs`, `crates/engine/src/agent.rs`: `Engine::agent_may`; its test in
  `crates/engine/tests/it/agent.rs`.
- `crates/e2e/tests/it/agent/reads.rs` (new), `agent/mod.rs`, `agent/support.rs` (new: the JSON-RPC helpers of the
  tests), `crates/e2e/tests/it/support/mod.rs` (`engine_operating`).
- `docs/architecture/README.md`, `docs/dependencies.md`.

## Produces

```rust
// crates/control/src/player.rs
impl Player<'_> {
    /// Tells `witness` every event received already, waiting for none: a read sees what ended since the last call.
    pub fn catch_up(&mut self, witness: &mut dyn Witness);
}

// crates/control/src/tools.rs
impl Tool { /// `core.agent.tool.read-window` …: its words in the window's list (`AGENT_TOOL_*`).
    pub(crate) fn words(self) -> CoreKey; }
/// The core commands an agent never runs: the window's own, the stored settings, the quit, and (added by the steps
/// that make them, ruling C8) the two switches. Looked at before any id is looked up.
pub(crate) const NOT_EXPOSED: &[&str] = &["open-settings", "show-keys", "user-menu", "show-menu", "context-menu",
    "open-palette", "toggle-button-bar", "toggle-folders-first", "quit"];

// crates/control/src/words.rs
/// The window's dictionary of the snapshot's locale.
pub(crate) struct Words { dictionary: Dictionary }
impl Words {
    pub(crate) fn of(engine: &Engine) -> Result<Words, CommandError>;
    /// `text` in words: `Dictionary::words`, and for a key the dictionary has only as plural forms, the form its
    /// `count` argument picks (`.one` for 1, else `.other`, the English rule; the only locale shipped).
    pub(crate) fn text(&self, text: &Text) -> String;
    /// `value` with every `Text` in it worded: each JSON object whose members are exactly `key` (a string) and `args`
    /// (an object), parsed back to a `Text`, becomes its words. For a question's body.
    pub(crate) fn value(&self, value: Value) -> Value;
}

// crates/control/src/session.rs
pub struct Session<'e> { engine: &'e Engine, id: AgentSessionId, place: AgentPlace, player: Player<'e>,
    protocol: Protocol, notices: Notices }
impl<'e> Session<'e> {
    /// `answer`, every event the player receives told `witness` too (the parity's runner, 02/04).
    pub fn answer_with(&mut self, line: &[u8], witness: &mut dyn Witness) -> Option<Vec<u8>>;
}
/// What the session keeps of the events for the reads: the reason of each panel's last `OpenFailed`, until that
/// panel's next `PanelChanged` that is `Ready` on another folder. Tells every event on to the caller's witness.
pub(crate) struct Notices { /* BTreeMap<PanelId, (Text, Vec<String>)> */ }
```

`Session::open` subscribes before `agent_connected` and makes the player with `SESSION_GUARD`, then
`of_session(id)` (01/03), so the session's end ends any wait in progress (ruling C7); `answer` is
`answer_with(line, &mut Silent)`. Each tool's call first runs `player.catch_up` with the session's `Notices` wrapping
the caller's witness, so a read sees every event received before it.

**The note of every call.** After a tool answers (refused or not; a `-32602` never reaches a tool and is no line),
`engine.agent_note(id, core_text(tool.words()), details, outcome)`: `outcome` is `Done`, `Refused { reason }` (the
refusal's `Text`), `Running` or `NotReached` (02/03). `details`, as the agent gave them: `read_window` the panel's word,
`first`, `count` when given; `read_log` `from`; `read_trace` `run`, `from`, `limit`; `list_commands` the query. A note
refused `NoAgent` (the engine ended the session) leaves the answer as it is; `serve` ends after it (`is_open`).

**`read_window`** → `structuredContent`, camelCase, every `Text` worded by `Words::text`, sizes in bytes and dates in
seconds since 1970 as numbers:

```json
{ "active": "left",
  "panels": { "left": <panel>, "right": <panel> },
  "zones": [ { "name": "Macintosh HD", "kind": "startup-disk", "space": { "free": 1, "total": 2 } | null,
               "notice": "<words>" | null, "readOnly": false, "mounted": true } ],
  "question": <question> | null,
  "operation": { "id": 3, "title": "<words>", "phase": "acting" | null,
                 "items": { "done": 2, "total": 3 | null }, "bytes": { "done": 0, "total": null } } | null,
  "agent": { "session": 1, "place": "sandbox" } }
```

- `<panel>`: `{ "zone": "<the tab's name>", "folder": ["Users", "me"], "rows": { "first": 0, "total": 4, "entries": [ {
  "name": "a.txt", "row": 1, "kind": "file", "size": 5 | null, "modified": 1700000000 | null, "selected": false,
  "hidden": false } ] }, "cursor": { "name": "a.txt", "row": 1 } | null, "selected": 0, "status": "<words>", "notice":
  "<words>" | null, "stale": false }`. The rows are `Engine::rows(panel, first, count)` (`first` 0, `count` 100 unless
  given): never the UI's window. `size`: a file's or a counted folder's bytes, else null. `cursor.name` read by
  `Engine::rows(panel, index, 1)`. `notice`: the session's `Notices`. With `panel` given, `panels` holds that panel and
  the other is `null`.
- A zone has no `state` in `ZoneView`; its `notice` says why it cannot be used, as its tab does. `readOnly` and
  `mounted` from `VolumeView` (`false` and `true` without one).
- `<question>`: `{ "id": 4, "title", "message" | null, "danger" | null, "body": <the IPC's body, its texts worded by
  Words::value>, "answers": [ { "key": "replace", "label": "<words>", "agentMay": false } ], "forAll": "<its label>" |
  null, "fields": [ { "id": "name", "kind": "text" | "choice" | "secret" | "check", "label": "<words>", "value": "…" |
  true | null, "options": [ { "value", "label" } ] } ], "problems": [ { "field", "text" } ] }`. `agentMay` is
  `agent_may_answer(question, asked_by, key, place)`; the session has the `QuestionView`, not the `Question`, so the
  rule is asked through a new `Engine::agent_may(id: QuestionId, answer: AnswerKey, place: AgentPlace) ->
  Result<bool, CommandError>` (the shown question and its asker, under the lock; `UnknownQuestion` otherwise).
  A secret's `value` is always null; a choice's `value` is its `selected`, `options` only for a choice; a check's its
  `on`.

**`read_report`** (after `catch_up`): from `Player::last_report` — `{ "operation": 3, "outcome": "done" | "cancelled" |
"failed" | "refused", "summary": "<words>", "lines": [ { "kind": "skipped", "text": "<words>" } ], "reason": "<words>"
}` (`reason` for `failed` and `refused` only, `lines` empty for `refused`); none seen in this session → `{ "none": true
}`.

**`read_log`**: from `Snapshot.agent` — `{ "lines": [ { "number": 3, "tool": "<words>", "details": ["left", "docs"],
"outcome": { "kind": "done" } | { "kind": "refused", "reason": "<words>" } | { "kind": "running" } | { "kind":
"not-reached" } } ], "dropped": 0 }`, the lines numbered `from` and after (all when not given). The call notes itself
after it reads, so its own line is not among them.

**`list_commands`**: `Engine::find_commands(query or "")`, in its order, keeping only what `run_command` runs (02/03):
a module's action (`KeyCommand::RunAction`, its id `String::from(action)`), a core command whose `KeyCommand` `plays`
and whose id is not in `NOT_EXPOSED` (the id from `core_commands()` by `command`), and `eject-zone`. Never a user
command. `{ "commands": [ { "id": "file-operations.copy", "title": "<words>", "keys": ["F5"], "menu": ["File"],
"enabled": true } ] }` (`keys` the chord's `label()`, `menu` the place's titles worded).

Every read's shape is a `#[derive(Serialize)] #[serde(rename_all = "camelCase")]` struct of `words.rs` (`WindowRead`,
`PanelRead`, `RowRead`, `CursorRead`, `ZoneRead`, `SpaceRead`, `QuestionRead`, `AnswerRead`, `FieldRead`,
`ProblemRead`, `OperationRead`, `CountRead`, `AgentRead`, `ReportRead`, `LineRead`, `LogRead`, `LogLineRead`,
`OutcomeRead`, `CommandsRead`, `CommandRead`), turned into a `Value` by `serde_json::to_value`; `{ "none": true }` is
`json!`.

A read the engine refuses (a snapshot after shutdown) is `isError` with the engine's refusal.

## Tests

`crates/engine/tests/it/agent.rs`: `mod negative` `agent_may_needs_the_shown_question` (`UnknownQuestion`); `mod
positive` `agent_may_says_what_the_rule_says` (a conflict's `Replace`: `false` on `RealDisk`, `true` in `Sandbox`).

`crates/control/src/words/tests.rs` (pure, a `Dictionary::parse` of a small English), `mod negative`:
`a_key_the_dictionary_lacks_is_its_key`, `an_object_that_is_not_a_text_is_left_as_it_is`; `mod positive`:
`a_plural_key_takes_the_form_of_its_count`, `the_texts_of_a_value_are_worded`.

`crates/e2e/tests/it/agent/reads.rs`, on `support::engine` over a fixture tree (no module, `RecordingOperations`), the
session opened with `AgentPlace::Sandbox`, every call through `Session::answer` (the helpers of `agent/support.rs`:
`initialized(engine, place) -> Session`, `call(&mut Session, tool, arguments) -> (Value, bool)`), `mod negative`:

- `a_row_window_past_the_listing_is_empty` — `read_window { first: 10000 }`: both panels' `entries` empty, `total` as
  listed; the panel's window (the snapshot's `rows.first`) unchanged.
- `a_tool_not_built_yet_is_refused_and_listed` — `read_trace {}`: `isError`, `not-exposed`; `read_log` shows it
  `refused` with the call's message as its reason. (`read_trace` stays not built until 05/04, which removes this
  test with 02/01's `a_tool_not_built_yet_is_not_exposed`.)
- `a_command_not_exposed_is_not_listed` — `list_commands`: no id of `NOT_EXPOSED`, no user command.

`mod positive`:

- `the_window_is_read_in_the_windows_words` — the status line in English words with its count (`4 items, 0 selected`),
  the rows' names, kinds, sizes in bytes, the cursor's name, the startup disk's tab; `read_window { panel: "left",
  first: 1, count: 2 }` gives two rows from 1 and `right` null.
- `every_call_is_a_line_of_the_log` — `read_window`, `read_report`, `list_commands`, a refused `open { panel:
  "left", name: "nope" }`: `read_log` lists four lines numbered 1 to 4 with their tools' words, details and outcomes;
  the window's `AgentCommand` events carried the same lines. The refused line's reason is compared with the call's
  own `message`, never a literal code: the `open` is refused in every later step too (`not-exposed` here,
  `not-listed` from 02/03), so the test holds unchanged.
- `the_report_is_read_once_an_operation_ended` — `{ "none": true }` first; then, on an engine with the
  file-operations module over a `RecordingOperations` (a new `support::engine_operating(home, data, operations:
  Arc<RecordingOperations>) -> Engine`), a copy run by the engine directly (`run_action`) and confirmed by the user's
  `answer_question`: after its `OperationFinished`, `read_report` gives its outcome, summary and lines in words.
- `list_commands_gives_the_ids_run_command_runs` — `select-all`, `sort-by-size`, `eject-zone` among them, each with its
  English title.

## Checks

- `cargo nextest run -p commander-control --locked`, `cargo nextest run -p commander-e2e --locked agent`,
  `npm run test:e2e:core`
- `cargo nextest run -p commander-engine --locked` (`agent_may`)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run
  check:machete`, `npm run check:crate-deps`

## Docs

- `docs/architecture/README.md`: `commander-control`'s row: the reads in the window's words (`words.rs`), the note of
  every call; the engine's row: `Engine::agent_may`.
- `docs/dependencies.md`: `serde`'s row gains `control`.

## Commit

`feat(control): the agent reads the window, the report, its list and the commands`

## Pre-flight

- `Dictionary::words` does not pick a plural form: the status line's `core.panel.summary` has only `.one` and `.other`
  in English and would come out as its key. `Words::text` picks the form by `count`, as the UI's `pluralKey` does; one
  locale ships, so the English rule is the rule. A later locale with more forms changes it here.
- `Engine::agent_may` is a read of the engine (no event, no change): it exists because the rule needs the `Question`
  and its asker, which never cross the IPC. It is added to the design's "The engine" in this commit.
- A panel's `notice` is the session's, not the engine's: `PanelView` has none, and the UI's notice line is the window's
  one for all. The design's panel shape keeps `notice`; zones have no `state` (the design's `state` is the `notice`).
- `read_window` calls `Engine::rows` and never `show_rows`: the test reads the snapshot's `rows.first` after it.
- `list_commands` hides `show-breakdown` too: it has no core call (`plays` is `false`) and is not `eject-zone`.
- **Ruling C8**: `NOT_EXPOSED` holds nine ids here; `toggle-agent-control` joins it in 03/02 and
  `toggle-debug-journal` in 05/04, each with its `KeyCommand`. Until then such an id is `unknown-command`: refused
  either way. The list is a slice, so a step adds an id without changing its type.
