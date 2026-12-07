# 006/02 — The engine asks

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, operations, testing,
app, ui, docs

The engine queues, shows and answers the core's questions: one window's queue (one shown, the rest waiting in the
order asked), the port it hands a module's action (`cx.ask`) and an operation's run (`Operations::run` gains
`questions`), the events `QuestionAsked` and `QuestionClosed`, the snapshot's shown question, the refusals
`unknown-question`, `bad-answer` and `invalid-fields` with the problems under the fields, and the command
`answer_question`. Every asker wakes: on an answer, on Cancel (its run cancelled), on `cancel_operation`, on its zone
gone and on shutdown. A confirmation whose setting is off is answered by the engine without being shown; the three
always-asked questions have no setting, and the settings screen lists them with their reason. The UI stores the shown
question (plan 03 draws it) and can send the answer; the argument names of every command are checked against the UI.
The design: [`../00-design.md`](../00-design.md), "Implementation" ("The port", "The confirmations", "The engine",
"The app", the UI's `ipc/`, `state/` and settings rows, the engine's, app's and UI state's tests); agent's calls 6, 11,
15, 17 and 19 of the design; review focus 1, 2, 3, 5 and 6 of [the global plan](../readme.md).

**Depends on:** plan 01 (every type it queues and checks, `ScriptedQuestions`, `Confirmation`, the four settings).
Plan 03 draws `CoreState.question` and sends `answerQuestion`; plan 04 plays it in the sandbox cases.

## Steps

| #   | Step                                                                                        | Status      | Consumes    |
| --- | ------------------------------------------------------------------------------------------- | ----------- | ----------- |
| 01  | [The queue, the question in the IPC and the module's form](./01-the-queue-and-the-modules-form.md) | ✔️ done     | plan 01     |
| 02  | [Operations ask](./02-operations-ask.md)                                                    | ✔️ done     | 02/01       |
| 03  | [The confirmations in the engine and the settings](./03-confirmations-in-settings.md)       | ✔️ done     | 02/01–02/02 |
| 04  | [The answer command and the argument names](./04-the-answer-command.md)                     | ✔️ done     | 02/01       |

The steps run in the order of the table. Step 01 changes the IPC (`Event`, `Snapshot`, `Refusal`), step 03 changes it
(`SettingsView.alwaysAsked`) and step 04 adds a command: each does the whole change in its commit (the core, the
engine, the regenerated bindings, the UI's `ipc/` and `state/`, both kits where something is drawn, the fixtures).
Step 02 changes no type of the IPC.

## Agent's calls (to check)

1. **The design's steps 01 and 02 are cut differently**: step 01 builds the queue together with its first asker (the
   module's form through `cx.ask`), `Engine::answer_question`, shutdown's wake and every IPC type of the questions
   (`QuestionAsked`, `QuestionClosed`, `Snapshot.question`, `Refusal.fields`, the three `CommandError`s), so the queue
   is used by real code in the commit that builds it and the IPC changes once; step 02 wires the operations (the
   port in `Operations::run`, `purge` for `cancel_operation` and a gone zone) and changes no IPC type. A pure queue
   alone would be dead code under `clippy -D warnings` until its asker came.
2. **`QuestionQueue::purge` comes with step 02**, its only callers (`cancel_operation`, a gone zone); step 01 has
   `push`, `answer`, `shut_down` and `view`.
3. **A Cancel answer cancels its run in `Engine::answer_question`**: the queue wakes the asker with `Cancelled` and
   names it; the engine then cancels the action's token (`State.action`) or the operation's
   (`RunningOperation.cancel`, when the ids match) (02/01 for an action; the operation's case with
   `Asker::Operation` in 02/02).
4. **An exhausted question counter answers `Refused`**, as an exhausted operation counter refuses the operation
   (02/01).
5. **The engine's tests of the asking live in `crates/engine/tests/questions.rs`** with a module of their own
   (`Asking`), since `src/testing.rs`'s `TestModule` is crate-private; its helpers go to `tests/support/mod.rs`.
6. **A confirmation skipped by its setting is answered `question.check(Confirm, false, vec![])`**: every field at its
   shown value (a copy's destination as the executor proposed it); if that check refuses a field, the question is
   shown after all (02/03).
7. **Only `Toggle(false)` skips**: `SettingsState::confirms(setting)` is false for a resolved `Toggle(false)` only, so a
   damaged value (resolved to the default, on) asks (02/03).
8. **`AlwaysAskedView` and `always_asked_views()` live in `confirmations.rs`** beside `ALWAYS_ASKED`, and their texts
   (`core.confirm.always.<id>.label|reason`) come with them in 02/03.
9. **An always-asked row's model key is its id** (`permanent-delete`, `conflict`, `protected`), which no setting key
   can equal (a setting key holds a dot); its control is `{ kind: 'always', text }` (02/03).
10. **The app's positive test of `answer_question` reads the UI's payload**: the composition of the app's tests has no
    asker in this plan (`NoOperations`, `demo.peek`), so `answer_question_reaches_the_engine` of the design is written
    in 04/01, when `demo.ask` exists; 02/04 has `answering_no_question_is_refused` and
    `the_arguments_the_ui_sends_deserialize` (02/04).
11. **The argument-name test's negative twin** feeds the parsers a Rust `for_all: bool` and a UI `{ for_all }` and
    expects `answer_question` named with `forAll` against `for_all` (the design's "`for_all` against `for_all`" reads as
    that) (02/04).
12. **`FieldAnswer` and `FieldValue` join the bindings with the command** (02/04), every other question type in 02/01,
    `AlwaysAskedView` in 02/03.
13. **`RecordingOperations::asking(questions)`** asks its questions in order after its progress steps and before its
    gate; an `Unanswered` ends the run `Cancelled` with the report of its steps; `replies()` returns what it got
    (02/02).
14. **The harness's `answering` takes `ScriptedReply`s** (plan 01's call 13), so a module test can answer a refused
    value first and see it refused (02/01).
15. **`Asker::Operation` comes with 02/02**, with `EngineQuestions` for an operation, its only maker: in 02/01 the
    enum has `Action` alone, so no variant is unconstructed in a commit (`dead_code` under `clippy -D warnings`).
16. **The engine checks a module's question before its setting**: the module check (a form of its own texts) comes
    first, then the skip by a setting, so a module never gets a `Confirm` for a delete question it may not ask
    (02/03).

## Conclusions

Built in 4 steps, 6 commits (steps 01 and 02 with their review's fixes), on `feat/006-dialogs` (`90a7cf4`,
`a46da39`, `acc5d94`, `c09232c`, `983ed13`, `d6268e3`).

- **Built**: the engine's `QuestionQueue` (`push`, `answer`, `purge`, `shut_down`, `view`) and `EngineQuestions`, the
  port of an action (`cx.ask`, a form of the module's own texts only) and of an operation (`Operations::run` takes
  `questions`; `GuardedOperations` passes it on, its dry run never asks); `Engine::answer_question`, Cancel cancelling
  the run before it wakes; `cancel_operation`, a gone zone and shutdown waking every asker; `QuestionAsked`,
  `QuestionClosed`, `Snapshot.question`, `Refusal.fields` and the refusals `unknown-question`, `bad-answer` and
  `invalid-fields`, through the bindings and the UI's `ipc/` and `state/`; the confirmations skipped by their setting
  in the engine (`SettingsState::confirms`), `SettingsView.alwaysAsked` and the always-asked rows in both kits
  (`settings-confirmations` screenshots); the eighteenth command `answer_question`, `answerQuestion` in `ipc/`, and
  the test that ties every command's parameters to the UI's arguments (`app/tauri/tests/config.rs`); the harness's
  `answering`, `HarnessRun.questions` and `RecordingOperations::asking`.
- **Decided** (the rulings of the reviews): `QuestionAsked` carries a `Box<QuestionView>` instead of silencing
  `large_enum_variant` (the TypeScript is unchanged); `QuestionQueue::answer` returns `Answered` (`#[must_use]`,
  `asker()`, `wake()`), so the engine cancels a run's token before its asker wakes; the test of a module's form
  waiting behind an operation's question lives in `src/operations.rs`, where the queue can be seen (a determinism
  choice, the brief had it in `tests/questions.rs`); a cancelled action's slot is awaited by a bounded retry, never a
  sleep; `serde_json` (engine, app) and `serde` (app) became dev-dependencies (workspace crates already in the lock,
  `docs/dependencies.md` updated); `FieldValue::Secret` is a `string` in TypeScript (`#[ts(type = "string")]`): the UI
  sends a secret as text and never receives one. The deferred test of the command arguments is done here, its file
  and row removed.
- **Parked** (review minors, none a breach): the harness does not refuse what the engine refuses from a module (a
  question that is not a form, another module's text); no dedicated test of an action asker's Cancel ordering;
  `a_dry_run_never_asks` repeats the dry run's setup; the questions test's store omits `core.confirm.protected=false`
  as the proof that a stored value cannot skip; a stale doc comment in `logic/use-settings.ts`; an odd `balanced`
  helper ending in an `expect` in `app/tauri/tests/config.rs`; the UI command-name parser expects one entry per line.
- **Left for later**: plan 005's executor asks through the port and keeps one `RunPolicies` per run.
