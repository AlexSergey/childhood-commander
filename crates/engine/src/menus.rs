//! The menu bar the engine keeps true: built from the commands, the keymap and what the active panel allows.

use std::sync::Arc;

use commander_core::{
    Availability, ButtonBarView, CommandError, CursorMove, EntryId, Event, FOLDERS_FIRST_SETTING, FavouriteAct,
    FavouriteId, FavouritePlace, KeyCommand, MENU_FAVOURITE_OPEN_IN_OTHER, MENU_FAVOURITE_REMOVE,
    MENU_FAVOURITE_RENAME, MenuBar, MenuItem, PICKER_NAME, PanelId, SHOW_HIDDEN_SETTING, TextArg, ZoneId, context_menu,
    core_text, menu_bar, user_menu, zone_menu,
};

use crate::buttons::{button_bar_shown, buttons_view};
use crate::engine::Inner;
use crate::navigation::favourites;
use crate::programs::user_commands_of;
use crate::registry::Registry;
use crate::state::State;

/// What was last sent with a bar: the availability and the button bar. The button bar is `None` until the first
/// snapshot, so nothing is sent to a UI that has not connected.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Menus {
    pub(crate) at: Availability,
    pub(crate) buttons: Option<ButtonBarView>,
}

/// The active panel's availability: `cursor` when its cursor is on an entry (not the parent row), `selection` when
/// it has a selected entry, which is what `Panels::target` gives `Target::applies`.
pub(crate) fn availability(state: &State) -> Availability {
    state.panels.get(state.panels.active()).availability()
}

/// The bar now, with the user menu of the provider's commands. Seven items are checkable: the button bar toggle,
/// checked from `commands.button-bar`; "folders before files" and "Show hidden files", each checked from its setting;
/// "Let an agent control this window", checked while the app's socket listens; "Write a debug journal of operations",
/// checked while the journal is on; "Link the panels", checked while they are linked; "Quick View", checked while it
/// is on.
/// The sort lines have no check: a panel's order is shown by its column headers, and each panel has its own.
pub(crate) fn menu_bar_of(registry: &Registry, state: &State) -> MenuBar {
    let shown = button_bar_shown(registry, state);
    let folders_first = state.settings.is_on(FOLDERS_FIRST_SETTING);
    let checked = |command: &KeyCommand| match command {
        KeyCommand::ToggleButtonBar => Some(shown),
        KeyCommand::ToggleFoldersFirst => Some(folders_first),
        KeyCommand::ToggleHidden => Some(state.settings.is_on(SHOW_HIDDEN_SETTING)),
        KeyCommand::ToggleAgentControl => Some(state.agent.listening),
        KeyCommand::ToggleDebugJournal => Some(state.agent.journal),
        KeyCommand::ToggleLinked => Some(state.navigation.linked),
        KeyCommand::QuickView => Some(state.viewers.is_quick_on()),
        _ => None,
    };
    let (bindings, at) = (&state.keys.panels.bindings, availability(state));
    let user = user_menu(&user_commands_of(registry, state), bindings, at);
    menu_bar(&registry.described(), &user, bindings, at, &checked)
}

/// When the availability differs from the one last sent: stores it and queues `MenuChanged` with the bar. Then, when
/// the button bar differs from the one last sent, stores it and queues `ButtonsChanged`, so it always follows the
/// event that changed it.
pub(crate) fn check_availability(registry: &Registry, state: &mut State) {
    let now = availability(state);
    if now != state.menus.at {
        state.menus.at = now;
        let menu = menu_bar_of(registry, state);
        state.queue(Event::MenuChanged { menu });
    }
    let Some(sent) = state.menus.buttons.as_ref() else {
        return;
    };
    let buttons = buttons_view(registry, state);
    if buttons != *sent {
        state.menus.buttons = Some(buttons.clone());
        state.queue(Event::ButtonsChanged { buttons });
    }
}

/// After a setting changed: the View menu's checks follow `commands.button-bar`, the folders-first setting and the
/// show-hidden setting, so a `MenuChanged` is queued when one of them changed.
pub(crate) fn refresh_check(registry: &Registry, state: &mut State, key: &str) {
    let button_bar =
        registry.user_commands().is_some_and(|(_, provision)| provision.button_bar_setting.as_str() == key);
    if button_bar || key == FOLDERS_FIRST_SETTING || key == SHOW_HIDDEN_SETTING {
        let menu = menu_bar_of(registry, state);
        state.queue(Event::MenuChanged { menu });
    }
}

/// The context menu of `entry` in `panel` (`None`: the background). Under the lock: a stale entry is refused before
/// anything changes; the cursor moves to the entry (the selection untouched) and the panel becomes the active one, so
/// an item runs on what the menu was opened on. After shutdown it answers an empty list and changes nothing.
pub(crate) fn context_menu_of(
    inner: &Arc<Inner>,
    panel: PanelId,
    entry: Option<EntryId>,
) -> Result<Vec<MenuItem>, CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(Vec::new());
    }
    let place = state.panels.get(panel).context_place(entry)?;
    if let Some(entry) = entry {
        state.panels.get_mut(panel).move_cursor(&CursorMove::To { entry })?;
        state.queue_panel(panel);
    }
    if state.panels.active() != panel {
        state.panels.set_active(panel);
        state.queue(Event::ActivePanelChanged { panel });
    }
    let at = state.panels.get(panel).availability();
    let items = context_menu(&inner.registry.described(), place, &state.keys.panels.bindings, at);
    drop(state);
    inner.send_events();
    Ok(items)
}

/// The menu of `zone`'s tab: the acts it offers, enabled unless something is being done to it (an operation on it
/// leaves them enabled: the refusal names the operation). Nothing changes; after shutdown it is empty.
pub(crate) fn zone_menu_of(inner: &Arc<Inner>, zone: ZoneId) -> Result<Vec<MenuItem>, CommandError> {
    let state = inner.state.lock()?;
    if state.shut_down {
        return Ok(Vec::new());
    }
    let info = state.zones.info(zone).ok_or(CommandError::UnknownZone { zone })?;
    let acts = info.volume.as_ref().map(|volume| volume.acts.as_slice()).unwrap_or_default();
    Ok(zone_menu(zone, acts, state.zones.running_act(zone).is_none()))
}

/// The menu of a favourite's tab in `panel`'s row (gap 07-9): a folder's Open in the other panel, Rename…, Remove; a
/// both-panels one's Rename…, Remove; a group's folders (Open each), a separator, Rename…, Remove. An open is enabled
/// while its favourite is available, an edit while the list is not read-only. `UnknownFavourite`; nothing changes;
/// after shutdown it is empty.
pub(crate) fn favourite_menu_of(
    inner: &Inner,
    panel: PanelId,
    favourite: FavouriteId,
) -> Result<Vec<MenuItem>, CommandError> {
    let state = inner.state.lock()?;
    if state.shut_down {
        return Ok(Vec::new());
    }
    let list = &state.navigation.favourites;
    let editable = !state.navigation.favourites_read_only;
    let item = |act, favourite, title, enabled| MenuItem::Favourite { act, panel, favourite, title, enabled };
    let edits = [
        item(FavouriteAct::Rename, favourite, core_text(MENU_FAVOURITE_RENAME), editable),
        item(FavouriteAct::Remove, favourite, core_text(MENU_FAVOURITE_REMOVE), editable),
    ];
    let mut items = Vec::new();
    if let Some(folders) = list.group_items(favourite) {
        for folder in folders {
            let title = core_text(PICKER_NAME).with("name", TextArg::Text(folder.name.clone()));
            items.push(item(FavouriteAct::Open, folder.id, title, favourites::is_available(&state, &folder.place)));
        }
        if !items.is_empty() {
            items.push(MenuItem::Separator);
        }
    } else {
        let found = list.favourite(favourite).ok_or(CommandError::UnknownFavourite { favourite })?;
        if let FavouritePlace::One(_) = found.place {
            let available = favourites::is_available(&state, &found.place);
            items.push(item(FavouriteAct::OpenInOther, favourite, core_text(MENU_FAVOURITE_OPEN_IN_OTHER), available));
        }
    }
    items.extend(edits);
    Ok(items)
}

#[cfg(test)]
mod tests {
    use commander_core::{
        ActionDescriptor, Applies, CursorMove, Entry, EntryKind, FunctionKeys, KeyChord, KeyContext, Location, MenuId,
        MenuItem, MenuPlace, MergedKeymap, ModuleDescriptor, Order, PanelId, SettingsSchema, ZoneId, merge_keymap,
    };
    use commander_testing::MemorySettingsStore;

    use super::*;
    use crate::ids::IdCounter;
    use crate::keys::Keys;
    use crate::panels::{Panel, Panels, SortedListing};
    use crate::settings::SettingsState;
    use crate::testing::{TestModule, descriptor};
    use crate::zones::ZoneTable;

    /// One action, `demo.peek` on F13, in the File menu, for an entry.
    fn registry() -> Registry {
        let plain = descriptor("demo", &[("demo.peek", Some("F13"))]);
        let actions = plain.actions().iter().map(|action| ActionDescriptor {
            applies: Applies::Entry,
            menu: Some(MenuPlace::new(MenuId::File, 1, 0)),
            ..action.clone()
        });
        let placed =
            ModuleDescriptor::new(plain.id().clone(), actions.collect(), Vec::new(), &[], plain.locales().clone())
                .unwrap();
        let mut registry = Registry::new().unwrap();
        registry.register(Box::new(TestModule::new(placed))).unwrap();
        registry
    }

    /// The left panel lists `entries` (below the root when `below_root`: the parent row comes first).
    fn state_with(registry: &Registry, entries: &[(&str, EntryKind)], below_root: bool) -> State {
        let path = if below_root { "/root/a" } else { "/root" };
        let mut left = Panel::loading(Location { zone: ZoneId::new(1), path: path.into() }, "/root".into());
        let listed = entries.iter().map(|(name, kind)| Entry::new(*name, *kind, 1)).collect();
        left.listed(SortedListing::new(listed, Order::default()), &mut IdCounter::new(), None).unwrap();
        let right = Panel::loading(Location { zone: ZoneId::new(1), path: "/root".into() }, "/root".into());
        let schema = SettingsSchema::new(&registry.settings()).unwrap();
        let settings = SettingsState::load(&schema, &MemorySettingsStore::new());
        let merged =
            merge_keymap(&[], &[], &registry.default_keys(), &|command| registry.knows(command, KeyContext::Panels));
        State::new(
            ZoneTable::default(),
            IdCounter::new(),
            Panels::new(left, right),
            "/root".into(),
            settings,
            Keys { panels: merged, viewer: MergedKeymap::default() },
            FunctionKeys::Standard,
        )
    }

    fn entry_named(state: &State, name: &str) -> EntryId {
        let rows = state.panels.get(PanelId::Left).view(None, None).rows.entries;
        rows.into_iter().find(|entry| entry.name == name).unwrap().id
    }

    fn checked_of(bar: &MenuBar, wanted: &KeyCommand) -> Option<bool> {
        bar.menus
            .iter()
            .flat_map(|menu| &menu.items)
            .find_map(|item| match item {
                MenuItem::Command { command, checked, .. } if command == wanted => Some(*checked),
                _ => None,
            })
            .flatten()
    }

    fn peek_item(bar: &MenuBar) -> (Option<KeyChord>, bool) {
        bar.menus
            .iter()
            .flat_map(|menu| &menu.items)
            .find_map(|item| match item {
                MenuItem::Command { command: KeyCommand::RunAction { .. }, chord, enabled, .. } => {
                    Some((chord.clone(), *enabled))
                }
                _ => None,
            })
            .unwrap()
    }

    mod negative {
        use super::*;

        #[test]
        fn the_parent_row_is_no_cursor() {
            let registry = registry();
            let state = state_with(&registry, &[("f.txt", EntryKind::File)], true);
            let rows = state.panels.get(PanelId::Left).view(None, None).rows.entries;
            assert_eq!(rows[0].kind, EntryKind::Parent);
            assert_eq!(availability(&state), Availability { cursor: false, selection: false });
        }

        #[test]
        fn an_unchanged_availability_queues_nothing() {
            let registry = registry();
            let mut state = state_with(&registry, &[("f.txt", EntryKind::File)], false);
            state.menus.at = availability(&state);
            check_availability(&registry, &mut state);
            assert_eq!(state.take_outbox(), None);
        }

        #[test]
        fn agent_control_is_unchecked_while_not_listening() {
            let registry = registry();
            let state = state_with(&registry, &[("f.txt", EntryKind::File)], false);

            let checked = checked_of(&menu_bar_of(&registry, &state), &KeyCommand::ToggleAgentControl);

            assert_eq!(checked, Some(false));
        }
    }

    mod positive {
        use commander_core::{FOLDERS_FIRST_SETTING, SettingValue};

        use super::*;

        #[test]
        fn folders_before_files_is_checked_as_its_setting() {
            let registry = registry();
            let mut state = state_with(&registry, &[("f.txt", EntryKind::File)], false);
            let sorts = |state: &State| checked_of(&menu_bar_of(&registry, state), &KeyCommand::ToggleFoldersFirst);
            assert_eq!(sorts(&state), Some(true));
            state.settings.apply(FOLDERS_FIRST_SETTING, SettingValue::Toggle(false), &[]);
            assert_eq!(sorts(&state), Some(false));
            let by_name = KeyCommand::SortBy { key: commander_core::SortKey::Name };
            assert_eq!(checked_of(&menu_bar_of(&registry, &state), &by_name), None);
        }

        #[test]
        fn the_help_menu_checks_agent_control_while_listening() {
            let registry = registry();
            let mut state = state_with(&registry, &[("f.txt", EntryKind::File)], false);
            state.agent.listening = true;

            let bar = menu_bar_of(&registry, &state);

            assert_eq!(checked_of(&bar, &KeyCommand::ToggleAgentControl), Some(true));
            let help = bar.menus.iter().find(|menu| menu.id == MenuId::Help).unwrap();
            assert!(
                help.items
                    .iter()
                    .any(|item| matches!(item, MenuItem::Command { command: KeyCommand::ToggleAgentControl, .. }))
            );
        }

        #[test]
        fn a_cursor_on_a_file_allows_entry_commands() {
            let registry = registry();
            let mut state = state_with(&registry, &[("f.txt", EntryKind::File)], false);
            let id = entry_named(&state, "f.txt");
            state.panels.get_mut(PanelId::Left).move_cursor(&CursorMove::To { entry: id }).unwrap();
            assert_eq!(availability(&state), Availability { cursor: true, selection: false });
            assert!(peek_item(&menu_bar_of(&registry, &state)).1);
        }

        #[test]
        fn a_selection_allows_selection_commands() {
            let registry = registry();
            let mut state = state_with(&registry, &[("f.txt", EntryKind::File)], true);
            let id = entry_named(&state, "f.txt");
            state.panels.get_mut(PanelId::Left).toggle_select(id).unwrap();
            assert_eq!(availability(&state), Availability { cursor: false, selection: true });
            check_availability(&registry, &mut state);
            let queued = state.take_outbox().unwrap();
            assert!(matches!(queued.as_slice(), [Event::MenuChanged { .. }]), "{queued:?}");
            assert_eq!(state.menus.at, Availability { cursor: false, selection: true });
        }

        #[test]
        fn the_bar_shows_the_merged_keymaps_chords() {
            let registry = registry();
            let state = state_with(&registry, &[], false);
            let (chord, enabled) = peek_item(&menu_bar_of(&registry, &state));
            assert_eq!(chord, Some(KeyChord::new("F13", &[]).unwrap()));
            assert!(!enabled);
        }
    }
}
