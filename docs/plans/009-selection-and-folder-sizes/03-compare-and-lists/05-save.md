# 009/03/05 — Save a list

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, e2e, app, ui, docs

The selection saved to a text file, through the stack in this commit. The core words the save form (`save_question`:
the file name, `selection.txt` proposed with its stem selected, and names or full paths); the engine asks it as a
question of its own and, on the answer, requests `WriteText` itself (`Requester::Engine`), launched once the lock is
released; a name that cannot be one line of UTF-8 refuses the save in the status line. One IPC command
`save_selection(panel)`, `save-selection` in `commandFor` and in the sandbox runner; the save form's fixture and
screenshot. The engine's tests close the round trip: what is saved loads back to the same entries. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core": `list_question.rs`; "The engine": "Save",
"Requests of the engine's own"; "The shell"; "The UI"; "Dictionary keys"); decision 6; agent's call 11.

## Consumes

03/04: `Operation::WriteText`, `OperationKind::WriteText` (its titles, its summaries, the engine's landing and kept
selection). 03/03: `list_question.rs` (`LIST_LIMIT`, `match_list`), `Engine::load_selection`, `FakeContent`,
`Setup.content`, `crates/engine/tests/lists.rs`, the IPC lines of `load_selection`. 03/02:
`Player::command`, `call`, `own_question`. 02/03: `Panel::acted_on`, `Panel::say`. 01/02:
`operations::request(state, action, panel, operation) -> Option<Launch>` (this step gives it a `Requester`),
`operations::launch`, `selection::keep`. 01/05:
`FieldKind::Text.suggestions` (empty here). 01/01: `KeyCommand::SaveSelection` (`{"kind":"save-selection"}`,
`Applies::Selection`, Selection 4, 0). The engine as built: `Asker`, `Pending::own`, `Answered::reply`,
`answer_question`; `crates/engine/src/actions.rs` (the one caller of `request`).

## Files

- `crates/core/src/list_question.rs` — `ListForm`, `LIST_FILE`, `SAVE_FILE_FIELD`, `SAVE_FORM_FIELD`,
  `save_question`, `saved_list`; tests.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the seven keys below.
- `crates/core/src/lib.rs` — the new exports.
- `crates/engine/src/lists.rs` — `SaveAsk`, `ask_save`, `apply_save`.
- `app/tauri/tests/config.rs` — `handler().len()` 35.
- `crates/engine/src/operations.rs` — `Requester`; `request(state, by: &Requester, panel, operation)`: no operation
  id → `ActionFailed` for an action, the requesting panel's status (`Panel::say` of `CommandError::Internal`'s text,
  the panel queued) for the engine; its tests.
- `crates/engine/src/actions.rs` — its call of `request` passes `&Requester::Action(action.clone())`.
- `crates/engine/src/questions.rs` — `Asker::SaveList(SaveAsk)`; `EngineQuestions`'s match (`… | Asker::SaveList(_) =>
  false`); a unit test.
- `crates/engine/src/engine.rs` — `Engine::save_selection`; `answer_question`'s arm `Asker::SaveList(ask)` and the
  launch after the lock.
- `crates/engine/tests/lists.rs` — the save tests and the round trip (below), with `engine_with_operations`.
- `app/tauri/src/commands.rs` — `save_selection` and its test; `lib.rs`, `build.rs`, `capabilities/default.json` — the
  command right after `load_selection`.
- `app/ui/src/ipc/commands.ts`, `index.ts`, `index.test.ts` — `saveSelection`.
- `app/ui/src/logic/use-keymap.ts`, `use-keymap.test.tsx` — `case 'save-selection'`.
- `app/ui/src/test/questions.ts` — `saveQuestion(id = 1): QuestionView` and the form's words in its dictionary.
- `app/ui/e2e/fixtures/questions.ts` — `questions.saveSelection` (`saveQuestion()`), `titles.saveSelection: 'Save the
  selection'`.
- `app/ui/e2e/screens.spec.ts` — `['question-save-selection', 'saveSelection', titles.saveSelection]`;
  `app/ui/e2e/screenshots/screens.spec.ts/modern/question-save-selection-{chromium,webkit}.png` (new, looked at).
- `crates/e2e/tests/sandboxes/run.rs` — `CoreCall::SaveSelection`; `core_call`'s and `call`'s arms; `End::Saved {
  panel }`; the `answer` step's end while `saving`.

## Produces

```rust
// crates/core/src/list_question.rs
/// What a saved list holds per line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListForm {
    /// The entry's name.
    Names,
    /// The entry's full path.
    Paths,
}
/// The name proposed for a saved list.
pub const LIST_FILE: &str = "selection.txt";
/// The ids of the save form's fields.
pub const SAVE_FILE_FIELD: &str = "file";
pub const SAVE_FORM_FIELD: &str = "form";
/// The save form: a text field `file` (`core.field.file.label`, value `LIST_FILE`, `Selection::Stem(EntryKind::File)`,
/// `TextRule::NewName { taken: NameSet::new(Vec::<String>::new()) }`: a plain name, no name taken, `suggestions`
/// empty), a choice `form` (`core.field.list-form.label`; options `names` and `paths`, labelled
/// `core.field.list-form.option.<value>`, `names` selected); title `core.question.save-selection.title`; Save
/// (`AnswerKey::Confirm`, `core.answer.save.label`, no letter, `Tone::Normal`) and Cancel, the default Save; body
/// `Form`, `CancelShown::Button`, no "for all".
pub fn save_question() -> Question;
/// The file name and the form of an answered save form; `None` when a field is missing or the choice is neither.
pub fn saved_list(values: &Values) -> Option<(String, ListForm)>;
```

```rust
// crates/core/src/texts.rs — fixed keys
QUESTION_SAVE_SELECTION_TITLE = "core.question.save-selection.title";     // Save the selection
ANSWER_SAVE_LABEL = "core.answer.save.label";                              // Save
FIELD_FILE_LABEL = "core.field.file.label";                                // File
FIELD_LIST_FORM_LABEL = "core.field.list-form.label";                      // Write
FIELD_LIST_FORM_OPTION_NAMES = "core.field.list-form.option.names";        // Names
FIELD_LIST_FORM_OPTION_PATHS = "core.field.list-form.option.paths";        // Full paths
/// The status line when a selected name cannot be a line of the list.
PANEL_SAVE_UNLISTABLE = "core.panel.save.unlistable";
    // A selected name holds a line break or is not plain text, so the list cannot be written. Nothing was saved.
```

```rust
// crates/engine/src/operations.rs
/// Who requests an operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Requester {
    /// A module's action (its failures are `ActionFailed` of that action).
    Action(ActionId),
    /// The engine itself (a saved list).
    Engine,
}
/// As before, `by` saying who asks; `selection::keep` as 01/02 left it (by the operation's kind).
pub(crate) fn request(state: &mut State, by: &Requester, panel: PanelId, operation: Operation) -> Option<Launch>;

// crates/engine/src/lists.rs
/// What a save question was asked for: the panel and the folder it showed then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SaveAsk { pub(crate) panel: PanelId, pub(crate) folder: Location }
/// Queues the save form when `panel` has something to save (the selection, or the cursor's entry); after shutdown,
/// or with nothing to save, asks nothing.
pub(crate) fn ask_save(state: &mut State, panel: PanelId) -> Result<(), CommandError>;
/// Under the lock: the `WriteText` of the answer, requested by the engine itself; `None` when the panel left the
/// folder, has nothing to save, or a name cannot be a line (then the status says so and the panel is queued).
pub(crate) fn apply_save(state: &mut State, ask: &SaveAsk, reply: &Reply) -> Option<Launch>;

// crates/engine/src/questions.rs
pub(crate) enum Asker { /* … */ SaveList(SaveAsk) }

// crates/engine/src/engine.rs
impl Engine {
    /// Asks the save form for `panel`; returns once asked. The answer, through `answer_question`, writes the selection's
    /// names or full paths as `WriteText`, requested by the engine; Cancel changes nothing.
    pub fn save_selection(&self, panel: PanelId) -> Result<(), CommandError>;
}
```

- `ask_save`: the items are `Panel::acted_on()` (02/03: the selected entries, else the cursor's entry; the parent
  row never); none → `Ok(())`, nothing asked. Else `SaveAsk { panel, folder: location().clone() }`, the question
  `save_question()`, pushed with `Pending::own(id, Asker::SaveList(ask), question)`, its `QuestionAsked` queued.
- `answer_question`: `Asker::SaveList(ask) => if let Some(reply) = answered.reply() { launch = apply_save(&mut state,
  ask, reply) }`; after `answered.wake()`, `drop(state)` and `send_events()`, `if let Some(launch) = launch {
  operations::launch(&self.inner, launch) }`.
- `apply_save`: nothing unless the panel's `location()` is `ask.folder` and it `is_ready()`; `saved_list(&reply.values)`
  gives `(name, form)`; the items again from `acted_on()` (none → `None`); each item's line: `Names` → its path's
  `file_name()`, `Paths` → its path, each `to_str()`; a line that is not UTF-8 or holds `\n` or `\r` →
  `Panel::say(core_text(PANEL_SAVE_UNLISTABLE))`, `queue_panel`, `None`; else `operations::request(state,
  &Requester::Engine, ask.panel, Operation::WriteText { parent: ask.folder.clone(), name, lines })` (a refusal ends
  `OperationFinished` refused, as 01/02 says). The lines come in the listing's order.

```rust
// app/tauri/src/commands.rs
/// Asks the save form; its answer writes the selection of `panel` to a list file.
#[tauri::command(async)]
pub(crate) fn save_selection(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.save_selection(panel).map_err(|error| error.refusal())
}
```

```ts
// app/ui/src/ipc/index.ts
/** Asks the save form; the answer writes the selection of `panel` to a list file. */
export const saveSelection = (panel: PanelId): Promise<void> => call('saveSelection', { panel });
// app/ui/src/logic/use-keymap.ts, commandFor
case 'save-selection': {
  return (): Promise<void> => saveSelection(active);
}
```

- `app/ui/src/test/questions.ts` `saveQuestion`: body `form`, title `core.question.save-selection.title`, the text
  field `file` (label, no hint, value `selection.txt`, selection `{ start: 0, end: 9 }`, `suggestions: []`), the choice
  `form` (`names`, `paths`, `selected: 'names'`), Save `core.answer.save.label` with no letter, then Cancel; default
  Confirm. Its dictionary gains the seven words.
- Runner: `core_call`: `KeyCommand::SaveSelection => CoreCall::SaveSelection`; `call`: `self.acting = Some(panel)` (the
  operation's touched panels are read from it), `self.engine.save_selection(panel)`, `self.saving = result.is_ok()`,
  `End::Nothing`. The `answer` step while `saving`: Cancel → `End::Answered { cancel: true }`; any other answer →
  `End::Saved { panel }`, reached by a `QuestionAsked` (the conflict question), an `OperationFinished`, or a
  `PanelChanged` of `panel` whose status key is `core.panel.save.unlistable`; `saving` is cleared once the answer is
  taken. The operation's end then waits for its panels' listings as a `run` step's does.

## Tests

- `crates/core/src/list_question.rs`, negative: `a_file_name_that_is_not_plain_is_refused_under_its_field` (`a/b`,
  `..`, blank → `Fields` under `file`), `a_choice_outside_the_options_is_refused` (`form` `lines` → `BadValues`);
  positive: `the_form_proposes_selection_txt_with_its_stem_selected` (the view: title, `file` value `selection.txt`
  selection 0..9, `form` `names`, answers Save then Cancel, default Confirm), `the_answered_form_gives_the_name_and_the_form`
  (Confirm with `file` `kept.txt`, `form` `paths` → `Some(("kept.txt", Paths))`; with nothing sent → `("selection.txt",
  Names)`).
- `crates/engine/src/questions.rs`, negative `a_save_question_is_never_a_modules`.
- `crates/engine/tests/lists.rs` (`TREE` of 03/03 plus `home/selection.txt` (empty) and `home/line\nbreak.txt`;
  `engine_with_operations` over `RecordingOperations`), negative: `cancel_saves_nothing` (no `OperationStarted`, nothing
  recorded), `a_name_holding_a_line_break_refuses_the_save` (that file selected → status `core.panel.save.unlistable`,
  nothing recorded), `an_answer_after_the_panel_moved_saves_nothing`, `nothing_to_save_asks_nothing` (in the empty
  `docs`, the cursor on `..` → no `QuestionAsked`, the barrier first), `shutdown_drops_a_waiting_save_question`.
  Positive: `asks_the_save_form_with_selection_txt`, `names_are_saved_in_the_listings_order` (`b.txt`, then `a.txt`
  selected → recorded `WriteText { parent: home, name: "selection.txt", lines: ["a.txt", "b.txt"] }`),
  `full_paths_are_saved` (`form` `paths` → `"<root>/home/a.txt"`), `the_cursor_entry_is_saved_when_nothing_is_selected`,
  `the_write_is_the_engines_own_operation` (`OperationStarted` kind `write-text`, title `core.operation.title.write-text`;
  no `ActionFailed`), `a_saved_list_loads_back_to_the_same_entries` (save `a.txt`, `c.txt` as names; the recorded lines
  joined with `\n` and a final `\n` put into `setup.content` at `home/selection.txt`; unselect all (`Engine::select(Left, SelectRequest::None)`, 01/02);
  `load_selection` of `selection.txt` → exactly `a.txt` and `c.txt` selected, `core.panel.list.loaded-all(selected=2)`;
  the same with `paths`).
- `app/tauri/src/commands.rs`, positive `save_selection_asks_the_save_form` (the cursor on a file of the fixture →
  the snapshot's `question` has the fields `file` and `form`).
- `app/ui/src/ipc/index.test.ts`, positive `sends save_selection with the panel`.
- `app/ui/src/logic/use-keymap.test.tsx`, negative `runs nothing for save-selection while paused`; positive
  `sends save_selection for the menu's save-selection`.
- `app/ui/e2e/screens.spec.ts`: `question-save-selection looks the same`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` → no change to `bindings.generated.ts`
- `cargo nextest run -p commander-e2e --test sandboxes`, `npm run test:e2e:core` (every golden unchanged: no case saves
  yet; `selection.toml` is 05/01's)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/logic` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:update --workspace app/ui` for the new screenshot only (look at both images), then
  `npm run test:e2e:ui` (every other screenshot unchanged)

## Docs

`docs/architecture/README.md`: "The panels" — save a selection (the engine's own form; names or full paths, one per
line; a name that cannot be a line refuses the save in the status line); "Modules and operations" — besides an action,
the engine requests one operation itself, `WriteText` (`Requester::Engine`); the layer line and "Events and commands"
— thirty-five commands, `save_selection { panel }`.

## Commit

`feat(engine): save the selection to a list file`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- `Requester` is born here, with its first caller (ruling C11); the design says so now. Restore's kept names do not
  depend on it: `selection::keep` keeps by the operation's kind (ruling C5), and `WriteText` keeps none, so a save
  never overwrites what Restore brings back.
- `Panel::acted_on` and `Panel::say` are 02/03's (R1); `match_list` and `LIST_LIMIT` 03/03's.
- 35 commands after this step (ruling C3): `tests/config.rs` asserts 35.
- A Replace of an existing list happens only through 03/04's conflict question; the engine writes nothing itself.
- The screenshot `question-save-selection` is taken here once (ruling C8).
