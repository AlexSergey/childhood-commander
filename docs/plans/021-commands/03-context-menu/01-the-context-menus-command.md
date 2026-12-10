# 021/03/01 — The context menu's command

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** engine, app, ui, e2e, docs

The engine answers the context menu of a right-click: `Engine::context_menu(panel, entry)` puts the cursor on the
entry (as `move_cursor` would, the selection untouched), makes the panel the active one, chooses the place
(`Selection` whenever something is selected, whichever row was clicked, else `Entry`; the parent row and no entry
answer `Background`) and returns
the items of plan 02's pure `context_menu` for that place, with the merged keymap's chords and the panel's
availability. One IPC command, `context_menu`, carries it to the UI's `ipc/`; nothing on screen calls it yet (03/02
does). The design: [`../00-design.md`](../00-design.md), "The context menu", "Implementation" ("The core: menus and
the palette": `ContextPlace`, `context_menu`; "The engine": the context menu; "The shell": commands); agent's call 4.

## Consumes

- 01/03: the merged keymap in `State.keys` (`Keys { merged, .. }`, `merged.bindings: Vec<KeyBinding>`), the snapshot's
  keymap read from it.
- 02/01: `ContextPlace { Entry, Selection, Background }`, `MenuItem`, `Availability { cursor, selection }` and
  `Availability::allows`, `Described`, the pure `context_menu(commands: &[Described], place: ContextPlace, keymap:
  &[KeyBinding], at: Availability) -> Vec<MenuItem>`, `ActionDescriptor.context`, the context places of
  `file-operations` (copy, copy-as, move, rename, trash, delete in `Entry` and `Selection`; make-folder, make-file in
  `Background`) and of the core's commands (`open` in `Entry`; select-by-mask and unselect-by-mask in `Background`).
- 01/03: `Registry::described() -> Vec<Described>` (02/01 gave each `Described` its `menu` and `context`).
- 02/02: `crates/engine/src/menus.rs` with the availability of the active panel and the rule that queues `MenuChanged`
  when it differs from the last one sent, run after every command that moves the cursor or changes the active panel;
  `crates/e2e/tests/menu.rs` and its helpers.
- 02/02: `MenuItem` listed in the bindings (the snapshot's `menu`), so this step adds no type to them.
- The engine as built: `Engine::move_cursor`, `Engine::activate_panel`, `Panel::move_cursor(&CursorMove::To { entry })`,
  `Panel::is_parent`, `Panel::cursor_entry`, `Panel.selected`, `State::queue_panel`, `Inner::send_events`
  (`crates/engine/src/{engine,panels,state}.rs`); the shell's command pattern (`app/tauri/src/commands.rs`:
  `#[tauri::command(async)]`, `.map_err(|error| error.refusal())`), `lib.rs`'s handler, `build.rs`'s `COMMANDS`,
  `capabilities/default.json`, `tests/config.rs` (handler = manifest = capability = UI `COMMANDS`); the UI's
  `ipc/{commands,index}.ts`.

## Files

- `crates/engine/src/panels.rs` — `Panel::context_place` and its unit tests.
- `crates/engine/src/menus.rs` — `context_menu_of` (the engine's side of the command).
- `crates/engine/src/engine.rs` — `Engine::context_menu`, delegating to `menus::context_menu_of`.
- `crates/engine/tests/context_menu.rs` (new) — the integration tests below.
- `crates/engine/tests/support/mod.rs` — `menu_module()`: the test module of the integration tests (below).
- `crates/e2e/tests/menu.rs` — the context menus of the release build's modules (tests below).
- `app/tauri/src/commands.rs` — `context_menu` and its test; `app/tauri/src/lib.rs` — the handler, after the last
  command plan 02 added; `app/tauri/build.rs` — `"context_menu"` at the same place;
  `app/tauri/capabilities/default.json` — `"allow-context-menu"` at the same place.
- `app/ui/src/ipc/commands.ts` — `contextMenu: 'context_menu'` (alphabetical, as the table keeps them);
  `app/ui/src/ipc/index.ts` — `contextMenu`; `app/ui/src/ipc/index.test.ts` — its test.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated; it does not change (no new type).

## Produces

```rust
// crates/engine/src/panels.rs
impl Panel {
    /// Where a right-click on `entry` lands: `Background` for `None` and for the parent row, `Selection` whenever
    /// something is selected (the actions act on the whole selection), else `Entry`; `UnknownEntry` for an id the
    /// panel does not list.
    pub(crate) fn context_place(&self, entry: Option<EntryId>) -> Result<ContextPlace, CommandError>;
}

// crates/engine/src/menus.rs
/// Under the lock: refuses a stale entry (`UnknownEntry`) before anything changes; moves the cursor of `panel` to
/// `entry` when one is given (the parent row too), the selection untouched, and queues `PanelChanged`; makes `panel`
/// active when it is not and queues `ActivePanelChanged`; runs 02/02's availability check (so `MenuChanged` follows
/// when the menu's enabled items change); then answers `context_menu(&registry.described(), place,
/// &state.keys.merged.bindings, availability of panel)`. After shutdown it answers an empty list and changes nothing.
pub(crate) fn context_menu_of(inner: &Arc<Inner>, panel: PanelId, entry: Option<EntryId>)
    -> Result<Vec<MenuItem>, CommandError>;

// crates/engine/src/engine.rs
impl Engine {
    /// The right-click menu of `entry` in `panel` (`None`: the panel's background). The cursor moves to the entry and
    /// the panel becomes the active one, so a chosen item runs, as its key would, on what the menu was opened on; the
    /// selection never changes. `UnknownEntry` for a stale entry.
    pub fn context_menu(&self, panel: PanelId, entry: Option<EntryId>) -> Result<Vec<MenuItem>, CommandError>;
}
```

```rust
// app/tauri/src/commands.rs
/// The context menu of `entry` (`None`: the background) in `panel`; the cursor moves to it first.
#[tauri::command(async)]
pub(crate) fn context_menu(
    engine: State<'_, Engine>,
    panel: PanelId,
    entry: Option<EntryId>,
) -> Result<Vec<MenuItem>, Refusal> {
    engine.context_menu(panel, entry).map_err(|error| error.refusal())
}
```

```ts
// app/ui/src/ipc/index.ts
/** The context menu of `entry` (`null`: the panel's background); the core moves the cursor to it first. */
export const contextMenu = (panel: PanelId, entry: EntryId | null): Promise<MenuItem[]> =>
  call('contextMenu', { entry, panel });
```

Wire: `invoke('context_menu', { entry: 7, panel: 'left' })` or `{ entry: null, panel: 'left' }` → an array of
`MenuItem` (`{ "kind": "command", "command": { "kind": "run-action", "action": "file-operations.copy" }, "title":
…, "chord": { "key": "F5", "modifiers": [] }, "enabled": true, "checked": null }`, `{ "kind": "separator" }`).

- The availability is the panel's own after the cursor moved: `Availability { cursor: target.cursor.is_some(),
  selection: target.cursor.is_some() || !target.selected.is_empty() }`, computed the way 02/02 computes it for the
  active panel (the panel is the active one by then, so it is the same value).
- Activating the panel matters because every command a menu item runs (`runCommand`, 02/03) acts on the active panel:
  a right-click on the inactive panel must not run its item on the other one.
- The order of the lists is 02/01's rule: the menus in `MenuId` order, within a menu its groups in order, a separator
  between groups and between menus, never a leading, trailing or doubled one.

## Tests

- `crates/engine/src/panels.rs` (a panel listed with `a.txt`, `b.txt` and, below the root, `..`), negative:
  `a_stale_entry_has_no_context_place` (`UnknownEntry`), `the_parent_row_is_the_background`; positive:
  `no_entry_is_the_background`, `an_entry_not_selected_is_an_entry`, `a_selected_entry_is_the_selection`,
  `an_unselected_entry_beside_a_selection_is_the_selection`.
- `crates/engine/tests/support/mod.rs`: `menu_module()` — a module `demo` (dictionary in a string literal) with
  `demo.peek` (`Applies::Entry`, `menu: Some(MenuPlace { menu: MenuId::File, group: 2, order: 0 })`, `context:
  vec![ContextPlace::Entry, ContextPlace::Selection]`, default key F3), `demo.make` (`Applies::Anywhere`, `menu:
  Some(MenuPlace { menu: MenuId::File, group: 1, order: 0 })`, `context: vec![ContextPlace::Background]`, no key) and
  `demo.inspect` (`Applies::Entry`, `menu: Some(MenuPlace { menu: MenuId::File, group: 1, order: 1 })`, `context:
  vec![ContextPlace::Background]`, no key: an item the background shows greyed without a cursor).
- `crates/engine/tests/context_menu.rs` (`TREE`: `home/a.txt`, `home/b.txt`, `home/docs/`; both panels at `home`;
  `menu_module()` registered; the items compared by their commands, `separator` written as such), negative:
  `a_stale_entry_is_refused_and_nothing_moves` (an id of the old listing after `open` of `docs` → `UnknownEntry`, no
  `PanelChanged`, no `ActivePanelChanged`), `an_unselected_row_beside_a_selection_gets_the_selections_menu` (`a.txt`
  selected, the menu of `b.txt` → `[run-action demo.peek]`, one
  row still selected), `the_selection_never_changes` (select `a.txt` and `b.txt`, then the menu of
  `b.txt` → the snapshot's `selected` is still 2, the `PanelChanged` holds both rows selected),
  `an_entry_action_is_greyed_without_a_cursor` (the right panel opened on the empty `docs`, whose only row is the
  parent row, so the target has no cursor entry: the menu of `None` → `demo.inspect` with `enabled: false`, `demo.make`
  with `enabled: true`), `after_shutdown_the_menu_is_empty`; positive:
  `the_menu_of_an_entry_lists_its_place_in_menu_order` (`a.txt` → `[open, separator, run-action demo.peek]`, the chord
  of `demo.peek` is F3, both enabled), `the_menu_of_a_selected_entry_is_the_selections` (`a.txt` selected →
  `[run-action demo.peek]`), `the_menu_of_the_background_lists_the_background_commands` (`None` with the cursor on
  `a.txt` → `[run-action demo.make, run-action demo.inspect, separator, select-by-mask add, select-by-mask remove]`, all
  enabled), `the_parent_row_gives_the_background_menu` (after `open` of `docs`, the
  parent row → the same list as `None`), `the_cursor_moves_to_the_entry_first` (cursor on `a.txt`, the menu of
  `b.txt` → a `PanelChanged` with the cursor on `b.txt` arrives before the command returns),
  `a_right_click_on_the_other_panel_makes_it_active` (left active, the menu of `a.txt` on the right → an
  `ActivePanelChanged { panel: Right }`; the snapshot's `active` is right).
- `crates/e2e/tests/menu.rs` (the release build's modules, classic preset; the negative first in its `negative`
  block): `the_context_menu_of_an_entry` (`[open, separator, copy, move, rename, copy-as, separator, trash, delete]`;
  the chords Enter, F5, F6, ⇧F6, ⇧F5, F8, ⇧F8: the first chord the keymap binds to each, a plain one included, since
  only the native menu leaves a plain chord out), `the_context_menu_of_the_selection` (`[copy, move, rename, copy-as,
  separator, trash, delete]`), `the_context_menu_of_the_background` (`[make-folder, make-file, separator,
  select-by-mask add, select-by-mask remove]`) are positive; `the_background_menu_lists_no_entry_command` (on an
  empty folder: no `open`, no `copy`, no `trash`) is negative.
- `app/tauri/src/commands.rs`, negative `context_menu_refuses_a_stale_entry` (`unknown-entry`); positive
  `context_menu_answers_the_items_of_the_cursor_entry` (a ready snapshot's first file → `Ok`, the first item is
  `open`).
- `app/ui/src/ipc/index.test.ts`, positive `sends context_menu with the panel and the entry` (`{ entry: 3, panel:
  LEFT }`), `sends context_menu with a null entry for the background` (`{ entry: null, panel: RIGHT }`).

## Checks

- `cargo nextest run -p commander-engine`, `cargo nextest run -p commander-e2e --test menu`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` (the file must not change), then
  `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc` (in `app/ui`), `npm run lint:ts`, `npx knip` (the new `contextMenu` is used by its test
  only until 03/02: if knip reports it, 03/02's caller is brought into this step instead of silencing knip)

## Docs

- `docs/architecture/README.md`: "Events and commands" — `context_menu` (`panel`, `entry` or `null`): it moves the
  cursor, makes the panel active and answers the items; the count of commands; "Menus" — the context menu is built by
  the core from the `context` places with the same `MenuItem` data, the place chosen by the engine (entry, selection,
  background), the selection never changed.
- `docs/architecture/modules.md`: an action's `context` places, and that the right-click acts on the active panel.

## Commit

`feat(engine): the context menu of an entry, the selection or the background`

## Pre-flight

- The command is the twenty-fifth (19 + 01/06's two + 02/03's, 02/04's and 02/05's one each + this one).
- `contextMenu` in `ipc/index.ts` has no caller but its test until 03/02; knip runs at `pre-push`, not at commit, so
  the export stays and 03/02 uses it (nothing is silenced).
- `MenuChanged` after the moved cursor goes out from `send_events` (02/02's check): `context_menu_of` needs no call of
  its own.
