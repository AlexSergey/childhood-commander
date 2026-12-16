# 029/01/02 — The session in the engine

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core, engine, e2e, app, ui, docs

The engine keeps an agent's session: its two switches, the session itself, the lines the window lists, the agent's
answers in the operation's report. An agent's answer goes through the one path of the user's, `answer_as`, which
refuses what `agent_may_answer` refuses; while a session is open every question is asked, whatever the settings. Rows
are read without moving the window the UI shows. The three events and `Snapshot.agent` cross the IPC; the UI keeps
`agent` and draws nothing of it yet (plan 04). `Ports` gains the journal's port, always off (plan 05 writes it). The
design: [`../00-design.md`](../00-design.md), "Implementation", "The core: who answers" (the session), "The engine",
"Limits", "Tests by plan" 1; decision 7; agent's calls 5, 8, 17, 23, 24, 29, 36.

**After this step** `Engine::answer_as(Answerer::Agent { .. }, …)` refuses a Replace on a real disk with
`needs-the-user` and leaves the question shown; nothing yet calls `agent_connected` but the tests.

## Consumes

- 01/01: `Answerer`, `AgentPlace`, `AskedBy`, `AgentSessionId`, `AgentLine`, `AgentOutcome`, `AgentView`,
  `AGENT_LINES`, `agent_may_answer`, `CommandError::{NeedsTheUser, AgentConnected, NoAgent, ControlOff}`,
  `REPORT_ANSWERED_BY_AGENT`.
- As built: `Engine`, `Inner::send_events`, `State` (`queue`, `panel_view`), `QuestionQueue` and `Pending`
  (`crates/engine/src/questions.rs`), `EngineQuestions::ask`, `Asker`, `operations.rs` (the end of a run, the
  `state.queue(Event::operation_finished(..))` after the outcome is made, ~line 380), `Panel::show_rows` and the private
  `Panel::rows` (`crates/engine/src/panels.rs`), `MAX_WINDOW`, `snapshot_of`, `Snapshot`, `Event`, `ReportLine`,
  `LineKind::Note`, `TextArg::List`.

## Files

- `crates/core/src/event.rs`: three variants and their test. `crates/core/src/command.rs`: `Snapshot.agent`.
- `crates/core/src/trace.rs` (new, its first half): `Journal`, `JournalRead`, `JournalPage`, `JournalError`, `NullTrace`
  (`Journal` only; plan 05/01 adds `Trace`, the run's types and `impl Trace for NullTrace`). `crates/core/src/lib.rs`.
- `crates/engine/src/agent.rs` (new): `AgentState`, `Session`, the bodies of the methods below.
- `crates/engine/src/engine.rs`: `Ports.journal`, the seven methods, `answer_question` through `answer_as`,
  `snapshot_of` with `agent`. `crates/engine/src/lib.rs`: `mod agent;`.
- `crates/engine/src/state.rs`: `State.agent`. `crates/engine/src/questions.rs`: `Asker::asked_by`,
  `QuestionQueue::shown`, the skip in `ask`. `crates/engine/src/operations.rs`: the report's lines.
  `crates/engine/src/panels.rs`: `Panel::rows_from`.
- Every `Ports { .. }`: `crates/engine/src/testing.rs`, `crates/engine/tests/it/support/mod.rs` (two),
  `crates/e2e/tests/it/{browse,menu,menu_changes}.rs`, `crates/e2e/tests/it/support/mod.rs`, `app/tauri/src/compose.rs`:
  `journal: Arc::new(NullTrace)`.
- `crates/engine/tests/it/agent.rs` (new), `crates/engine/tests/it/main.rs` (`mod agent;`),
  `crates/engine/tests/it/questions.rs` (`mod helpers` becomes `pub(crate) mod helpers`, for the new tests).
- `app/tauri/tests/bindings.rs`: the five types. `app/ui/src/ipc/bindings.generated.ts` (regenerated).
- `app/ui/src/state/core-state.ts` (`AGENT_LINES`), `app/ui/src/state/reduce.ts`, `app/ui/src/state/reduce.test.ts`,
  `app/ui/src/test/fixtures.ts`, `app/ui/e2e/fixtures/{browse,demo}.ts` (`agent: null`), and any other `Snapshot`
  literal `npm run lint:ts` finds (the mock's included).
- Docs, below.

## Produces

```rust
// crates/core/src/event.rs, after MenuActivated
    /// An agent's session began.
    #[serde(rename_all = "camelCase")]
    AgentConnected { agent: AgentView },
    /// One command of the agent, as the window lists it.
    #[serde(rename_all = "camelCase")]
    AgentCommand { line: AgentLine },
    /// The agent's session ended, whoever ended it.
    #[serde(rename_all = "camelCase")]
    AgentDisconnected { session: AgentSessionId },

// crates/core/src/command.rs, Snapshot, after `breakdown`
    /// The agent's session, while one is open.
    pub agent: Option<AgentView>,

// crates/core/src/trace.rs
/// The debug journal's switch and reader.
pub trait Journal: Send + Sync {
    fn set_on(&self, on: bool) -> Result<(), JournalError>;
    fn is_on(&self) -> bool;
    fn read(&self, read: JournalRead) -> Result<JournalPage, JournalError>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JournalRead { pub run: Option<u64>, pub from: u64, pub limit: u32 }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JournalPage { pub on: bool, pub runs: Vec<u64>, pub run: Option<u64>, pub lines: Vec<String>, pub next: Option<u64> }
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum JournalError {
    #[error("the journal cannot be used: {detail}")] Unreadable { detail: String },
    #[error("no run {run} in the journal")] NoRun { run: u64 },
}
/// The journal that is never on: `set_on(true)` refuses (`Unreadable`), a read is an empty page.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullTrace;
```

Wire forms (`serde_json::to_value`):

- `{"type":"agent-connected","agent":{"session":1,"place":"real-disk","lines":[],"dropped":0}}`
- `{"type":"agent-command","line":{"number":3,"tool":{"key":"core.agent.tool.open","args":{}},"details":["left","docs"],"outcome":{"kind":"done"}}}`;
  a refusal
  `"outcome":{"kind":"refused","reason":{"key":"core.error.needs-the-user","args":{"question":{"kind":"count","value":4}}}}`
- `{"type":"agent-disconnected","session":1}`

```rust
// crates/engine/src/engine.rs
pub struct Ports { /* as built, then: */
    /// The debug journal's switch and reader (`NullTrace` until plan 05 composes the file's).
    pub journal: Arc<dyn Journal>,
}

impl Engine {
    /// The menu's check of "Let an agent control this window": the app calls it once its socket listens (`true`) or is
    /// gone (`false`). Off ends a session (`AgentDisconnected`). `MenuChanged` when the check changes.
    pub fn set_agent_listening(&self, on: bool) -> Result<(), CommandError>;
    /// A session begins: `AgentConnected` with its view. `ControlOff` while not listening, `AgentConnected` (the error)
    /// while one is open.
    pub fn agent_connected(&self, place: AgentPlace) -> Result<AgentSessionId, CommandError>;
    /// The session ends, whoever ends it (the agent, Disconnect, the switch, the quit): `AgentDisconnected`; a session
    /// already ended does nothing. Its open question stays shown, for the user; a running operation runs on.
    pub fn agent_disconnected(&self, session: AgentSessionId);
    /// Lists one command of `session` in the window: numbered, `AgentCommand`; the oldest line goes past
    /// `AGENT_LINES`. `NoAgent` for a session that is not the open one.
    pub fn agent_note(&self, session: AgentSessionId, tool: Text, details: Vec<String>, outcome: AgentOutcome)
        -> Result<(), CommandError>;
    /// `answer_question` for `by`. An agent's answer: `NoAgent` for a session not open; then, the question being the
    /// shown one, `NeedsTheUser` when `agent_may_answer` refuses (nothing changes, no event); then as the user's.
    pub fn answer_as(&self, by: Answerer, id: QuestionId, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer>)
        -> Result<(), CommandError>;
    /// `count` rows of `panel`'s listing from `first`, `count` clamped to `1..=MAX_WINDOW`; a `first` past the
    /// listing gives no row. The panel's window, its cursor and its events do not change.
    pub fn rows(&self, panel: PanelId, first: u32, count: u32) -> Result<RowWindow, CommandError>;
}

// crates/engine/src/agent.rs
#[derive(Debug, Default)]
pub(crate) struct AgentState {
    /// The app's socket listens: "Let an agent control this window" is checked.
    pub(crate) listening: bool,
    /// The debug journal is on: "Write a debug journal of operations" is checked. Off in a new engine; set only by
    /// 05/04's `set_debug_journal`, which also removes the attribute below by reading it in `menu_bar_of`.
    #[expect(dead_code, reason = "the Help menu's check of the debug journal (029/05/04) reads it")]
    pub(crate) journal: bool,
    /// The number the next session takes; 0 until the first (`AgentSessionId` counts from 1).
    pub(crate) next: u32,
    pub(crate) session: Option<Session>,
    /// The agent's accepted answers to the questions of a running operation, in order: its id, the question's title,
    /// the answer's label. Taken out when that operation ends; kept when the session ends first.
    pub(crate) answered: Vec<(OperationId, Text, Text)>,
}
#[derive(Debug)]
pub(crate) struct Session { pub(crate) id: AgentSessionId, pub(crate) place: AgentPlace,
    pub(crate) lines: VecDeque<AgentLine>, pub(crate) dropped: u32 }
impl Session { pub(crate) fn view(&self) -> AgentView; }

// crates/engine/src/questions.rs
impl Asker { /// What the rule knows of it. `Mask`, `Compare`, `SaveList` → `Dialog`.
    pub(crate) fn asked_by(&self) -> AskedBy; }
impl QuestionQueue { /// The shown question, its id and its asker.
    pub(crate) fn shown(&self) -> Option<(QuestionId, &Question, &Asker)>; }

// crates/engine/src/panels.rs
impl Panel { /// The rows from `first`, `count` clamped to `1..=MAX_WINDOW`; none past the listing. The window stays.
    pub(crate) fn rows_from(&self, first: u32, count: u32) -> RowWindow; }
```

**How each works**, all under the state's lock, the events queued and sent by `send_events` after it:

- `set_agent_listening(on)`: sets `listening`; `false` with a session open ends it as `agent_disconnected` does. The
  menu's check is 03/02's: as built, `set_agent_listening` queues the `MenuChanged` itself when the check changes.
- `agent_connected(place)`: `ControlOff` unless `listening`; `AgentConnected` (the error) when a session is open; else
  `next` + 1 (`checked_add`, `Internal` when it overflows) is the id, `Session { lines: [], dropped: 0 }`, and
  `Event::AgentConnected { agent: session.view() }`.
- `agent_disconnected(session)`: only when the open session's id is `session`: `session` → `None`,
  `Event::AgentDisconnected`. `answered` stays: the operation that runs on still gets its lines.
- `agent_note`: `NoAgent` unless the open session is `session`; `number` = `dropped + lines.len() + 1`; pushed back;
  past `AGENT_LINES` the front goes and `dropped` + 1; `Event::AgentCommand { line }`.
- `answer_as(Answerer::User, ..)` is `answer_question`'s body as built, moved; `answer_question` calls it.
  `answer_as(Answerer::Agent { session }, id, answer, ..)`: `NoAgent` unless the open session is `session`;
  `QuestionQueue::shown()` not of `id` → `UnknownQuestion { question: id }`; `!agent_may_answer(question,
  asker.asked_by(), answer, place)` → `NeedsTheUser { question: id }`, returned before anything changes; then the
  user's path. When the queue accepted the answer and the asker is `Asker::Operation(op)`:
  `answered.push((op, view.title, label))`, the title from `question.view(id)` and the label of `answer` among
  `question.answers()`, taken before the queue consumes the question. Cancel too.
- **Every question asked while a session is open**: in `EngineQuestions::ask` the settings' skip gets one more
  condition, `state.agent.session.is_none()`, first. Nothing else changes there.
- **The report's lines**: in `operations.rs`, where a run's outcome is made and before
  `state.queue(Event::operation_finished(id, ..))`, the entries of `answered` for `id` are taken out, in order, and each
  becomes `ReportLine { kind: LineKind::Note, text: core_text(REPORT_ANSWERED_BY_AGENT).with("question",
  TextArg::List(vec![title])).with("answer", TextArg::List(vec![label])) }` pushed at the end of the report's `lines`
  (`Done`, `Cancelled`, `Failed`; a `Refused` run asked nothing). One function, `agent::report_answers(&mut State,
  OperationId, &mut OperationOutcome)`.
- `rows(panel, first, count)`: `state.panels.get(panel).rows_from(first, count)`. `Panel::rows` becomes
  `self.rows_from(self.window.first, self.window.count)`, so one function makes a window.
- `snapshot_of`: `agent: state.agent.session.as_ref().map(Session::view)`.
- `NullTrace`'s `Journal`: `set_on(false)` is `Ok`, `set_on(true)` is `Err(Unreadable { detail: "no journal".into() })`,
  `is_on` is `false`, `read` is `Ok(JournalPage::default())`. Nothing calls `Ports.journal` until 05/04.

**The UI.** `reduce.ts` gains three cases, each through `withSnapshot`:

- `agent-connected`: `agent: action.agent`.
- `agent-command`: with `snapshot.agent` set, `lines` gets `action.line` at the end; past `AGENT_LINES` (500, exported
  by `core-state.ts` with a comment naming the core's `AGENT_LINES`) the first goes and `dropped` + 1, as the core keeps
  them; with no agent, unchanged.
- `agent-disconnected`: `agent: null` when `snapshot.agent?.session === action.session`, else unchanged.

`snapshot-loaded` keeps `snapshot.agent` as it is. `fixtures.ts` gains `agent: null` in `snapshot` and the three events
(`agentConnected`, `agentCommand`, `agentDisconnected`) beside the others.

## Tests

`crates/engine/tests/it/agent.rs`, on the helpers of `questions.rs` (`operating`, `asking_operations`, `conflict`,
`trash`, `switched_off`, `request`, `until_finished`) and a conflict question whose `Replace` is offered, `mod
negative`:

- `a_session_is_refused_while_control_is_off` — `agent_connected` before `set_agent_listening(true)`: `ControlOff`, no
  event.
- `a_second_session_is_refused` — `AgentConnected` (the error); the first stays open (`snapshot().agent`).
- `an_answer_of_an_ended_session_is_refused` — after `agent_disconnected`: `answer_as(Agent)` is `NoAgent`, the question
  still shown.
- `an_agents_replace_on_a_real_disk_needs_the_user_and_the_question_stays` — `RealDisk`, the operation's conflict,
  `Replace`: `NeedsTheUser { question }`; no event before the barrier (`assert_no_event_before_the_barrier`); the
  snapshot's question the same view, same id.
- `a_confirmation_turned_off_is_asked_while_an_agent_is_connected` — `switched_off(&["core.confirm.trash"])`, a session
  open (`RealDisk`), the operation asks `trash()`: `QuestionAsked`; the agent's `Confirm` of it is `NeedsTheUser`, the
  question still shown.
- `an_agents_answer_to_a_question_not_shown_is_refused` — two questions asked, the second waiting: the agent's
  `answer_as` of the waiting one's id is `UnknownQuestion`, before the rule; both still asked, the shown one the same.
- `a_question_open_when_the_agent_leaves_stays_the_users` — the session ends with the conflict shown: it stays; the
  user's `answer_question` answers it.
- `an_operation_runs_on_when_the_agent_leaves` — the agent answers `Skip`, the session ends before the run's end: the
  run ends `Done`.

`mod positive`:

- `the_user_answers_what_the_agent_may_not` — after the refused `Replace`, `answer_question(id, Replace, ..)` is
  accepted and the run goes on.
- `an_agents_answer_is_a_line_of_the_report` — the agent answers `Skip` (`Sandbox` and `RealDisk` alike): the
  `OperationFinished`'s report ends with one `Note` line `core.report.answered-by-agent` whose `question` and `answer`
  are the title's and the label's texts; the user's answer adds none.
- `the_confirmations_are_skipped_again_after_the_session` — the same settings after `agent_disconnected`: no question,
  the run goes on.
- `the_session_keeps_its_last_500_lines` — 501 `agent_note`s: `snapshot().agent` holds 500, the first `number` 2,
  `dropped` 1; the last `AgentCommand` numbered 501.
- `rows_are_read_without_moving_the_window` — a folder of 300 files (`engine_on` with `Node::File` × 300):
  `rows(Left, 256, 256)` gives the 45 rows from 256 (the parent row counts); `rows(Left, 400, 10)` gives none;
  the snapshot's window still starts at 0; no event before the barrier.

`crates/core/src/event.rs`, `mod positive`: `agent_events_are_tagged_with_their_fields` (the three wire forms above,
compared as `serde_json::Value`). `crates/core/src/trace.rs`, `mod negative`: `the_null_journal_cannot_be_turned_on`;
`mod positive`: `the_null_journal_reads_an_empty_page`.

`app/ui/src/state/reduce.test.ts`, `describe('negative cases')`: `ignores an agent's command with no agent shown`,
`keeps the agent when another session disconnects`; `describe('positive cases')`: `keeps the agent of the snapshot and
of its events`, `drops the oldest line past 500 and counts it`.

`app/tauri/tests/bindings.rs`: the generated file holds `AgentPlace`, `AgentSessionId`, `AgentLine`, `AgentOutcome`,
`AgentView`, listed after `QuestionView` and before `Event`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-app --locked`, `npm run test:e2e:core` (every
  golden unchanged)
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then the same without it; the diff of
  `bindings.generated.ts` read: only the five types, `Event`'s three members and `Snapshot.agent`
- `npx vitest run src/state/reduce.test.ts` (in `app/ui`), `npm run lint:ts`; Playwright (the fixtures' `agent: null`)
  by a config in the scratchpad that imports `app/ui/playwright.config.ts` and changes only the port (4391), the
  reporter and the output folder: never `npm run test:e2e:ui`, which serves on 4173 (ruling C4)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run
  check:crate-deps`

## Docs

- `docs/restrictions/deletion-safety.md`: a new section "An agent's commands" — the design's table of who answers (the
  core's `agent_may_answer`), that every confirmation is asked while a session is open (`EngineQuestions::ask`), that an
  agent's refused answer leaves the question for the user, that the agent's accepted answers are lines of the report,
  and rule 8 held by the user's switch, the mark and Disconnect (agent's call 36); where each is enforced and tested.
  The socket's and the journal's rows of the allowlist come with their steps (03/01, 05/01).
- `docs/architecture/README.md`: the engine's row (`agent.rs`: the session; `Engine::rows`); "Events and commands":
  the three events and `Snapshot.agent`; the `Ports` paragraph: `journal` (`Journal`, `NullTrace` until plan 05).

## Commit

`feat(engine): an agent's session, its refusals and every question asked while it is connected`

## Pre-flight

- `rows` does not clamp `first` as `show_rows` does: the agent reads the total from the snapshot and a window past it
  is empty (02's `a_row_window_past_the_listing_is_empty`). The design's "clamped as `show_rows` clamps" holds for
  `count` alone; the design is corrected in this commit.
- `answered` lives in `AgentState`, not in `Session`: an operation that runs on after the agent left still says who
  answered (decision 7). The design's `Session { answered }` moves there in this commit.
- `AgentState.journal` is made here (ruling C6: one owner for the journal's read half, `Ports.journal` and the
  field), though nothing reads it before 05/04: it carries `#[expect(dead_code, reason = …)]` (not `cfg_attr`: no
  test reads it either), which 05/04 removes. This is the plan's one such field.
- `NullTrace::set_on(true)` refuses (`Unreadable { detail: "no journal" }`): an engine without a journal says so
  rather than check an item that writes nothing. 05/01's `FileJournal` is the only `Journal` the app composes.
  `JournalPage` gets no `Serialize` here: 05/04, which first sends it to the agent, derives it.
- **Safety, cross-check.** The rule is asked of the shown question only, under the same lock as the answer, so a
  question that changes between the agent's read and its answer is never answered by a stale `agentMay`: an id not
  shown is `UnknownQuestion` before the rule. `answer_as(Answerer::Agent { .. }, …)` is the only way in for an
  agent; `answer_question` (the IPC's) is always the user's.
- An accepted Note line may change where the window shows the outcome (`OperationOutcome::display` reads the report's
  lines): that is intended, the report says who answered.
- `Snapshot` gains a field: every `Snapshot` literal of the UI and of Playwright's fixtures gains `agent: null`; no
  golden of `fixtures/sandboxes/golden/` holds a snapshot.
