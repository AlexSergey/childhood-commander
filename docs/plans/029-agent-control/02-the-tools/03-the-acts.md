# 029/02/03 — The acts

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** control, e2e, docs

The agent acts as a person does with the keyboard and the menus: `run_command`, `open_zone`, `open`, `open_parent`,
`activate_panel`, `put_cursor`, `select`, `answer`, `cancel_operation`, `wait_until`, each through the player of 01/03,
each closed by its end and the barrier, so a read after it sees its effect. Each refusal has its code; an answer only
the user may give is refused by the engine and the question stays. The tools are proved on an app composed in sandbox
mode, "a real disk" proved as `AgentPlace::RealDisk` on the same sandbox. The design:
[`../00-design.md`](../00-design.md), "What the agent can do: the tools", "Safety", "Implementation", "The control
crate": "The tools" (the acted result, `run_command`'s ids, `answer`'s values), "Limits", "Test doubles and fixtures",
"Tests by plan" 2; decisions 4, 5; agent's calls 2, 3, 18 to 21, 26, 27, 37, 38.

**After this step** every tool but `read_trace` works; an agent on `serve` can run a copy, answer its questions within
the rules and read its report.

## Consumes

- 02/02: `Session` (`player`, `place`, `notices`, `answer_with`), `Words`, the reads' shapes (`QuestionRead`,
  `ReportRead`), the note of every call, `NOT_EXPOSED` (nine ids), `Tool`.
- 02/01: `check`, the `core.agent.refused.*` keys, `SESSION_GUARD`, `tool_result`.
- 01/03: `Player::{entry, zone, play, wait, last_report}`, `Call`, `Played`, `PlayError`, `Until`, `Given`, `typed`,
  `plays`. 01/02: `Engine::answer_as`, `Answerer::Agent`, `CommandError::NeedsTheUser`. 01/01: `AgentOutcome`.
- As built: `core_commands()`, `ActionId::parse`, `KeyCommand::{RunAction, EjectZone}`, `ZoneAct::Eject`, the runner's
  `run_with` (`crates/e2e/tests/it/sandboxes/run.rs`), the case files of `fixtures/sandboxes/`, `TreeSnapshot`,
  `RecordingOperations::held`, `Gate`.

## Files

- `crates/control/src/tools.rs`: the dispatch of the acts. `crates/control/src/tools/acts.rs` (new: `run_command`,
  `open_zone`, `open`, `open_parent`, `activate_panel`, `put_cursor`, `select`, `cancel_operation`),
  `tools/answer.rs` (new), `tools/wait.rs` (new), `tools/refused.rs` (new: a `PlayError` as a refusal).
- `crates/control/src/session.rs`: `open_with_guard`.
- `crates/e2e/tests/it/sandboxes/run.rs`: `run_with`'s preparation extracted as `compose_case` (no behaviour change).
- `crates/e2e/tests/it/agent/acts.rs` (new), `agent/support.rs` (`Composed`), `agent/mod.rs`;
  `crates/e2e/tests/it/support/mod.rs` (`engine_operating` with a held `RecordingOperations`, if 02/02's does not take
  it already).
- `docs/architecture/README.md`, `docs/restrictions/deletion-safety.md`.

## Produces

```rust
// crates/control/src/session.rs
impl<'e> Session<'e> {
    /// `open` with another guard than `SESSION_GUARD`: a test's, for a command held on purpose.
    pub fn open_with_guard(engine: &'e Engine, place: AgentPlace, guard: Duration) -> Result<Self, ControlError>;
}

// crates/control/src/tools/refused.rs
/// A refusal as a tool gives it: `{ code, message }` and the `Text` of the window's list.
pub(crate) struct ToolRefusal { pub(crate) code: String, pub(crate) text: Text }
pub(crate) fn of_play(error: &PlayError) -> ToolRefusal;
```

`of_play`: `NotListed` → `not-listed` (`core.agent.refused.not-listed`, `name`); `AmbiguousName` → `ambiguous-name`;
`NoSuchZone` → `no-such-zone`; `AmbiguousZone` → `ambiguous-zone`; `NotACommand` → `not-exposed`; `NotAField`,
`WrongValue` → `CommandError::BadAnswer`'s refusal; `Disconnected` → `disconnected`; `NoBarrier` →
`CommandError::Internal`'s; `Engine(e)` → `e.refusal()`. `Played::Refused(refusal)` is its `code` and `text`. Every
refusal is `isError: true`, `structuredContent: { "code", "message": <its text worded> }`, and the note's
`AgentOutcome::Refused { reason: <its text> }`.

**The acted result** (`run_command`, `open_zone`, `open`, `open_parent`, `activate_panel`, `put_cursor`, `select`,
`answer`, `cancel_operation`): `{ "outcome": "done" | "running", "question": <QuestionRead> (when one is shown after
it), "report": <ReportRead> (when an `OperationFinished` came during it: `last_report`'s operation differs from before
the call) }`. `running`: `Played::Running`, the note's outcome `Running`; nothing is undone, the agent waits with
`wait_until`.

| Tool | Before the engine (refused, nothing played) | Played |
| --- | --- | --- |
| `run_command` | an id with a dot: `ActionId::parse` fails → `unknown-command`; else a core id in `NOT_EXPOSED` → `not-exposed`; `eject-zone` → the panel's zone; another core id: not among `core_commands()` → `unknown-command`, its command not `plays` → `not-exposed` | an action: `Call::Command { panel, command: &KeyCommand::RunAction { action } }` (the engine refuses an action it does not know: `unknown-action`); `eject-zone`: `Call::ZoneAct { zone: <the panel's zone>, act: ZoneAct::Eject }`; a core command: `Call::Command { panel, command }`. The panel is not made active (`Call::Command` never does): every core call takes its panel |
| `open_zone` | `player.zone(zone)`: `no-such-zone`, `ambiguous-zone` | `Call::OpenZone` |
| `open` | `player.entry(panel, name, row)`: `not-listed`, `ambiguous-name` | `Call::Open` (a file: the engine's `not-a-folder`) |
| `open_parent` | — | `Call::Parent` |
| `activate_panel` | — | `Call::Activate` |
| `put_cursor` | `entry` | `Call::Cursor` |
| `select` | every name's `entry` first (a string, or `{ name, row }`): one refused → that refusal, nothing toggled | a `Call::Toggle` for each, in order; a refusal stops there and is the answer |
| `answer` | no question shown → `no-question`; `values` → `Given` (a string `Text`, a boolean `Check`) → `typed` against the shown question: `bad-answer` | `Call::Answer { by: Answerer::Agent { session }, question, answer, for_all: forAll or false, values }`: the engine refuses `needs-the-user`, `unknown-question`, `bad-answer`, `invalid-fields` as for the user |
| `cancel_operation` | no operation running (the snapshot's `operation`) → `no-operation` | `Call::Cancel { operation }` |
| `wait_until` | — | `player.wait(until, limitMs or 10 000 ms)`: `{ "reached": true | false }`; the note's outcome `Done` or `NotReached` |

`wait_until`'s `what`: `operation-ended` → `Until::OperationEnded`, `question-asked` → `QuestionAsked`, `panel-listed`
→ `PanelListed { panel }`, `zones-changed` → `ZonesChanged`.

**The note's details** of the acts: the panel's word and `command` (`run_command`); the panel's word and `zone`
(`open_zone`); the panel's word, `name` and `row` when given (`open`, `put_cursor`); the panel's word (`open_parent`,
`activate_panel`); the panel's word then each name, `name#row` when a row is given (`select`); the question's id, the
answer's kebab key, `for-all` when set, then `field=value` for each value in the shown question's field order, a
secret's (and a field the question does not show) as `field=<secret>` (`answer`); none (`cancel_operation`); `what`,
the panel's word when given, `limitMs` (`wait_until`).

**`compose_case`** (the e2e runner, extracted from `run_with`, which calls it): `pub(crate) fn compose_case(case_file:
&CaseFile, case: &Case, phones: &CasePhones, disks: &CaseDisks) -> Result<ComposedCase, String>` — the fixture tree
with `sandbox/` and `outside/canary.txt`, `Restore`, `generate`, `SandboxRoot::open`, `Paths`, `host_of`, `compose(..,
Mode::Sandbox { root })`; `ComposedCase { tree, sandbox, data, outside, composition, _restore }`. The runner's report
does not change.

`crates/e2e/tests/it/agent/support.rs`: `Composed::case(feature: &str, case: &str, place: AgentPlace) -> Composed` —
the case of `fixtures/sandboxes/<feature>.toml` named `case`, composed by `compose_case`, both panels settled
(`listed_with`), `set_agent_listening(true)`, the session opened at `place` and initialized; `Composed::tree()` a
`TreeSnapshot` of the sandbox without its data folder; `Composed::call(tool, arguments) -> (Value, bool)`.

## Tests

`crates/e2e/tests/it/agent/acts.rs`, `mod negative`:

- `a_name_not_listed_is_refused_before_the_engine` — `open { name: "nope" }`: `not-listed`; no event but the note's
  before the barrier; `read_log`'s line `refused`.
- `a_zone_name_not_shown_is_refused` — `open_zone { zone: "nope" }`: `no-such-zone`.
- `a_command_not_exposed_is_refused` — `quit`, `open-settings`, `toggle-folders-first`, `toggle-button-bar`:
  `not-exposed`; `no-such-thing` and `file-operations.nope.x`: `unknown-command`; the settings file unchanged.
- `an_agents_replace_on_a_real_disk_is_refused_and_nothing_changes` — `file-operations`, "a copy onto an existing file
  answered Skip keeps it", `RealDisk`: the agent selects and runs `file-operations.copy`, confirms the copy (`agentMay`
  true), the conflict's `agentMay` for `replace` is false, `answer replace` → `needs-the-user`; `read_window`'s question
  the same id; the tree byte for byte as before; then the user's `answer_question(skip)` ends it, and the report has
  one `answered-by-agent` line, the agent's confirm of the copy (the executor asks it, `Asker::Operation`), and none for
  the user's Skip.
- `an_agents_permanent_delete_resume_no_trash_and_lock_are_refused` — each up to its question, in `Sandbox` unless said:
  "a permanent delete answered with its default changes nothing" (`confirm` → `needs-the-user`); "a Trash that cannot
  take the item deletes nothing on Cancel" (the no-Trash `confirm`); "a locked item is never replaced without its own
  answer" (`replace` of the protected question); "Resume is refused on a file that is not a prefix", `RealDisk`
  (`resume`). Each: the question still shown, the tree unchanged; each then cancelled by the agent (`cancel` is always
  the agent's).
- `a_wait_ends_by_its_limit_and_changes_nothing` — nothing running, `wait_until { what: "question-asked", limitMs: 50
  }`: `{ "reached": false }`, the log's outcome `not-reached`, the tree unchanged.
- `an_answer_without_a_question_is_refused` — `no-question`.
- `an_agents_trash_on_a_real_disk_with_its_confirmation_off_waits_for_the_user` — `file-operations`, a case with a
  file to put in the Trash, `RealDisk`, `core.confirm.trash` turned off by `update_setting` before the session: the
  agent's `run_command file-operations.trash` answers with its `question` (asked though the setting is off), its
  `agentMay` for `confirm` false; `answer confirm` → `needs-the-user`; the tree unchanged, the Trash's fake empty; the
  user's `answer_question(confirm)` then puts it in the Trash.
- `a_session_ended_during_a_wait_ends_the_wait` — a `wait_until question-asked` (`limitMs` 60 000) on a scoped thread
  while the test calls `agent_disconnected` of the session: the call answers `disconnected` (`isError`), its answer
  received by a channel's `recv_timeout(GUARD)`, whether the end came before the wait began (seen by `catch_up`) or
  during it (ruling C7).
- `a_selection_with_a_name_not_listed_toggles_nothing` — `select { names: ["a.txt", "nope"] }`: `not-listed`, nothing
  selected.

`mod positive`:

- `the_question_says_what_the_agent_may_answer` — the conflict of the copy above in `Sandbox`: every `agentMay` true
  but none refused; on `RealDisk`: `replace`, `replace-if-older`, `replace-if-size-differs`, `resume` false.
- `a_copy_is_run_answered_and_reported` — `Sandbox`, the same case: select, `run_command file-operations.copy`, `answer
  confirm`, `answer replace`: the last acted result has `report` with the outcome `done` and two `answered-by-agent`
  lines, the confirm's and the Replace's, in that order; `read_window` shows the replaced file's size; `after` of the
  case holds.
- `a_long_run_is_running_then_waited_for` — `support::engine_operating` with a held `RecordingOperations`,
  `Session::open_with_guard(.., Duration::from_millis(100))`: `run_command file-operations.copy` answers `running`
  (the held run asks nothing and does not end); the gate opened,
  `wait_until operation-ended` → `reached: true`, `read_report` its outcome.
- `every_act_is_a_line_of_the_log` — the tools of the copy above: `read_log` numbers each with its details (the
  answer's `question id`, `replace`), and the refused one `refused` with its words.
- `eject_zone_ejects_the_panels_zone` — `volumes`, a case with a disk image's zone open in a panel: `run_command
  eject-zone` ends with the tab gone (the case's fake disks).

## Checks

- `cargo nextest run -p commander-e2e --locked agent`, `npm run test:e2e:core` (every golden unchanged)
- `cargo nextest run -p commander-control --locked`
- `grep -rn "Answerer::User" crates/control/src/tools crates/control/src/session.rs` finds nothing: no tool answers as
  the user
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run
  check:crate-deps`

## Docs

- `docs/restrictions/deletion-safety.md`, "An agent's commands": the tools reach the engine's methods only, entries by
  name, never a path; the refusals before the engine; "proved by" names `crates/e2e/tests/it/agent/acts.rs`.
- `docs/architecture/README.md`: `commander-control`'s row: the acts through `Player`, the acted result, `running`.

## Commit

`feat(control): the agent acts through the player: commands, navigation, selection, answers and waits`

## Pre-flight

- `select` toggles, as a click does (the runner's `select` step does the same, so 02/04's parity holds); the tool's
  description says so. An entry already selected is unselected by it: the agent reads `selected` first.
- `run_command` with an action does not make the panel active, as a `run` step does not; a core command takes its panel
  too. Only `switch-panel` changes the active panel, as its key does.
- `eject-zone` is the window's command (`plays` is `false`): the tool plays it as `Call::ZoneAct` on the panel's zone,
  as the UI's keymap does with `actOnZone`.
- `answer`'s Cancel is always the agent's (`agent_may_answer`); a Cancel of an operation's question ends the run as for
  the user and is a line of its report.
- The tests never wait by the wall clock for an effect: `limitMs` and the held run's guard bound a wait whose outcome is
  known (nothing will come; the gate is closed).
- **The one way in for the agent's answers** (cross-check, safety): `tools/answer.rs` builds `Answerer::Agent {
  session: <its own id> }` alone, never from the agent's arguments; the check above proves no tool writes
  `Answerer::User`. The engine checks the rule on the shown question (01/02), so `agentMay` is advice, never the guard.
- **`run_command` reaches every module's action.** At `c4e3c601` none starts a program (`commands`, `demo`,
  `file-operations`, `hotkeys`: read once, written in the step's notes); a program is started only by a user command,
  which no tool reaches, and its questions are the user's (`AskedBy::Program`). A module that adds an action starting
  a program must keep it from the agent in its own plan.
- **Ruling C8**: `run_command` looks at `NOT_EXPOSED` (02/02) before any lookup; it holds nine ids here, the two
  switches join with their steps (03/02, 05/04), and until then their ids are `unknown-command`.
- `PlayError::Disconnected` (the session's end seen by a wait, ruling C7) is the refusal `disconnected`; the session
  ends after its answer (`is_open` is false).

## Notes from the implementation

- **No action starts a program**: the actions of `commands`, `demo`, `file-operations` and `hotkeys` were read once;
  none of them reaches the programs port, so `run_command` starts no program.
- `compose_case(case_file, case, phones) -> ComposedCase` makes the case's disks itself and hands them back in
  `ComposedCase::disks`: their roots are below the sandbox, whose path is known only once the app opened it.
- A session borrows the engine, so `Composed` cannot hold one: `Composed::case(feature, case)` composes and settles,
  `Composed::session(place)` opens and initializes the session, and the tests call through `support::call`.
- The case "a copy onto an existing file answered Skip keeps it" expects the old file after it; answered Replace by
  the agent, the test checks the replaced file instead (`home/n4/dst/a.txt` holds `new`).
- `Words::text` picks the plural form of a text inside a list argument too: the report's line of an agent's answer
  names the question's plural title (`core.question.copy.title`).
- The review of 01/03, fixed here: a wait's limit past the clock's end waits for as long as it takes
  (`checked_add`); `End::ZoneActed` ends on its own zone gone, or its volume mounted otherwise than before the act
  (an unmount and a mount make another zone of the volume), never on another zone's change; `Until::OperationEnded`
  passes a barrier first and then waits for the panels the ended operation touched that no event told
  listed again yet, however the event was received (a read's catch-up too); the relisting shares the wait's limit.
