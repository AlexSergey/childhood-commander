# 006/02/02 — Operations ask

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, operations, testing,
app, docs

An operation's run gets the port: `Operations::run` takes `questions`, `GuardedOperations` passes it to the executor,
its dry run never asks, `NoOperations` ignores it, and `RecordingOperations::asking` asks the questions its test gives
it, so the engine's tests drive the whole flow with a scripted operation. The engine hands each run an
`EngineQuestions` of `Asker::Operation`; `cancel_operation` and a zone gone under the run purge its question (closed,
the run woken `Cancelled`), and the run ends `Cancelled` or `Failed` with its done part as today. A module's form asked
while an operation's question is shown waits and is shown next. No type of the IPC changes. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The port": `Operations::run`; "The engine": a question's
life 3; the `guarded.rs` test; the operation half of `tests/questions.rs`; "commander-testing"); agent's calls 6 and 20
of the design; agent's calls 2, 3 and 13 of [the plan](./readme.md); review focus 1, 2 and 3 of
[the global plan](../readme.md); the global constraint "No thread waits forever".

## Consumes

02/01: `QuestionQueue` (`push`, `answer`, `shut_down`, `view`), `Pending`, `Asker` (`Action` only),
`EngineQuestions::new`, `Engine::answer_question` (its Cancel of the action), `tests/questions.rs` and its `Asking`
module. Plan 01:
`Questions`, `Unanswered`, `Question`, `Reply`, `delete_question`, `conflict_question`, `ConflictPair`,
`ScriptedQuestions`, `ScriptedReply`. Plan 002/004: `Operations`, `OperationError::Cancelled`, `RunningOperation`,
`operations::{launch, run, cancel, zones_gone, shut_down}`, `GuardedOperations`, `NoOperations`, `RecordingOperations`
(`with_progress`, `held`, `recorded`), `FakeZones` (a zone removed), the engine tests' `Ticking`, `FailsOnCancel`,
`Boom`.

## Files

- `crates/core/src/operation.rs` — `Operations::run` gains `questions: &dyn Questions`; the test's `Fake` and its
  calls take a local `NoQuestions` fake (the core cannot use `commander-testing`; plan 01's call 12).
- `crates/operations/src/guarded.rs` — `run` and `admitted_run` pass `questions` to the executor; the dry run does
  not take it. `crates/operations/src/dry_run.rs` does not change (the guard's dry run never calls the executor).
- `crates/operations/src/guarded/tests.rs` — the calls take `&ScriptedQuestions::new(Vec::new())`; the tests below.
- `crates/testing/src/recording_operations.rs` — `asking`, `replies`; the new parameter; the tests.
- `crates/engine/src/questions.rs` — `Asker::Operation(OperationId)`; `QuestionQueue::purge`; its test.
- `crates/engine/src/engine.rs` — `answer_question`'s Cancel also cancels the running operation when its id is the
  asker's (`operations::cancel_asker`, below).
- `crates/engine/src/operations.rs` — `run` makes `EngineQuestions::new(Arc::downgrade(inner),
  Asker::Operation(id), cancel.clone())` and passes it; `cancel` and `zones_gone` purge the operation's question; the
  tests' `Ticking`, `FailsOnCancel` and `Boom` take the parameter.
- `crates/engine/tests/questions.rs`, `crates/engine/tests/support/mod.rs` — the tests below; `support` gains
  `engine_with_operations(tree, modules, store, operations: Arc<RecordingOperations>) -> Setup` (`engine_over` takes
  the operations; `ports_with` keeps `RecordingOperations::new()` for the others), and the test file's modules gain
  `Requesting`, whose action requests a delete of the cursor's entry (listed, so `check_listed` accepts it) so the
  scripted operation runs.
- `app/tauri/src/adapters.rs` — `NoOperations::run` takes `_questions`; its test.
- `app/tauri/src/compose/tests.rs` — the call takes `&ScriptedQuestions::new(Vec::new())`.
- `docs/architecture/README.md`, `docs/testing.md` — below.

## Produces

```rust
// commander-core, operation.rs
pub trait Operations: Send + Sync {
    /// Runs `operation`, reporting to `progress`, asking through `questions`; stops between items when `cancel` is
    /// cancelled.
    fn run(&self, operation: &Operation, cancel: &CancelToken, progress: &mut dyn ProgressSink,
           questions: &dyn Questions) -> Result<OperationReport, OperationError>;
}

// commander-engine, questions.rs
impl QuestionQueue {
    /// Wakes every question of `asker` with `Cancelled` and drops it; `[QuestionClosed, QuestionAsked of the next]`
    /// when its question was the shown one, nothing for a waiting one.
    pub(crate) fn purge(&mut self, asker: &Asker) -> Vec<Event>;
}
pub(crate) enum Asker { Operation(OperationId), Action(ActionId) }
// operations.rs: `cancel` → under the lock, the token cancelled, then `state.questions.purge(&Asker::Operation(id))`
// queued, the lock released, `send_events`. `zones_gone` → the same purge, its events queued (its caller sends).
/// Under the lock: cancels the running operation when it is `id` (a Cancel answer to its question).
pub(crate) fn cancel_asker(state: &State, id: OperationId);

// commander-testing, recording_operations.rs
impl RecordingOperations {
    /// Asks `questions` in order through the port after the progress steps and before the gate; the first
    /// `Unanswered` ends the run `Cancelled` with the report of the last step.
    pub fn asking(self, questions: Vec<Question>) -> Self;
    /// The replies the asked questions got, in order.
    pub fn replies(&self) -> Vec<Reply>;
}
```

## Tests

- `crates/engine/src/questions.rs`: positive `purge_wakes_only_its_asker` (an operation's shown question and an
  action's waiting one: purging the operation wakes it `Cancelled`, the action's is shown next with its
  `QuestionAsked`), `purging_a_waiting_question_sends_nothing`.
- `crates/engine/tests/questions.rs` (through `Engine`, `RecordingOperations::asking`): negative
  `cancel_ends_the_operation_with_its_done_part` (progress `items_done` 2, then a conflict question answered Cancel:
  `QuestionClosed`, `OperationFinished` `cancelled` with `itemsDone` 2), `cancel_operation_closes_its_question`
  (`cancel_operation` while shown: `QuestionClosed`, the run ends `cancelled`, a later `answer_question` of that id is
  `unknown-question`), `a_zone_gone_closes_its_question` (a volume added with `FakeZones::add`, opened, the delete run
  on it, the volume removed with `FakeZones::remove` while the question is shown, as the zone-gone test of
  `src/operations.rs` does: `QuestionClosed`, the run ends `failed` with `core.operation.zone-gone`),
  `shutdown_wakes_a_waiting_operation`
  (`shutdown` returns; nothing is published after it), `an_answer_after_cancel_is_unknown` (Escape then a click:
  the second answer `unknown-question`, the operation ended once); positive `an_operation_waits_for_its_answer` (a
  delete question shown, the run not ended until `answer_question(Confirm)`; `replies()` is that Confirm),
  `an_answer_for_all_reaches_the_run` (a conflict answered KeepBoth with `for_all`: the reply's `for_all` is true),
  `a_module_form_waits_behind_an_operations_question` (an operation's conflict shown, then an action's form asked: no
  second `QuestionAsked` until the conflict is answered; then the form is shown with its own id, each answer reaching
  its own asker, and an answer to the form's id while it waited was `unknown-question`).
- `crates/operations/src/guarded/tests.rs`: negative `a_dry_run_never_asks` (a `ScriptedQuestions` records no
  question); positive `the_executor_gets_the_questions_port` (an admitted delete with `RecordingOperations::asking`
  a `delete_question`, scripted Confirm: the executor's `replies()` holds Confirm and the script recorded the question).
- `crates/testing/src/recording_operations.rs`: negative `an_unanswered_question_ends_the_run_cancelled` (progress
  step 2, the script empty: `Cancelled` with `items_done` 2); positive `asking_records_each_reply_in_order`.
- `app/tauri/src/adapters.rs`: `no_operations_answers_unavailable` passes the port and asks nothing.
- Every existing test of the engine, the operations, `commander-testing`, the app and `commander-e2e` passes with the
  new parameter.

## Checks

- `cargo nextest run -p commander-core -p commander-operations -p commander-engine -p commander-testing -p commander-app
  -p commander-e2e`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/architecture/README.md`, "Modules and operations", the **Operations** bullet: a run gets the port
  `questions`; `GuardedOperations` passes it to the executor and its dry run never asks; cancelling the run
  (`cancel_operation`, its zone gone, shutdown) closes its question and wakes it.
- `docs/testing.md`, the fakes: `RecordingOperations::asking(questions)` and `replies()`.

## Commit

`feat(engine): operations ask through the questions port`
