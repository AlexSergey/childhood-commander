# 021/02/05 — Quit

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, app, ui, e2e, docs

F10 (`quit`, the classic preset) asks "Quit Childhood Commander?" through the engine's own question; Quit queues
`QuitConfirmed`, which the shell forwards and then ends the app. ⌘Q stays the system's Quit (the App menu's
predefined item) and asks nothing. The design: [`../00-design.md`](../00-design.md), "Implementation", "The core:
settings, the descriptor, questions…" (`quit_question`, `Event::QuitConfirmed`), "The engine" ("Quit"), "The shell"
("Quit"), "Dictionary keys"; decision 10; agent's call 7.

## Consumes

01/02: `KeyCommand::Quit`. 01/04: F10 bound to `quit` in the classic preset. 02/03: `EventForwarder::send` (the
forwarder this step extends), the UI's `CoreStore.listen` and `reduce`'s signal handling. As built:
`crates/core/src/question.rs` (`Question::built`, `QuestionParts`, `QuestionBody::Form`, `Answer`, `AnswerKey`,
`cancel_answer`, `CancelShown`, `Tone`), `mask_question.rs` (the model of an engine-own question),
`crates/engine/src/questions.rs` (`Asker`, `Pending::own`, `module_may_ask`), `masks.rs` (`ask_mask`), `engine.rs`
(`answer_question`'s `match` on the asker, `select_by_mask`), `app/tauri/src/events.rs` (`EventForwarder::start`),
`lib.rs` (`setup`), `commands.rs`; the UI's `ipc/`, `logic/use-keymap.ts` (`commandFor`), `test/questions.ts`,
`e2e/fixtures/questions.ts`.

## Files

- `crates/core/src/question.rs` — `quit_question` and its tests; `crates/core/src/event.rs` — `QuitConfirmed`;
  `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `QUESTION_QUIT_TITLE`, `ANSWER_QUIT_LABEL`,
  `ANSWER_QUIT_KEY`; `crates/core/src/lib.rs` — `pub use`.
- `crates/engine/src/quit.rs` (new) — `ask_quit`, `apply_quit`; `crates/engine/src/questions.rs` — `Asker::Quit`
  (`EngineQuestions::may_ask` answers false for it, as for `Mask`: the engine never asks it through a port);
  `crates/engine/src/engine.rs` — `Engine::ask_quit`, the `Asker::Quit` arm of `answer_question`;
  `crates/engine/src/lib.rs` — `mod quit;`; `crates/engine/tests/questions.rs` — the tests below.
- `app/tauri/src/events.rs` — `EventForwarder::start` takes the quit callback; tests.
- `app/tauri/src/lib.rs` — `EventForwarder::start(events, quit)` with `AppHandle::exit(0)`; `commands::ask_quit` in
  the handler list; `app/tauri/src/commands.rs` — `ask_quit` and its test; `build.rs` — `"ask_quit"`;
  `capabilities/default.json` — `"allow-ask-quit"`; regenerated bindings (the `Event` union).
- `app/ui/src/ipc/commands.ts` — `askQuit: 'ask_quit'`; `ipc/index.ts` — `askQuit`; `ipc/index.test.ts`;
  `ipc/mock.ts`.
- `app/ui/src/logic/use-keymap.ts` — `case 'quit'` → `askQuit()`; `app/ui/src/state/reduce.ts` — `quit-confirmed`
  changes nothing; tests.
- `app/ui/src/test/questions.ts` — `quitQuestion(id = 1): QuestionView` and the three English words in its core
  dictionary; `app/ui/e2e/fixtures/questions.ts` — `questions.quit`, `titles.quit: 'Quit Childhood Commander?'`.
- `app/ui/e2e/core-mock.ts` — `askQuit`; `app/ui/e2e/quit.spec.ts` (new).

## Produces

```rust
// crates/core/src/question.rs
/// "Quit Childhood Commander?": a form without fields; Quit (`AnswerKey::Confirm`, letter `core.answer.quit.key`,
/// `Tone::Normal`) and Cancel as a button; the default Quit. It is no confirmation: no setting skips it.
pub fn quit_question() -> Question;

// crates/core/src/event.rs
pub enum Event { /* … */
    /// Quit was confirmed; the shell ends the app.
    QuitConfirmed,                                        // {"type":"quit-confirmed"}
}

// crates/engine/src/questions.rs
pub(crate) enum Asker { Operation(OperationId), Action(ActionId), Mask(MaskAsk),
    /// The engine itself: the quit question, answered under the lock.
    Quit }

// crates/engine/src/quit.rs (new)
/// Queues the quit question as the engine's own; nothing after shutdown, nothing when a quit question is already
/// shown or waiting.
pub(crate) fn ask_quit(state: &mut State) -> Result<(), CommandError>;
/// On Confirm queues `QuitConfirmed`; Cancel changes nothing.
pub(crate) fn apply_quit(state: &mut State, reply: &Reply);

// crates/engine/src/engine.rs
impl Engine {
    /// Asks whether to quit; returns once asked. Quit, through `answer_question`, publishes `QuitConfirmed`.
    pub fn ask_quit(&self) -> Result<(), CommandError>;
}

// app/tauri/src/events.rs
impl EventForwarder {
    /// As before, and after forwarding `QuitConfirmed` (sent or not) calls `quit` once.
    pub(crate) fn start(events: Receiver<Event>, quit: Box<dyn Fn() + Send>) -> io::Result<Self>;
}

// app/tauri/src/commands.rs
/// Asks whether to quit (F10).
#[tauri::command(async)]
pub(crate) fn ask_quit(engine: State<'_, Engine>) -> Result<(), Refusal>;
```

```ts
// app/ui/src/ipc/index.ts
export const askQuit = (): Promise<void> => call('askQuit');
// app/ui/src/logic/use-keymap.ts, commandFor
case 'quit': { return (): Promise<void> => askQuit(); }
```

- **The exit**: `setup` clones the `AppHandle` into the forwarder's callback, `move || handle.exit(0)`; the run
  loop's existing `RunEvent::ExitRequested` shuts the engine down, as for any quit.
- **The question** is drawn by the existing question view (a form without fields: title, Quit, Cancel); the keymap is
  paused while it is shown, so F10 again does nothing until it is answered.

**Dictionary keys**: `core.question.quit.title` Quit Childhood Commander?; `core.answer.quit.label` Quit;
`core.answer.quit.key` Q.

## Tests

- `crates/core/src/question.rs` (or `question/tests.rs`): negative `the_quit_question_is_no_confirmation`
  (`confirmation()` is `None`); positive `the_quit_question_offers_quit_and_cancel_with_quit_by_default`.
- `crates/engine/tests/questions.rs`: negative `cancel_on_the_quit_question_sends_no_quit_confirmed`,
  `a_second_ask_quit_asks_nothing_more`, `ask_quit_after_shutdown_asks_nothing`; positive
  `ask_quit_shows_the_quit_question`, `quit_sends_quit_confirmed`.
- `crates/core/src/event.rs`: positive `quit_confirmed_is_tagged`.
- `app/tauri/src/events.rs`: negative `another_event_does_not_quit`; positive `quit_confirmed_is_forwarded_then_quits`
  (the callback records a call after the channel got `{"type":"quit-confirmed"}`),
  `quit_confirmed_without_a_channel_still_quits`.
- `app/tauri/src/commands.rs`: positive `ask_quit_shows_the_quit_question`.
- `app/ui/src/ipc/index.test.ts`: positive `sends ask_quit`.
- `app/ui/src/logic/use-keymap.test.tsx`: negative `F10 while paused sends nothing`; positive `quit sends ask_quit`.
- `app/ui/src/state/reduce.test.ts`: positive `quit-confirmed changes nothing`.
- `app/ui/e2e/quit.spec.ts` (mocked core, keyboard only): `describe('negative cases')`: `Escape on the quit question
  cancels` (`answer_question` with `cancel`, the dialog gone); `describe('positive cases')`: `F10 asks to quit with
  Quit as the default` (`ask_quit` sent; the dialog titled “Quit Childhood Commander?”, Quit focused), `Enter
  answers Quit` (`answer_question` with `confirm`).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/logic src/state` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:core` (nothing changes), `npm run test:e2e:ui`
- **By hand** (reported to the controller for the plan's conclusions): F10 asks; Quit ends the app; Cancel keeps it; ⌘Q
  quits at once.

## Docs

`docs/architecture/README.md`: "Events and commands" — twenty-four commands, `ask_quit`; the event `quit-confirmed`
and the shell's exit on it; "The keymap" — F10 asks to quit, ⌘Q is the system's.

## Commit

`feat(app): F10 asks to quit`

## Pre-flight

- The engine's port of questions decides who may ask in `EngineQuestions::may_ask` (`crates/engine/src/questions.rs`),
  not in `module_may_ask`: `Asker::Quit` answers false there, as `Asker::Mask` does; the quit question is pushed as the
  engine's own (`Pending::own`).
