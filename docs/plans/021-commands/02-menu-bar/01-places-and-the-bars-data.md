# 021/02/01 — Places and the bar's data

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, modules, testing

Every command learns where it sits: `MenuPlace` (a menu of the closed `MenuId`, a group, an order) and the
right-click places `ContextPlace`, on the actions (`ActionDescriptor.menu`, `.context`) and on the core's commands.
The core lays out the menu bar and a context menu as pure functions of the described commands, the merged keymap and
what the active panel allows (`Availability`), with the system's own items at fixed places. Nothing crosses the IPC
yet: the engine puts the bar in the snapshot in 02/02. The design: [`../00-design.md`](../00-design.md),
"Implementation", "The core: menus and the palette" (`menu.rs` but the native shapes), "The core: settings, the
descriptor…" (`ActionDescriptor`), "The modules" (the places of `file-operations` and of the core's commands),
"Dictionary keys" (`core.menu.*`); "Design", "The menu bar" (the menus laid down); agent's calls 3, 4, 17.

## Consumes

01/02: `KeyCommand`, `KeyBinding`, `CoreCommand { id, command, name, description, applies }`, `core_commands`,
`Described { command, title, description, applies }`, `CoreCommand::described`. 01/03: `Registry::described`. As
built: `Applies`, `Target::applies` (the rule `Availability::allows` copies), `ActionDescriptor { id, applies,
default_keys }` and every literal of it (`crates/core/src/{module.rs, module_texts.rs}`,
`crates/testing/src/harness.rs`, `crates/engine/src/{dictionary.rs, settings.rs, testing.rs}`,
`crates/engine/tests/support/mod.rs`, `modules/file-operations/src/actions.rs` (`ACTIONS`, `descriptors`),
`modules/demo/src/lib.rs`), `Text`, `TextKey::as_str`.

## Files

- `crates/core/src/menu.rs` (new) — `MenuId`, `MenuPlace`, `ContextPlace`, `SystemItem`, `MenuItem`, `Menu`,
  `MenuBar`, `Availability`, `menu_bar`, `context_menu`; tests.
- `crates/core/src/commands.rs` — `CoreCommand` and `Described` gain `menu` and `context`; the core's places.
- `crates/core/src/module.rs` — `ActionDescriptor.menu`, `.context`; every literal in the crate's tests.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `MENU_APP` … `MENU_HELP`, `MENU_USER_COMMANDS`.
- `crates/core/src/lib.rs` — `mod menu;`, `pub use menu::{Availability, ContextPlace, Menu, MenuBar, MenuId,
  MenuItem, MenuPlace, SystemItem, context_menu, menu_bar}`.
- `crates/engine/src/registry.rs` — `described()` carries each action's `menu` and `context`.
- Every other `ActionDescriptor { … }` literal (the files above) — `menu: None, context: Vec::new()`.
- `modules/file-operations/src/actions.rs` — `ACTIONS` gains each action's place and contexts; `descriptors` sets
  them; tests.
- `modules/demo/src/lib.rs` — no place (`menu: None`, `context: Vec::new()`).

## Produces

```rust
// crates/core/src/menu.rs (new)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum MenuId { App, File, Edit, Selection, Commands, View, Go, Window, Help }

/// Where a command sits: its menu, its group (a separator between groups) and its order in the group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MenuPlace { pub menu: MenuId, pub group: u8, pub order: u8 }

/// Where a right-click lands. A column header (plan 007) and a zone tab (plan 022) are added by their plans.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ContextPlace { Entry, Selection, Background }

/// An item of the system's own, worded and acted by macOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SystemItem {
    About, Services, Hide, HideOthers, ShowAll, Quit, Undo, Redo, Cut, Copy, Paste, SelectAll, Minimise, Zoom,
    BringAllToFront, EnterFullScreen,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum MenuItem {
    /// `chord`: the first chord the keymap binds to the command; `checked`: `Some` for a toggle.
    /// {"kind":"command","command":{"kind":"open"},"title":{…},"chord":{…}|null,"enabled":true,"checked":null}
    Command { command: KeyCommand, title: Text, chord: Option<KeyChord>, enabled: bool, checked: Option<bool> },
    Submenu { title: Text, items: Vec<MenuItem> },        // {"kind":"submenu","title":{…},"items":[…]}
    Separator,                                            // {"kind":"separator"}
    System { item: SystemItem },                          // {"kind":"system","item":"hide-others"}
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Menu { pub id: MenuId, pub title: Text, pub items: Vec<MenuItem> }

/// The menu bar, and the user menu (F2), built by the engine from the commands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MenuBar { pub menus: Vec<Menu>, pub user: Vec<MenuItem> }

/// What the active panel allows now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Availability {
    /// The cursor is on an entry (not the parent row).
    pub cursor: bool,
    /// Something is selected.
    pub selection: bool,
}
impl Availability {
    /// `Anywhere` always; `Entry` with a cursor; `Selection` with a cursor or a selection (`Target::applies`'s rule).
    pub fn allows(self, applies: Applies) -> bool;
}

/// Pure: the bar (layout below); `user` is the user menu, copied into `MenuBar.user`.
pub fn menu_bar(commands: &[Described], user: &[MenuItem], keymap: &[KeyBinding], at: Availability,
    checked: &dyn Fn(&KeyCommand) -> Option<bool>) -> MenuBar;

/// Pure: the context menu of `place`: the commands whose `context` holds it, those with a menu place first in menu
/// order (`MenuId`, group, order, then title key), those without one after by title key; a separator where the
/// menu or the group changes; `checked: None`.
pub fn context_menu(commands: &[Described], place: ContextPlace, keymap: &[KeyBinding], at: Availability)
    -> Vec<MenuItem>;

// crates/core/src/commands.rs
pub struct CoreCommand { /* id, command, name, description, applies, then: */
    pub menu: Option<MenuPlace>, pub context: Vec<ContextPlace> }
pub struct Described { /* command, title, description, applies, then: */
    pub menu: Option<MenuPlace>, pub context: Vec<ContextPlace> }

// crates/core/src/module.rs
pub struct ActionDescriptor {
    pub id: ActionId, pub applies: Applies, pub default_keys: Vec<KeyChord>,
    /// Its place in the menu bar; `None` keeps it out of the bar (the palette still lists it).
    pub menu: Option<MenuPlace>,
    /// The right-click menus it is in.
    pub context: Vec<ContextPlace>,
}
```

**The layout of `menu_bar`.** For each `MenuId` in order, the menu `core.menu.<id>` holds, in this order:

1. the system items that lead it — App: About; Edit: Undo, Redo, —, Cut, Copy, Paste, Select all;
2. its commands: those whose `menu.menu` is the menu, by group, each group by `order` then title key, a separator
   between groups; for Commands, then the submenu `core.menu.user-commands` holding `user` when `user` is not empty
   (a group of its own);
3. the system items that end it — App: Services, —, Hide, Hide others, Show all, —, Quit; View: Enter full screen;
   Window: Minimise, Zoom, —, Bring all to front.

A separator stands between two non-empty parts; there is never a separator first, last or twice in a row. A menu with
no command and no system item is left out. A `Command` item: `title` the described title, `chord` the first binding of
`keymap` whose command is the item's, `enabled` = `at.allows(applies)`, `checked` = `checked(&command)`.

**The places.** The core's commands: App group 1: `open-settings` (0); File group 0: `open` (0); Selection group 0:
`toggle-select` (0); group 1: `select-by-mask` (0), `unselect-by-mask` (1); Commands group 0: `open-palette` (0),
`user-menu` (1); View group 0: `toggle-button-bar` (0); Go group 0: `open-parent` (0), `switch-panel` (1); Help
group 0: `show-keys` (0); the cursor moves, `show-menu`, `context-menu` and `quit` have none. Contexts: `open` in
`Entry`; `select-by-mask` and `unselect-by-mask` in `Background`.
`file-operations`: File group 1: `make-folder` (0), `make-file` (1); group 3: `copy` (0), `move` (1), `rename` (2),
`copy-as` (3); group 6: `trash` (0), `delete` (1). Contexts: `copy`, `copy-as`, `move`, `rename`, `trash`, `delete`
in `Entry` and `Selection`; `make-folder`, `make-file` in `Background`. `demo`: none.

**Dictionary keys**: `core.menu.app` Childhood Commander, `core.menu.file` File, `core.menu.edit` Edit,
`core.menu.selection` Selection, `core.menu.commands` Commands, `core.menu.view` View, `core.menu.go` Go,
`core.menu.window` Window, `core.menu.help` Help, `core.menu.user-commands` User commands.

## Tests

- `crates/core/src/menu.rs`, `mod tests`:
  - negative: `a_menu_without_commands_or_system_items_is_left_out` (Selection with no command → absent),
    `an_entry_command_is_greyed_without_a_cursor`, `a_selection_command_is_greyed_without_a_cursor_or_a_selection`,
    `no_separator_is_first_last_or_doubled` (over every menu of a bar with empty groups),
    `an_unbound_command_has_no_chord`, `an_empty_user_menu_adds_no_submenu`,
    `a_command_without_the_place_is_not_in_the_context_menu`.
  - positive: `the_menus_follow_the_order_of_menu_id`, `the_app_menu_puts_settings_between_about_and_services`,
    `the_edit_menu_starts_with_the_systems_items`, `groups_are_separated_and_ordered`,
    `ties_in_a_group_go_by_title_key`, `the_chord_is_the_first_the_keymap_binds`,
    `a_selection_command_is_enabled_by_the_cursor_alone`, `checked_comes_from_the_callback`,
    `the_user_menu_is_a_submenu_of_commands`, `the_window_menu_is_the_systems`,
    `the_context_menu_follows_the_menu_order_with_separators`, `menu_items_are_tagged_on_the_wire` (the four forms
    above).
- `crates/core/src/commands.rs`: positive `the_core_commands_have_the_designs_places`.
- `modules/file-operations/src/actions.rs`: negative `no_two_actions_share_a_place`; positive
  `the_places_are_the_designs` (the eight places and contexts), `make_folder_and_make_file_are_in_the_background_menu`.
- `crates/engine/src/registry.rs`: positive `described_carries_the_actions_places`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-module-file-operations
  -p commander-module-demo -p commander-testing`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run test:e2e:core` (nothing changes: the bar is not sent yet)

## Docs

`docs/architecture/modules.md`: an action declares its menu place and its context places (with the closed `MenuId`
and `ContextPlace`), the template's `ActionDescriptor` literal. The architecture's "Menus" paragraph comes with 02/02,
where the bar reaches the UI.

## Commit

`feat(core): menu places and the layout of the menu bar`
