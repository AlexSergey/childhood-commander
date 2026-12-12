# 007/02/01 — The commands and the keys

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, engine, modules, app, ui, e2e,
docs

The plan's one change of the IPC's commands, whole in this commit: two kinds of `KeyCommand`, five core commands with
their words and menu places, the keys of both layouts, the Tauri commands `sort_by` and `toggle_folders_first`, the
bindings, the UI's `ipc/` and keymap, the mocks and the goldens. The design: [`../00-design.md`](../00-design.md),
"Implementation" ("Commands, keys and the menu", "Words"); decisions 6 and 8; agent's calls 2, 7 and 8.

## Consumes

01/03, 01/04: `Engine::sort_by`, `Engine::toggle_folders_first`, `FOLDERS_FIRST_SETTING`. `core_commands`, `KeyCommand`,
`table()` (`modules/hotkeys/src/presets.rs`), `menu_bar_of` and `refresh_check`
(`crates/engine/src/menus.rs`), `matches` and `commandFor` (`app/ui/src/logic/use-keymap.ts`), `chordOf`.

## Files

- `crates/core/src/keymap.rs` — the two variants; `crates/core/src/commands.rs` — the five commands after
  `cancel-sizing`; `crates/core/src/texts.rs`, `crates/core/locales/en.json` — their ten words.
- `crates/core/src/menu.rs` — `ContextPlace`'s comment: a column header waits for plan 018.
- `crates/engine/src/menus.rs` — the check of `ToggleFoldersFirst`; `refresh_check` also on `FOLDERS_FIRST_SETTING`.
- `modules/hotkeys/src/presets.rs` — four rows after `CancelSizing`; `const CONTROL_OPTION_COMMAND`; its tests.
- `app/tauri/src/commands.rs`, `src/lib.rs`, `build.rs`, `capabilities/default.json` — the two commands after
  `cancel_sizing`; `app/ui/src/ipc/bindings.generated.ts` — regenerated.
- `app/ui/src/ipc/{commands,index}.ts`, `index.test.ts`; `app/ui/src/logic/use-keymap.ts`, `chord-of.ts` and their
  tests.
- `app/ui/e2e/fixtures/browse.ts` — `KEYMAP` gains the classic layout's four chords; `app/ui/e2e/sandbox-cases.ts` —
  `effective` returns `null` for both kinds.
- `crates/e2e/tests/it/sandboxes/run.rs` — nothing: `core_call` answers `None` for them until 02/03.
- `fixtures/golden/menu-bar-{classic,mac}.json`, `fixtures/sandboxes/golden/*` — rewritten (the View menu; the
  keymap; the number of bindings in the `keymap-changed` lines).

## Produces

```rust
// crates/core/src/keymap.rs
pub enum KeyCommand { /* … */
    /// Sorts the active panel by a column; again, the other way round.
    SortBy { /** The column. */ key: SortKey },
    /// Lists folders before files in both panels, or sorts them together.
    ToggleFoldersFirst,
}

// app/tauri/src/commands.rs
#[tauri::command(async)]
pub(crate) fn sort_by(engine: State<'_, Engine>, panel: PanelId, key: SortKey) -> Result<(), Refusal>;
#[tauri::command(async)]
pub(crate) fn toggle_folders_first(engine: State<'_, Engine>) -> Result<(), Refusal>;
```

```ts
// app/ui/src/ipc/index.ts
export const sortBy = (panel: PanelId, key: SortKey): Promise<void> => call('sortBy', { key, panel });
export const toggleFoldersFirst = (): Promise<void> => call('toggleFoldersFirst');

// app/ui/src/logic/chord-of.ts
/** The key pressed; with Option held a digit is read from the key itself (`event.code`), as Option types another character. */
export const pressedKey = (event: KeyboardEvent): string;
```

- `matches` compares `pressedKey(event)` with the chord's key; `chordOf` reads it too.
- `commandFor`: `sort-by` → `sortBy(active, command.key)`; `toggle-folders-first` → `toggleFoldersFirst()`.
- The presets' rows, the first key first, as the menu shows it:

| Command                | Classic                         | Mac                             |
| ---------------------- | ------------------------------- | ------------------------------- |
| `SortBy { Name }`      | `("1", CONTROL_OPTION_COMMAND)` | `("1", CONTROL_OPTION_COMMAND)` |
| `SortBy { Extension }` | `("2", CONTROL_OPTION_COMMAND)` | `("2", CONTROL_OPTION_COMMAND)` |
| `SortBy { Size }`      | `("6", CONTROL_OPTION_COMMAND)` | `("6", CONTROL_OPTION_COMMAND)` |
| `SortBy { Modified }`  | `("5", CONTROL_OPTION_COMMAND)` | `("5", CONTROL_OPTION_COMMAND)` |

`ToggleFoldersFirst` has no key. The menu places, names and descriptions are the design's tables.

## Tests

- `crates/core/src/keymap.rs`, negative `a_sort_by_without_its_key_does_not_deserialize`; positive
  `the_sort_commands_are_tagged_on_the_wire`.
- `crates/core/src/commands.rs`, positive `the_core_commands_are_the_forty_in_order` (renamed from thirty-five),
  `the_core_commands_have_the_designs_places` (the View group 2).
- `crates/engine/src/menus.rs`, positive `folders_before_files_is_checked_as_its_setting`;
  `crates/engine/tests/it/sorting.rs`, positive `turning_folders_first_over_sends_the_menu`.
- `modules/hotkeys/src/presets.rs`, negative: `no_preset_binds_a_reserved_chord` holds unchanged;
  `no_preset_binds_an_option_letter_chord` tests letters (`char::is_alphabetic`), as its name says. Positive: both
  table tests.
- `app/tauri/src/commands.rs`, positive `sort_by_publishes_the_sorted_panel`,
  `toggle_folders_first_saves_the_setting`; `app/tauri/src/menu/tests.rs`, positive: ⌃⌥⌘1 is `Ctrl+Alt+Cmd+1`.
- `app/ui/src/ipc/index.test.ts`, positive `sends sort_by with the panel and the key`, `sends toggle_folders_first`.
- `app/ui/src/logic/chord-of.test.ts`, negative `a digit without Option is the character typed`; positive
  `a digit with Option is read from the key itself` (`key: '¡'`, `code: 'Digit1'`).
- `app/ui/src/logic/use-keymap.test.tsx`, negative `sends nothing for ⌃⌥⌘6 while paused`, `6 alone is not ⌃⌥⌘6`;
  positive `sends sort_by size for ⌃⌥⌘6`, `sends sort_by name for ⌃⌥⌘1 whatever character Option types`,
  `sends toggle_folders_first from the menu`.
- `crates/e2e/tests/it/menu.rs`: the two goldens.

## Pre-flight

- **The menu's key equivalent** is ⌃⌥⌘1 in both layouts; `accelerator` takes it as it is (a chord with Command). Nothing
  new guards against a chord run twice, by the menu and by the page: ⌃⌥⌘1 goes the way ⌘D goes today, and the user's
  checklist (02/04) asks it.
- **A chord recorded before this step with Option and a digit** was stored as the character it typed (`¡`) and no longer
  matches; it is recorded again in the key editor. No preset has one.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-module-hotkeys`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app bindings`, then `cargo nextest run -p commander-app`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read (the keymaps and the View menu; in the `.txt` files only the
  counts of `keymap-changed`: 4 more bindings in either layout), then `npm run test:e2e:core`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`; in `app/ui`: `npx vitest run src/ipc src/logic src/app`
- `npm run test:e2e:ui` (no screenshot changes)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/architecture/README.md`: thirty-eight commands (the layers' line and "Commands", both described), twenty-six
  kinds of `KeyCommand`, "The keymap" (the sort keys, the digit with Option), "Menus" (the second
  check; why the sort lines have none).
- `docs/plans/021-commands/00-design.md` — not changed: it is the record of its time.

## Commit

`feat(app): sort a panel from the keyboard and the View menu`
