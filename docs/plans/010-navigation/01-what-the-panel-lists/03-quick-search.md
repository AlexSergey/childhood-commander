# 010/01/03 — Quick search

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** engine, app, ui

Typing a name's start in the active panel moves its cursor there, with no field to open: a letter the keymap does not
bind goes to the quick search, the core moves the cursor to the first shown name that starts with the text typed, then
to one that holds it. The UI keeps the text, shows it over the panel's foot, and forgets it after a pause of one second
or by `Escape`. The design: [`../00-design.md`](../00-design.md), "Behaviour" (Quick search), "The engine"
(`quick_search`), "The UI" (`QuickSearch`, `use-quick-search.ts`), "Limits".

**After this step** typing `rep` in a panel puts the cursor on `report.txt`; a text no name holds says so and leaves the
cursor where it was.

## Consumes

- 01/01: `Panel.entries` as the shown rows, `crates/engine/src/panels/shown.rs`.
- 01/02: `PanelProps.filterBar` (the slot form the new slot follows), `KeymapOptions.onQuickFilter`.
- As built: `fold_name`, `Panel::keep_cursor_in_window`, `Engine::change_panel`, `isAppKey`, `matches`.

## Files

- `crates/engine/src/panels/shown.rs`, `crates/engine/src/panels/shown_tests.rs`, `crates/engine/src/engine.rs`,
  `crates/engine/tests/it/filters.rs`.
- `app/tauri/src/{commands,lib}.rs`, `app/tauri/build.rs`, `app/tauri/capabilities/default.json`.
- `app/ui/src/ipc/{commands,index,index.test}.ts`, `app/ui/src/logic/use-quick-search.ts` (new),
  `app/ui/src/logic/use-quick-search.test.tsx` (new), `app/ui/src/logic/{use-keymap,use-keymap.test}.ts(x)`,
  `app/ui/src/logic/{models,index}.ts`, `app/ui/src/kit/contract.ts`, `app/ui/src/app/screen.tsx`,
  `app/ui/src/themes/modern/{quick-search.tsx,quick-search.test.tsx}` (new), the modern kit's `Panel` and index,
  `modern.css`, `app/ui/src/locales/en.json`.

## Produces

### The engine

```rust
// crates/engine/src/panels/shown.rs
/// Moves the cursor to the first shown row (never `..`) whose name, folded, starts with `text` folded, else to the
/// first that holds it; keeps it in the window and refreshes the status. `false`, nothing moved, for an empty text
/// or one no shown name holds.
pub(crate) fn quick_search(&mut self, text: &str) -> bool;

// crates/engine/src/engine.rs
/// Moves `panel`'s cursor to the first shown name starting with `text`, else holding it (case folded), and publishes
/// the panel; `false` when none does (the cursor stays, no event). After shutdown `false`.
#[expect(clippy::needless_pass_by_value, reason = "a command takes its arguments as the IPC delivers them: owned")]
pub fn quick_search(&self, panel: PanelId, text: String) -> Result<bool, CommandError>;
```

No core type, no event, no dictionary key of the core: the answer is the command's own `bool`.

### The app and the UI

- `#[tauri::command] quick_search(engine, panel: PanelId, text: String) -> Result<bool, Refusal>`, in
  `invoke_handler`, `build.rs`, `capabilities` (`allow-quick-search`). `COMMANDS.quickSearch = 'quick_search'`;
  `quickSearch = (panel: PanelId, text: string): Promise<boolean>`.
- **`KeymapOptions`** gains `readonly onQuickSearchKey: (event: KeyboardEvent, bound: boolean) => boolean`: the keymap
  calls it for every app key (`isAppKey`) before it runs a binding, `bound` telling whether one matches; `true` means
  the quick search took the key and the keymap does nothing more. Not while paused, a module view is open or the
  breakdown is open (the breakdown's keys are its own).
- **`use-quick-search.ts`**: `export const QUICK_SEARCH_PAUSE_MS = 1000;`
  `useQuickSearch(panel: PanelId): { readonly model: QuickSearchModel | null; readonly key: (event: KeyboardEvent,
  bound: boolean) => boolean }`
  for the active panel. It takes: a key of one character with no ⌘, ⌃ or ⌥ (Shift may be held) that `bound` is false
  for, appended to the text; while the text is not empty, any such key but Space, bound or not (`-` in `my-notes`; since
  the final review), Escape (clears) and Backspace (drops the last character; held, it stays the quick search's after
  the text is empty). Each change of a non-empty text sends `quickSearch(panel, text)` and keeps its answer as `found`.
  The text is cleared `QUICK_SEARCH_PAUSE_MS` after the last key, when the active panel changes and when the panel's
  folder changes; the cursor stays where the core put it. `model` is `null` while the text is empty.
- **Kit**: `QuickSearchModel = { readonly found: boolean; readonly label: string /* ui.quick-search.label */; readonly
  notFound: null | string /* ui.quick-search.not-found, null while found */; readonly text: string }`;
  `QuickSearchProps = { readonly model: QuickSearchModel }`; `ThemeKit.QuickSearch`; `PanelProps` gains
  `readonly quickSearch: ReactNode`, drawn over the panel's foot (a polite live region); only the active panel's
  `PanelSlot` gives one. A text not found is said in words, not by a colour alone.

| Key (UI) | English |
| --- | --- |
| `ui.quick-search.label` | Quick search |
| `ui.quick-search.not-found` | No name holds “{text}” |

## Tests

`crates/engine/src/panels/shown_tests.rs`, negative: `quick_search_never_lands_on_the_parent_row`,
`a_text_no_name_holds_leaves_the_cursor`, `quick_search_sees_only_the_shown_rows` (a name the filter leaves out is not
found), `an_empty_text_moves_nothing`. Positive: `quick_search_prefers_a_start_then_a_part`,
`quick_search_folds_the_case`, `quick_search_keeps_the_cursor_in_the_window`.

`crates/engine/tests/it/filters.rs`, negative: `a_quick_search_that_finds_nothing_sends_no_event`. Positive:
`a_quick_search_publishes_the_panel_with_its_cursor`.

Vitest (fake timers, `vi.useFakeTimers()`; no wall clock), negative first: `use-quick-search.test.tsx` — "takes no key
the keymap binds", "takes no key with ⌘, ⌃ or ⌥", "a text no name holds says so and keeps the text", "Escape and
Backspace are not taken while the text is empty"; then "sends the whole text typed", "clears the text 1 s after the
last key", "Escape clears the text and is taken", "Backspace drops the last character", "a change of the active panel
clears the text". `use-keymap.test.tsx`: "hands an app key to the quick search before its binding", "runs the binding
when the quick search does not take the key". `quick-search.test.tsx` (the kit's words and live region).
`index.test.ts`: "sends quick_search and gives its answer".

## Checks

- `cargo nextest run -p commander-engine -p commander-app`
- `npx vitest run src/logic/use-quick-search.test.tsx src/logic/use-keymap.test.tsx src/ipc/index.test.ts
  src/themes/modern/quick-search.test.tsx` (in `app/ui`); `npm run test:e2e:ui`
- `npm run lint`, `npm run knip`

## Docs

- `docs/architecture/README.md`, "The panels": quick search (the core moves the cursor, the UI keeps the text and its
  pause); "Events and commands": `quick_search`; "UI": the quick search's slot and `use-quick-search.ts`.

## Commit

`feat(ui): quick search moves the cursor as a name is typed`

## Pre-flight

- Quick search writes nothing and sends no event of its own: the core's answer is the command's `bool`, the panel's
  `PanelChanged` only when the cursor moved.
- Classic `Backspace` is Up and `Escape` is `cancel-sizing`: the quick search takes them only while its text is not
  empty (gap 01-9), so both keep their meaning otherwise.
- The pause is the UI's (`QUICK_SEARCH_PAUSE_MS`), tested with `vi.useFakeTimers()` alone: no wall clock, no sleep.
