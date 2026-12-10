# 026/01/03 — The keys and the command through the stack

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, app, ui, e2e, docs

The one IPC change of the plan, whole in this commit: the keymap's new command `KeyCommand::SelectByMask { mode }` on
`+`, `⇧+`, `-` and `⇧-`; the command `select_by_mask { panel, mode }` from the UI to `Engine::select_by_mask`; the
regenerated bindings; the UI's `ipc/` and the keymap's `commandFor`; the e2e keymap, the mask dialog's fixture, its
spec and its screenshot; the `.json` goldens, which hold the keymap. The dialog itself is drawn by the existing question
view: no new component. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The core": `keymap.rs`,
"The command and the UI", "Tests": keymap, app, ui, e2e); decision 8; agent's calls 1 and 5.

## Consumes

01/01: `MaskMode`, `mask_question` (its view is the fixture's model). 01/02: `Engine::select_by_mask`. The stack as
built: `default_keymap` (`crates/core/src/keymap.rs`), `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`,
`capabilities/default.json`, `tests/bindings.rs`, `tests/config.rs` (handler = manifest = capability = UI `COMMANDS`,
the arguments of `ipc/index.ts`); `app/ui/src/ipc/{commands,index}.ts`, `logic/use-keymap.ts` (`matches`,
`commandFor`); e2e `fixtures/browse.ts` (`KEYMAP`, `NOTES`), `fixtures/questions.ts` (`asked`, `closed`, `questions`,
`titles`, `openAsking`), `core-mock.ts`, `screens.spec.ts` (the "questions" list).

## Files

- `crates/core/src/keymap.rs` — `KeyCommand::SelectByMask { mode: MaskMode }`; four bindings after `Space`:
  `browse("+", add)`, `with_modifiers("+", &[Modifier::Shift], add)`, `browse("-", remove)`,
  `with_modifiers("-", &[Modifier::Shift], remove)`; the doc comment of `default_keymap` names them; tests.
- `app/tauri/src/commands.rs` — `select_by_mask` and its test; `app/tauri/src/lib.rs` — the handler, after
  `toggle_select`; `app/tauri/build.rs` — `"select_by_mask"` after `"toggle_select"`;
  `app/tauri/capabilities/default.json` — `"allow-select-by-mask"` after `"allow-toggle-select"`;
  `app/tauri/tests/bindings.rs` — `listed::<MaskMode>`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated, never edited.
- `app/ui/src/ipc/commands.ts` — `selectByMask: 'select_by_mask'`; `app/ui/src/ipc/index.ts` — `selectByMask`;
  `app/ui/src/ipc/index.test.ts` — its test.
- `app/ui/src/logic/use-keymap.ts` — `case 'select-by-mask'`; `app/ui/src/logic/use-keymap.test.tsx` — its tests
  (the mocked core gains `selectByMask`).
- `app/ui/src/test/questions.ts` — `maskQuestion(mode: MaskMode, proposal: string, id = 1): QuestionView`, the view
  `mask_question` gives (body `form`, title `core.question.select-by-mask.title` or `…unselect…`, one text field
  `mask` with its label, hint, value and selection `{ start: 0, end: proposal.length }`, Confirm `core.answer.select
  .label` or `…unselect…` with no letter, then Cancel; default Confirm), and the dialog's six English words
  (`core.question.select-by-mask.title`, `core.question.unselect-by-mask.title`, `core.answer.select.label`,
  `core.answer.unselect.label`, `core.field.mask.label`, `core.field.mask.hint`) and the status's three
  (`core.panel.mask.matched.one`, `.other`, `core.panel.mask.none`) in its dictionary of core words, as in `en.json`.
- `app/ui/e2e/fixtures/browse.ts` — `KEYMAP` gains the four bindings in the core's order.
- `app/ui/e2e/fixtures/questions.ts` — `questions.selectByMask` (`maskQuestion('add', '*.txt')`),
  `titles.selectByMask: 'Select by mask'`.
- `app/ui/e2e/select-by-mask.spec.ts` (new) — below.
- `app/ui/e2e/screens.spec.ts` — `['question-select-by-mask', 'selectByMask', titles.selectByMask]` in the
  "questions" list; `app/ui/e2e/screenshots/screens.spec.ts/modern/question-select-by-mask-{chromium,webkit}.png`
  (new, looked at before the commit).
- `fixtures/sandboxes/golden/{demo,file-operations,panels}.json` — rewritten: only `keymap` changes.

## Produces

```rust
// crates/core/src/keymap.rs
pub enum KeyCommand { /* … */ SelectByMask { mode: MaskMode } }   // {"kind":"select-by-mask","mode":"add"}

// app/tauri/src/commands.rs
/// Asks for a mask and selects, or unselects, what it matches in `panel`.
#[tauri::command(async)]
pub(crate) fn select_by_mask(engine: State<'_, Engine>, panel: PanelId, mode: MaskMode) -> Result<(), Refusal> {
    engine.select_by_mask(panel, mode).map_err(|error| error.refusal())
}
```

```ts
// app/ui/src/ipc/index.ts
export const selectByMask = (panel: PanelId, mode: MaskMode): Promise<void> => call('selectByMask', { mode, panel });
// app/ui/src/logic/use-keymap.ts, commandFor (no cursor needed: the core proposes from it)
case 'select-by-mask': {
  return (): Promise<void> => selectByMask(active, command.mode);
}
```

`matches` is unchanged: `⇧=` arrives as key `+` with Shift (the `⇧+` chord), keypad `+` as key `+` alone (the `+`
chord). The keymap is paused while a question is shown and a key typed in a field is never matched, so typing `+` or
`-` in the mask field types it.

## Tests

- `crates/core/src/keymap.rs`: negative `the_default_keymap_binds_no_chord_twice` (kept, now over 17); positive
  `plus_and_shift_plus_select_by_mask`, `minus_and_shift_minus_unselect_by_mask`,
  `select_by_mask_is_tagged_on_the_wire` (`{"kind":"select-by-mask","mode":"add"}`), the length test at 17.
- `app/tauri/src/commands.rs`, positive `select_by_mask_asks_the_mask_question` (ready snapshot, the command → `Ok`,
  the snapshot's `question` has the field `mask`).
- `app/ui/src/ipc/index.test.ts`, positive `sends select_by_mask with the panel and the mode` (`{ mode: 'remove',
  panel: 'left' }` to `select_by_mask`).
- `app/ui/src/logic/use-keymap.test.tsx`, negative `sends nothing for + while paused (a question is shown)`; positive
  `sends select_by_mask add for + and Shift and +` (a `keydown` of key `+` without and with `shiftKey`), `sends
  select_by_mask remove for -`.
- `app/ui/e2e/select-by-mask.spec.ts` (cursor on `notes.txt`; `selectByMask` answered with
  `asked(questions.selectByMask)`), `describe('negative cases')`: `an invalid mask keeps the dialog with the problem
  under the field` (`answerQuestion` refused `invalid-fields` with `core.field.problem.pattern.two-bars` under `mask`:
  the field `aria-invalid`, the words shown, the dialog stays), `Escape cancels and nothing is selected` (Cancel sent,
  the dialog gone, no row `[data-selected]`); `describe('positive cases')`: `+ asks with the core's proposal selected
  whole and Enter selects` (`Shift+Equal`; `select_by_mask` sent with `{ mode: 'add', panel: 'left' }`; the field holds
  `*.txt`, all of it selected; Enter → `answer_question` with `mask: '*.txt'`; the mocked answer pushes `closed(1)` and
  a `panel-changed` with `notes.txt` selected, `selected: 1` and the status `core.panel.mask.matched` → the row
  `[data-selected]` and the status line “*.txt” matches 1 entry, 1 selected), `keypad + asks the same` (`NumpadAdd` →
  `select_by_mask` add), `- asks to unselect by mask` (`Minus` → `select_by_mask` remove).
- `app/ui/e2e/screens.spec.ts`: `question-select-by-mask looks the same`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (fails only on the three `.json` goldens' `keymap`), `UPDATE_GOLDEN=1 npm run
  test:e2e:core`, the diff read (only `keymap` changed, no `.txt` changed), `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/logic src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:update --workspace app/ui` for the new screenshot only (look at both images), then
  `npm run test:e2e:ui` (every other screenshot unchanged)

## Docs

`docs/architecture/README.md`: "Events and commands" — nineteen commands, `select_by_mask` after `toggle_select`
(`panel`, `mode`: it asks; the mask comes back through `answer_question`); "The keymap" — `+` and `⇧+` select by mask,
`-` and `⇧-` unselect, matched by the character, so `⇧=` and keypad `+` both work.

## Commit

`feat(app): + and - select and unselect by mask`
