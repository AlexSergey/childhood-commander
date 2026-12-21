# 010/07/04 — The favourites picker

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control, e2e,
app, ui, docs

The second view of the one list: the favourites picker (`⌘B`), its folders picked by their letter or by typing, a
group entered, and the list edited in it (decision 8): rename, letter, move, group, remove. The design:
[`../00-design.md`](../00-design.md), "Favourites as tabs" (one list, two views), "Pickers" (the lists, the letters),
"Commands" (`show-favourites`), "The keys", "The UI" (`use-picker.ts`); decision 8; agent's calls 7, 9 and 11.

**After this step** the favourites are reached from the keyboard alone, and edited where they are listed.

## Consumes

- 07/02: `Favourites::{items, favourite, name_of, is_group}`, `FavouriteItem`, `Favourite`.
- 07/03: `State.navigation.{favourites, favourites_read_only}`, `navigation/favourites.rs` (`view_of`, `update`),
  `Engine::{open_favourite, edit_favourites, favourite_menu}`, `FavouriteEdit`, `FavouriteId`, `FavouritesChanged`,
  the UI's `editFavourites`, `favouriteMenu`, `openFavourite`.
- 05/01: `PickerKind::Favourites`, `PickerRequest::{Open, Typed, Enter, Pick, Close}`, `PickerView` (its `group`,
  `editable`), `PickerItemView`, `PickerItemKind::{Folder, Both, Group}`, `PlaceState::{Here, ZoneAbsent}`,
  `PickTarget`, `PickerItemId`, `PICKER_ITEMS`, `Engine::picker`, `NavigationState.picker` (`OpenPicker`),
  `KeyCommand::ShowPicker { list, panel }` and its `CoreCall::ShowPicker` (any list plays), `PickerChanged`,
  `CommandError::{NoPicker, UnknownPickerItem}`, the letter rule of `Typed`, the writer of an item's `detail` (`~/…`,
  `STICK/…`), the text `core.picker.favourites`.
- 05/02: the kit's `Picker`, `PickerModel`, `use-picker.ts`.
- 05/03: `read_window`'s `picker`, the `pick` tool, `Step::Pick`.

## Files

- `crates/core/src/picker.rs` (`PickerItemView.favourite`), `keymap.rs` (nothing new: `ShowPicker`), `commands.rs`
  (the row `show-favourites`), `texts.rs`, `locales/en.json`.
- `crates/engine/src/navigation/pickers.rs` (the favourites' list, `Enter`, `Pick` of a group, the rebuild after an
  edit), `navigation/favourites.rs` (the picker rebuilt in `update`), `crates/engine/tests/it/` (the file of 05/01's
  picker tests, or `favourites.rs`).
- `modules/hotkeys/src/presets.rs` (⌘B in both presets) and its tests.
- `app/tauri/tests/bindings.rs`, `app/ui/src/ipc/bindings.generated.ts` (regenerated).
- `app/ui/src/logic/use-picker.ts` and its test, `logic/models.ts` (`PickerModel.edits`), the kit's `Picker`
  (`themes/modern/picker.tsx` as 05/02 names it) and its test, `test/plain-kit/index.tsx`, `ipc/mock.ts`,
  `e2e/core-mock.ts`, `app/ui/src/locales/en.json`.
- `crates/e2e/tests/it/agent/acts.rs`, `crates/e2e/tests/it/lines/mod.rs` (`picker-changed`'s items of a favourites
  list: a group shown as `<name>(group)`); goldens of the menu bar and the keymaps.

## Produces

```rust
// crates/core/src/picker.rs, PickerItemView (05/01's), gains
    /// The favourite (or group) the item is, for the edits; `None` in the other lists.
    pub favourite: Option<FavouriteId>,
```

| `KeyCommand` | id | Applies | Menu place | Classic | Mac |
| --- | --- | --- | --- | --- | --- |
| `ShowPicker { list: Favourites, panel: None }` | `show-favourites` | Anywhere | Go 4, 0 | ⌘B | ⌘B |

The row comes after `add-favourite-both` (07/03) in `core_commands()` and in the presets.

**The list** (`navigation/pickers.rs`, `kind: Favourites`):

- The top level in order; a group entered by `Enter { group }` (or by `Pick` of a group's item, which enters it: gap
  07-11) lists its folders, and `PickerView.group` is its name; `Enter { group: None }` goes back.
- An item: `kind` `Folder`, `Both` or `Group`; `label` `core.picker.name` (`{name}`); `detail` the folder as 05/01
  writes one, a both-panels one's two details joined by ` · ` (left first), `None` for a group; `letter` as kept;
  `state` `Here`, or `ZoneAbsent` while 07/03's `available` is false; `current` for the folder the panel shows (as
  `PanelView.favourite`, at any level); `favourite: Some(id)`.
- `editable`: `!favourites_read_only`.
- A typed letter picks at the shown level (05/01's rule); a `Pick` opens by `Engine::open_favourite(panel, id, target)`
  (a both-panels one sets both); a `ZoneAbsent` item is refused with its reason, as 05/01 refuses one.
- `update` (07/03) rebuilds an open favourites picker after every change, keeps the group shown when it still exists
  (else the top level) and queues `PickerChanged`; the highlight is the UI's.

**The edits in the picker** (`use-picker.ts`, on the highlighted row's `favourite`; the picker holds the keys while it
is open, as it holds the letters). In the favourites picker a key means the same whether or not the list may be
written: in a read-only list an edit key is sent all the same and refused with the read-only notice, never taken as a
letter's ⌘-pick (fix round 1); a lettered favourite opens in the other panel by ⌘Enter on its row. The drag, the
right-click and the hint are offered only while `editable`:

| Key | Edit |
| --- | --- |
| ⌘R | `Rename` (the name dialog of 07/03) |
| ⌘⌫ | `Remove` (asks nothing) |
| ⌃⌘ and a letter / ⌃⌘⌫ | `SetLetter` with it / with none |
| ⌥⌘↑ / ⌥⌘↓ | `Move` one place up / down in its level |
| ⌥⌘← | `Move` an item of a group to the top level, after its group |
| ⇧⌘N | `NewGroup` |
| a row dropped on a group's row | `Move` into that group, at its end |
| right-click on a row | `favourite_menu(panel, id)` popped at the point |
| Escape in a group | `Enter { group: None }`: back to the top level (at the top level it closes, as 05/02) |

The kit's `Picker` shows, while `editable`, one line of hints under the rows (`ui.picker.favourites-hint`); a refused
edit's words come as any refusal does (the notice). These keys are the picker's own, as ↑, ↓ and Enter are, not
commands of the keymap (gap 07-12). The picker's title names a group entered (`core.picker.favourites-group`,
"Favourites › {group}"), drawn above the typed text.

| Key | English |
| --- | --- |
| `core.command.show-favourites.name` / `.description` | Favourites… / Lists the favourite folders; a letter opens one. |
| `ui.picker.favourites-hint` | ⌘R rename · ⌘⌫ remove · ⌃⌘ letter · ⌥⌘↑↓ move · ⇧⌘N new group |

## Tests

`crates/engine/tests/it/…` (with 05/01's picker tests), negative:

- `a_favourite_not_available_is_refused_with_its_reason`
- `a_read_only_list_is_not_editable`
- `a_letter_after_typing_filters_the_favourites`
- `a_removed_group_shown_goes_back_to_the_top_level`

Positive:

- `the_favourites_picker_lists_the_top_level_with_letters`
- `a_letter_opens_its_favourite`, `a_letter_with_command_opens_it_in_the_other_panel`
- `picking_a_group_enters_it`, `back_from_a_group_is_the_top_level`
- `the_picker_follows_an_edit`
- `a_both_panels_item_details_both_folders`

`modules/hotkeys`: ⌘B for `show-favourites` in both presets.

Vitest `app/ui/src/logic/use-picker.test.tsx`: negative `no_edit_while_the_list_is_read_only`,
`no_edit_on_a_row_without_a_favourite`; positive one test per key of the table, the drop on a group, the right-click.
The kit's `Picker` test: the hints line only while editable.

`crates/e2e/tests/it/agent/acts.rs`: positive `pick_opens_a_favourite` (`run_command show-favourites`, then `pick` by
its label).

## Checks

- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then without it
- `cargo nextest run -p commander-core -p commander-engine -p commander-module-hotkeys -p commander-control
  -p commander-app`
- `UPDATE_GOLDEN=1 npm run test:e2e:core` (the Go menu, the keymaps; every change read), then `npm run test:e2e:core`
- `npm run test:ui`, `npm run lint`, `npm run knip`, `npm run test:e2e:ui`

## Docs

- `docs/architecture/README.md`: the favourites picker is the list's second view, edited in place. The rest is 08/02's.

## Commit

`feat(engine): the favourites picker, edited where it lists them`

## Pre-flight

- The picker's wire form is 05/01's (ruling C11): this step fills the favourites' list and adds one field,
  `PickerItemView.favourite`; it re-creates no type. `ShowPicker`'s field is `list` (ruling C10).
- The edit keys are the picker's own while it is open, as ↑, ↓ and Enter are (gap 07-12): the keymap is paused, so
  `⌘R`, `⌘⌫`, `⌥⌘↓` and `⌥⌘←` do not reach rename, trash, mirror or open-in-other meanwhile. Every edit goes through
  07/03's `edit_favourites`, which writes `favourites.json` alone.
- An agent may pick a favourite (`pick`) but never edit one: the edits are no core command and no tool.
