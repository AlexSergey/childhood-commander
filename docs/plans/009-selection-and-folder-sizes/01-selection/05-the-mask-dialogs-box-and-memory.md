# 009/01/05 — The mask dialog's box and memory

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, store, testing, engine, app,
ui, sandbox, e2e, docs

The mask dialog of plan 026 gains a check box "Folders too" (a file mask then takes folders as well) and remembers the
last ten masks: they are the mask field's suggestions, newest first, kept in `recent.json` in the app's data folder.
A form's text field gains `suggestions` (empty for every field but the mask), drawn by both kits as a list the user
may pick from; the answer is still the typed text. This changes the question view on the wire, so the whole change is
here: the core, the engine, the store and its fake, the shell's composition, the regenerated bindings, the UI's model
and kits, the e2e fixtures, the `.json` goldens and the screenshot of the mask dialog. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core": `form.rs`, `mask_question.rs`, `recent.rs`; "The
engine": Masks; "The adapters": `FileRecentStore`, `MemoryRecent`; "The UI": the suggestions; "The sandbox cases":
`select-by-mask.toml`); decisions 3, 4, 14; agent's calls 14, 15; the plan's agent's calls 6 and 7
([`readme.md`](./readme.md)).

## Consumes

01/01: `NamePattern::selects_with`. 01/04: the `.json` goldens with the new keymap (this step rewrites them again for
the fields). Plan 026: `mask_question`, `MASK_FIELD`, `MaskAsk`, `ask_mask`, `apply_mask` (`crates/engine/src/masks.rs`),
`Panel::select_by_mask`, `Engine::answer_question`'s `Asker::Mask` arm, the case file `select-by-mask.toml`, the UI's
`maskQuestion` (`app/ui/src/test/questions.ts`), `app/ui/e2e/select-by-mask.spec.ts`. Plan 006: `Field`,
`FieldKind::{Text, Check}`, `FieldViewKind`, `Values::check`. The store as built: `DataFolder`, `read_file`,
`write_atomic` (`atomic.rs`), `read_versioned`, `write_versioned`, `Versioned` (`versioned.rs`), `StoreError`
(`commander-core`, `settings/mod.rs`). The engine's `Ports` and every place that builds them (`app/tauri/src/compose.rs`,
`crates/engine/src/testing.rs`, `crates/engine/tests/support/mod.rs` (two), `crates/e2e/tests/support/mod.rs`,
`browse.rs`, `menu.rs`, `menu_changes.rs`).

## Files

- `crates/core/src/form.rs` — `FieldKind::Text.suggestions`, `FieldViewKind::Text.suggestions`, copied by `view()`;
  tests.
- Every `FieldKind::Text { … }` literal gains `suggestions: Vec::new()` and every `FieldViewKind::Text { … }` literal
  `suggestions: Vec::new()` (patterns with `..` need nothing): `crates/core/src/{form,mask_question,module_texts,
  name_question,program_question,question,secret}.rs`, `crates/core/src/question/tests.rs`,
  `crates/engine/src/questions.rs`, `crates/engine/tests/{questions,select_by_mask}.rs`,
  `crates/testing/src/{harness,scripted_questions}.rs`, `crates/operations/tests/rename.rs`,
  `crates/e2e/tests/sandboxes.rs`, `crates/e2e/tests/lines/mod.rs`, `crates/e2e/tests/sandboxes/answer.rs`,
  `modules/demo/src/ask.rs` (the compiler lists each).
- `crates/core/src/mask_question.rs` — `MASK_FOLDERS_FIELD`; `mask_question(mode, proposal, recent)`; tests.
- `crates/core/src/recent.rs` (new) — `RecentLists`, `RECENT_MASKS`, `RecentLists::remember_mask`, `RecentStore`;
  tests.
- `crates/core/src/texts.rs` — `FIELD_MASK_FOLDERS_LABEL`; `crates/core/locales/en.json` — its English.
- `crates/core/src/lib.rs` — `mod recent;`, `pub use recent::{RECENT_MASKS, RecentLists, RecentStore};`,
  `MASK_FOLDERS_FIELD` in the `mask_question` export.
- `crates/store/src/recent_file.rs` (new) — `FileRecentStore`, `RECENT_FILE`; tests. `crates/store/src/lib.rs` —
  `mod recent_file;`, `pub use recent_file::{FileRecentStore, RECENT_FILE};`, the crate doc names it.
- `crates/testing/src/memory_recent.rs` (new) — `MemoryRecent`; `crates/testing/src/lib.rs` — its export.
- `crates/engine/src/engine.rs` — `Ports.recent`; `Engine::start` loads the lists; `answer_question` saves them after
  the lock is released; `Engine::answer_question`'s doc.
- `crates/engine/src/state.rs` — `State.recent_lists` (default in `State::new`, set by `start`).
- `crates/engine/src/masks.rs` — `ask_mask` passes the masks; `apply_mask` reads the box, remembers the mask and
  returns the lists to save.
- `crates/engine/src/panels.rs` — `Panel::select_by_mask(pattern, mode, mask, folders)`; its tests' helper `by_mask`.
- `crates/engine/src/testing.rs`, `crates/engine/tests/support/mod.rs`, `crates/e2e/tests/support/mod.rs`,
  `crates/e2e/tests/browse.rs`, `menu.rs`, `menu_changes.rs` — `recent: Arc::new(MemoryRecent::new())` in each
  `Ports`; `crates/engine/tests/support/mod.rs` keeps it in `Setup.recent: Arc<MemoryRecent>` and gains
  `engine_with_recent(tree: &[Node<'_>], recent: MemoryRecent) -> Setup` (no module, an empty settings store).
- `crates/engine/tests/select_by_mask.rs` — the tests below.
- `app/tauri/src/compose.rs` — `recent: Arc::new(FileRecentStore::new(paths.data_folder.clone()))`; the doc comment of
  `compose` names it.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated (`FieldViewKind`'s text gains `suggestions`).
- `app/ui/src/logic/models.ts` — the text `FieldModel` gains `suggestions: readonly string[]`.
- `app/ui/src/logic/question-model.ts` — copies the view's `suggestions`; `question-model.test.ts`.
- `app/ui/src/themes/modern/question-fields.tsx` — the suggestions under a text field; the rule in
  `app/ui/src/themes/modern/dialogs.css` (`.mk-field-suggestions`, `.mk-field-suggestion`, the theme's tokens only);
  `question.test.tsx`.
- `app/ui/src/test/plain-kit/index.tsx` — the suggestions as a list of buttons.
- `app/ui/src/locales/en.json` — `ui.question.suggestions`.
- Every TS literal of a text `FieldViewKind` gains `suggestions: []` (`tsc` lists each: `app/ui/src/test/questions.ts`,
  `test/fixtures.ts`, `app/ui/e2e/fixtures/questions.ts`, `screens.ts`, the specs and tests that build one).
- `app/ui/src/test/questions.ts` — `maskQuestion(mode, proposal, id = 1, suggestions: readonly string[] = [])`: the
  `mask` field with `suggestions`, then the `folders` check box (`core.field.mask-folders.label`, off); the core
  words of its dictionary gain `core.field.mask-folders.label`.
- `app/ui/e2e/fixtures/questions.ts` — `questions.selectByMaskRecent` (`maskQuestion('add', '*.txt', 1, ['*.md',
  '*.jpg'])`).
- `app/ui/e2e/select-by-mask.spec.ts` — the tests below.
- `app/ui/e2e/screens.spec.ts` — `['question-select-by-mask-recent', 'selectByMaskRecent', titles.selectByMask]` in the
  "questions" list; `app/ui/e2e/screenshots/screens.spec.ts/modern/question-select-by-mask-{chromium,webkit}.png`
  rewritten (the check box) and `question-select-by-mask-recent-{chromium,webkit}.png` new, all four looked at.
- `fixtures/sandboxes/select-by-mask.toml` — the case p6 (below); `fixtures/sandboxes/golden/select-by-mask.{txt,json}`
  rewritten; every other `.json` golden whose cases ask a text field rewritten (`suggestions: []`).
- `docs/architecture/README.md`, `docs/restrictions/privacy.md`, `docs/testing.md` — below.

## Produces

```rust
// crates/core/src/form.rs
pub enum FieldKind { /* … */
    Text {
        value: String,
        placeholder: Option<Text>,
        select: Selection,
        rule: TextRule,
        /// Texts the user may pick instead of typing, in order; empty for every field but the mask.
        suggestions: Vec<String>,
    },
}
pub enum FieldViewKind { /* … */
    Text { value: String, placeholder: Option<Text>, selection: TextRange, suggestions: Vec<String> },
}

// crates/core/src/mask_question.rs
/// The id of the mask dialog's check box.
pub const MASK_FOLDERS_FIELD: &str = "folders";
/// The mask dialog: as plan 026's, its text field holding `recent` as suggestions (newest first), then a check box
/// `folders` (`core.field.mask-folders.label`, off).
pub fn mask_question(mode: MaskMode, proposal: &str, recent: &[String]) -> Question;

// crates/core/src/recent.rs (new)
/// How many masks are kept.
pub const RECENT_MASKS: usize = 10;
/// The lists the app remembers between sessions; plans 010 and 012 add theirs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentLists {
    /// The masks applied, newest first, at most `RECENT_MASKS`.
    pub masks: Vec<String>,
}
impl RecentLists {
    /// Puts `mask` first, dropping an equal one and the oldest past `RECENT_MASKS`.
    pub fn remember_mask(&mut self, mask: &str);
}
/// Where the remembered lists are kept; `commander-store` keeps them in a file, `commander-testing` in memory.
pub trait RecentStore: Send + Sync {
    /// The lists; a missing file is empty lists.
    fn load(&self) -> Result<RecentLists, StoreError>;
    /// Writes the lists; a file of a newer version is never written over (`NewerVersion`).
    fn save(&self, lists: &RecentLists) -> Result<(), StoreError>;
}

// crates/store/src/recent_file.rs (new)
/// The file of the remembered lists, in the data folder.
pub const RECENT_FILE: &str = "recent.json";
/// `recent.json`: `{ "format": "recent", "version": 1, "lists": { "masks": [ … ] } }`, written atomically.
#[derive(Debug, Clone)]
pub struct FileRecentStore { folder: DataFolder }
impl FileRecentStore { pub fn new(folder: DataFolder) -> Self; }
impl RecentStore for FileRecentStore { /* below */ }

// crates/testing/src/memory_recent.rs (new)
/// The core's `RecentStore` for tests: starts from given lists, keeps each save, may fail every save.
#[derive(Debug, Default)]
pub struct MemoryRecent { /* lists, saves, failure */ }
impl MemoryRecent {
    pub fn new() -> Self;                             // empty lists
    pub fn with(lists: RecentLists) -> Self;          // `load` answers `lists`
    pub fn failing(error: StoreError) -> Self;        // every `save` fails with `error`, nothing kept
    pub fn saves(&self) -> Vec<RecentLists>;          // every saved lists, in order
}

// crates/engine/src/engine.rs
pub struct Ports { /* … as today, then: */
    /// The remembered masks.
    pub recent: Arc<dyn RecentStore>,
}

// crates/engine/src/state.rs
pub(crate) struct State { /* … */
    /// The remembered lists, loaded at the start (empty when the file is missing, broken or newer).
    pub(crate) recent_lists: RecentLists,
}

// crates/engine/src/masks.rs
pub(crate) fn ask_mask(state: &mut State, panel: PanelId, mode: MaskMode) -> Result<(), CommandError>;
/// Selects or unselects what the answered mask matches (folders too when the box is on), remembers the mask and
/// returns the lists to save; `None` when nothing was applied (the panel left the folder, the listing is not in).
pub(crate) fn apply_mask(state: &mut State, ask: &MaskAsk, reply: &Reply) -> Option<RecentLists>;

// crates/engine/src/panels.rs
impl Panel {
    pub(crate) fn select_by_mask(&mut self, pattern: &NamePattern, mode: MaskMode, mask: &str, folders: bool);
}
```

- `mask_question`: the `mask` field as plan 026's with `suggestions: recent.to_vec()`; then `Field { id:
  FieldId::core(MASK_FOLDERS_FIELD), label: core_text(FIELD_MASK_FOLDERS_LABEL), hint: None, kind: FieldKind::Check {
  on: false } }`. The folders box is not remembered.
- `remember_mask`: `masks.retain(|kept| kept != mask)`, `masks.insert(0, mask.to_owned())`,
  `masks.truncate(RECENT_MASKS)`.
- `FileRecentStore::load`: no file → `RecentLists::default()`; `read_versioned(bytes, "recent", 1)`: another format
  or a broken body → `Broken`, a newer version → `NewerVersion { found }`; `lists.masks` must be an array of strings
  (else `Broken`); other keys of `lists` are ignored. `save`: when a file is there and reads `NewerVersion`, returns
  that error and writes nothing; a broken file is replaced; writes `write_versioned("recent", 1, { "lists": { "masks":
  [...] } })` with `write_atomic`.
- `Engine::start`: `state.recent_lists = ports.recent.load().unwrap_or_default()`.
- `ask_mask`: `mask_question(mode, &mask_proposal(cursor), &state.recent_lists.masks)` (the palette's `State.recent`
  of plan 021 is another list).
- `apply_mask`: as today up to the parse; `folders = reply.values.check(MASK_FOLDERS_FIELD).unwrap_or(false)`;
  `shown.select_by_mask(&pattern, ask.mode, text, folders)`; `queue_panel`; then
  `state.recent_lists.remember_mask(text)` and `Some(state.recent_lists.clone())`.
- `Engine::answer_question`: the `Asker::Mask` arm keeps what `apply_mask` returns; after `drop(state)` and
  `send_events`, `if let Some(lists) = save { let _ = self.inner.ports.recent.save(&lists); }`: a failed save keeps
  the lists in memory and says nothing.
- `Panel::select_by_mask`: the rows are those `pattern.selects_with(&view.name, view.kind, folders)` takes; the rest
  as today (the status `core.panel.mask.matched` / `.none`).
- **The UI**: the text model's `suggestions` are the view's. The modern kit draws them, when there are any, as a list
  (`<ul aria-label={t('ui.question.suggestions')}>`) of buttons under the input, before the hint; `ArrowDown` in the
  input focuses the first (the key's default prevented), `ArrowDown`/`ArrowUp` move between them, `ArrowUp` on the
  first returns to the input; a click, Enter or Space on one calls `field.change(text)` and focuses the input (Enter on
  a focused button is the button's own: the question's keys leave it). The plain kit draws the same list of buttons.
- **Words**: core `core.field.mask-folders.label` → `Folders too` (`FIELD_MASK_FOLDERS_LABEL`); UI
  `ui.question.suggestions` → `Recent`.
- **The case** `select-by-mask.toml` p6, "with Folders too a file mask takes a folder": the folder `home/p6/old.txt/`
  and the file `home/p6/b.txt`; open `p6`, cursor `b.txt`, `select-by-mask`, `answer confirm` with `values = {
  folders = true }` (the proposal `*.txt`) → `old.txt` and `b.txt` selected
  (`core.panel.mask.matched(count=2, mask=*.txt, selected=2)`); tree unchanged.

## Tests

- `crates/core/src/form.rs`, positive: `a_text_view_carries_its_suggestions` (the view's `suggestions` are the
  field's, in order), `suggestions_are_sent_on_the_wire` (`{"kind":"text",…,"suggestions":["*.md"]}`).
- `crates/core/src/mask_question.rs`, negative: `the_folders_box_is_off` (its view `Check { on: false }`),
  `no_recent_mask_gives_no_suggestion`. Positive: `the_recent_masks_are_the_fields_suggestions_newest_first`,
  `the_question_holds_the_mask_then_the_folders_box` (two fields, ids `mask`, `folders`, the label key),
  `a_checked_box_is_answered_true` (`check(Confirm, false, [mask, folders = true])` → `values.check(MASK_FOLDERS_FIELD)
  == Some(true)`); the plan-026 tests pass with `&[]`.
- `crates/core/src/recent.rs`, negative: `remembering_an_eleventh_mask_drops_the_oldest`,
  `remembering_a_mask_again_keeps_one_copy`; positive: `remember_mask_puts_it_first`.
- `crates/store/src/recent_file.rs` (on a `FixtureTree`'s data folder), negative: `a_broken_file_is_refused_broken`,
  `a_newer_file_is_refused_and_never_written_over` (`save` → `NewerVersion`, the bytes unchanged),
  `masks_that_are_not_strings_are_broken`, `a_missing_file_is_empty_lists`. Positive: `saved_lists_load_back`,
  `the_file_is_the_documented_json` (the exact text, `format` and `version` first, a final newline),
  `a_broken_file_is_replaced_by_the_next_save`.
- `crates/engine/src/panels.rs`, negative: `without_folders_a_file_mask_takes_no_folder` (the plan-026 test kept with
  `folders: false`); positive: `with_folders_a_file_mask_takes_the_folder_too` (`*.txt` → `old.txt` and `c.txt`).
- `crates/engine/tests/select_by_mask.rs`, negative: `a_failed_save_keeps_the_mask_for_the_next_question`
  (`MemoryRecent::failing` → the next question still suggests it), `a_mask_answered_after_the_panel_moved_is_not_remembered`,
  `cancel_remembers_nothing`. Positive: `the_question_suggests_the_masks_loaded_at_the_start` (`MemoryRecent::with`
  `*.md`, `*.jpg`), `an_applied_mask_is_saved_newest_first`, `the_folders_box_selects_folders_too` (`*` with `folders`
  → `docs` among the selected).
- `app/ui/src/logic/question-model.test.ts`, positive: `copies a text field's suggestions`.
- `app/ui/src/themes/modern/question.test.tsx`, negative: `draws no list without suggestions`; positive:
  `draws the suggestions under the field`, `ArrowDown from the field focuses the first suggestion`,
  `Enter on a suggestion puts it in the field and returns the focus`, `a click on a suggestion puts it in the field`.
- `app/ui/e2e/select-by-mask.spec.ts`, negative: `without remembered masks no list is shown`; positive:
  `Folders too is answered with the mask` (Space on the switch, then Enter in the mask's field, since Enter on a
  focused switch toggles it (plan 006) → `answer_question` with `mask: '*.txt'` and `folders: true`), `a remembered
  mask is picked with ArrowDown and Enter` (the dialog `selectByMaskRecent`: ArrowDown, Enter → the field holds
  `*.md`; Enter → `answer_question` with `mask: '*.md'`).
- `app/ui/e2e/screens.spec.ts`: `question-select-by-mask looks the same` (rewritten),
  `question-select-by-mask-recent looks the same` (new).
- `crates/e2e/tests/sandboxes.rs`: `the_select_by_mask_cases_hold` with p6; `app/ui/e2e/sandboxes.spec.ts` replays it
  (the switch toggled by Space, as the player's `fill` does for a check box).

## Checks

- `cargo nextest run -p commander-core -p commander-store -p commander-testing -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read, then
  `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (fails on `select-by-mask` and on the `.json` goldens holding a text field),
  `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read (`suggestions: []` added; `select-by-mask.txt` shows
  `fields=[mask:text folders:check]` and the new p6; nothing else), `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/logic src/themes src/test src/app src/ipc` (in `app/ui`), `npm run lint:ts`,
  `npm run lint:code`, `npx knip`
- `npm run test:e2e:update --workspace app/ui` for the two mask-dialog screenshots only (look at the four images),
  then `npm run test:e2e:ui` (every other screenshot unchanged)
- `npm run sandbox -- select-by-mask` once: its `EXPECTED.md` lists p6

## Docs

- `docs/architecture/README.md`: "The selection by mask" — the "Folders too" box (a file mask then takes folders too,
  `NamePattern::selects_with`) and the last ten masks as the field's suggestions, remembered after each applied mask
  (a failed save keeps them in memory, silently); "Questions" — a text field may carry `suggestions`, drawn as a list
  the user may pick from; "The app's data folder and settings" — `recent.json` (`format` `recent`, version 1,
  `lists.masks`), read at the start, a broken file replaced by the next save, a newer one never written; the
  `commander-store` row of "Crates" names `FileRecentStore`; "Layers" — `Ports` gains `recent`.
- `docs/restrictions/privacy.md`: the masks typed are kept in `recent.json` in the app's own data folder, on the Mac
  only, never sent.
- `docs/testing.md`, "Sandboxes": `select-by-mask.toml` holds 5 negative and 6 positive cases.

## Commit

`feat(core): the mask dialog's Folders too box and the last ten masks`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- `State.recent_lists` (not `State.recent`, plan 021's palette list) holds the masks (ruling C11); the design says
  so now.
- `Ports.recent` is the first of the two new ports; every builder of `Ports` gets it here (`ports_over` and
  `engine_with_programs` in `crates/engine/tests/support/mod.rs`, `crates/engine/src/testing.rs`, the e2e
  `support/mod.rs`, `browse.rs`, `menu.rs`, `menu_changes.rs`, `app/tauri/src/compose.rs`); the builders later steps
  add (`engine_over_source`, `engine_with_source` in 02/02) build their `Ports` with it from the start.
- A failed save of `recent.json` is silent by design (agent's call 14): it loses nothing of the user's files.
- The screenshot `question-select-by-mask` is rewritten here only; later steps never retake it (ruling C8).
