# 029/01/01 — Who answers

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core, docs

The core learns that a question may be answered by the window's user or by an agent's session, and which answers are
the user's alone: a pure rule, `agent_may_answer`, proved by a table test over every question kind, every answer and
both places. The refusals the later steps give get their codes and their words. Nothing calls the rule yet: the engine
takes it in 01/02. The design: [`../00-design.md`](../00-design.md), "Implementation", "The core: who answers",
"Dictionary keys", "Tests by plan" 1; decision 4; agent's calls 4, 21, 22, 38.

**After this step** `commander_core::agent_may_answer` says, for any question, answer and place, whether an agent may
give it; `CommandError` has the six refusals of the plan, each with its text.

## Consumes

- As built (`c4e3c601`): `Question` (`body()`), `QuestionBody`, `DeleteMode`, `AnswerKey` (`writes_over()`),
  `CommandError` (`CODES`, `code()`, `text()`, `refusal()`), the `catalog!` of `crates/core/src/texts.rs`, `Text`,
  `TextArg`, `core_text`, `QuestionId`.
- The builders the table test uses: `delete_question`, `no_trash_question`, `transfer_question`, `transfer_fields`,
  `error_question`, `conflict_question`, `delete_first_question` (`ConflictPair`), `protected_question` (`Why`),
  `program_question`, `form_question`, `quit_question`, `Question::with_form_notes`.

## Files

- `crates/core/src/agent.rs` (new): the types and the rule.
- `crates/core/src/agent/tests.rs` (new): the table and the named tests (`#[cfg(test)] mod tests;` in `agent.rs`, as
  `question.rs` has).
- `crates/core/src/lib.rs`: `mod agent;` and its `pub use`.
- `crates/core/src/error.rs`: six variants, `CODES`, `code()`, `text()`, the test list `every_error`.
- `crates/core/src/texts.rs`: the catalog's new keys. `crates/core/locales/en.json`: their English.
- `docs/architecture/README.md`: the core's row.

## Produces

```rust
// crates/core/src/agent.rs
/// Who answers a question: the window's user, or the agent of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answerer { User, Agent { session: AgentSessionId } }

/// Where an agent's session acts. `Sandbox` only for a sandbox build (`Mode::Sandbox`): every write is in its `home`.
/// A dry run and a release build are `RealDisk`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum AgentPlace { Sandbox, RealDisk }

/// Who asked, as the rule needs it: the engine maps its `Asker` to it (`Mask`, `Compare`, `SaveList` → `Dialog`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskedBy { Operation, Action, Dialog, Program, Quit }

/// The number of an agent's session in this launch, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct AgentSessionId(u32);
impl AgentSessionId { pub fn new(number: u32) -> Self; pub fn get(self) -> u32; }

/// One command of the agent as the window lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentLine {
    /// From 1 in the session.
    pub number: u32,
    /// `core.agent.tool.<tool>`.
    pub tool: Text,
    /// Its arguments as the agent gave them: a panel's word, names, an id; a secret field's value never.
    pub details: Vec<String>,
    pub outcome: AgentOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum AgentOutcome { Done, Refused { reason: Text }, Running, NotReached }

/// The session the window shows: its lines, the newest last, at most `AGENT_LINES`; `dropped` older ones not kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentView { pub session: AgentSessionId, pub place: AgentPlace, pub lines: Vec<AgentLine>, pub dropped: u32 }

/// The most lines a session keeps.
pub const AGENT_LINES: usize = 500;

/// Pure: whether an agent may give `answer` to `question`, asked by `asked_by`, in `place`. It does not check that
/// the answer is offered: `Question::check` does, after it.
pub fn agent_may_answer(question: &Question, asked_by: AskedBy, answer: AnswerKey, place: AgentPlace) -> bool;
```

Every public item has its doc comment (`#![warn(missing_docs)]`); each field and variant above without one gets one.
`lib.rs` re-exports `AGENT_LINES`, `AgentLine`, `AgentOutcome`, `AgentPlace`, `AgentSessionId`, `AgentView`,
`Answerer`, `AskedBy`, `agent_may_answer`.

**The rule, in this order** (the design's table; a body or an answer it does not name is the user's):

1. `Cancel` → `true`, whoever asked, wherever.
2. `asked_by` is `Program` or `Quit` → `false`.
3. By `question.body()`, a `match` with an arm for every variant and no `_`, so a new kind of question must be decided:

| Body | Answer | `Sandbox` | `RealDisk` |
| --- | --- | --- | --- |
| `Delete { mode: Permanent }` (the no-Trash question too) | any | no | no |
| `Delete { mode: Trash }` | `Confirm` | yes | no |
| `Protected` | `Skip`, `SkipAll` | yes | yes |
| `Protected` | any other (the yes is `Replace`) | no | no |
| `Conflict` (the phone's "delete the old one first" too) | `writes_over()` | yes | no |
| `Conflict` | `Skip`, `SkipAll`, `KeepBoth`, `RenameExisting`, `Compare` | yes | yes |
| `Error` | `Retry`, `Skip`, `SkipAll` | yes | yes |
| `Transfer`, `Form`, `Notes` | `Confirm` | yes | yes |
| `Program` | any | no | no |
| any of them | an answer not in its rows | no | no |

**`CommandError`** gains, after `DiskBusy`, in this order, each with its code in `CODES` and its arm in `code()` and
`text()`:

| Variant | Code | Text |
| --- | --- | --- |
| `NeedsTheUser { question: QuestionId }` | `needs-the-user` | `core.error.needs-the-user`, argument `question` (`TextArg::Count`) |
| `AgentConnected` | `agent-connected` | `core.error.agent-connected` |
| `NoAgent` | `no-agent` | `core.error.no-agent` |
| `ControlOff` | `control-off` | `core.error.control-off` |
| `ControlUnavailable { detail: String }` | `control-unavailable` | `core.error.control-unavailable`, argument `detail` (`TextArg::Text`) |
| `JournalUnreadable { detail: String }` | `journal-unreadable` | `core.error.journal-unreadable`, argument `detail` (`TextArg::Text`) |

`NeedsTheUser` carries the question so the agent knows which one stays; its text carries it as the argument `question`
too, as `core.error.unknown-question` does, though the English below does not show it (no check asks a template to use
every argument).

**Dictionary keys**, each a catalog constant of `texts.rs` with its doc comment and its English in `en.json`:

| Constant | Key | English |
| --- | --- | --- |
| `ERROR_NEEDS_THE_USER` | `core.error.needs-the-user` | Only you can answer this. The question stays in the window for you. |
| `ERROR_AGENT_CONNECTED` | `core.error.agent-connected` | An agent is connected to this window already. |
| `ERROR_NO_AGENT` | `core.error.no-agent` | No agent is connected to this window. |
| `ERROR_CONTROL_OFF` | `core.error.control-off` | Letting an agent in is off. Turn it on in the Help menu. |
| `ERROR_CONTROL_UNAVAILABLE` | `core.error.control-unavailable` | An agent cannot be let in: {detail} |
| `ERROR_JOURNAL_UNREADABLE` | `core.error.journal-unreadable` | The debug journal cannot be used: {detail} |
| `REPORT_ANSWERED_BY_AGENT` | `core.report.answered-by-agent` | The agent answered “{question}” with “{answer}”. |
| `AGENT_TOOL_READ_WINDOW` | `core.agent.tool.read-window` | Read the window |
| `AGENT_TOOL_READ_REPORT` | `core.agent.tool.read-report` | Read the report |
| `AGENT_TOOL_READ_LOG` | `core.agent.tool.read-log` | Read its list |
| `AGENT_TOOL_READ_TRACE` | `core.agent.tool.read-trace` | Read the debug journal |
| `AGENT_TOOL_LIST_COMMANDS` | `core.agent.tool.list-commands` | Listed the commands |
| `AGENT_TOOL_RUN_COMMAND` | `core.agent.tool.run-command` | Ran a command |
| `AGENT_TOOL_OPEN_ZONE` | `core.agent.tool.open-zone` | Opened a place |
| `AGENT_TOOL_OPEN` | `core.agent.tool.open` | Opened a folder |
| `AGENT_TOOL_OPEN_PARENT` | `core.agent.tool.open-parent` | Went up |
| `AGENT_TOOL_ACTIVATE_PANEL` | `core.agent.tool.activate-panel` | Switched to a panel |
| `AGENT_TOOL_PUT_CURSOR` | `core.agent.tool.put-cursor` | Moved the cursor |
| `AGENT_TOOL_SELECT` | `core.agent.tool.select` | Selected |
| `AGENT_TOOL_ANSWER` | `core.agent.tool.answer` | Answered the question |
| `AGENT_TOOL_CANCEL_OPERATION` | `core.agent.tool.cancel-operation` | Cancelled the operation |
| `AGENT_TOOL_WAIT_UNTIL` | `core.agent.tool.wait-until` | Waited |

The report's and the tools' keys are emitted from 01/02 and 02/02; they are in the catalog now so that the core's key
tests (`every_key_the_core_emits_is_in_english`, `english_has_no_key_the_core_never_emits`) hold in every step. The two
commands' keys (`core.command.toggle-agent-control.*`, `core.command.toggle-debug-journal.*`) come with their commands
in 03/02 and 05/04.

## Tests

`crates/core/src/agent/tests.rs`, `mod negative` first:

- `an_agent_never_confirms_a_permanent_delete` — `delete_question(DeleteMode::Permanent, …)`, `Confirm`, both places,
  every asker but `Program` and `Quit`: `false`.
- `an_agent_never_confirms_the_no_trash_delete` — `no_trash_question(…)`, `Confirm` (labelled Delete): `false` in both.
- `an_agent_never_clears_a_lock` — `protected_question` for `Why::Locked` and `Why::ReadOnly`, `Replace`: `false` in
  both places.
- `an_agent_never_writes_over_a_file_on_a_real_disk` — `conflict_question` and `delete_first_question`, each of
  `Replace`, `ReplaceIfOlder`, `ReplaceIfSizeDiffers`, `Resume`, `RealDisk`: `false`.
- `an_agent_never_confirms_a_trash_delete_on_a_real_disk` — `delete_question(DeleteMode::Trash, …)`, `Confirm`,
  `RealDisk`: `false`.
- `an_agent_never_answers_the_quit_or_a_program_question` — `quit_question()` asked by `Quit` and `program_question(…)`
  asked by `Program`, every answer but `Cancel`, both places: `false`; a `form_question` asked by `Program` (a user
  command's asked text): `Confirm` is `false` too.

`mod positive`:

- `an_agent_may_cancel_any_question` — every question of the table, every `AskedBy`, both places: `Cancel` is `true`.
- `an_agent_may_write_over_in_a_sandbox` — the four `writes_over()` answers to a conflict, `Sandbox`: `true`; a Trash
  delete's `Confirm`, `Sandbox`: `true`.
- `an_agent_may_confirm_a_copy_a_move_and_a_form` — `transfer_question` for `Copy`, `Move`, `DropCopy`, `DropMove`, a
  `form_question` asked by `Dialog` and one with notes, `Confirm`, `RealDisk`: `true`.
- `an_agent_may_skip_keep_both_and_rename_the_existing` — a conflict's `Skip`, `SkipAll`, `KeepBoth`, `RenameExisting`,
  `Compare`, an error's `Retry`, `Skip`, `SkipAll`, a protected item's `Skip`, `RealDisk`: `true`.
- `the_rule_holds_its_table_for_every_body_answer_and_place` — for one question of each body (both delete modes, the
  no-Trash one, the four transfers, error, conflict, delete-first, the three `Why`, program, form, notes), each of the
  12 `AnswerKey`s and both places and every `AskedBy`, the rule equals an expected value written in the test as its own
  table (a `fn expected(body: &str, answer: AnswerKey, place, asked_by) -> bool` of literal rows, not a call of the
  rule).

`crates/core/src/error.rs`: `every_error` lists the six; the existing negatives
(`every_error_has_a_code_listed_in_codes`, `no_two_errors_share_a_code`,
`every_text_key_is_well_formed_and_never_a_delegating_key`, `every_other_refusal_has_no_fields`) hold them. Positive,
new: `needs_the_user_names_the_question`, `control_unavailable_and_journal_unreadable_carry_their_detail`.
`crates/core/src/texts.rs`: the existing `every_error_code_has_its_text`, `every_key_the_core_emits_is_in_english`,
`english_has_no_key_the_core_never_emits` hold the new keys.

## Checks

- `cargo nextest run -p commander-core --locked`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`

## Docs

- `docs/architecture/README.md`, the row of `commander-core`: "who answers a question (`agent.rs`: `Answerer`,
  `AgentPlace`, the pure `agent_may_answer`, the session's view `AgentView`)".

No other doc: the rule has no effect until the engine calls it (01/02, which writes deletion safety's "An agent's
commands").

## Commit

`feat(core): who may answer a question, the user or an agent`

## Pre-flight

- `AnswerKey` has no list of its variants: the test writes the 12 in a `const` of its own.
- `delete_first_question` is a `Conflict` whose `Replace` is labelled "Delete it first": the `writes_over()` row covers
  it, so a phone's old file is never deleted on an agent's word outside a sandbox.
- The rule is not told which answers the question offers; `Protected`'s yes is `Replace` (`yes_or_no` in
  `run_policies.rs`), which the `Protected` row refuses everywhere.
- No `Serialize` on `Answerer` or `AskedBy`: neither crosses the IPC.
- **The `Confirm` rows of `Transfer`, `Form` and `Notes` are the agent's only because none of them deletes or writes
  over** (cross-check). Before the rule is written, every caller of `transfer_question`, `form_question` and
  `Question::with_form_notes` is read (`grep -rn` over `crates/` and `modules/`): a copy, a move, a drop, a rename's or
  a new item's name, a saved list's name. A form whose `Confirm` would remove or write over an existing item of the
  user is not allowed to pass: the step stops and reports it, and the table gains a row for it as the user's. The
  list read goes into the step's notes.

## Notes from the implementation

- The cross-check of the `Confirm` rows read every question whose body is `Transfer`, `Form` or `Notes`:
  `transfer_question` (`crates/operations/src/executor/plan/confirm.rs` and
  `crates/operations/src/zones/plan/confirm.rs`: a copy, a move, a drop); `form_question` (`modules/demo/src/ask.rs`,
  and test helpers only elsewhere); `Question::with_form_notes` (`crates/operations/src/zones/copy_as.rs`, a copy's new
  name, and `crates/operations/src/zones/make.rs`, a move into a new folder); and the core's own `Form` builders:
  `name_question` (a rename's or a new item's name; a taken name is refused under its field),
  `into_new_folder_question`, `save_question` (a saved list's name; a name that appears before the write is never
  removed), `mask_question`, `compare_question`, `asked_question` (asked by `Program`, so the user's) and
  `quit_question` (asked by `Quit`). None of their `Confirm`s removes or writes over an existing item of the user: no
  row was added.
- A move on a phone may take another entry of the folder that is the same file; the question says so in its notes (the
  one-file note) and the `Confirm` stays the agent's, as every move's is.
- Two `#[expect(clippy::match_same_arms)]` keep one arm per row of the table, in the rule and in the test's `expected`.
