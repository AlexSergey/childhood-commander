//! The context menu through the engine's public API: the place chosen by the engine, the cursor and the active panel
//! moved first, the selection never changed.

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_on, events_until, menu_module, next_event, wait_both_ready,
    zones_where,
};
use commander_core::{
    ActionId, CommandError, CursorMove, EntryId, EntryKind, Event, KeyChord, KeyCommand, ListingState, MaskMode,
    MenuItem, PanelId, PanelView, SelectHow, SelectRequest, VolumeInfo, VolumeKind, ZoneAct, ZoneId, ZoneInfo, ZoneKey,
    ZoneKind, ZoneState,
};
use commander_testing::{FakeFolderSource, Node};
use helpers::*;
use std::path::Path;
use std::sync::Arc;

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] =
        &[Node::File("home/a.txt", 1), Node::File("home/b.txt", 2), Node::Folder("home/docs")];

    /// An engine on `TREE` with the menu module, both panels listed at `home`.
    pub(crate) fn listed() -> Setup {
        let setup = engine_on(TREE, vec![Box::new(menu_module())]);
        wait_both_ready(&setup);
        setup
    }

    pub(crate) fn view(setup: &Setup, panel: PanelId) -> PanelView {
        let snapshot = setup.engine.snapshot().unwrap();
        if panel == PanelId::Left { snapshot.left } else { snapshot.right }
    }

    pub(crate) fn row(setup: &Setup, panel: PanelId, name: &str) -> EntryId {
        view(setup, panel).rows.entries.into_iter().find(|entry| entry.name == name).unwrap().id
    }

    /// Opens `docs` in `panel` and waits for its listing: only the parent row is in it.
    pub(crate) fn open_docs(setup: &Setup, panel: PanelId) {
        let docs = row(setup, panel, "docs");
        setup.engine.open_entry(panel, docs).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: changed, view }
                if *changed == panel && view.listing == ListingState::Ready && view.rows.entries.len() == 1)
        });
    }

    /// Moves the left cursor to `name` and waits for the panel it publishes.
    pub(crate) fn cursor_on(setup: &Setup, name: &str) {
        let entry = row(setup, PanelId::Left, name);
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry }).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { .. }));
    }

    /// The commands of `items`, a separator as `None`.
    pub(crate) fn commands(items: &[MenuItem]) -> Vec<Option<KeyCommand>> {
        items
            .iter()
            .map(|item| match item {
                MenuItem::Command { command, .. } => Some(command.clone()),
                MenuItem::Separator => None,
                other => unreachable!("not in a context menu: {other:?}"),
            })
            .collect()
    }

    pub(crate) fn run(action: &str) -> KeyCommand {
        KeyCommand::RunAction { action: ActionId::parse(action).unwrap() }
    }

    /// Whether the item of `action` is enabled, and its chord.
    pub(crate) fn item_of(items: &[MenuItem], action: &str) -> (bool, Option<KeyChord>) {
        items
            .iter()
            .find_map(|item| match item {
                MenuItem::Command { command, enabled, chord, .. } if *command == run(action) => {
                    Some((*enabled, chord.clone()))
                }
                _ => None,
            })
            .unwrap()
    }

    /// Plugs in a removable volume `CARD` that offers eject and unmount; its zone once the engine has it.
    pub(crate) fn plug_card(setup: &Setup) -> ZoneId {
        let root = Path::new("/Volumes/CARD");
        let acts = VolumeKind::Removable.acts().to_vec();
        let volume =
            VolumeInfo { kind: VolumeKind::Removable, read_only: false, device: "disk4".to_owned(), acts, uuid: None };
        let info = ZoneInfo {
            key: ZoneKey::new(root.to_string_lossy()),
            kind: ZoneKind::Volume,
            name: "CARD".to_owned(),
            root: root.to_path_buf(),
            space: None,
            state: ZoneState::Ready,
            parts: None,
            epoch: 1,
            volume: Some(volume),
        };
        setup.zones.add(info, Arc::new(FakeFolderSource::new(root, &[]).unwrap()));
        let zones = zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.name == "CARD"));
        zones.iter().find(|zone| zone.name == "CARD").unwrap().id
    }

    /// The acts and the enabled flags of a zone's menu.
    pub(crate) fn acts_of(items: &[MenuItem]) -> Vec<(ZoneAct, bool)> {
        items
            .iter()
            .map(|item| match item {
                MenuItem::ZoneAct { act, enabled, .. } => (*act, *enabled),
                other => unreachable!("not in a zone's menu: {other:?}"),
            })
            .collect()
    }

    pub(crate) fn selection_menu() -> Vec<Option<KeyCommand>> {
        vec![Some(run("demo.peek")), None, Some(KeyCommand::CountEntries)]
    }

    pub(crate) fn background() -> Vec<Option<KeyCommand>> {
        vec![
            Some(run("demo.make")),
            Some(run("demo.inspect")),
            None,
            Some(KeyCommand::SelectByMask { mode: MaskMode::Add }),
            Some(KeyCommand::SelectByMask { mode: MaskMode::Remove }),
            None,
            Some(KeyCommand::Select { how: SelectHow::All }),
            Some(KeyCommand::Select { how: SelectHow::None }),
            Some(KeyCommand::Select { how: SelectHow::Invert }),
        ]
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_stale_entry_is_refused_and_nothing_moves() {
        let setup = listed();
        let stale = row(&setup, PanelId::Left, "a.txt");
        open_docs(&setup, PanelId::Left);
        let refused = setup.engine.context_menu(PanelId::Left, Some(stale));
        assert_eq!(refused, Err(CommandError::UnknownEntry { entry: stale }));
        // The barrier's own event is the next one: the refused menu changed nothing.
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn an_unselected_row_beside_a_selection_gets_the_selections_menu() {
        let setup = listed();
        let (a, b) = (row(&setup, PanelId::Left, "a.txt"), row(&setup, PanelId::Left, "b.txt"));
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: a }).unwrap();
        let items = setup.engine.context_menu(PanelId::Left, Some(b)).unwrap();
        assert_eq!(commands(&items), selection_menu());
        assert_eq!(view(&setup, PanelId::Left).selected, 1);
        assert_eq!(view(&setup, PanelId::Left).cursor.map(|at| at.entry), Some(b));
    }

    #[test]
    fn the_selection_never_changes() {
        let setup = listed();
        let (a, b) = (row(&setup, PanelId::Left, "a.txt"), row(&setup, PanelId::Left, "b.txt"));
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: a }).unwrap();
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: b }).unwrap();
        setup.engine.activate_panel(PanelId::Left).unwrap();
        events_until(&setup.events, |event| matches!(event, Event::ActivePanelChanged { .. }));
        setup.engine.context_menu(PanelId::Left, Some(b)).unwrap();
        let Event::PanelChanged { view, .. } =
            next_event(&setup.events, |event| matches!(event, Event::PanelChanged { .. }))
        else {
            unreachable!("a panel change was awaited")
        };
        assert_eq!(view.rows.entries.iter().filter(|entry| entry.selected).count(), 2);
        assert_eq!(view.cursor.map(|at| at.entry), Some(b));
        assert_eq!(self::view(&setup, PanelId::Left).selected, 2);
    }

    #[test]
    fn an_entry_action_is_greyed_without_a_cursor() {
        let setup = listed();
        open_docs(&setup, PanelId::Right);
        let items = setup.engine.context_menu(PanelId::Right, None).unwrap();
        assert!(!item_of(&items, "demo.inspect").0);
        assert!(item_of(&items, "demo.make").0);
    }

    #[test]
    fn the_menu_of_an_unknown_zone_is_refused() {
        let setup = listed();
        let zone = ZoneId::new(9_999);
        assert_eq!(setup.engine.zone_menu(zone), Err(CommandError::UnknownZone { zone }));
    }

    #[test]
    fn the_menu_of_the_startup_disk_is_empty() {
        let setup = listed();
        let zones = setup.engine.snapshot().unwrap().zones;
        let startup = zones.iter().find(|zone| zone.kind == ZoneKind::StartupDisk).unwrap().id;
        assert_eq!(setup.engine.zone_menu(startup), Ok(Vec::new()));
    }

    #[test]
    fn a_zone_being_ejected_has_its_items_disabled() {
        let setup = listed();
        let acts = setup.zones.hold_acts();
        let card = plug_card(&setup);
        setup.engine.act_on_zone(card, ZoneAct::Eject).unwrap();
        assert!(acts.wait_until_reached());
        let items = setup.engine.zone_menu(card).unwrap();
        assert_eq!(acts_of(&items), [(ZoneAct::Eject, false), (ZoneAct::Unmount, false)]);
        acts.open();
    }

    #[test]
    fn a_zones_menu_moves_no_cursor_and_no_focus() {
        let setup = listed();
        let card = plug_card(&setup);
        setup.engine.zone_menu(card).unwrap();
        assert_eq!(setup.engine.snapshot().unwrap().active, PanelId::Left);
        // The barrier's own event is the next one: no panel changed, no panel became the active one.
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn after_shutdown_a_zones_menu_is_empty() {
        let setup = listed();
        let card = plug_card(&setup);
        setup.engine.shutdown();
        assert_eq!(setup.engine.zone_menu(card), Ok(Vec::new()));
    }

    #[test]
    fn after_shutdown_the_menu_is_empty() {
        let setup = listed();
        setup.engine.shutdown();
        assert_eq!(setup.engine.context_menu(PanelId::Left, None), Ok(Vec::new()));
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_card_offers_eject_and_unmount() {
        let setup = listed();
        let card = plug_card(&setup);
        let items = setup.engine.zone_menu(card).unwrap();
        assert_eq!(acts_of(&items), [(ZoneAct::Eject, true), (ZoneAct::Unmount, true)]);
        assert!(items.iter().all(|item| matches!(item, MenuItem::ZoneAct { zone, .. } if *zone == card)));
    }

    #[test]
    fn the_menu_of_an_entry_lists_its_place_in_menu_order() {
        let setup = listed();
        let a = row(&setup, PanelId::Left, "a.txt");
        let items = setup.engine.context_menu(PanelId::Left, Some(a)).unwrap();
        assert_eq!(
            commands(&items),
            [
                Some(KeyCommand::Open),
                Some(KeyCommand::View),
                None,
                Some(run("demo.peek")),
                None,
                Some(KeyCommand::CountEntries),
                Some(KeyCommand::ShowBreakdown),
            ]
        );
        let (enabled, chord) = item_of(&items, "demo.peek");
        assert!(enabled);
        assert_eq!(chord, Some(KeyChord::new("F3", &[]).unwrap()));
        assert!(items.iter().all(|item| !matches!(item, MenuItem::Command { enabled: false, .. })));
    }

    #[test]
    fn the_menu_of_a_selected_entry_is_the_selections() {
        let setup = listed();
        let a = row(&setup, PanelId::Left, "a.txt");
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: a }).unwrap();
        let items = setup.engine.context_menu(PanelId::Left, Some(a)).unwrap();
        assert_eq!(commands(&items), selection_menu());
    }

    #[test]
    fn the_menu_of_the_background_lists_the_background_commands() {
        let setup = listed();
        cursor_on(&setup, "a.txt");
        let items = setup.engine.context_menu(PanelId::Left, None).unwrap();
        assert_eq!(commands(&items), background());
        assert!(items.iter().all(|item| !matches!(item, MenuItem::Command { enabled: false, .. })));
    }

    #[test]
    fn the_parent_row_gives_the_background_menu() {
        let setup = listed();
        open_docs(&setup, PanelId::Left);
        let parent = view(&setup, PanelId::Left)
            .rows
            .entries
            .into_iter()
            .find(|entry| entry.kind == EntryKind::Parent)
            .unwrap()
            .id;
        let of_parent = setup.engine.context_menu(PanelId::Left, Some(parent)).unwrap();
        let of_background = setup.engine.context_menu(PanelId::Left, None).unwrap();
        assert_eq!(commands(&of_parent), background());
        assert_eq!(of_parent, of_background);
    }

    #[test]
    fn the_cursor_moves_to_the_entry_first() {
        let setup = listed();
        cursor_on(&setup, "a.txt");
        let b = row(&setup, PanelId::Left, "b.txt");
        setup.engine.context_menu(PanelId::Left, Some(b)).unwrap();
        let Event::PanelChanged { view, .. } =
            next_event(&setup.events, |event| matches!(event, Event::PanelChanged { .. }))
        else {
            unreachable!("a panel change was awaited")
        };
        assert_eq!(view.cursor.map(|at| at.entry), Some(b));
    }

    #[test]
    fn a_right_click_on_the_other_panel_makes_it_active() {
        let setup = listed();
        let a = row(&setup, PanelId::Right, "a.txt");
        setup.engine.context_menu(PanelId::Right, Some(a)).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::ActivePanelChanged { panel: PanelId::Right }));
        assert_eq!(setup.engine.snapshot().unwrap().active, PanelId::Right);
    }
}
