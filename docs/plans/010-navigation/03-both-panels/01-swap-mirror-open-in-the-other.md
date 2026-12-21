# 010/03/01 — Swap, mirror, open in the other

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control,
sandbox, e2e, app, ui

Three commands of both panels: Swap the panels (`⌘U`) lists each panel's folder in the other; Show this folder in the
other panel (`⌥⌘↓`) lists the active panel's folder in the other; Open in the other panel (`⌥⌘→`, `⌥⌘←`) lists there
the folder under the cursor, the parent for `..`, and refuses a file. The design:
[`../../00-design.md`](../../00-design.md), "Commands", "The engine" (`swap_panels`, `mirror_panel`, `open_in_other`),
"The keys"; agent's call 10.

**After this step** the three commands run from the keys, the menus, the palette, the sandbox and the agent.

## Consumes

- 02/01: `Arrival` and `history::arrived` (each landing is history), `End::Arrived { panels }` and the `loading`
  panels after a call. 02/03: `core_commands()`'s order up to `clear-history`.
- As built: `Panel::{heading_to, cursor_entry, folder_of, is_parent, parent_of_heading}`, `start_listing`,
  `Arrival::{Opened, Up}`.

## Files

- `crates/core/src/keymap.rs`, `crates/core/src/commands.rs`, `crates/core/src/texts.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/navigation.rs` (`mod both;`), `crates/engine/src/navigation/both.rs` (new),
  `crates/engine/src/engine.rs`; `crates/engine/tests/it/both_panels.rs` (new), `crates/engine/tests/it/main.rs`.
- `modules/hotkeys/src/presets.rs`; `crates/control/src/player/calls.rs`, `calls/tests.rs`.
- `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/default.json`, `app/tauri/src/menu/tests.rs`.
- `app/ui/src/ipc/bindings.generated.ts` (regenerated), `commands.ts`, `index.ts`, `index.test.ts`,
  `app/ui/src/logic/use-keymap.ts`, `use-keymap.test.tsx`, `app/ui/e2e/sandbox-cases.ts`.
- `fixtures/sandboxes/navigation.toml`; the goldens as 02/01 regenerates them.

## Produces

```rust
// crates/core/src/keymap.rs, KeyCommand, after `ClearHistory`
    /// Lists in the other panel the folder under the active panel's cursor (`..`: the parent).
    OpenInOther,                 // "open-in-other"
    /// Each panel lists the folder the other shows.
    SwapPanels,                  // "swap-panels"
    /// The other panel lists the active panel's folder.
    MirrorPanel,                 // "mirror-panel"

// crates/engine/src/engine.rs
impl Engine {
    /// Each panel lists the folder the other is heading to (`heading_to`), both taken under one lock, then listed
    /// left first, `Arrival::Opened` each. After shutdown nothing starts.
    pub fn swap_panels(&self) -> Result<(), CommandError>;
    /// The other panel lists `panel`'s folder (`heading_to`), `Arrival::Opened`.
    pub fn mirror_panel(&self, panel: PanelId) -> Result<(), CommandError>;
    /// The other panel lists the folder under `panel`'s cursor (`Arrival::Opened`); on `..`, `panel`'s parent
    /// (`parent_of_heading`, `Arrival::Up { left }`: the other's cursor lands on `panel`'s folder; at the root
    /// nothing); `NotAFolder` for a file or a link; no cursor: nothing.
    pub fn open_in_other(&self, panel: PanelId) -> Result<(), CommandError>;
}

// crates/engine/src/navigation/both.rs
pub(crate) fn swap_panels(inner: &Arc<Inner>) -> Result<(), CommandError>;
pub(crate) fn mirror_panel(inner: &Arc<Inner>, panel: PanelId) -> Result<(), CommandError>;
pub(crate) fn open_in_other(inner: &Arc<Inner>, panel: PanelId) -> Result<(), CommandError>;
```

- Each panel keeps its own order, selection rule and mask: only the folders move. The active panel stays active.
- `core_commands()`, after `clear-history`: `open-in-other` (`Applies::Entry`, Go 5, 0), `swap-panels` (Anywhere,
  Commands 1, 0), `mirror-panel` (Anywhere, Commands 1, 1); no context menu for any (the design gives none).
- Keys, both presets, rows after `ClearHistory`'s place in the table (after the places' rows): `OpenInOther`
  `("ArrowRight", OPTION_COMMAND)` and `("ArrowLeft", OPTION_COMMAND)`, `SwapPanels` `("u", COMMAND)`, `MirrorPanel`
  `("ArrowDown", OPTION_COMMAND)`. `EXPECTED` gains `("⌥⌘ArrowRight", Some("Alt+Cmd+Right"))`,
  `("⌥⌘ArrowLeft", Some("Alt+Cmd+Left"))`, `("⌘U", Some("Cmd+U"))`, `("⌥⌘ArrowDown", Some("Alt+Cmd+Down"))`.
- **IPC**: `open_in_other(panel)`, `swap_panels()`, `mirror_panel(panel)` after `clear_history`; `COMMANDS`
  `openInOther`, `swapPanels`, `mirrorPanel`; `use-keymap.ts`: `'open-in-other'` → `openInOther(active)` (no cursor:
  nothing, as `open`), `'swap-panels'` → `swapPanels()`, `'mirror-panel'` → `mirrorPanel(active)`; `effective` →
  `null` for the three.
- **The agent**: `CoreCall::{OpenInOther, SwapPanels, MirrorPanel}`, each ended by `End::Arrived` of the panels
  `Loading` after the call (02/01); a refusal (`not-a-folder`) is told as any.

| Key | English |
| --- | --- |
| `core.command.open-in-other.name` / `.description` | Open in the other panel / Lists the folder under the cursor in the other panel. |
| `core.command.swap-panels.name` / `.description` | Swap the panels / Each panel shows the folder the other showed. |
| `core.command.mirror-panel.name` / `.description` | Show this folder in the other panel / The other panel shows the folder of this one. |

## Tests

`crates/engine/tests/it/both_panels.rs`, negative: `open_in_other_refuses_a_file` (`NotAFolder`, no event before the
barrier), `open_in_other_without_a_cursor_does_nothing`, `open_in_other_at_the_root_on_the_parent_row_does_nothing`
(no parent row at the root: the cursor is on the first entry, a file: refused). Positive: `swap_exchanges_the_folders`,
`swap_is_history_of_both`, `mirror_lists_this_folder_in_the_other`, `open_in_other_lists_the_folder_under_the_cursor`,
`open_in_other_on_the_parent_row_lists_the_parent_with_the_cursor_on_this_folder`.

Commands' tests (order, places, `open-in-other`'s `Applies::Entry`), presets' tables, `calls/tests.rs`,
`use-keymap.test.tsx` (`sends swap_panels for ⌘U`, `sends open_in_other on the active panel for ⌥⌘→`,
`open-in-other without a cursor sends nothing`), `index.test.ts`: as 02/01.

`fixtures/sandboxes/navigation.toml`, negative: "a file does not open in the other panel" (`cursor` on a file,
`command` `open-in-other`: the refusal). Positive: "the panels swap their folders" (left opens `a`, `key` `u` with
`command`), "this folder shows in the other panel" (`command` `mirror-panel`), "the folder under the cursor opens in
the other panel" (`cursor` on `a`, `key` `ArrowRight` with `option`, `command`).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-module-hotkeys -p commander-control -p
  commander-app`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, then `npm run test:e2e:core`; the diff holds only the three commands, their
  keys and the new cases
- `npx vitest run app/ui/src/logic/use-keymap.test.tsx app/ui/src/ipc/index.test.ts`, `npm run lint:ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run knip`

## Docs

`docs/architecture/README.md` (ruling C9): "The panels" — swap (two listings, never an exchange of the panels), mirror,
open in the other panel; "Events and commands" — `swap_panels`, `mirror_panel`, `open_in_other`.

## Commit

`feat(engine): swap the panels, mirror one, open in the other`

## Pre-flight

- `core_commands()` order after this step: … `switch-panel`, `go-back`, `go-forward`, the six places, `clear-history`,
  `open-in-other`, `swap-panels`, `mirror-panel`; the presets' rows in the same order. Later steps append after these
  (03/02 `toggle-linked`, 04/01 `go-to-folder`, 05/01 the `show-*`, 07/03 `add-favourite*`, 07/04 `show-favourites`).
- Swap takes both folders under one lock, then starts the left listing, then the right: the player's `End::Arrived`
  tells the left panel's lines first.
