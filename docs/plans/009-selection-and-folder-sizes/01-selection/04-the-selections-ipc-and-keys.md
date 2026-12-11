# 009/01/04 — The selection's IPC and keys

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** engine, hotkeys, app, ui, e2e, docs

The selection's one IPC change, whole in this commit: the command `select { panel, request }` replaces
`toggle_select`, from the UI to `Engine::select`; Space sends `toggle-by-key` (it moves on), a click's toggle
`toggle`; the keymap's `select` kind sends its `how`; both presets bind the new keys; the native menu's "Select all"
carries ⌘A while a text field keeps ⌘A for its own text (ruling C2); the sandbox runner plays the keys as the UI does;
the `.json` goldens and the menu goldens take the new keymap. The IPC keeps twenty-nine commands. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The presets", "The shell", "The UI": `ipc/`,
`use-keymap.ts`, `use-panel.ts`; "The sandbox cases": the `key` step); decision 13; agent's calls 1, 3; the
controller's rulings C1 (no plain `/`: Restore is ⌃⌘R in both presets) and C2.

## Consumes

01/01: `SelectRequest`, `SelectHow`, `KeyCommand::Select`, the core commands `select-*`, `unselect-all`,
`invert-selection`, `restore-selection`. 01/02: `Engine::select`. Plan 021: the presets' `table()`
(`modules/hotkeys/src/presets.rs`: `row`, `SHIFT`, `COMMAND`, `SHIFT_COMMAND`, `CONTROL_COMMAND`), `reserved()`, the
menu's key equivalents (`app/tauri/src/menu/accelerator.rs`: a chord with ⌘ gets one), `commandFor` and `matches`
(`app/ui/src/logic/use-keymap.ts`), `isTextField`. The runner (`crates/e2e/tests/sandboxes/run.rs`: `CoreCall`,
`core_call`, `Player::press`, `Player::toggle`), the UI player (`app/ui/e2e/sandbox-cases.ts`: `effective`,
`caseAnswers`; `sandboxes.spec.ts`: `play`, `expectKey`).

## Files

- `crates/engine/src/engine.rs` — `Engine::toggle_select` removed (`Panel::toggle_select` stays: `Panel::select` uses
  it). Its callers send `select(panel, SelectRequest::Toggle { entry })`: `crates/engine/src/actions.rs` and
  `operations.rs` (tests), `crates/engine/tests/browsing.rs`, `context_menu.rs`, `user_commands.rs`,
  `crates/e2e/tests/menu.rs`, `menu_changes.rs`.
- `app/tauri/src/commands.rs` — `select` in place of `toggle_select`; its tests. `app/tauri/src/lib.rs` — the
  handler `commands::select` where `commands::toggle_select` was; `app/tauri/build.rs` — `"select"` in its place;
  `app/tauri/capabilities/default.json` — `"allow-select"` in place of `"allow-toggle-select"`;
  `app/tauri/tests/bindings.rs` — `listed::<SelectRequest>` after `listed::<SelectHow>`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated, never edited.
- `modules/hotkeys/src/presets.rs` — the rows below; `select(how)` helper as `mask(mode)` is; the two table tests.
- `app/tauri/src/menu/tests.rs` — `EXPECTED` gains the new chords (below).
- `crates/e2e/tests/sandboxes/run.rs` — `CoreCall::ToggleSelect` sends `ToggleByKey` with the cursor;
  `CoreCall::Select(&SelectHow)` new; `Player::toggle` (the `select` step) sends `Toggle`.
- `fixtures/sandboxes/golden/{commands,demo,file-operations,hotkeys,panels,select-by-mask}.json` — rewritten: only
  `keymap` changes; `fixtures/golden/menu-bar-classic.json`, `menu-bar-mac.json` — rewritten: the Selection menu's
  items carry their first chord.
- `app/ui/src/ipc/commands.ts` — `select: 'select'` in place of `toggleSelect` (sorted: after `runUserCommand`);
  `app/ui/src/ipc/index.ts` — `select` in place of `toggleSelect`; `app/ui/src/ipc/index.test.ts`.
- `app/ui/src/logic/use-keymap.ts` — `case 'toggle-select'` and `case 'select'`; `use-keymap.test.tsx`.
- `app/ui/src/logic/use-panel.ts` — the model's `toggleSelect` sends `select`; `use-panel.test.tsx`.
- `app/ui/src/app/kit-swap.test.tsx` — the mocked core answers `select` in place of `toggleSelect`.
- `app/ui/e2e/fixtures/browse.ts` — `KEYMAP` gains the classic preset's new bindings, in its order.
- `app/ui/e2e/sandbox-cases.ts` — `['select', turns(['select'], selected)]` in place of `toggleSelect`; `effective`
  maps the kind `select` to `{ ...step, do: 'select', names: [''] }` (it leaves the `null` group); the doc comment.
- `app/ui/e2e/sandboxes.spec.ts` — `expectSent(page, before, 'select')` in the two `select` cases.
- `app/ui/e2e/mouse.spec.ts`, `settings.spec.ts`, `context-menu.spec.ts` — the command name `select` where they
  named `toggle_select`.
- `docs/architecture/README.md` — "Events and commands", "The keymap" (below).

## Produces

```rust
// app/tauri/src/commands.rs
/// Changes `panel`'s selection as `request` says.
#[tauri::command(async)]
pub(crate) fn select(engine: State<'_, Engine>, panel: PanelId, request: SelectRequest) -> Result<(), Refusal> {
    engine.select(panel, request).map_err(|error| error.refusal())
}

// modules/hotkeys/src/presets.rs, the new rows right after the mask rows; the mask rows gain ⌘= and ⌘- first, so
// the menu shows them (ruling C10: a menu item shows its command's first chord)
fn select(how: SelectHow) -> KeyCommand { KeyCommand::Select { how } }
row(mask(MaskMode::Add), &[("=", COMMAND), ("+", &[]), ("+", SHIFT)], &[("=", COMMAND), ("+", &[]), ("+", SHIFT)]),
row(mask(MaskMode::Remove), &[("-", COMMAND), ("-", &[]), ("-", SHIFT)], &[("-", COMMAND), ("-", &[]), ("-", SHIFT)]),
row(select(SelectHow::Sweep { to: CursorMove::Previous }), &[("ArrowUp", SHIFT)], &[("ArrowUp", SHIFT)]),
row(select(SelectHow::Sweep { to: CursorMove::Next }), &[("ArrowDown", SHIFT)], &[("ArrowDown", SHIFT)]),
row(select(SelectHow::All), &[("a", COMMAND)], &[("a", COMMAND)]),
row(select(SelectHow::None), &[("a", SHIFT_COMMAND)], &[("a", SHIFT_COMMAND)]),
row(select(SelectHow::Invert), &[("i", SHIFT_COMMAND), ("*", &[])], &[("i", SHIFT_COMMAND)]),
row(select(SelectHow::SameExtension), &[("=", CONTROL_COMMAND)], &[("=", CONTROL_COMMAND)]),
row(select(SelectHow::Restore), &[("r", CONTROL_COMMAND)], &[("r", CONTROL_COMMAND)]),
```

```ts
// app/ui/src/ipc/index.ts
export const select = (panel: PanelId, request: SelectRequest): Promise<void> => call('select', { panel, request });

// app/ui/src/logic/use-keymap.ts, commandFor
case 'select': {
  return (): Promise<void> => select(active, command.how);
}
case 'toggle-select': {
  return cursor === null ? null : (): Promise<void> => select(active, { entry: cursor, kind: 'toggle-by-key' });
}

// app/ui/src/logic/use-panel.ts, the model
toggleSelect: (entry): void => {
  send(() => select(panel, { entry, kind: 'toggle' }));
},
```

- **The keys** (labels, in the table's order): the mask rows `⌘=`, `+`, `⇧+` and `⌘-`, `-`, `⇧-`; then classic —
  `⇧ArrowUp`, `⇧ArrowDown`, `⌘A`, `⇧⌘A`, `⇧⌘I`, `*`, `⌃⌘=`, `⌃⌘R`; Mac — the same without `*`. The Selection menu
  shows ⌘= (select by mask), ⌘- (unselect by mask), ⌘A, ⇧⌘A, ⇧⌘I, ⌃⌘= and ⌃⌘R in both presets (ruling C10). `*` is the keypad's (the main keyboard's `⇧8` arrives with Shift, so the plain chord never
  matches it). No plain `/` is bound (C1). None is reserved; none is an `⌥`+letter chord.
- **⌘A** (C2): the Selection menu's "Select all" shows ⌘A (its first chord holds ⌘, so it is the item's key
  equivalent); the Edit menu keeps the system's Select all. Outside a text field the keymap matches ⌘A, prevents the
  key's default and sends `select all` once: the key was taken by the page, so no menu item runs it again. In a text
  field the keymap leaves ⌘A alone (as every key, `isTextField`), the page does not take it, and the Edit menu's system
  item, earlier in the bar, selects the field's text. A choice of the Selection menu's item runs through
  `menu-activated` and `runCommand`, as every item does.
- **The runner**: `core_call` maps `KeyCommand::ToggleSelect` to `CoreCall::ToggleSelect` (the runner sends
  `select(panel, ToggleByKey { entry: cursor })`, nothing without a cursor) and `KeyCommand::Select { how }` to
  `CoreCall::Select(how)` (`select(panel, how.clone().into())`); both end with `End::Nothing`. The `select` step sends
  `Toggle` for each name (a click's toggle: the cursor does not move).
- **The UI player**: a `key` step bound to `select` replays as a `select` step (the mock answers `select` with the
  step's events), as one bound to `toggle-select` does.

## Tests

- `modules/hotkeys/src/presets.rs`, negative (kept): `no_preset_binds_a_chord_twice`,
  `no_preset_binds_a_reserved_chord`, `no_preset_binds_an_option_letter_chord`; positive:
  `the_classic_preset_is_the_table`, `the_mac_preset_is_the_table` (the new pairs in the order above),
  `no_preset_binds_a_plain_slash` (neither binds `/` without a modifier).
- `app/tauri/src/commands.rs`, negative: `a_stale_entry_is_refused_as_unknown_entry` (the kept test: `select` with
  `Toggle` of a stale id → `unknown-entry`); positive: `select_all_selects_every_entry` (ready snapshot, `select(Left,
  All)` → `Ok`, the snapshot's `left.selected` equals its entries less the parent row).
- `crates/e2e/tests/menu.rs`, positive: `the_classic_bar_is_the_golden`, `the_mac_bar_is_the_golden` (rewritten), and
  `select_all_shows_command_a_in_the_selection_menu` (the bar's `select-all` item has the chord `⌘A` in both presets),
  `the_selection_menu_shows_the_chords_it_can` (`select-by-mask` ⌘=, `unselect-by-mask` ⌘-, `invert-selection` ⇧⌘I
  in both presets).
- `app/tauri/src/menu/tests.rs`, positive: `every_preset_chord_gets_its_expected_accelerator` with its `EXPECTED`
  table gaining the new non-plain chords: `⇧ArrowUp` and `⇧ArrowDown` → none (Shift alone on a typing key), `⌘A` →
  `Cmd+A`, `⇧⌘A` → `Shift+Cmd+A`, `⌘=` → `Cmd+Equal`, `⌘-` → `Cmd+Minus`, `⇧⌘I` → `Shift+Cmd+I`, `⌃⌘=` →
  `Ctrl+Cmd+Equal`, `⌃⌘R` → `Ctrl+Cmd+R` (the plain `*` is not in the table: plain chords are filtered out).
- `app/ui/src/ipc/index.test.ts`, positive: `sends select with the panel and the request` (`{ panel: 'left', request:
  { kind: 'all' } }` to `select`).
- `app/ui/src/logic/use-keymap.test.tsx`, negative: `toggle-select without a cursor sends nothing` (kept),
  `Meta+A in a text field sends nothing and leaves the key to the field` (`defaultPrevented` false),
  `a select key while paused sends nothing`. Positive: `Space sends select toggle-by-key with the cursor`,
  `Meta+A outside a field sends select all once and takes the key` (one `select` call, `defaultPrevented` true),
  `Shift+ArrowDown sends select sweep next`, `keypad * sends select invert` (key `*`, no modifier),
  `Control+Meta+R sends select restore`, `moves the cursor and toggles the selection on the active panel` (now
  `['move_cursor', 'select']`).
- `app/ui/src/logic/use-panel.test.tsx`, positive: the model's `toggleSelect(6)` sends `select` with `{ panel,
  request: { entry: 6, kind: 'toggle' } }`.
- `app/ui/e2e/sandboxes.spec.ts`: every case replays as before (the `select` steps send `select`).

## Checks

- `cargo nextest run -p commander-engine -p commander-module-hotkeys`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read (`SelectRequest` new), then
  `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (fails only on the six `.json` goldens' `keymap` and the two menu goldens),
  `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read (no `.txt` changed), `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/logic src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (no screenshot changes)

## Docs

`docs/architecture/README.md`: "Events and commands" — `select` (`panel`, `request`: `toggle`, `toggle-by-key`,
`sweep`, `all`, `none`, `invert`, `same-extension`, `restore`) in place of `toggle_select`, still twenty-nine
commands; "The keymap" — Space sends `toggle-by-key` (the engine moves on as `core.panels.space-advances` says), ⇧↑ ⇧↓
sweep, ⌘A all, ⇧⌘A none, ⇧⌘I (and the keypad's `*` in the classic preset) invert, ⌃⌘= the same extension, ⌃⌘R
Restore, ⌘= and ⌘- select and unselect by mask; ⌘A outside a field is the keymap's and the Selection menu shows it,
inside a field the Edit menu's system Select all selects the field's text; a key command counts its kinds from
`KeyCommand` (twenty-four).

## Commit

`feat(app): select replaces toggle_select; the selection's keys`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- Ruling C10 applied above: ⌘= and ⌘- now come first in the two mask rows and ⇧⌘I before `*`, so the menu shows a
  shortcut for each; `+`, `⇧+`, `-`, `⇧-` and `*` stay bound. The two table tests, `KEYMAP` of
  `app/ui/e2e/fixtures/browse.ts` and the rewritten goldens follow this order; plan 026's `select-by-mask.spec.ts`
  still presses `+` and `-` and passes unchanged.
- Ruling C1: no plain `/` anywhere (`no_preset_binds_a_plain_slash`).
- The IPC keeps 29 commands (`app/tauri/tests/config.rs` stays at 29); the architecture's two counts say
  twenty-nine.
- `sandbox-cases.ts`'s `select` step answers the command `select` (was `toggleSelect` in `caseAnswers`) and
  `expectKey`/`play` expect `select` where they expected `toggle_select`.
