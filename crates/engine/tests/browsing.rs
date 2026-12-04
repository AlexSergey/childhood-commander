//! Browsing through the engine's public API, on the fakes of the ports.

#[cfg(test)]
mod support;

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};

use commander_core::{
    CancelToken, Capabilities, CommandError, CursorMove, DEFAULT_THEME, EntryId, Event, FolderSource, LOCALE_SETTING,
    ListingSink, ListingState, Locale, PanelId, PanelView, SettingUpdate, SettingValue, SourceError, Text, ZoneId,
    ZoneInfo, ZoneKey, ZoneKind, default_keymap,
};
use commander_engine::{Engine, EngineConfig, EngineError, Registry};
use commander_testing::{FakeFolderSource, FakeZones, Node};
use helpers::*;
use support::{GUARD, Setup, engine_on, home, next_event, ports};

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] =
        &[Node::Folder("home/docs"), Node::File("home/docs/inner.txt", 3), Node::File("home/a.txt", 5)];

    pub(crate) const STICK: &str = "/Volumes/Stick";

    pub(crate) fn stick() -> ZoneInfo {
        ZoneInfo {
            key: ZoneKey::new(STICK),
            kind: ZoneKind::Volume,
            name: "Stick".to_owned(),
            root: STICK.into(),
            space: None,
        }
    }

    pub(crate) fn stick_source() -> FakeFolderSource {
        FakeFolderSource::new(Path::new(STICK), &[Node::File("photo.jpg", 9)]).unwrap()
    }

    /// The next `PanelChanged` of `panel` that `wanted` accepts.
    pub(crate) fn panel_event(
        events: &Receiver<Event>,
        panel: PanelId,
        wanted: impl Fn(&PanelView) -> bool,
    ) -> PanelView {
        let event = next_event(
            events,
            |event| matches!(event, Event::PanelChanged { panel: changed, view } if *changed == panel && wanted(view)),
        );
        let Event::PanelChanged { view, .. } = event else { unreachable!("only panel changes are awaited") };
        view
    }

    /// The next view of `panel` whose listing is in.
    pub(crate) fn ready(events: &Receiver<Event>, panel: PanelId) -> PanelView {
        panel_event(events, panel, |view| view.listing == ListingState::Ready)
    }

    /// Both panels' views once their first listings are in: (left, right).
    pub(crate) fn both_ready(setup: &Setup) -> (PanelView, PanelView) {
        let (mut left, mut right) = (None, None);
        while left.is_none() || right.is_none() {
            let event = next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
            );
            if let Event::PanelChanged { panel, view } = event {
                match panel {
                    PanelId::Left => left = Some(view),
                    PanelId::Right => right = Some(view),
                }
            }
        }
        (left.unwrap(), right.unwrap())
    }

    pub(crate) fn zones_changed(events: &Receiver<Event>) -> Vec<commander_core::ZoneView> {
        let Event::ZonesChanged { zones } = next_event(events, |event| matches!(event, Event::ZonesChanged { .. }))
        else {
            unreachable!("only zone changes are awaited")
        };
        zones
    }

    /// Connects the stick read through `source` and returns its id.
    pub(crate) fn connect_stick(setup: &Setup, source: Arc<FakeFolderSource>) -> ZoneId {
        setup.zones.add(stick(), source);
        zones_changed(&setup.events).into_iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id
    }

    pub(crate) fn id_of(view: &PanelView, name: &str) -> EntryId {
        view.entries.iter().find(|entry| entry.name == name).unwrap().id
    }

    pub(crate) fn names(view: &PanelView) -> Vec<&str> {
        view.entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    /// Every event left once the engine is gone and the channel is closed.
    pub(crate) fn rest_until_closed(events: &Receiver<Event>) -> Vec<Event> {
        let mut rest = Vec::new();
        loop {
            match events.recv_timeout(GUARD) {
                Ok(event) => rest.push(event),
                Err(error) => {
                    assert_eq!(error, RecvTimeoutError::Disconnected);
                    return rest;
                }
            }
        }
    }

    pub(crate) fn is_ready_in(event: &Event, zone: ZoneId) -> bool {
        matches!(event, Event::PanelChanged { view, .. } if view.zone == zone && view.listing == ListingState::Ready)
    }

    /// Shows the stick in both panels, then unplugs it; returns the left panel's first ready view back home.
    /// Connects the stick and lists its root in both panels.
    pub(crate) fn show_the_stick_in_both_panels(setup: &Setup) {
        both_ready(setup);
        let stick = connect_stick(setup, Arc::new(stick_source()));
        for panel in [PanelId::Left, PanelId::Right] {
            setup.engine.open_zone(panel, stick).unwrap();
            panel_event(&setup.events, panel, |view| view.zone == stick && view.listing == ListingState::Ready);
        }
    }

    /// A source whose every listing panics.
    pub(crate) struct Panicking;

    impl FolderSource for Panicking {
        fn capabilities(&self) -> Capabilities {
            Capabilities::none()
        }

        fn list(&self, _: &Path, _: &CancelToken, _: &mut dyn ListingSink) -> Result<(), SourceError> {
            std::panic::resume_unwind(Box::new("a source that breaks"))
        }
    }

    pub(crate) fn unplug_the_stick_under_both_panels(setup: &Setup) -> PanelView {
        show_the_stick_in_both_panels(setup);
        setup.zones.remove(&ZoneKey::new(STICK));
        let (left, right) = both_ready(setup);
        assert_eq!((right.zone, &right.status), (left.zone, &left.status));
        left
    }
}

mod negative {
    use super::*;

    #[test]
    fn does_not_start_without_a_startup_disk() {
        let zones = Arc::new(FakeZones::new().with(stick(), Arc::new(stick_source())));
        let started = Engine::new(Registry::new().expect("a registry"), ports(&zones), EngineConfig { home: home() });
        assert!(matches!(started, Err(EngineError::NoStartupDisk)));
    }

    #[test]
    fn opening_a_stale_entry_is_refused() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        let stale = id_of(&left, "a.txt");
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        ready(&setup.events, PanelId::Left);
        assert_eq!(setup.engine.open_entry(PanelId::Left, stale), Err(CommandError::UnknownEntry { entry: stale }));
    }

    #[test]
    fn opening_a_file_is_refused_as_not_a_folder() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        assert_eq!(setup.engine.open_entry(PanelId::Left, id_of(&left, "a.txt")), Err(CommandError::NotAFolder));
    }

    #[test]
    fn opening_an_unknown_zone_is_refused() {
        let setup = engine_on(TREE, Vec::new());
        let unknown = ZoneId::new(999);
        assert_eq!(setup.engine.open_zone(PanelId::Left, unknown), Err(CommandError::UnknownZone { zone: unknown }));
    }

    #[test]
    fn a_command_on_a_loading_panel_is_refused_as_an_unknown_entry() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        let (held, _gate) = stick_source().held();
        let stick = connect_stick(&setup, Arc::new(held));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        let entry = id_of(&left, "a.txt");
        let unknown = Err(CommandError::UnknownEntry { entry });
        assert_eq!(setup.engine.toggle_select(PanelId::Left, entry), unknown);
        assert_eq!(setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry }), unknown);
        assert_eq!(setup.engine.open_entry(PanelId::Left, entry), unknown);
    }

    #[test]
    fn a_new_listing_cancels_the_running_one() {
        let setup = engine_on(TREE, Vec::new());
        let (_, right) = both_ready(&setup);
        let (held, gate) = stick_source().held();
        let held = Arc::new(held);
        let stick = connect_stick(&setup, Arc::clone(&held));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        panel_event(&setup.events, PanelId::Left, |view| view.zone == stick);

        setup.engine.open_zone(PanelId::Left, right.zone).unwrap();
        let left = ready(&setup.events, PanelId::Left);
        assert_eq!(left.zone, right.zone);
        gate.open();
        drop(setup.engine);

        assert!(!rest_until_closed(&setup.events).iter().any(|event| is_ready_in(event, stick)));
        assert_eq!(held.listings(), 1);
    }

    #[test]
    fn an_unreadable_folder_shows_the_source_text_and_keeps_the_panel() {
        let setup = engine_on(TREE, Vec::new());
        let (left, right) = both_ready(&setup);
        setup.source.disappear();
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();

        let failed = panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Failed);
        assert_eq!(failed.status, Text::new(SourceError::Gone.text()));
        assert_eq!(failed.zone, left.zone);
        assert_eq!(failed.folder.segments, ["home", "docs"]);
        assert_eq!(failed.entries, []);
        let snapshot = setup.engine.snapshot().unwrap();
        assert_eq!(snapshot.left, failed);
        assert_eq!(snapshot.right, right);
    }

    #[test]
    fn a_source_that_panics_ends_the_listing_as_failed() {
        let setup = engine_on(TREE, Vec::new());
        both_ready(&setup);
        setup.zones.add(stick(), Arc::new(Panicking));
        let stick = zones_changed(&setup.events).into_iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id;
        setup.engine.open_zone(PanelId::Left, stick).unwrap();

        let failed = panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Failed);
        assert_eq!((failed.zone, failed.status), (stick, Text::new(SourceError::Failed.text())));
        setup.engine.open_zone(PanelId::Left, setup.engine.snapshot().unwrap().right.zone).unwrap();
        ready(&setup.events, PanelId::Left);
    }

    #[test]
    fn a_vanished_zone_is_published_with_its_panels_already_home() {
        let setup = engine_on(TREE, Vec::new());
        let disk = setup.engine.snapshot().unwrap().left.zone;
        show_the_stick_in_both_panels(&setup);
        setup.zones.remove(&ZoneKey::new(STICK));

        let next = || setup.events.recv_timeout(GUARD).unwrap();
        assert!(matches!(next(), Event::ZonesChanged { zones } if zones.len() == 1));
        for panel in [PanelId::Left, PanelId::Right] {
            let Event::PanelChanged { panel: changed, view } = next() else {
                unreachable!("the panels follow the zones")
            };
            assert_eq!((changed, view.zone, view.listing), (panel, disk, ListingState::Loading));
        }
    }

    #[test]
    fn a_vanished_zone_moves_its_panels_home() {
        let setup = engine_on(TREE, Vec::new());
        let home_zone = setup.engine.snapshot().unwrap().left.zone;
        let left = unplug_the_stick_under_both_panels(&setup);
        assert_eq!(left.zone, home_zone);
        assert_eq!(left.folder.segments, ["home"]);
        assert_eq!(names(&left), ["docs", "a.txt"]);
        assert_eq!(left.status.key().as_str(), "core.panel.zone-gone");
        assert_eq!(setup.engine.snapshot().unwrap().zones.len(), 1);
    }
}

mod positive {
    use super::*;

    #[test]
    fn both_panels_start_listing_the_home_folder() {
        let setup = engine_on(TREE, Vec::new());
        let disk = setup.engine.snapshot().unwrap().zones[0].id;
        let (left, right) = both_ready(&setup);
        for view in [&left, &right] {
            assert_eq!(view.zone, disk);
            assert_eq!(view.folder.segments, ["home"]);
            assert_eq!(names(view), ["docs", "a.txt"]);
            assert_eq!(view.cursor, Some(view.entries[0].id));
            assert_eq!(view.status.key().as_str(), "core.panel.summary");
        }
        assert!(left.entries.iter().all(|entry| !right.entries.iter().any(|other| other.id == entry.id)));
    }

    #[test]
    fn the_snapshot_holds_both_panels_zones_keymap_and_actions() {
        let setup = engine_on(TREE, Vec::new());
        let (left, right) = both_ready(&setup);
        let snapshot = setup.engine.snapshot().unwrap();
        assert_eq!((snapshot.left, snapshot.right), (left, right));
        assert_eq!(snapshot.active, PanelId::Left);
        let zone = &snapshot.zones[0];
        assert_eq!((snapshot.zones.len(), zone.kind, zone.name.as_str()), (1, ZoneKind::StartupDisk, "Disk"));
        assert_eq!(snapshot.keymap, default_keymap());
        assert_eq!(snapshot.actions, []);
        assert_eq!((snapshot.locale, snapshot.theme.as_str()), (Locale::english(), DEFAULT_THEME));
    }

    #[test]
    fn a_setting_update_is_saved_and_published() {
        let setup = engine_on(TREE, Vec::new());
        let update = SettingUpdate { key: LOCALE_SETTING.to_owned(), value: SettingValue::Text("en".to_owned()) };
        setup.engine.update_setting(update.clone()).unwrap();
        let expected = Event::SettingChanged { key: update.key, value: update.value };
        assert_eq!(next_event(&setup.events, |e| matches!(e, Event::SettingChanged { .. })), expected);
        let saved = setup.store.saved();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].values.get(LOCALE_SETTING), Some(&SettingValue::Text("en".to_owned())));
        let snapshot = setup.engine.hello(&["en-US".to_owned()]).unwrap();
        assert_eq!(snapshot.locale, Locale::english());
    }

    #[test]
    fn opening_a_folder_lists_it() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        let loading = panel_event(&setup.events, PanelId::Left, |_| true);
        assert_eq!(loading.listing, ListingState::Loading);
        let docs = ready(&setup.events, PanelId::Left);
        assert_eq!(docs.folder.segments, ["home", "docs"]);
        assert_eq!(names(&docs), ["inner.txt"]);
    }

    #[test]
    fn moving_the_cursor_publishes_the_panel() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        setup.engine.move_cursor(PanelId::Left, CursorMove::Next).unwrap();
        let moved = panel_event(&setup.events, PanelId::Left, |_| true);
        assert_eq!(moved.cursor, Some(id_of(&left, "a.txt")));
    }

    #[test]
    fn toggling_the_selection_publishes_the_panel() {
        let setup = engine_on(TREE, Vec::new());
        let (_, right) = both_ready(&setup);
        let file = id_of(&right, "a.txt");
        setup.engine.toggle_select(PanelId::Right, file).unwrap();
        let toggled = panel_event(&setup.events, PanelId::Right, |_| true);
        assert_eq!(toggled.selected, [file]);
    }

    #[test]
    fn activating_a_panel_publishes_it() {
        let setup = engine_on(TREE, Vec::new());
        setup.engine.activate_panel(PanelId::Right).unwrap();
        next_event(&setup.events, |event| *event == Event::ActivePanelChanged { panel: PanelId::Right });
        assert_eq!(setup.engine.snapshot().unwrap().active, PanelId::Right);
    }

    #[test]
    fn a_new_zone_is_published_with_a_fresh_id() {
        let setup = engine_on(TREE, Vec::new());
        let disk = setup.engine.snapshot().unwrap().zones[0].id;
        let first = connect_stick(&setup, Arc::new(stick_source()));
        assert_ne!(first, disk);
        setup.zones.remove(&ZoneKey::new(STICK));
        assert_eq!(zones_changed(&setup.events).len(), 1);
        let again = connect_stick(&setup, Arc::new(stick_source()));
        assert!(again != first && again != disk);
    }

    #[test]
    fn dropping_the_engine_shuts_it_down() {
        let setup = engine_on(TREE, Vec::new());
        both_ready(&setup);
        let (held, _gate) = stick_source().held();
        let held = Arc::new(held);
        let stick = connect_stick(&setup, Arc::clone(&held));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        panel_event(&setup.events, PanelId::Left, |view| view.zone == stick);

        drop(setup.engine);
        assert!(!rest_until_closed(&setup.events).iter().any(|event| is_ready_in(event, stick)));
    }

    #[test]
    fn the_zone_gone_status_gives_way_to_the_summary_after_the_next_command() {
        let setup = engine_on(TREE, Vec::new());
        unplug_the_stick_under_both_panels(&setup);
        setup.engine.move_cursor(PanelId::Left, CursorMove::Last).unwrap();
        let moved = panel_event(&setup.events, PanelId::Left, |_| true);
        assert_eq!(moved.status.key().as_str(), "core.panel.summary");
        assert_eq!(setup.engine.snapshot().unwrap().right.status.key().as_str(), "core.panel.zone-gone");
    }
}
