//! The menu bar and the context menus: where each command sits, and the pure functions that lay them out.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::commands::Described;
use crate::disks::ZoneAct;
use crate::favourites::FavouriteId;
use crate::ids::{PanelId, ZoneId};
use crate::keymap::{KeyBinding, KeyChord, KeyCommand};
use crate::module::Applies;
use crate::text::Text;
use crate::texts::{self, CoreKey, core_text};

/// A menu of the bar, in the order the bar shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum MenuId {
    /// The app's own menu: about, settings, services, hide, quit.
    App,
    /// Files and folders.
    File,
    /// Editing text.
    Edit,
    /// Selecting entries.
    Selection,
    /// The commands: the palette, the user menu.
    Commands,
    /// What the window shows.
    View,
    /// Going to other places.
    Go,
    /// The window's own commands.
    Window,
    /// Help.
    Help,
}

impl MenuId {
    /// Every menu, in the bar's order.
    const ALL: [Self; 9] = [
        Self::App,
        Self::File,
        Self::Edit,
        Self::Selection,
        Self::Commands,
        Self::View,
        Self::Go,
        Self::Window,
        Self::Help,
    ];

    /// The menu's title.
    pub fn title(self) -> Text {
        core_text(self.title_key())
    }

    fn title_key(self) -> CoreKey {
        match self {
            Self::App => texts::MENU_APP,
            Self::File => texts::MENU_FILE,
            Self::Edit => texts::MENU_EDIT,
            Self::Selection => texts::MENU_SELECTION,
            Self::Commands => texts::MENU_COMMANDS,
            Self::View => texts::MENU_VIEW,
            Self::Go => texts::MENU_GO,
            Self::Window => texts::MENU_WINDOW,
            Self::Help => texts::MENU_HELP,
        }
    }
}

/// Where a command sits: its menu, its group (a separator between groups) and its order in the group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MenuPlace {
    /// The menu.
    pub menu: MenuId,
    /// The group in the menu.
    pub group: u8,
    /// The order in the group.
    pub order: u8,
}

impl MenuPlace {
    /// The place `order` in `group` of `menu`.
    pub const fn new(menu: MenuId, group: u8, order: u8) -> Self {
        Self { menu, group, order }
    }
}

/// Where a right-click lands. A column header (plan 018) is added by its plan; the menu of a zone's tab is `zone_menu`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ContextPlace {
    /// An entry that is not in the selection.
    Entry,
    /// An entry of the selection.
    Selection,
    /// The empty part of a panel.
    Background,
}

/// An item of the system's own, worded and acted by macOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SystemItem {
    /// About the app.
    About,
    /// The Services submenu.
    Services,
    /// Hides the app.
    Hide,
    /// Hides the other apps.
    HideOthers,
    /// Shows every app.
    ShowAll,
    /// Quits the app.
    Quit,
    /// Undoes in a text field.
    Undo,
    /// Redoes in a text field.
    Redo,
    /// Cuts text.
    Cut,
    /// Copies text.
    Copy,
    /// Pastes text.
    Paste,
    /// Selects all text.
    SelectAll,
    /// Minimises the window.
    Minimise,
    /// Zooms the window.
    Zoom,
    /// Brings every window of the app forward.
    BringAllToFront,
    /// Enters or leaves full screen.
    EnterFullScreen,
}

/// An item of a menu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum MenuItem {
    /// A command. `chord`: the first chord the keymap binds to it; `checked`: `Some` for a toggle.
    Command {
        /// The command it runs.
        command: KeyCommand,
        /// Its title.
        title: Text,
        /// Its first chord.
        chord: Option<KeyChord>,
        /// Whether the active panel allows it now.
        enabled: bool,
        /// Whether a toggle is on.
        checked: Option<bool>,
    },
    /// A submenu.
    Submenu {
        /// Its title.
        title: Text,
        /// Its items.
        items: Vec<MenuItem>,
    },
    /// A line between groups.
    Separator,
    /// An item of the system's own.
    System {
        /// Which.
        item: SystemItem,
    },
    /// An act on a zone, in the menu of its tab: a command of the keymap cannot name a zone of this session.
    ZoneAct {
        /// The act.
        act: ZoneAct,
        /// The zone it is done to.
        zone: ZoneId,
        /// Its title.
        title: Text,
        /// Whether it can be asked now.
        enabled: bool,
    },
    /// An act on a favourite, in the menu of its tab: a command of the keymap cannot name a favourite.
    Favourite {
        /// The act.
        act: FavouriteAct,
        /// The panel whose tab row the menu was opened in: the native popup's choice comes back without one.
        panel: PanelId,
        /// The favourite it is done to.
        favourite: FavouriteId,
        /// Its title.
        title: Text,
        /// Whether it can be done now.
        enabled: bool,
    },
}

/// What a favourite's menu item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum FavouriteAct {
    /// Opens it in the panel (a group's folder).
    Open,
    /// Opens it in the other panel.
    OpenInOther,
    /// Asks its new name.
    Rename,
    /// Removes it.
    Remove,
}

/// A menu of the bar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Menu {
    /// Which.
    pub id: MenuId,
    /// Its title.
    pub title: Text,
    /// Its items.
    pub items: Vec<MenuItem>,
}

/// The menu bar, and the user menu (F2), built by the engine from the commands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MenuBar {
    /// The menus, in the bar's order; a menu with nothing in it is left out.
    pub menus: Vec<Menu>,
    /// The user menu.
    pub user: Vec<MenuItem>,
}

/// An item of a menu as the UI sends it to the shell, every `Text` resolved (`set_menu`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum NativeItem {
    /// A command.
    Command {
        /// The UI's handle, echoed in `MenuActivated`.
        id: String,
        /// Its title.
        title: String,
        /// Its first chord; the shell makes it the key equivalent unless it types into a field.
        chord: Option<KeyChord>,
        /// Whether it can run now.
        enabled: bool,
        /// `Some` for a toggle: whether it is on.
        checked: Option<bool>,
    },
    /// A submenu.
    Submenu {
        /// Its title.
        title: String,
        /// Its items.
        items: Vec<NativeItem>,
    },
    /// A line between groups.
    Separator,
    /// An item of the system's own.
    System {
        /// Which.
        item: SystemItem,
    },
}

/// A menu of the bar as the UI sends it to the shell.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NativeMenu {
    /// Which.
    pub id: MenuId,
    /// Its title (the app's menu shows the app's name whatever it says).
    pub title: String,
    /// Its items.
    pub items: Vec<NativeItem>,
}

/// The menu bar as the UI sends it to the shell, every `Text` resolved in the current locale.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NativeMenuBar {
    /// The menus, in the bar's order.
    pub menus: Vec<NativeMenu>,
}

/// What the active panel allows now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Availability {
    /// The cursor is on an entry (not the parent row).
    pub cursor: bool,
    /// Something is selected.
    pub selection: bool,
}

impl Availability {
    /// `Anywhere` always; `Entry` with a cursor; `Selection` with a cursor or a selection. `Target::applies` asks it.
    pub fn allows(self, applies: Applies) -> bool {
        match applies {
            Applies::Anywhere => true,
            Applies::Entry => self.cursor,
            Applies::Selection => self.cursor || self.selection,
        }
    }
}

/// Pure: the bar; `user` is the user menu, copied into `MenuBar.user`. The menus hold the system's leading items,
/// the commands by group, then the system's closing items; `checked` tells a toggle's state.
pub fn menu_bar(
    commands: &[Described],
    user: &[MenuItem],
    keymap: &[KeyBinding],
    at: Availability,
    checked: &dyn Fn(&KeyCommand) -> Option<bool>,
) -> MenuBar {
    let menus = MenuId::ALL
        .iter()
        .filter_map(|&id| {
            let mut parts = system_parts(id, Side::Leading);
            parts.extend(command_groups(commands, id, keymap, at, checked));
            if id == MenuId::Commands && !user.is_empty() {
                let title = core_text(texts::MENU_USER_COMMANDS);
                parts.push(vec![MenuItem::Submenu { title, items: user.to_vec() }]);
            }
            parts.extend(system_parts(id, Side::Closing));
            let items = join(parts);
            (!items.is_empty()).then(|| Menu { id, title: id.title(), items })
        })
        .collect();
    MenuBar { menus, user: user.to_vec() }
}

/// Pure: the context menu of `place`: the commands whose `context` holds it, those with a menu place first in menu
/// order (`MenuId`, group, order, then title key), those without one after by title key; a separator where the
/// menu or the group changes; `checked: None`.
pub fn context_menu(
    commands: &[Described],
    place: ContextPlace,
    keymap: &[KeyBinding],
    at: Availability,
) -> Vec<MenuItem> {
    let mut chosen: Vec<&Described> = commands.iter().filter(|command| command.context.contains(&place)).collect();
    chosen.sort_by_key(|command| (command.menu.is_none(), command.menu, command.title.key().as_str()));
    let group_of = |command: &Described| command.menu.map(|place| (place.menu, place.group));
    let mut parts: Vec<Vec<MenuItem>> = Vec::new();
    let mut last = None;
    for command in chosen {
        let group = group_of(command);
        if parts.is_empty() || last != Some(group) {
            parts.push(Vec::new());
        }
        last = Some(group);
        parts.last_mut().into_iter().for_each(|part| part.push(command_item(command, keymap, at, &|_| None)));
    }
    join(parts)
}

/// Pure: the menu of a zone's tab, its acts in the order the zone offers them.
pub fn zone_menu(zone: ZoneId, acts: &[ZoneAct], enabled: bool) -> Vec<MenuItem> {
    acts.iter().map(|&act| MenuItem::ZoneAct { act, zone, title: act.title(), enabled }).collect()
}

/// The commands placed in `id`, one part per group.
fn command_groups(
    commands: &[Described],
    id: MenuId,
    keymap: &[KeyBinding],
    at: Availability,
    checked: &dyn Fn(&KeyCommand) -> Option<bool>,
) -> Vec<Vec<MenuItem>> {
    let mut placed: Vec<(MenuPlace, &Described)> = commands
        .iter()
        .filter_map(|command| command.menu.filter(|place| place.menu == id).map(|place| (place, command)))
        .collect();
    placed.sort_by_key(|(place, command)| (place.group, place.order, command.title.key().as_str()));
    let mut parts: Vec<Vec<MenuItem>> = Vec::new();
    let mut last = None;
    for (place, command) in placed {
        if last != Some(place.group) {
            parts.push(Vec::new());
        }
        last = Some(place.group);
        parts.last_mut().into_iter().for_each(|part| part.push(command_item(command, keymap, at, checked)));
    }
    parts
}

fn command_item(
    command: &Described,
    keymap: &[KeyBinding],
    at: Availability,
    checked: &dyn Fn(&KeyCommand) -> Option<bool>,
) -> MenuItem {
    MenuItem::Command {
        command: command.command.clone(),
        title: command.title.clone(),
        chord: keymap.iter().find(|binding| binding.command == command.command).map(|binding| binding.chord.clone()),
        enabled: at.allows(command.applies),
        checked: checked(&command.command),
    }
}

/// The parts with a separator between two non-empty ones.
fn join(parts: Vec<Vec<MenuItem>>) -> Vec<MenuItem> {
    let mut items = Vec::new();
    for part in parts.into_iter().filter(|part| !part.is_empty()) {
        if !items.is_empty() {
            items.push(MenuItem::Separator);
        }
        items.extend(part);
    }
    items
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Leading,
    Closing,
}

/// The system's items of `id` on one `side` of its commands, grouped as they are shown.
fn system_parts(id: MenuId, side: Side) -> Vec<Vec<MenuItem>> {
    use SystemItem::{
        About, BringAllToFront, Copy, Cut, EnterFullScreen, Hide, HideOthers, Minimise, Paste, Quit, Redo, SelectAll,
        Services, ShowAll, Undo, Zoom,
    };
    let groups: &[&[SystemItem]] = match (id, side) {
        (MenuId::App, Side::Leading) => &[&[About]],
        (MenuId::Edit, Side::Leading) => &[&[Undo, Redo], &[Cut, Copy, Paste, SelectAll]],
        (MenuId::App, Side::Closing) => &[&[Services], &[Hide, HideOthers, ShowAll], &[Quit]],
        (MenuId::View, Side::Closing) => &[&[EnterFullScreen]],
        (MenuId::Window, Side::Closing) => &[&[Minimise, Zoom], &[BringAllToFront]],
        _ => &[],
    };
    groups.iter().map(|group| group.iter().map(|&item| MenuItem::System { item }).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ActionId;
    use crate::keymap::Modifier;

    fn chord(key: &str) -> KeyChord {
        KeyChord::new(key, &[]).unwrap()
    }

    fn bind(key: &str, command: &KeyCommand) -> KeyBinding {
        KeyBinding { chord: chord(key), command: command.clone() }
    }

    fn action(name: &str) -> KeyCommand {
        KeyCommand::RunAction { action: ActionId::parse(&format!("demo.{name}")).unwrap() }
    }

    fn described(name: &str, applies: Applies, menu: Option<MenuPlace>, context: &[ContextPlace]) -> Described {
        let key = |part: &str| crate::text::TextKey::new(&format!("demo.action.{name}.{part}")).unwrap();
        Described {
            command: action(name),
            title: Text::new(key("name")),
            description: Text::new(key("description")),
            applies,
            menu,
            context: context.to_vec(),
            at: crate::KeyContext::Panels,
        }
    }

    fn placed(name: &str, menu: MenuId, group: u8, order: u8) -> Described {
        described(name, Applies::Anywhere, Some(MenuPlace::new(menu, group, order)), &[])
    }

    fn unchecked(_: &KeyCommand) -> Option<bool> {
        None
    }

    const EVERYTHING: Availability = Availability { cursor: true, selection: true };

    fn bar(commands: &[Described]) -> MenuBar {
        menu_bar(commands, &[], &[], EVERYTHING, &unchecked)
    }

    fn menu(bar: &MenuBar, id: MenuId) -> &Menu {
        bar.menus.iter().find(|menu| menu.id == id).unwrap()
    }

    /// The items as a short script: a command's action name, `-` a separator, `>` a submenu, `sys:` a system item.
    fn script(items: &[MenuItem]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item {
                MenuItem::Command { title, .. } => title.key().as_str().split('.').nth(2).unwrap().to_owned(),
                MenuItem::Submenu { title, .. } => format!(">{}", title.key().as_str()),
                MenuItem::Separator => "-".to_owned(),
                MenuItem::System { item } => format!("sys:{}", serde_json::to_value(item).unwrap().as_str().unwrap()),
                MenuItem::ZoneAct { title, .. } | MenuItem::Favourite { title, .. } => title.key().as_str().to_owned(),
            })
            .collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_zone_without_acts_has_an_empty_menu() {
            assert_eq!(zone_menu(ZoneId::new(4), &[], true), Vec::new());
        }

        #[test]
        fn a_menu_without_commands_or_system_items_is_left_out() {
            let bar = bar(&[placed("one", MenuId::File, 0, 0)]);
            assert!(bar.menus.iter().all(|menu| menu.id != MenuId::Selection));
            assert!(bar.menus.iter().any(|menu| menu.id == MenuId::File));
        }

        #[test]
        fn an_entry_command_is_greyed_without_a_cursor() {
            let entry = described("one", Applies::Entry, Some(MenuPlace::new(MenuId::File, 0, 0)), &[]);
            let nothing = Availability { cursor: false, selection: true };
            let bar = menu_bar(&[entry], &[], &[], nothing, &unchecked);
            assert!(matches!(menu(&bar, MenuId::File).items[0], MenuItem::Command { enabled: false, .. }));
        }

        #[test]
        fn a_selection_command_is_greyed_without_a_cursor_or_a_selection() {
            let many = described("one", Applies::Selection, Some(MenuPlace::new(MenuId::File, 0, 0)), &[]);
            let bar = menu_bar(&[many], &[], &[], Availability::default(), &unchecked);
            assert!(matches!(menu(&bar, MenuId::File).items[0], MenuItem::Command { enabled: false, .. }));
        }

        #[test]
        fn no_separator_is_first_last_or_doubled() {
            let commands = [
                placed("a", MenuId::App, 1, 0),
                placed("b", MenuId::Edit, 4, 0),
                placed("c", MenuId::Edit, 9, 0),
                placed("d", MenuId::Window, 2, 0),
                placed("e", MenuId::View, 0, 0),
                placed("f", MenuId::Commands, 0, 0),
                placed("g", MenuId::Commands, 5, 0),
            ];
            let user = [MenuItem::Separator];
            let bar = menu_bar(&commands, &user, &[], EVERYTHING, &unchecked);
            assert_ne!(bar.menus.len(), 0);
            for menu in &bar.menus {
                let items = script(&menu.items);
                assert_ne!(items.first().map(String::as_str), Some("-"), "{:?}", menu.id);
                assert_ne!(items.last().map(String::as_str), Some("-"), "{:?}", menu.id);
                assert!(items.windows(2).all(|pair| pair != ["-", "-"]), "{:?}: {items:?}", menu.id);
            }
        }

        #[test]
        fn an_unbound_command_has_no_chord() {
            let bar = menu_bar(&[placed("one", MenuId::File, 0, 0)], &[], &[], EVERYTHING, &unchecked);
            assert!(matches!(menu(&bar, MenuId::File).items[0], MenuItem::Command { chord: None, .. }));
        }

        #[test]
        fn an_empty_user_menu_adds_no_submenu() {
            let bar = bar(&[placed("one", MenuId::Commands, 0, 0)]);
            assert_eq!(script(&menu(&bar, MenuId::Commands).items), ["one"]);
        }

        #[test]
        fn a_command_without_the_place_is_not_in_the_context_menu() {
            let commands = [
                described("one", Applies::Anywhere, None, &[ContextPlace::Entry]),
                described("two", Applies::Anywhere, None, &[ContextPlace::Background]),
                described("three", Applies::Anywhere, Some(MenuPlace::new(MenuId::File, 0, 0)), &[]),
            ];
            let items = context_menu(&commands, ContextPlace::Selection, &[], EVERYTHING);
            assert_eq!(items.len(), 0);
            let items = context_menu(&commands, ContextPlace::Entry, &[], EVERYTHING);
            assert_eq!(script(&items), ["one"]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_menu_of_a_zone_names_it_in_each_item() {
            let zone = ZoneId::new(4);
            let items = zone_menu(zone, &[ZoneAct::Eject, ZoneAct::Unmount], false);
            let expected = |act: ZoneAct| MenuItem::ZoneAct { act, zone, title: act.title(), enabled: false };
            assert_eq!(items, vec![expected(ZoneAct::Eject), expected(ZoneAct::Unmount)]);
            assert_eq!(script(&items), ["core.zone-act.eject", "core.zone-act.unmount"]);
        }

        #[test]
        fn a_zone_act_serializes_with_its_zone() {
            let item = zone_menu(ZoneId::new(4), &[ZoneAct::Eject], true).remove(0);
            assert_eq!(
                serde_json::to_value(item).unwrap(),
                serde_json::json!({
                    "kind": "zone-act",
                    "act": "eject",
                    "zone": 4,
                    "title": { "key": "core.zone-act.eject", "args": {} },
                    "enabled": true
                })
            );
        }

        #[test]
        fn the_menus_follow_the_order_of_menu_id() {
            let commands: Vec<Described> =
                MenuId::ALL.iter().rev().map(|id| placed(&format!("{id:?}").to_lowercase(), *id, 0, 0)).collect();
            let ids: Vec<MenuId> = bar(&commands).menus.iter().map(|menu| menu.id).collect();
            assert_eq!(ids, MenuId::ALL);
        }

        #[test]
        fn the_app_menu_puts_settings_between_about_and_services() {
            let bar = bar(&[placed("settings", MenuId::App, 1, 0)]);
            let app = menu(&bar, MenuId::App);
            assert_eq!(app.title, core_text(texts::MENU_APP));
            assert_eq!(
                script(&app.items),
                [
                    "sys:about",
                    "-",
                    "settings",
                    "-",
                    "sys:services",
                    "-",
                    "sys:hide",
                    "sys:hide-others",
                    "sys:show-all",
                    "-",
                    "sys:quit"
                ]
            );
        }

        #[test]
        fn the_edit_menu_starts_with_the_systems_items() {
            let bar = bar(&[placed("one", MenuId::Edit, 0, 0)]);
            assert_eq!(
                script(&menu(&bar, MenuId::Edit).items),
                ["sys:undo", "sys:redo", "-", "sys:cut", "sys:copy", "sys:paste", "sys:select-all", "-", "one"]
            );
        }

        #[test]
        fn groups_are_separated_and_ordered() {
            let commands = [
                placed("late", MenuId::File, 3, 0),
                placed("second", MenuId::File, 0, 1),
                placed("first", MenuId::File, 0, 0),
                placed("middle", MenuId::File, 1, 0),
                placed("elsewhere", MenuId::Go, 0, 0),
            ];
            assert_eq!(
                script(&menu(&bar(&commands), MenuId::File).items),
                ["first", "second", "-", "middle", "-", "late"]
            );
        }

        #[test]
        fn ties_in_a_group_go_by_title_key() {
            let commands = [placed("b", MenuId::File, 0, 0), placed("a", MenuId::File, 0, 0)];
            assert_eq!(script(&menu(&bar(&commands), MenuId::File).items), ["a", "b"]);
        }

        #[test]
        fn the_chord_is_the_first_the_keymap_binds() {
            let one = placed("one", MenuId::File, 0, 0);
            let keymap = [bind("F5", &KeyCommand::Open), bind("F3", &one.command), bind("F4", &one.command)];
            let bar = menu_bar(&[one], &[], &keymap, EVERYTHING, &unchecked);
            let MenuItem::Command { chord: first, .. } = &menu(&bar, MenuId::File).items[0] else { unreachable!() };
            assert_eq!(first.as_ref(), Some(&chord("F3")));
        }

        #[test]
        fn a_selection_command_is_enabled_by_the_cursor_alone() {
            let many = described("one", Applies::Selection, Some(MenuPlace::new(MenuId::File, 0, 0)), &[]);
            let cursor_only = Availability { cursor: true, selection: false };
            let bar = menu_bar(&[many], &[], &[], cursor_only, &unchecked);
            assert!(matches!(menu(&bar, MenuId::File).items[0], MenuItem::Command { enabled: true, .. }));
        }

        #[test]
        fn checked_comes_from_the_callback() {
            let toggle = placed("one", MenuId::View, 0, 0);
            let command = toggle.command.clone();
            let on = move |asked: &KeyCommand| (*asked == command).then_some(true);
            let bar = menu_bar(&[toggle], &[], &[], EVERYTHING, &on);
            assert!(matches!(menu(&bar, MenuId::View).items[0], MenuItem::Command { checked: Some(true), .. }));
        }

        #[test]
        fn the_user_menu_is_a_submenu_of_commands() {
            let user = [MenuItem::System { item: SystemItem::About }];
            let commands = [placed("one", MenuId::Commands, 0, 0)];
            let bar = menu_bar(&commands, &user, &[], EVERYTHING, &unchecked);
            let items = &menu(&bar, MenuId::Commands).items;
            assert_eq!(script(items), ["one", "-", ">core.menu.user-commands"]);
            assert!(matches!(&items[2], MenuItem::Submenu { items, .. } if *items == user));
            assert_eq!(bar.user, user);
        }

        #[test]
        fn the_window_menu_is_the_systems() {
            let bar = bar(&[]);
            assert_eq!(
                script(&menu(&bar, MenuId::Window).items),
                ["sys:minimise", "sys:zoom", "-", "sys:bring-all-to-front"]
            );
            assert_eq!(script(&menu(&bar, MenuId::View).items), ["sys:enter-full-screen"]);
        }

        #[test]
        fn the_context_menu_follows_the_menu_order_with_separators() {
            let on = &[ContextPlace::Entry];
            let commands = [
                described("loose-b", Applies::Anywhere, None, on),
                described("go", Applies::Anywhere, Some(MenuPlace::new(MenuId::Go, 0, 0)), on),
                described("file-two", Applies::Anywhere, Some(MenuPlace::new(MenuId::File, 1, 0)), on),
                described("loose-a", Applies::Anywhere, None, on),
                described("file-one", Applies::Anywhere, Some(MenuPlace::new(MenuId::File, 0, 0)), on),
                described("file-one-b", Applies::Anywhere, Some(MenuPlace::new(MenuId::File, 0, 1)), on),
            ];
            let items = context_menu(&commands, ContextPlace::Entry, &[], EVERYTHING);
            assert_eq!(
                script(&items),
                ["file-one", "file-one-b", "-", "file-two", "-", "go", "-", "loose-a", "loose-b"]
            );
            assert!(items.iter().all(|item| !matches!(item, MenuItem::Command { checked: Some(_), .. })));
        }

        #[test]
        fn a_native_bar_deserializes() {
            let json = serde_json::json!({"menus": [{"id": "file", "title": "File", "items": [
                {"kind": "command", "id": "m1", "title": "New folder",
                    "chord": {"key": "n", "modifiers": ["shift", "command"]}, "enabled": true, "checked": null},
                {"kind": "command", "id": "m2", "title": "Show the button bar", "chord": null, "enabled": false,
                    "checked": true},
                {"kind": "separator"},
                {"kind": "submenu", "title": "User commands", "items": [{"kind": "system", "item": "hide-others"}]}
            ]}]});

            let bar: NativeMenuBar = serde_json::from_value(json).unwrap();

            let chord = KeyChord::new("n", &[Modifier::Shift, Modifier::Command]).unwrap();
            let items = vec![
                NativeItem::Command {
                    id: "m1".to_owned(),
                    title: "New folder".to_owned(),
                    chord: Some(chord),
                    enabled: true,
                    checked: None,
                },
                NativeItem::Command {
                    id: "m2".to_owned(),
                    title: "Show the button bar".to_owned(),
                    chord: None,
                    enabled: false,
                    checked: Some(true),
                },
                NativeItem::Separator,
                NativeItem::Submenu {
                    title: "User commands".to_owned(),
                    items: vec![NativeItem::System { item: SystemItem::HideOthers }],
                },
            ];
            let expected = NativeMenu { id: MenuId::File, title: "File".to_owned(), items };
            assert_eq!(bar, NativeMenuBar { menus: vec![expected] });
        }

        #[test]
        fn menu_items_are_tagged_on_the_wire() {
            let one = placed("one", MenuId::File, 0, 0);
            let command = MenuItem::Command {
                command: KeyCommand::Open,
                title: one.title.clone(),
                chord: None,
                enabled: true,
                checked: None,
            };
            let json = serde_json::to_value(&command).unwrap();
            assert_eq!(json["kind"], "command");
            assert_eq!(json["command"]["kind"], "open");
            assert_eq!(json["enabled"], true);
            assert!(json["chord"].is_null() && json["checked"].is_null());
            assert!(json["title"].is_object());
            let submenu = MenuItem::Submenu { title: one.title, items: vec![MenuItem::Separator] };
            let json = serde_json::to_value(&submenu).unwrap();
            assert_eq!(json["kind"], "submenu");
            assert_eq!(json["items"][0], serde_json::json!({"kind": "separator"}));
            let system = serde_json::to_value(MenuItem::System { item: SystemItem::HideOthers }).unwrap();
            assert_eq!(system, serde_json::json!({"kind": "system", "item": "hide-others"}));
        }
    }
}
