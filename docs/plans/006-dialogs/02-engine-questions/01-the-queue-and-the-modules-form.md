# 006/02/01 — The queue, the question in the IPC and the module's form

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, testing, app, ui,
docs

The engine keeps one window's questions: one shown, the rest waiting in the order asked. A module's action asks with
`cx.ask`: the engine refuses a question that is not a form or speaks with another module's texts, queues the rest,
publishes `QuestionAsked`, and the action's thread waits on its own channel — never the UI's thread, never the
engine's lock. `Engine::answer_question` checks the answer with `Question::check`: a refused one leaves the question
shown and is refused `bad-answer` or `invalid-fields` with the problem under each field; an accepted one wakes the
asker, publishes `QuestionClosed` and shows the next; Cancel wakes it `Cancelled` and cancels the action; `shutdown`
wakes every asker. The IPC carries it: `Event::QuestionAsked`, `Event::QuestionClosed`, `Snapshot.question`,
`Refusal.fields`; the bindings are regenerated and the UI stores the shown question without drawing it. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The port": `ModuleContext`; "The engine"; "The commands and
events"; the UI's `ipc/refusal.ts` and `state/`; the engine's queue tests and the module half of `tests/questions.rs`);
agent's calls 6 and 15 of the design; agent's calls 1–5, 12 and 14 of [the plan](./readme.md); review focus 1 (two
module questions), 2, 3 (the app quit) and 5 of [the global plan](../readme.md).

## Consumes

Plan 01: `Question` (`body`, `check`, `view`, `own_texts`), `QuestionBody::Form`, `QuestionId`, `QuestionView`,
`AnswerKey`, `Reply`, `AnswerError`, `FieldAnswer`, `FieldProblem`, `Questions`, `Unanswered`, `form_question`,
`delete_question`, `Secret`, `ScriptedQuestions`, `ScriptedReply`. Plan 002/004/008: `State` (`queue`,
`take_outbox`), `SharedState::{lock, lock_lenient}`, `IdCounter`, `Inner::send_events`, `start_action`, `Ended`,
`finish`, `is_own_text`, `ModuleContext`, `ModuleError`, `CommandError` (`CODES`, `code`, `text`, `refusal`),
`Refusal`, `Event`, `Snapshot`, `snapshot_of`, `Engine::shutdown`, `ModuleHarness`, `HarnessRun`, the engine's
`tests/support/mod.rs` (`engine_on`, `next_event`), the UI's `reduce`, `CoreState`, `asRefusal`, the fixtures.

## Files

- `crates/core/src/error.rs` — `CommandError::{UnknownQuestion, BadAnswer, InvalidFields}`, `CODES`, `code`, `text`;
  `Refusal.fields`; `impl From<AnswerError> for CommandError`.
- `crates/core/src/event.rs` — `Event::QuestionAsked`, `Event::QuestionClosed`.
- `crates/core/src/command.rs` — `Snapshot.question`.
- `crates/core/src/module.rs` — `ModuleContext.questions`, `new`'s parameter, `ask`; the test's local fake.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the three error keys.
- `crates/engine/src/questions.rs` (new) — `Asker`, `Pending`, `QuestionQueue`, `EngineQuestions`; the queue's tests.
- `crates/engine/src/state.rs` — `questions: QuestionQueue`, `question_ids: IdCounter`.
- `crates/engine/src/engine.rs` — `answer_question`; `shutdown` wakes the askers; `snapshot_of` fills `question`.
- `crates/engine/src/actions.rs` — the action's `EngineQuestions` handed to `ModuleContext::new`.
- `crates/engine/src/lib.rs` — `mod questions;`.
- `crates/engine/tests/questions.rs` (new), `crates/engine/tests/support/mod.rs` — the `Asking` module and helpers.
- `crates/testing/src/harness.rs` — `answering`, `HarnessRun.questions`; their tests.
- `app/tauri/tests/bindings.rs` — the listed types (below).
- `app/ui/src/ipc/bindings.generated.ts` — regenerated.
- `app/ui/src/ipc/refusal.ts` — `asRefusal` keeps `fields`.
- `app/ui/src/state/core-state.ts`, `app/ui/src/state/reduce.ts` — `CoreState.question`.
- `app/ui/src/test/fixtures.ts`, `app/ui/e2e/fixtures/browse.ts`, `app/ui/e2e/fixtures/demo.ts` — `question: null` in
  each snapshot; `fields: []` in each refusal; `app/ui/e2e/core-mock.ts` and every test that writes a `Refusal`
  literal (`src/ipc/index.test.ts`, `src/state/reduce.test.ts`, `src/state/connect.test.tsx`,
  `src/logic/use-notice.test.tsx`) — `fields: []`.
- `app/ui/src/ipc/mock.ts` — `refuse(code, text, fields = [])` builds the refusal with its `fields` (plan 03's tests
  refuse an answer with a problem under a field through it).
- `docs/architecture/README.md`, `docs/restrictions/privacy.md`, `docs/testing.md` — below.

## Produces

```rust
// commander-core, error.rs
pub enum CommandError { …,
    /// Not the shown question, or already answered.
    #[error("unknown question {question:?}")] UnknownQuestion { question: QuestionId },
    /// An answer not offered, "for all" not offered, or values that do not fit the fields.
    #[error("the answer does not fit the question")] BadAnswer,
    /// The values were checked and some refused.
    #[error("some fields were refused")] InvalidFields { problems: Vec<FieldProblem> },
}
// CODES gains "unknown-question", "bad-answer", "invalid-fields" (18 in all); text(): ERROR_UNKNOWN_QUESTION with
// `question` (Count), ERROR_BAD_ANSWER, ERROR_INVALID_FIELDS.
pub struct Refusal { pub code: String, pub text: Text,
    /// The problem under each refused field; empty but for `invalid-fields`.
    pub fields: Vec<FieldProblem> }
impl From<AnswerError> for CommandError { /* NotOffered, ForAllNotOffered, BadValues → BadAnswer;
                                             Fields { problems } → InvalidFields { problems } */ }

// event.rs
pub enum Event { …,
    /// A question is shown; it stays until `QuestionClosed`.
    QuestionAsked { question: QuestionView },
    /// The shown question was answered, cancelled or ended with its run.
    QuestionClosed { question: QuestionId } }          // "question-asked", "question-closed"

// command.rs
pub struct Snapshot { …, /// The question shown now, if any.
                      pub question: Option<QuestionView> }

// module.rs
pub struct ModuleContext<'a> { …, /// Asks the user; the action waits for the answer.
                               pub questions: &'a dyn Questions }
impl<'a> ModuleContext<'a> {
    pub fn new(clock, folders, settings, cancel, questions: &'a dyn Questions) -> Self;
    /// `Cancelled` and `ShutDown` → `ModuleError::Cancelled`; `Refused` → `ModuleError::Failed { reason:
    /// core_text(MODULE_FAILED) }`.
    pub fn ask(&self, question: Question) -> Result<Reply, ModuleError>;
}

// commander-engine, questions.rs
/// Who waits on a question; `Operation(OperationId)` comes with 02/02, with its only maker, so no variant is ever
/// unconstructed under `clippy -D warnings`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Asker { Action(ActionId) }
#[derive(Debug)]
pub(crate) struct Pending { id: QuestionId, asker: Asker, question: Question,
                            reply: mpsc::SyncSender<Result<Reply, Unanswered>> }
impl Pending { pub(crate) fn new(id, asker, question, reply) -> Pending; }
#[derive(Debug, Default)]
pub(crate) struct QuestionQueue { shown: Option<Pending>, waiting: VecDeque<Pending> }
impl QuestionQueue {
    /// Shown at once when none is: `Some(QuestionAsked)`; else waits, `None`.
    pub(crate) fn push(&mut self, pending: Pending) -> Option<Event>;
    /// `UnknownQuestion` unless `id` is the shown one; `Question::check`'s refusal as `BadAnswer` or
    /// `InvalidFields`, the question kept; Cancel → the asker woken `Err(Cancelled)`; else `Ok(reply)`. Returns the
    /// asker and `[QuestionClosed, QuestionAsked of the next]`.
    pub(crate) fn answer(&mut self, id: QuestionId, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer>)
        -> Result<(Asker, Vec<Event>), CommandError>;
    /// Wakes every question with `ShutDown` and empties the queue; no event.
    pub(crate) fn shut_down(&mut self);
    pub(crate) fn view(&self) -> Option<QuestionView>;
}
/// The port the engine hands a run.
pub(crate) struct EngineQuestions { inner: Weak<Inner>, asker: Asker, cancel: CancelToken }
impl EngineQuestions { pub(crate) fn new(inner: Weak<Inner>, asker: Asker, cancel: CancelToken) -> EngineQuestions; }
impl Questions for EngineQuestions { fn ask(&self, question: Question) -> Result<Reply, Unanswered>; }

// engine.rs
impl Engine {
    /// Answers the shown question: `UnknownQuestion`, `BadAnswer`, `InvalidFields` as the queue says; on Cancel the
    /// asker's run is cancelled too. Publishes `QuestionClosed` and the next `QuestionAsked`.
    pub fn answer_question(&self, id: QuestionId, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer>)
        -> Result<(), CommandError>;
}

// commander-testing, harness.rs
impl ModuleHarness<'_> {
    /// The replies the action's questions get, in order (`ScriptedQuestions`); without it every question is
    /// `Cancelled`.
    pub fn answering(self, replies: Vec<ScriptedReply>) -> Self;
}
pub struct HarnessRun { …, /// Every question the action asked, in order.
                        pub questions: Vec<Question> }
```

`EngineQuestions::ask`, in order: the engine gone (`Weak` not upgraded) → `ShutDown`; under `lock_lenient`:
`state.shut_down` → `ShutDown`; `cancel` cancelled → `Cancelled`; an `Asker::Action` whose question's body is not
`Form`, or one of whose `own_texts()` is not `is_own_text` of the action's module → `Refused`; `question_ids.next()`
failing → `Refused`; then a `sync_channel(1)`, `push`, the event queued, the lock released, the strong reference
dropped, `send_events`, and the thread waits on `recv()` — a closed channel is `ShutDown`. `start_action` makes
`EngineQuestions::new(Arc::downgrade(&worker), Asker::Action(id.clone()), cancel.clone())` beside the context.
`Engine::answer_question` holds the lock while the queue answers (sending on a `SyncSender` of capacity 1 never
blocks), queues the events, and on Cancel cancels `state.action` (the asker is an action; 02/02 adds the
operation's case); then `send_events`. `shutdown` calls `state.questions.shut_down()` with the other cancels, before it
waits for the workers.

The catalog and `en.json`:

| Constant                 | Key                           | English                                  |
| ------------------------ | ----------------------------- | ---------------------------------------- |
| `ERROR_UNKNOWN_QUESTION` | `core.error.unknown-question` | Question {question} is no longer asked.  |
| `ERROR_BAD_ANSWER`       | `core.error.bad-answer`       | That answer does not fit the question.   |
| `ERROR_INVALID_FIELDS`   | `core.error.invalid-fields`   | Some fields need another value.          |

The bindings list, after `Tone`: `QuestionId`, `AnswerKey`, `Answer`, `ForAll`, `Transfer`, `DeleteMode`, `ItemFacts`,
`Newer`, `Why`, `QuestionBody`, `TextRange`, `ChoiceOption`, `FieldId`, `FieldViewKind`, `FieldView`,
`FieldProblem`, `QuestionView` (each before the first type that names it). The TypeScript: `Event` gains `{ type:
"question-asked", question: QuestionView } | { type: "question-closed", question: QuestionId }`, `Snapshot.question:
QuestionView | null`, `Refusal.fields: Array<FieldProblem>`.

The UI:

```ts
// state/core-state.ts
/** The question the core shows now; plan 03 draws it. */
readonly question: null | QuestionView;            // initialState: null
// state/reduce.ts: 'snapshot-loaded' takes `snapshot.question`; 'question-asked' sets it; 'question-closed' clears
// it when its id is the stored one's, else changes nothing; both ignored before the snapshot, as every event is.
// ipc/refusal.ts: asRefusal keeps `fields` when it is an array, else `[]`; the internal refusal has `fields: []`.
// ipc/mock.ts: export const refuse = (code: string, text: Text = …, fields: readonly FieldProblem[] = []): never;
```

## Tests

- `crates/engine/src/questions.rs` (the queue, pure, with `delete_question` and a one-field `form_question`):
  negative `an_answer_to_a_waiting_question_is_unknown`, `an_answer_twice_is_unknown`,
  `a_refused_answer_keeps_the_question_shown_and_sends_nothing` (`InvalidFields` with the field's problem; no event; the
  asker's channel empty), `an_answer_not_offered_is_a_bad_answer`, `an_exhausted_question_counter_refuses_the_question`
  (over `src/testing.rs`' engine, the state's `question_ids` set to `IdCounter::starting_at(u32::MAX)` under the
  lock, as `panels.rs` tests a spent counter: the action's `ask` gets `Refused`, the action ends `ActionFailed`);
  positive `a_second_question_waits_and_is_shown_next`
  (the events `[QuestionClosed(1), QuestionAsked(2)]`; each reply reaches its own channel),
  `cancel_wakes_the_asker_cancelled`, `shut_down_wakes_every_asker` (shown and waiting both `ShutDown`; no event),
  `view_is_the_shown_question`.
- `crates/engine/tests/questions.rs` (the `Asking` module asks the question its test builds, then shows
  `ask.result.done` with the answer, or reports what its `ask` returned on a channel): negative
  `a_module_question_that_is_not_a_form_is_refused` (a `delete_question`: no `QuestionAsked`, `ActionFailed` with
  `core.module.failed`), `a_module_question_with_a_foreign_text_is_refused` (a form titled `other.form.title`),
  `an_answer_to_no_question_is_unknown` (`UnknownQuestion`, code `unknown-question`), `a_double_answer_is_unknown`
  (the second `answer_question` of the same id: `UnknownQuestion`, one `QuestionClosed`),
  `a_refused_field_keeps_the_question_shown` (an empty required name: `InvalidFields`, the refusal's `fields` naming
  `name`; the snapshot still holds the question; no `QuestionClosed`), `cancel_ends_the_action_with_nothing_shown`
  (`QuestionClosed`, then no `ModuleShows` and no `ActionFailed`; a second action can start),
  `shutdown_wakes_a_waiting_action` (`shutdown` returns; the module's `ask` got `ModuleError::Cancelled`),
  `no_event_carries_a_secret` (a form with a required `name` and a `password` secret: answered once with an empty name
  and the canary `canary-7f3a`, refused, then with a name and the canary: every event serialized with `serde_json`,
  the refusal serialized and its `Debug`, and the snapshot serialized hold no `canary-7f3a`; the module saw the
  canary through `expose`); positive `a_module_asks_and_gets_its_values` (a text, a choice and a check box answered:
  the module's `Values` hold them; `QuestionAsked` then `QuestionClosed` then `ModuleShows`),
  `the_snapshot_holds_the_shown_question` (`snapshot().question` is the view while shown, `None` after),
  `a_second_module_question_waits_for_the_first` (the module asks twice: the second is shown after the first is
  answered, with id 2).
- `app/ui/src/ipc/mock.ts`'s `refuse` is covered by `src/ipc/index.test.ts`' positive `'keeps the fields of a
  refusal'` (a mocked refusal with one problem reaches `asRefusal` whole).
- `crates/core/src/error.rs`: the existing code tests cover the three codes (`every_error()` gains them);
  negative `every_other_refusal_has_no_fields`; positive `an_invalid_fields_refusal_carries_its_fields`,
  `an_answer_error_becomes_its_refusal` (`NotOffered` → `bad-answer`, `Fields` → `invalid-fields`).
- `crates/core/src/event.rs`: positive `question_events_serialize_tagged` (`"type": "question-asked"`,
  `question.id`; `"question-closed"` with the number).
- `crates/core/src/module.rs`: negative `a_refused_ask_fails_the_action` (`Refused` → `Failed` with
  `core.module.failed`); positive `a_cancelled_or_shut_down_ask_cancels_the_action`, `ask_returns_the_reply`.
- `crates/testing/src/harness.rs`: negative `a_question_without_a_reply_is_cancelled`; positive
  `answering_replies_and_records_the_questions`.
- `app/ui/src/state/reduce.test.ts`: negative `'ignores a question event before the snapshot'`, `'a closed question
  that is not shown changes nothing'`; positive `'stores the asked question'`, `'clears the question when it is
  closed'`, `'takes the question of the snapshot'`.
- `app/ui/src/ipc/index.test.ts`: negative `'gives a refusal without fields none'`; positive `'keeps the fields of a
  refusal'`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-testing -p commander-module-demo`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (the goldens hold no refusal and do not change)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`, `npm run test:e2e:ui` (no
  screenshot changes)

## Docs

- `docs/architecture/README.md`, "Modules and operations": a module asks with `cx.ask` and its action's thread waits;
  the engine accepts only a form whose texts are the module's own (the core's Cancel aside), as it checks outcomes.
  "Events and commands": the events gain `QuestionAsked` and `QuestionClosed`; `Refusal { code, text, fields }`, the
  `fields` empty but for `invalid-fields`; the snapshot carries the shown question; the engine keeps one queue per
  window, one question shown, the others waiting in the order asked, every asker woken on its answer, Cancel or
  shutdown.
- `docs/restrictions/privacy.md`, "Secrets typed in a dialog", **Enforced by**: the engine's test
  `no_event_carries_a_secret`.
- `docs/testing.md`, the module harness: `.answering(replies)` and `HarnessRun.questions`.

## Commit

`feat(engine): the question queue, the module's form and the questions in the IPC`
