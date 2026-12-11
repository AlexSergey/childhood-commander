# 009/02/04 — The sizes' IPC and keys

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** modules, e2e, app, ui, docs

The three commands of the sizes reach the app and the keys, whole in this commit: `size_folders { panel, which }`,
`cancel_sizing { panel }` and `count_entries { panel }`, each one line into the engine, listed in `build.rs`, the
capability and the UI's `COMMANDS`; the UI's `ipc/` and the keymap's `commandFor` send them for `SizeFolders`,
`CancelSizing` and `CountEntries` (the menu and the palette reach them through the same `commandFor`); both presets
bind ⌥⇧Enter (every folder's size) and Escape (stop computing sizes); the sandbox runner calls them for a `key` step and
waits for a sizing's or a count's end (`End::Settled`), Space included; the UI's end-to-end test plays Space through a
folder. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The presets", "The shell", "The UI":
`use-keymap.ts`, "The sandbox cases": `End::Settled`, "End to end"), "Plans" 02/04; decisions 7, 13; agent's call 3;
this plan's calls 5 and 6; ruling C3 (36 commands at the end of the plan; 32 after this step).

## Consumes

01/01: `KeyCommand::{SizeFolders { which }, CancelSizing, CountEntries}`, `SizeScope`, the core commands
`size-selected-folders`, `size-all-folders`, `count-entries`, `cancel-sizing` (their menu places and texts). 01/04:
`select` (the IPC command), `commandFor`'s `toggle-select` → `select(active, { kind: 'toggle-by-key', entry })`, the
runner's key mapping of Space (`CoreCall::ToggleSelect`, `select(panel, ToggleByKey { entry: cursor })`), the
presets' selection rows, the `EXPECTED` table of `app/tauri/src/menu/tests.rs`, the `.json` and menu goldens as 01/04
left them. 01/01: `listed::<SizeScope>` in `tests/bindings.rs` (the bindings need nothing new here).
02/02: `Engine::size_folders`, `Engine::cancel_sizing`, the sizing's publishes. 02/03: `Engine::count_entries`,
`core.panel.counting`. The stack as built: `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`,
`capabilities/default.json`, `tests/config.rs`; `app/ui/src/ipc/{commands,index}.ts`, `logic/use-keymap.ts`; the
presets' `table()` (`modules/hotkeys/src/presets.rs`); the runner (`crates/e2e/tests/sandboxes/run.rs`: `CoreCall`,
`core_call`, `End`, `Player::{press, finish, write}`); e2e `fixtures/browse.ts` (`KEYMAP`, `panelView`, `DOCUMENTS`,
`browseSnapshot`), `core-mock.ts` (`answering`, `pushEvent`), `open-browse.ts` (`openBrowse`, `argsOf`).

## Files

- `app/tauri/src/commands.rs` — `size_folders`, `cancel_sizing`, `count_entries` and their tests;
  `app/tauri/src/lib.rs` — the three in the handler, after `select_by_mask`; `app/tauri/build.rs` — `"size_folders"`,
  `"cancel_sizing"`, `"count_entries"` after `"select_by_mask"`; `app/tauri/capabilities/default.json` —
  `"allow-size-folders"`, `"allow-cancel-sizing"`, `"allow-count-entries"` after `"allow-select-by-mask"`;
  `app/tauri/tests/config.rs` — `handler().len()` 32.
- `app/tauri/src/menu/tests.rs` — `EXPECTED` gains `⌥⇧Enter` → `None`: only ⌘ and F-key chords get a native
  accelerator, so the menu item shows no key (ruling C12); Escape is plain: filtered out.
- `app/ui/src/ipc/commands.ts` — `cancelSizing: 'cancel_sizing'`, `countEntries: 'count_entries'`,
  `sizeFolders: 'size_folders'` (in the object's key order); `app/ui/src/ipc/index.ts` — `sizeFolders`, `cancelSizing`,
  `countEntries`; `app/ui/src/ipc/index.test.ts` — their tests.
- `app/ui/src/logic/use-keymap.ts` — `case 'cancel-sizing'`, `case 'count-entries'`, `case 'size-folders'`;
  `app/ui/src/logic/use-keymap.test.tsx` — their tests (the mocked core gains `cancelSizing`, `countEntries`,
  `sizeFolders`).
- `modules/hotkeys/src/presets.rs` — `const OPTION_SHIFT: &[Modifier] = &[Modifier::Option, Modifier::Shift];` two
  rows after the selection rows of 01/04 (after `restore-selection`); both table tests.
- `crates/e2e/tests/sandboxes/run.rs` — `CoreCall::{SizeFolders(SizeScope), CancelSizing, CountEntries}`, their
  `core_call` arms and `press` arms; `End::Settled { panel }`; Space's call ends at `End::Settled`; `Player.settling`;
  `write` leaves out the throttled `panel-changed` lines of a settling step.
- `fixtures/sandboxes/golden/*.json` — rewritten: only `keymap` changes (the two new bindings);
  `fixtures/golden/menu-bar-classic.json`, `menu-bar-mac.json` — rewritten: View › "Compute every folder's size"
  carries ⌥⇧Enter.
- `app/ui/e2e/fixtures/browse.ts` — `KEYMAP` gains `⌥⇧Enter` → `{ kind: 'size-folders', which: 'all' }` and `Escape`
  → `{ kind: 'cancel-sizing' }`, in the classic preset's order.
- `app/ui/e2e/selection.spec.ts` (new; plan 05/02 adds its other flows to it) — the tests below.

## Produces

```rust
// app/tauri/src/commands.rs
/// Computes the sizes of `panel`'s selected folders (the cursor's when none is selected) or of every folder.
#[tauri::command(async)]
pub(crate) fn size_folders(engine: State<'_, Engine>, panel: PanelId, which: SizeScope) -> Result<(), Refusal> {
    engine.size_folders(panel, which).map_err(|error| error.refusal())
}
/// Stops every sizing and counting of `panel`.
#[tauri::command(async)]
pub(crate) fn cancel_sizing(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.cancel_sizing(panel).map_err(|error| error.refusal())
}
/// Counts what `panel`'s selection, or its cursor's entry, holds.
#[tauri::command(async)]
pub(crate) fn count_entries(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.count_entries(panel).map_err(|error| error.refusal())
}

// modules/hotkeys/src/presets.rs, table(), after the selection rows
row(KeyCommand::SizeFolders { which: SizeScope::All }, &[("Enter", OPTION_SHIFT)], &[("Enter", OPTION_SHIFT)]),
row(KeyCommand::CancelSizing, &[("Escape", &[])], &[("Escape", &[])]),

// crates/e2e/tests/sandboxes/run.rs
enum CoreCall<'a> { /* … as 01/04 left it, then: */ SizeFolders(SizeScope), CancelSizing, CountEntries }
enum End { /* … */
    /// A sizing's or a count's end: a `Ready` `panel-changed` of `panel` whose rows hold no `counting` size and whose
    /// status is not `core.panel.counting`.
    Settled { panel: PanelId },
}
struct Player<'a> { /* … */
    /// The panel whose sizing or count the step waits for, and whether its first unsettled `panel-changed` was
    /// written: the later unsettled ones are not (their number follows the machine's speed).
    settling: Option<(PanelId, bool)>,
}
```

- `press`: `SizeFolders(which)` → `engine.size_folders(panel, which)`, `End::Settled { panel }`; `CountEntries` →
  `engine.count_entries(panel)`, `End::Settled { panel }`; `CancelSizing` → `engine.cancel_sizing(panel)`,
  `End::Nothing` (it publishes before it returns, when it publishes at all); the Space call of 01/04
  (`ToggleByKey` on the cursor's entry) now ends at `End::Settled { panel }` (a file's toggle settles on its own
  `panel-changed`). `play` sets `settling = Some((panel, false))` before such a call and clears it after `finish`.
- `write`: while `settling` is `Some((panel, written))`, a `panel-changed` of `panel` that does not reach
  `End::Settled` is written only when `written` is `false` (then `written` becomes `true`); its names and rows are kept
  as for any `panel-changed`. The settling `panel-changed` is written.
- `step_words` and the checklist need nothing new: a `key` step's line names the chord (`key left ⌥⇧Enter`).

```ts
// app/ui/src/ipc/index.ts
export const sizeFolders = (panel: PanelId, which: SizeScope): Promise<void> => call('sizeFolders', { panel, which });
export const cancelSizing = (panel: PanelId): Promise<void> => call('cancelSizing', { panel });
export const countEntries = (panel: PanelId): Promise<void> => call('countEntries', { panel });

// app/ui/src/logic/use-keymap.ts, commandFor
case 'cancel-sizing': {
  return (): Promise<void> => cancelSizing(active);
}
case 'count-entries': {
  return (): Promise<void> => countEntries(active);
}
case 'size-folders': {
  return (): Promise<void> => sizeFolders(active, command.which);
}
```

The keymap is paused while a question or a sheet of the UI is shown, so Escape there closes the dialog and never
reaches `cancel-sizing`; in the panels it sends `cancel_sizing` (an answer with nothing running publishes nothing).

## Tests

- `app/tauri/src/commands.rs`, negative `cancel_sizing_with_nothing_running_changes_nothing` (ready snapshot, the
  command → `Ok`, the snapshot's left panel unchanged). Positive `size_folders_sizes_the_cursors_folder` (cursor on
  `projects`, `size_folders(Left, Selection)` → `Ok`; events until a `PanelChanged` whose `projects` row is
  `counted`), `count_entries_says_the_tally` (cursor on `notes.txt` → `Ok`; the snapshot's left status is
  `core.panel.counted` with `files=1`, `size=3B`).
- `app/tauri/tests/config.rs`: `every_command_is_in_the_handler_the_manifest_the_capability_and_the_ui` at 32; the
  arguments test passes with `which` and `panel`.
- `modules/hotkeys/src/presets.rs`: `the_classic_preset_is_the_table` and `the_mac_preset_is_the_table` gain, after
  the selection rows, `pair("⌥⇧Enter", &KeyCommand::SizeFolders { which: SizeScope::All })` and `pair("Escape",
  &KeyCommand::CancelSizing)`; `no_preset_binds_a_chord_twice`, `no_preset_binds_a_reserved_chord` and
  `no_preset_binds_an_option_letter_chord` pass (Enter is not a letter).
- `app/ui/src/ipc/index.test.ts`, positive `sends size_folders with the panel and the scope` (`{ panel: 'left', which:
  'all' }`), `sends cancel_sizing with the panel`, `sends count_entries with the panel`.
- `app/ui/src/logic/use-keymap.test.tsx`, negative `sends nothing for Escape while paused (a question is shown)`;
  positive `sends size_folders all for Option Shift Enter`, `sends cancel_sizing for Escape`, `runs count_entries from
  the menu` (`runCommand({ kind: 'count-entries' })` → `count_entries` with the active panel).
- `crates/e2e/tests/sandboxes.rs`: every case file holds (the `.json` goldens' keymap rewritten); the runner's
  `End::Settled` is proved by plan 05's `selection.toml` (Space through a folder, the counts); until then no case
  presses ⌥⇧Enter or Space on a folder.
- `app/ui/e2e/selection.spec.ts` (the left panel at home, the cursor on `Documents`), `describe('negative cases')`:
  `Escape stops the sizing and the size is empty again` (Space answered with a `panel-changed` where `Documents` is
  `counting`; the cell says `Counting…`; `Escape` → `cancel_sizing` sent with `{ panel: 'left' }`; a pushed
  `panel-changed` with `Documents` `unknown` → the cell is empty). `describe('positive cases')`: `Space on a folder
  selects it, moves on and shows its size` (`Space` → `select` with `{ panel: 'left', request: { entry: 1, kind:
  'toggle-by-key' } }`; the answer pushes `Documents` selected and `counting`, the cursor on `Photos`, the status
  `core.panel.summary.at-least`: the cell says `Counting…`, the status line `4 items, 1 selected, at least 0 bytes`;
  `pushEvent` of `Documents` `counted` 4096 and `core.panel.summary.sized` → the cell `4.1 kB`, the status line
  `4 items, 1 selected, 4.1 kB`), `Option Shift Enter computes every folder's size` (`Alt+Shift+Enter` →
  `size_folders` with `{ panel: 'left', which: 'all' }`).

## Checks

- `cargo nextest run -p commander-module-hotkeys -p commander-app`
- `cargo nextest run -p commander-app` (the bindings unchanged: `SizeScope` is listed since 01/01)
- `npm run test:e2e:core` (fails only on the `.json` goldens' `keymap` and the two menu goldens),
  `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read (only `keymap` and the View item's chord changed, no `.txt`
  changed), `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/logic src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (the new spec passes; every screenshot unchanged)

## Docs

- `docs/architecture/README.md`: the layer line and "Events and commands" — thirty-two commands; `size_folders`
  (`panel`, `which`), `cancel_sizing` (`panel`), `count_entries` (`panel`) after `select_by_mask`; "The keymap" — the
  presets bind ⌥⇧Enter (every folder's size) and Escape (stop computing sizes); Space sizes a folder as its setting
  says.
- `docs/testing.md`, "Sandboxes": a `key` step also calls `size_folders`, `cancel_sizing` and `count_entries`; a
  sizing's or a count's step (Space included) ends at `End::Settled` (a `Ready` `panel-changed` with no `counting` row
  and a status that is not `core.panel.counting`), its throttled `panel-changed` lines left out of the report.

## Commit

`feat(app): compute, count and stop folder sizes from the keys`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- `SizeScope` is listed in the bindings since 01/01: no regeneration here (the conditional of the first draft
  dropped).
- The presets' new chords: ⌥⇧Enter gets no native accelerator (ruling C12: the key works from the webview, the menu
  item shows no key), so the menu test's `EXPECTED` lists it with `None`, and the two menu goldens change in this
  commit; Escape is plain and unreserved (the key editor refuses to record a plain
  Escape, which does not touch a preset's binding).
- 32 commands after this step: `app/tauri/tests/config.rs` asserts `handler().len()` 32; the architecture's layer
  line and "Commands" say thirty-two.
- `app/ui/e2e/selection.spec.ts` is created here (ruling C8); 03/02 and 05/02 extend it.
- `settling` is set where the call is made, so a `command` step (03/02) that calls `SizeFolders` or `CountEntries`
  gets the same end: 03/02 moves the arms into the shared `call`, `settling` with them.
- `sandbox-cases.ts`'s `effective` keeps `size-folders`, `cancel-sizing` and `count-entries` in the `null` group: no
  case the UI replays presses ⌥⇧Enter or Escape (05/01's replayed cases press only Space and the selection's keys).
