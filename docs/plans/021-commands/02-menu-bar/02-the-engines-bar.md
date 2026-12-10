# 021/02/02 — The engine's bar

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, e2e, app, ui, docs

The engine builds the bar and keeps it true: the snapshot carries `menu`, `KeymapChanged` carries the bar of the new
keymap, and whenever the active panel's availability changes (its cursor, its selection, its listing, or another
panel made active) `MenuChanged` sends the bar with its items enabled anew. The bar of the release build's modules
with each preset is checked by two golden files. The UI's state keeps the bar (drawn natively in 02/03). The design:
[`../00-design.md`](../00-design.md), "Implementation", "The engine" ("Availability"), "The core: settings, the
descriptor, questions, the snapshot and the events" (`Snapshot.menu`, `KeymapChanged`, `MenuChanged`), "End to end"
(Rust, `tests/menu.rs`); agent's call 5.

## Consumes

02/01: `MenuBar`, `MenuItem`, `Availability`, `menu_bar`, `Described.menu`, `Registry::described` (with places).
01/03: `State.keys`, `keys::refresh_keys`, `Event::KeymapChanged { keymap, actions }`, `snapshot_of`. 01/04:
`HotkeysModule`, the presets. 01/05: `Ports.keyboard`, `FixedKeyboard`. As built: `crates/engine/src/engine.rs`
(`Inner::send_events`, `snapshot`, `hello`), `state.rs` (`State`, `take_outbox`, `panels`), `panels.rs`
(`Panels::target`, `active`), `crates/e2e/tests/support/mod.rs` (`assert_golden`, `settle`, `GUARD`),
`crates/e2e/tests/sandboxes/run.rs` (`write`), `crates/e2e/tests/lines/mod.rs` (`event_line`), `crates/e2e/Cargo.toml`;
the UI's `state/reduce.ts`, `state/core-state.ts`.

## Files

- `crates/core/src/command.rs` — `Snapshot.menu`; `crates/core/src/event.rs` — `KeymapChanged.menu`,
  `MenuChanged`; tests.
- `crates/engine/src/menus.rs` (new) — `Menus`, `availability`, `menu_bar_of`, `check_availability`; tests.
- `crates/engine/src/state.rs` — `State.menus: Menus`.
- `crates/engine/src/engine.rs` — `Inner::send_events` calls `check_availability` under the lock that takes the
  outbox; `snapshot_of` sets `menu`; `crates/engine/src/keys.rs` — `refresh_keys` puts `menu_bar_of` in
  `KeymapChanged`; `crates/engine/src/lib.rs` — `mod menus;`.
- `crates/e2e/tests/menu_changes.rs` (new) — the tests below (the engine crate depends on no module, so they live in
  the e2e crate).
- `crates/e2e/Cargo.toml` — dev-dependencies `commander-module-hotkeys`, `commander-module-file-operations`.
- `crates/e2e/tests/menu.rs` (new); `fixtures/golden/menu-bar-classic.json`, `fixtures/golden/menu-bar-mac.json`
  (new, written by `UPDATE_GOLDEN=1`).
- `crates/e2e/tests/sandboxes/run.rs` — `write` records no `MenuChanged`; `crates/e2e/tests/lines/mod.rs` —
  `KeymapChanged` keeps its short line (the bar is not written).
- `fixtures/sandboxes/golden/hotkeys.json` — rewritten (its `keymap-changed` events carry `menu`).
- `app/tauri/tests/bindings.rs` — `listed::<MenuId>`, `listed::<SystemItem>`, `listed::<MenuItem>`,
  `listed::<Menu>`, `listed::<MenuBar>` before `listed::<Snapshot>`; regenerated bindings.
- `app/ui/src/state/reduce.ts` — `case 'menu-changed'`, `keymap-changed` also replaces `menu`; tests.
- Every TypeScript `Snapshot` fixture gains `menu: { menus: [], user: [] }` (`app/ui/src/test/fixtures.ts`,
  `app/ui/e2e/fixtures/browse.ts`, `app/ui/e2e/sandbox-cases.ts`, any other the type check finds).

## Produces

```rust
// crates/core/src/command.rs
pub struct Snapshot { /* … as today, then: */ pub menu: MenuBar }       // "menu":{"menus":[…],"user":[]}
// crates/core/src/event.rs
pub enum Event {
    /// The keymap, the actions' keys or the commands changed (a preset, a change; plan 04: a user command).
    KeymapChanged { keymap: Vec<KeyBinding>, actions: Vec<ActionView>, menu: MenuBar },
    /// What can run now changed: the bar with its items enabled anew.
    #[serde(rename_all = "camelCase")]
    MenuChanged { menu: MenuBar },                                      // {"type":"menu-changed","menu":{…}}
    /* … */
}

// crates/engine/src/menus.rs (new)
/// The availability last sent with a bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Menus { pub(crate) at: Availability }

/// The active panel's availability: `cursor` when its cursor is on an entry (not the parent row), `selection` when
/// it has a selected entry — what `Panels::target` gives `Target::applies`.
pub(crate) fn availability(state: &State) -> Availability;

/// The bar now: `menu_bar(&registry.described(), &[], &state.keys.merged.bindings, availability(state), checked)`
/// with `checked` = `Some(false)` for `ToggleButtonBar` (05/01 reads `commands.button-bar`) and `None` for any other;
/// the user menu is empty until 04/03.
pub(crate) fn menu_bar_of(registry: &Registry, state: &State) -> MenuBar;

/// When the availability differs from `state.menus.at`: stores it and queues `MenuChanged { menu_bar_of(…) }`.
pub(crate) fn check_availability(registry: &Registry, state: &mut State);
```

- **Where it is checked**: `Inner::send_events` takes the state lock to take the outbox; it calls
  `check_availability(&self.registry, &mut state)` first, so the `MenuChanged` goes out in the same batch, after the
  events of the change. Every command and every listing ends with `send_events`, so nothing needs its own call.
  `Engine::start` sets `State.menus.at` from the state before the first listing (both panels loading: no cursor).
- **The snapshot** carries `menu_bar_of` and `State.menus.at` is the availability it was built with, so a `hello`
  never races a `MenuChanged` into an older bar.
- **Existing tests**: a test that asserts the exact sequence of events it receives (the engine's, the shell's, the
  e2e `browse.rs` and `demo.rs` recorders) now also meets `MenuChanged`; each skips it where it awaits events (the
  helpers await by predicate), and no golden `.txt` gains a `menu-changed` line. `cargo nextest run --workspace` is
  run to find them.
- **The UI**: the store keeps `snapshot.menu`; `menu-changed` replaces it; `keymap-changed` replaces `keymap`,
  `actions` and `menu`. Nothing draws it yet.

```rust
// crates/e2e/tests/menu.rs (new)
// An engine over a fixture tree (FakeZones, the real local source, a MemorySettingsStore holding
// `hotkeys.preset`), the registry of the release build's modules — HotkeysModule then FileOperationsModule (plan 04
// adds CommandsModule) — FixedKeyboard(Standard); after `settle`, the snapshot's `menu` as pretty JSON compared with
// `golden/menu-bar-<preset>.json` by `assert_golden`.
```

## Tests

- `crates/engine/src/menus.rs`: negative `the_parent_row_is_no_cursor`, `an_unchanged_availability_queues_nothing`;
  positive `a_cursor_on_a_file_allows_entry_commands`, `a_selection_allows_selection_commands`,
  `the_bar_shows_the_merged_keymaps_chords`.
- `crates/e2e/tests/menu_changes.rs` (the hotkeys and file-operations modules over a fixture tree): negative
  `an_entry_action_is_greyed_on_an_empty_folder` (Rename disabled, New folder enabled),
  `moving_the_cursor_between_two_files_sends_no_menu_changed`; positive
  `moving_the_cursor_onto_a_file_sends_menu_changed_with_rename_enabled`,
  `selecting_sends_menu_changed_after_the_panel_changed`, `switching_to_an_empty_panel_sends_menu_changed`,
  `a_preset_change_sends_the_bar_in_keymap_changed` (Copy's chord `F5` → `⇧⌘c` with the Mac preset),
  `the_snapshot_carries_the_bar`.
- `crates/core/src/event.rs`: positive `menu_changed_is_tagged`, `keymap_changed_carries_the_menu`.
- `crates/e2e/tests/menu.rs`: positive `the_classic_bar_is_the_golden`, `the_mac_bar_is_the_golden`; negative
  `the_bar_lists_no_menu_without_items` (no empty `items`, no leading or trailing separator in either golden).
- `app/ui/src/state/reduce.test.ts`: positive `menu-changed replaces the menu`, `keymap-changed replaces the menu
  too`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (fails on the two new goldens and `hotkeys.json`), `UPDATE_GOLDEN=1 npm run
  test:e2e:core`, the two bars read whole (every menu, group, chord and greyed item as the design lays them),
  `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run check:machete`
- `npx vitest run src/state` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`; `npm run test:e2e:ui`

## Docs

`docs/architecture/README.md`: a new "Menus" paragraph (the places, the core's layout, the system items, the
availability and `MenuChanged`); "Events and commands" — `MenuChanged`, `KeymapChanged`'s `menu`; the snapshot's
`menu`. `docs/testing.md`, "Golden files and generated bindings" — `menu-bar-classic.json`, `menu-bar-mac.json`.

## Commit

`feat(engine): the menu bar in the snapshot and its availability`

## Pre-flight

- The runner's `write` drops `MenuChanged` (no line, no `.json` event): the rule every later step keeps; 05/01 drops
  `ButtonsChanged` the same way, so no sandbox golden gains a line for the bar's availability.
- `crates/e2e/tests/menu.rs` registers the release build's modules by hand (`HotkeysModule`, `FileOperationsModule`):
  04/04 adds `CommandsModule` there; 03/01 adds the context menus' tests; 06/02 the one-keymap tests.
