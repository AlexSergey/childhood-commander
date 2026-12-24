//! `MenuChanged` and the snapshot's bar end to end: the bar follows what the active panel allows, over the hotkeys and
//! file-operations modules on a fixture tree.

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use crate::support::{settle, wait_for};
use commander_core::{
    CursorMove, EntryId, Event, FunctionKeys, KeyChord, KeyCommand, ListingState, MenuBar, MenuItem, Modifier,
    NoZoneOperations, NullTrace, PanelId, PreviewError, SelectRequest, SettingUpdate, SettingValue,
};
use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_module_file_operations::FileOperationsModule;
use commander_module_hotkeys::HotkeysModule;
use commander_system::{LocalContent, LocalFolderSource};
use commander_testing::{
    FakeClock, FakeDesktop, FakePreviews, FakePrograms, FakeZones, FixedKeyboard, FixtureTree, MemoryNavigation,
    MemoryRecent, MemorySelectionList, MemorySettingsStore, Node, RecordingOperations, startup_disk,
};

/// Both panels start in `home`, one folder below the zone's root, so its listing starts with the parent row.
const TREE: &[Node<'_>] = &[Node::File("home/a.txt", 1), Node::File("home/b.txt", 1), Node::Folder("home/empty")];
const EMPTY: &[Node<'_>] = &[Node::Folder("home")];

struct Setup {
    engine: Engine,
    events: Receiver<Event>,
    _home: FixtureTree,
}

/// Both panels listed, and every event of the listings received.
fn settled(tree: &[Node<'_>]) -> Setup {
    let home = FixtureTree::build(tree).unwrap();
    let zones = FakeZones::new().with(startup_disk(home.root(), "Disk"), Arc::new(LocalFolderSource));
    let ports = Ports {
        zones: Arc::new(zones),
        clock: Arc::new(FakeClock::at(0)),
        operations: Arc::new(RecordingOperations::new()),
        zone_operations: Arc::new(NoZoneOperations),
        settings: Arc::new(MemorySettingsStore::new()),
        programs: Arc::new(FakePrograms::new()),
        selection_list: Arc::new(MemorySelectionList::new()),
        keyboard: Arc::new(FixedKeyboard::new(FunctionKeys::Standard)),
        recent: Arc::new(MemoryRecent::new()),
        navigation: Arc::new(MemoryNavigation::new()),
        content: Arc::new(LocalContent),
        previews: Arc::new(FakePreviews::refusing(PreviewError::Unreadable)),
        desktop: Arc::new(FakeDesktop::new()),
        journal: Arc::new(NullTrace),
    };
    let mut registry = Registry::new().unwrap();
    registry.register(Box::new(HotkeysModule::new().unwrap())).unwrap();
    registry.register(Box::new(FileOperationsModule::new().unwrap())).unwrap();
    let engine = Engine::new(
        registry,
        ports,
        EngineConfig { home: home.root().join("home"), applications: home.root().join("Applications") },
    )
    .unwrap();
    let events = engine.subscribe();
    settle(&engine, &events);
    // `settle` ends at a barrier: everything queued before it has been received.
    while events.try_recv().is_ok() {}
    Setup { engine, events, _home: home }
}

fn next_event(events: &Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event {
    wait_for(events, wanted)
}

/// Every event up to and including the first that `last` accepts, in order.
fn events_until(events: &Receiver<Event>, last: impl Fn(&Event) -> bool) -> Vec<Event> {
    let mut seen = Vec::new();
    loop {
        let event = next_event(events, |_| true);
        let done = last(&event);
        seen.push(event);
        if done {
            return seen;
        }
    }
}

fn entry(setup: &Setup, panel: PanelId, name: &str) -> EntryId {
    let snapshot = setup.engine.snapshot().unwrap();
    let view = if panel == PanelId::Left { snapshot.left } else { snapshot.right };
    view.rows.entries.into_iter().find(|entry| entry.name == name).unwrap().id
}

fn find(items: &[MenuItem], name: &str) -> Option<(bool, Option<KeyChord>)> {
    items.iter().find_map(|item| match item {
        MenuItem::Command { command: KeyCommand::RunAction { action }, enabled, chord, .. }
            if action.name() == name =>
        {
            Some((*enabled, chord.clone()))
        }
        MenuItem::Submenu { items, .. } => find(items, name),
        _ => None,
    })
}

/// The item of the action `name` in the bar: whether it is enabled and its chord.
fn item(bar: &MenuBar, name: &str) -> (bool, Option<KeyChord>) {
    bar.menus.iter().find_map(|menu| find(&menu.items, name)).unwrap()
}

fn menu_changed(event: &Event) -> bool {
    matches!(event, Event::MenuChanged { .. })
}

fn bar_of(event: Event) -> MenuBar {
    match event {
        Event::MenuChanged { menu } | Event::KeymapChanged { menu, .. } => menu,
        other => unreachable!("not a bar: {other:?}"),
    }
}

mod negative {
    use super::*;

    #[test]
    fn an_entry_action_is_greyed_on_an_empty_folder() {
        let setup = settled(EMPTY);
        let bar = setup.engine.snapshot().unwrap().menu;
        assert!(!item(&bar, "rename").0);
        assert!(item(&bar, "make-folder").0);
    }

    #[test]
    fn moving_the_cursor_between_two_files_sends_no_menu_changed() {
        let setup = settled(TREE);
        setup
            .engine
            .move_cursor(PanelId::Left, CursorMove::To { entry: entry(&setup, PanelId::Left, "a.txt") })
            .unwrap();
        next_event(&setup.events, menu_changed);
        setup
            .engine
            .move_cursor(PanelId::Left, CursorMove::To { entry: entry(&setup, PanelId::Left, "b.txt") })
            .unwrap();
        setup.engine.activate_panel(PanelId::Left).unwrap();
        let seen = events_until(&setup.events, |event| matches!(event, Event::ActivePanelChanged { .. }));
        assert!(seen.iter().any(|event| matches!(event, Event::PanelChanged { .. })));
        assert!(!seen.iter().any(menu_changed), "{seen:?}");
    }
}

mod positive {
    use super::*;

    #[test]
    fn moving_the_cursor_onto_a_file_sends_menu_changed_with_rename_enabled() {
        let setup = settled(TREE);
        assert!(!item(&setup.engine.snapshot().unwrap().menu, "rename").0);
        setup
            .engine
            .move_cursor(PanelId::Left, CursorMove::To { entry: entry(&setup, PanelId::Left, "a.txt") })
            .unwrap();
        let bar = bar_of(next_event(&setup.events, menu_changed));
        assert!(item(&bar, "rename").0);
    }

    #[test]
    fn selecting_sends_menu_changed_after_the_panel_changed() {
        let setup = settled(TREE);
        setup
            .engine
            .select(PanelId::Left, SelectRequest::Toggle { entry: entry(&setup, PanelId::Left, "a.txt") })
            .unwrap();
        let seen = events_until(&setup.events, menu_changed);
        assert!(matches!(seen.as_slice(), [Event::PanelChanged { .. }, Event::MenuChanged { .. }]), "{seen:?}");
        let Some(Event::MenuChanged { menu }) = seen.into_iter().last() else { unreachable!("MenuChanged ends it") };
        assert!(item(&menu, "copy").0);
    }

    #[test]
    fn switching_to_an_empty_panel_sends_menu_changed() {
        let setup = settled(TREE);
        setup
            .engine
            .move_cursor(PanelId::Left, CursorMove::To { entry: entry(&setup, PanelId::Left, "a.txt") })
            .unwrap();
        next_event(&setup.events, menu_changed);
        setup.engine.open_entry(PanelId::Right, entry(&setup, PanelId::Right, "empty")).unwrap();
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Right, view } if view.listing == ListingState::Ready),
        );
        while setup.events.try_recv().is_ok() {}
        setup.engine.activate_panel(PanelId::Right).unwrap();
        let seen = events_until(&setup.events, menu_changed);
        assert!(matches!(seen.first(), Some(Event::ActivePanelChanged { panel: PanelId::Right })), "{seen:?}");
        let Some(Event::MenuChanged { menu }) = seen.into_iter().last() else { unreachable!("MenuChanged ends it") };
        assert!(!item(&menu, "rename").0);
    }

    #[test]
    fn a_preset_change_sends_the_bar_in_keymap_changed() {
        let setup = settled(TREE);
        assert_eq!(item(&setup.engine.snapshot().unwrap().menu, "copy").1, Some(KeyChord::new("F5", &[]).unwrap()));
        let update = SettingUpdate { key: "hotkeys.preset".to_owned(), value: SettingValue::Text("mac".to_owned()) };
        setup.engine.update_setting(update).unwrap();
        let event = next_event(&setup.events, |event| matches!(event, Event::KeymapChanged { .. }));
        let shifted = KeyChord::new("c", &[Modifier::Shift, Modifier::Command]).unwrap();
        assert_eq!(item(&bar_of(event), "copy").1, Some(shifted));
    }

    #[test]
    fn the_snapshot_carries_the_bar() {
        let setup = settled(TREE);
        let bar = setup.engine.snapshot().unwrap().menu;
        assert_eq!(bar.user, Vec::<MenuItem>::new());
        assert!(bar.menus.iter().any(|menu| find(&menu.items, "make-folder").is_some()));
    }
}
