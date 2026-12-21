//! Browsing through the engine's public API, on the fakes of the ports.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};

use crate::support::{
    GUARD, Setup, applications, assert_no_event_before_the_barrier, engine_denying, engine_on, engine_with_navigation,
    home, next_event, ports, zones_where,
};
use commander_core::{
    CancelToken, Capabilities, CommandError, CursorMove, DEFAULT_THEME, EntryId, EntryKind, Event, FolderSource,
    LOCALE_SETTING, ListingSink, ListingState, Locale, PanelId, PanelView, PathStart, SelectRequest, SettingUpdate,
    SettingValue, SourceError, StoreError, Text, ZoneId, ZoneInfo, ZoneKey, ZoneKind, ZoneState, default_keymap,
};
use commander_engine::{Engine, EngineConfig, EngineError, Registry};
use commander_testing::{FakeFolderSource, FakeZones, Gate, MemoryNavigation, Node};
use helpers::*;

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
            state: ZoneState::Ready,
            parts: None,
            epoch: 0,
            volume: None,
        }
    }

    pub(crate) fn stick_source() -> FakeFolderSource {
        FakeFolderSource::new(Path::new(STICK), &[Node::File("photo.jpg", 9)]).unwrap()
    }

    /// `count` files named `home/<folder>/f<number>`, in listing order.
    pub(crate) fn many_files(folder: &str, count: usize) -> Vec<String> {
        (0..count).map(|at| format!("home/{folder}/f{at:06}")).collect()
    }

    /// The engine's setup over `home` holding the folder `big` with `count` files; both panels list `home`.
    pub(crate) fn engine_with_big_folder(count: usize) -> Setup {
        let paths = many_files("big", count);
        let nodes: Vec<Node<'_>> = paths.iter().map(|path| Node::File(path, 1)).collect();
        engine_on(&nodes, Vec::new())
    }

    /// The next `PanelChanged` of `panel` that `wanted` accepts.
    pub(crate) fn panel_event(
        events: &Receiver<Event>,
        panel: PanelId,
        wanted: impl Fn(&PanelView) -> bool,
    ) -> PanelView {
        let event = next_event(events, |event| {
            assert!(!matches!(event, Event::OpenFailed { .. }), "an unexpected {event:?}");
            matches!(event, Event::PanelChanged { panel: changed, view } if *changed == panel && wanted(view))
        });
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
        zones_where(events, |_| true)
    }

    /// Connects the stick read through `source` and returns its id.
    pub(crate) fn connect_stick(setup: &Setup, source: Arc<FakeFolderSource>) -> ZoneId {
        setup.zones.add(stick(), source);
        zones_changed(&setup.events).into_iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id
    }

    pub(crate) fn id_of(view: &PanelView, name: &str) -> EntryId {
        view.rows.entries.iter().find(|entry| entry.name == name).unwrap().id
    }

    pub(crate) fn names(view: &PanelView) -> Vec<&str> {
        view.rows.entries.iter().map(|entry| entry.name.as_str()).collect()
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

    /// The stick's `DCIM` folder, which `HoldingDcim` holds.
    pub(crate) const DCIM: &str = "/Volumes/Stick/DCIM";

    /// The stick with the folder `DCIM`, whose listing waits for `gate`; every other listing is answered at once.
    pub(crate) struct HoldingDcim {
        pub(crate) inner: FakeFolderSource,
        pub(crate) gate: Gate,
    }

    impl HoldingDcim {
        pub(crate) fn new() -> Self {
            let nodes = [Node::Folder("DCIM"), Node::File("DCIM/1.jpg", 4), Node::File("photo.jpg", 9)];
            Self { inner: FakeFolderSource::new(Path::new(STICK), &nodes).unwrap(), gate: Gate::new() }
        }
    }

    impl FolderSource for HoldingDcim {
        fn capabilities(&self) -> Capabilities {
            self.inner.capabilities()
        }

        fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
            if folder == Path::new(DCIM) {
                self.gate.wait_or_cancel(cancel);
            }
            self.inner.list(folder, cancel, sink)
        }
    }

    /// The stick with the folders `a/b/c`; once `hold` names a folder, its listings wait for `gate` (or a cancel).
    pub(crate) struct HoldingLater {
        inner: FakeFolderSource,
        held: Mutex<Option<PathBuf>>,
        pub(crate) gate: Gate,
    }

    impl HoldingLater {
        pub(crate) fn new() -> Self {
            let nodes = [Node::Folder("a/b/c"), Node::File("a/b/c/f.txt", 1)];
            let inner = FakeFolderSource::new(Path::new(STICK), &nodes).unwrap();
            Self { inner, held: Mutex::new(None), gate: Gate::new() }
        }

        /// From now on the listings of `folder` (below the stick's root; `""`: the root) wait for the gate.
        pub(crate) fn hold(&self, folder: &str) {
            *self.held.lock().unwrap() = Some(Path::new(STICK).join(folder));
        }

        pub(crate) fn listings(&self) -> usize {
            self.inner.listings()
        }
    }

    impl FolderSource for HoldingLater {
        fn capabilities(&self) -> Capabilities {
            self.inner.capabilities()
        }

        fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
            let held = self.held.lock().unwrap().clone();
            if held.as_deref() == Some(folder) && !self.gate.wait_or_cancel(cancel) {
                return Err(SourceError::Cancelled);
            }
            self.inner.list(folder, cancel, sink)
        }
    }

    /// Shows the stick read through a `HoldingLater` in the left panel and opens its folders `names` one by one.
    pub(crate) fn left_down_the_stick(setup: &Setup, names: &[&str]) -> Arc<HoldingLater> {
        both_ready(setup);
        let source = Arc::new(HoldingLater::new());
        let stick = connect_stick_over(setup, Arc::clone(&source) as Arc<dyn FolderSource>);
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        let mut shown =
            panel_event(&setup.events, PanelId::Left, |view| view.zone == stick && view.listing == ListingState::Ready);
        for name in names {
            setup.engine.open_entry(PanelId::Left, id_of(&shown, name)).unwrap();
            shown = ready(&setup.events, PanelId::Left);
        }
        source
    }

    /// The left panel's next `Loading` view.
    pub(crate) fn loading(events: &Receiver<Event>) -> PanelView {
        panel_event(events, PanelId::Left, |view| view.listing == ListingState::Loading)
    }

    /// Connects the stick read through `source` (any source) and returns its id.
    pub(crate) fn connect_stick_over(setup: &Setup, source: Arc<dyn FolderSource>) -> ZoneId {
        setup.zones.add(stick(), source);
        zones_changed(&setup.events).into_iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id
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

    /// A source that says, once its gate is open, that its zone is listed as others now; no cancel ends it.
    pub(crate) struct Answering(pub(crate) Gate);

    impl FolderSource for Answering {
        fn capabilities(&self) -> Capabilities {
            Capabilities::none()
        }

        fn list(&self, _: &Path, _: &CancelToken, _: &mut dyn ListingSink) -> Result<(), SourceError> {
            self.0.wait_or_cancel(&CancelToken::new());
            Err(SourceError::Answered)
        }
    }

    pub(crate) fn zone(key: &str, kind: ZoneKind) -> ZoneInfo {
        ZoneInfo { key: ZoneKey::new(key), kind, name: key.to_owned(), root: "/".into(), ..stick() }
    }

    /// Waits until the left panel's open fails, checks that the panel shows what it showed `before`, and returns why.
    pub(crate) fn kept_with(setup: &Setup, before: &PanelView) -> SourceError {
        let mut shown = None;
        loop {
            match setup.events.recv_timeout(GUARD).unwrap() {
                Event::PanelChanged { panel: PanelId::Left, view } => {
                    assert_eq!((view.zone, &view.folder), (before.zone, &before.folder), "the panel left its folder");
                    shown = Some(view.listing);
                }
                Event::OpenFailed { panel, reason } => {
                    assert_eq!((panel, shown), (PanelId::Left, Some(ListingState::Ready)));
                    let known = [SourceError::Gone, SourceError::Answered];
                    return known.into_iter().find(|error| Text::new(error.text()) == reason).unwrap();
                }
                _ => {}
            }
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
    fn a_session_store_that_fails_every_save_changes_nothing() {
        let failing = MemoryNavigation::failing(StoreError::Io { kind: std::io::ErrorKind::PermissionDenied });
        let setup = engine_with_navigation(TREE, failing);
        let (left, right) = both_ready(&setup);
        for view in [left, right] {
            assert!(matches!(view.folder.start, PathStart::Home { .. }), "{view:?}");
        }
        assert_eq!(setup.navigation.sessions(), []);
    }

    #[test]
    fn open_parent_at_the_root_does_nothing() {
        let setup = engine_on(TREE, Vec::new());
        both_ready(&setup);
        setup.engine.open_ancestor(PanelId::Left, 0).unwrap();
        let root = ready(&setup.events, PanelId::Left);
        assert!(root.folder.segments.is_empty() && !names(&root).contains(&".."));
        assert_eq!(root.folder.start, PathStart::ZoneRoot);
        assert_eq!(setup.engine.open_parent(PanelId::Left), Ok(()));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn open_parent_while_the_zones_root_is_pending_starts_nothing_more() {
        let setup = engine_on(TREE, Vec::new());
        let source = left_down_the_stick(&setup, &["a"]);
        source.hold("");
        setup.engine.open_parent(PanelId::Left).unwrap();
        assert_eq!(loading(&setup.events).folder.segments, ["a"]);
        assert!(source.gate.wait_until_reached());
        let listings = source.listings();

        assert_eq!(setup.engine.open_parent(PanelId::Left), Ok(()));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(source.listings(), listings);
    }

    #[test]
    fn open_ancestor_at_or_below_the_current_depth_does_nothing() {
        let setup = engine_on(TREE, Vec::new());
        both_ready(&setup);
        assert_eq!(setup.engine.open_ancestor(PanelId::Left, 2), Ok(()));
        assert_eq!(setup.engine.open_ancestor(PanelId::Left, 9), Ok(()));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_panel_changed_never_carries_more_than_256_rows() {
        let setup = engine_with_big_folder(100_000);
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "big")).unwrap();
        let listed = panel_event(&setup.events, PanelId::Left, |view| {
            view.listing == ListingState::Ready && view.total == 100_001
        });
        assert_eq!((listed.total, listed.rows.entries.len()), (100_001, 64));

        setup.engine.show_rows(PanelId::Left, 0, 100_000).unwrap();
        let shown = panel_event(&setup.events, PanelId::Left, |_| true);
        assert_eq!((shown.total, shown.rows.entries.len()), (100_001, 256));
    }

    #[test]
    fn holding_page_down_to_the_end_stops_on_the_last_row() {
        let setup = engine_with_big_folder(100_000);
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "big")).unwrap();
        panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Ready && view.total == 100_001);
        for _ in 0..1_600 {
            setup.engine.move_cursor(PanelId::Left, CursorMove::PageDown).unwrap();
        }
        let end = setup.engine.snapshot().unwrap().left;
        assert_eq!(end.cursor.map(|at| at.index), Some(100_000));
        assert_eq!(end.rows.first + 64, 100_001);
    }

    #[test]
    fn does_not_start_without_a_startup_disk() {
        let zones = Arc::new(FakeZones::new().with(stick(), Arc::new(stick_source())));
        let started = Engine::new(
            Registry::new().expect("a registry"),
            ports(&zones),
            EngineConfig { home: home(), applications: applications() },
        );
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
    fn the_startup_disk_opens_at_home_when_the_other_panel_is_on_another_zone() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        ready(&setup.events, PanelId::Left);
        let stick = connect_stick(&setup, Arc::new(stick_source()));
        setup.engine.open_zone(PanelId::Right, stick).unwrap();
        ready(&setup.events, PanelId::Right);

        setup.engine.open_zone(PanelId::Left, left.zone).unwrap();
        let home = ready(&setup.events, PanelId::Left);
        assert_eq!((home.zone, home.folder.segments.join("/")), (left.zone, "home".to_owned()));
        assert_eq!(home.folder.start, PathStart::Home { depth: 1 });
    }

    #[test]
    fn a_volume_opens_at_its_root_when_the_other_panel_is_on_another_zone() {
        let setup = engine_on(TREE, Vec::new());
        both_ready(&setup);
        let stick = connect_stick(&setup, Arc::new(stick_source()));

        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        let root = ready(&setup.events, PanelId::Left);
        assert_eq!((root.zone, root.folder.segments.len()), (stick, 0));
        assert_eq!(root.folder.start, PathStart::ZoneRoot);
        assert_eq!(names(&root), ["photo.jpg"]);
    }

    #[test]
    fn the_other_panels_folder_that_cannot_be_listed_keeps_the_panel_and_sends_open_failed() {
        let setup = engine_denying(TREE, &["home"]);
        let disk = panel_event(&setup.events, PanelId::Right, |view| view.listing == ListingState::Failed);
        let stick = connect_stick(&setup, Arc::new(stick_source()));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        let on_stick =
            panel_event(&setup.events, PanelId::Left, |view| view.zone == stick && view.listing == ListingState::Ready);

        setup.engine.open_zone(PanelId::Left, disk.zone).unwrap();
        let failed = next_event(&setup.events, |event| matches!(event, Event::OpenFailed { .. }));
        let reason = Text::new(SourceError::PermissionDenied.text());
        assert_eq!(failed, Event::OpenFailed { panel: PanelId::Left, reason });
        assert_eq!(setup.engine.snapshot().unwrap().left, on_stick);
    }

    #[test]
    fn a_command_on_a_loading_panel_is_refused_as_an_unknown_entry() {
        let setup = engine_denying(TREE, &["home"]);
        let (held, _gate) = stick_source().held();
        let stick = connect_stick(&setup, Arc::new(held));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        let loading = panel_event(&setup.events, PanelId::Left, |view| view.zone == stick);
        assert_eq!((loading.listing, loading.total), (ListingState::Loading, 0));
        let entry = EntryId::new(1);
        let unknown = Err(CommandError::UnknownEntry { entry });
        assert_eq!(setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry }), unknown);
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
        panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Loading);
        assert!(gate.wait_until_reached());

        setup.engine.open_zone(PanelId::Left, right.zone).unwrap();
        let left = ready(&setup.events, PanelId::Left);
        assert_eq!(left.zone, right.zone);
        gate.open();
        drop(setup.engine);

        assert!(!rest_until_closed(&setup.events).iter().any(|event| is_ready_in(event, stick)));
        assert_eq!(held.listings(), 1);
    }

    #[test]
    fn an_unreadable_folder_keeps_the_panel_and_sends_open_failed() {
        let setup = engine_denying(TREE, &["home/docs"]);
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();

        let back = ready(&setup.events, PanelId::Left);
        let reason = Text::new(SourceError::PermissionDenied.text());
        let failed = next_event(&setup.events, |event| matches!(event, Event::OpenFailed { .. }));
        assert_eq!(failed, Event::OpenFailed { panel: PanelId::Left, reason });
        assert_eq!(back, left);
        assert_eq!(setup.engine.snapshot().unwrap().left, left);
    }

    #[test]
    fn the_other_panel_is_untouched_by_an_open_failed() {
        let setup = engine_denying(TREE, &["home/docs"]);
        let (left, right) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::OpenFailed { .. }));
        assert_eq!(setup.engine.snapshot().unwrap().right, right);
    }

    #[test]
    fn the_first_listing_that_fails_shows_failed() {
        let setup = engine_denying(TREE, &["home"]);
        let mut failed = Vec::new();
        while failed.len() < 2 {
            let event = next_event(&setup.events, |event| {
                assert!(!matches!(event, Event::OpenFailed { .. }), "an unexpected {event:?}");
                matches!(event, Event::PanelChanged { .. })
            });
            if let Event::PanelChanged { view, .. } = event
                && view.listing == ListingState::Failed
            {
                failed.push(view);
            }
        }
        for view in failed {
            assert_eq!(view.status, Text::new(SourceError::PermissionDenied.text()));
            assert_eq!(view.rows.entries, []);
        }
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_cancelled_open_sends_no_open_failed() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        let (held, gate) = stick_source().held();
        let stick = connect_stick(&setup, Arc::new(held));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Loading);
        setup.engine.open_zone(PanelId::Left, left.zone).unwrap();
        ready(&setup.events, PanelId::Left);
        gate.open();
        drop(setup.engine);
        let rest = rest_until_closed(&setup.events);
        assert!(!rest.iter().any(|event| matches!(event, Event::OpenFailed { .. })), "{rest:?}");
    }

    /// Only a panel that shows a gone zone goes home: this one still shows its own folder, so it keeps it, and the open
    /// ends in words of its own. A phone that answers leaves its zone this way in the middle of the open.
    #[test]
    fn a_zone_removed_under_a_pending_open_keeps_the_panel_and_says_gone() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        let (held, gate) = stick_source().held();
        let stick = connect_stick(&setup, Arc::new(held));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Loading);
        setup.zones.remove(&ZoneKey::new(STICK));
        assert_eq!(zones_changed(&setup.events).len(), 1);
        gate.open();

        assert_eq!(kept_with(&setup, &left), SourceError::Gone);
        assert_eq!(setup.engine.open_zone(PanelId::Left, left.zone), Ok(()));
    }

    #[test]
    fn an_open_of_a_zone_that_answers_keeps_the_panel_and_says_so() {
        for answers_first in [false, true] {
            let setup = engine_on(TREE, Vec::new());
            let (left, _) = both_ready(&setup);
            let source = Arc::new(Answering(Gate::new()));
            setup.zones.add(zone("phone:1", ZoneKind::Phone), Arc::clone(&source) as _);
            let phone = zones_changed(&setup.events).into_iter().find(|zone| zone.kind == ZoneKind::Phone).unwrap().id;
            setup.engine.open_zone(PanelId::Left, phone).unwrap();
            panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Loading);
            let replace = || {
                setup.zones.remove(&ZoneKey::new("phone:1"));
                for key in ["phone:1:1", "phone:1:2"] {
                    setup.zones.add(zone(key, ZoneKind::Phone), Arc::new(stick_source()));
                }
                zones_where(&setup.events, |zones| zones.len() == 3);
            };

            if answers_first {
                source.0.open();
                assert_eq!(kept_with(&setup, &left), SourceError::Answered);
                replace();
            } else {
                replace();
                source.0.open();
                assert_eq!(kept_with(&setup, &left), SourceError::Answered);
            }

            let now = setup.engine.snapshot().unwrap();
            assert_eq!((now.left.zone, now.left.listing, now.zones.len()), (left.zone, ListingState::Ready, 3));
        }
    }

    #[test]
    fn a_panel_that_shows_a_zone_that_goes_away_still_goes_home_while_it_opens_another() {
        let setup = engine_on(TREE, Vec::new());
        let disk = setup.engine.snapshot().unwrap().left.zone;
        show_the_stick_in_both_panels(&setup);
        let source = Arc::new(Answering(Gate::new()));
        setup.zones.add(zone("phone:1", ZoneKind::Phone), Arc::clone(&source) as _);
        let phone = zones_changed(&setup.events).into_iter().find(|zone| zone.kind == ZoneKind::Phone).unwrap().id;
        setup.engine.open_zone(PanelId::Left, phone).unwrap();
        panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Loading);

        setup.zones.remove(&ZoneKey::new(STICK));
        assert_eq!(zones_changed(&setup.events).len(), 2);
        source.0.open();

        // `ready` refuses an `OpenFailed` on the way: the open was cancelled.
        let home = ready(&setup.events, PanelId::Left);
        assert_eq!((home.zone, home.status.key().as_str()), (disk, "core.panel.zone-gone"));
    }

    #[test]
    fn a_source_that_panics_ends_the_open_as_failed() {
        let setup = engine_on(TREE, Vec::new());
        both_ready(&setup);
        setup.zones.add(stick(), Arc::new(Panicking));
        let stick = zones_changed(&setup.events).into_iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id;
        setup.engine.open_zone(PanelId::Left, stick).unwrap();

        let failed = next_event(&setup.events, |event| matches!(event, Event::OpenFailed { .. }));
        assert_eq!(failed, Event::OpenFailed { panel: PanelId::Left, reason: Text::new(SourceError::Failed.text()) });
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
        assert_eq!(names(&left), ["..", "docs", "a.txt"]);
        assert_eq!(left.status.key().as_str(), "core.panel.zone-gone");
        assert_eq!(setup.engine.snapshot().unwrap().zones.len(), 1);
    }

    #[test]
    fn a_stick_mounted_anew_at_the_same_path_sends_its_panels_home() {
        let setup = engine_on(TREE, Vec::new());
        let home_zone = setup.engine.snapshot().unwrap().left.zone;
        show_the_stick_in_both_panels(&setup);
        let old = setup.engine.snapshot().unwrap().left.zone;

        let other = FakeFolderSource::new(Path::new(STICK), &[Node::File("other.txt", 1)]).unwrap();
        setup.zones.add(ZoneInfo { epoch: stick().epoch + 1, ..stick() }, Arc::new(other));

        let (left, right) = both_ready(&setup);
        for view in [&left, &right] {
            assert_eq!(view.zone, home_zone);
            assert_eq!(view.folder.segments, ["home"]);
            assert_eq!(view.status.key().as_str(), "core.panel.zone-gone");
        }
        let zones = setup.engine.snapshot().unwrap().zones;
        assert_eq!(zones.len(), 2);
        assert!(zones.iter().all(|zone| zone.id != old), "{zones:?}");
        assert_eq!(setup.engine.open_zone(PanelId::Left, old), Err(CommandError::UnknownZone { zone: old }));
    }

    #[test]
    fn an_ejected_volume_moves_its_panel_home_and_leaves_the_other() {
        let setup = engine_on(TREE, Vec::new());
        let (home_view, _) = both_ready(&setup);
        let stick = connect_stick(&setup, Arc::new(stick_source()));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        panel_event(&setup.events, PanelId::Left, |view| view.zone == stick && view.listing == ListingState::Ready);
        let right = setup.engine.snapshot().unwrap().right;

        setup.zones.remove(&ZoneKey::new(STICK));

        let mut zones = None;
        let left = loop {
            match setup.events.recv_timeout(GUARD).unwrap() {
                Event::ZonesChanged { zones: changed } => zones = Some(changed),
                Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready => {
                    break view;
                }
                Event::PanelChanged { panel: PanelId::Left, .. } | Event::MenuChanged { .. } => {}
                other => unreachable!("only the zones and the left panel change: {other:?}"),
            }
        };
        assert!(zones.unwrap().iter().all(|zone| zone.id != stick && zone.kind != ZoneKind::Volume));
        assert_eq!(left.zone, home_view.zone);
        assert_eq!(left.folder.segments, ["home"]);
        assert_eq!(left.status.key().as_str(), "core.panel.zone-gone");
        assert_eq!(setup.engine.snapshot().unwrap().right, right);
        assert_no_event_before_the_barrier(&setup);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_zone_tab_opens_the_other_panels_folder_even_in_the_zone_already_shown() {
        let setup = engine_on(TREE, Vec::new());
        let (left, right) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        let docs = ready(&setup.events, PanelId::Left);

        setup.engine.open_zone(PanelId::Right, right.zone).unwrap();
        let opened = ready(&setup.events, PanelId::Right);
        assert_eq!((opened.zone, &opened.folder), (docs.zone, &docs.folder));
        assert_eq!(names(&opened), ["..", "inner.txt"]);
    }

    #[test]
    fn a_zone_tab_opens_the_folder_the_other_panel_is_going_to() {
        let setup = engine_on(TREE, Vec::new());
        both_ready(&setup);
        let source = Arc::new(HoldingDcim::new());
        let stick = connect_stick_over(&setup, Arc::clone(&source) as Arc<dyn FolderSource>);
        setup.engine.open_zone(PanelId::Right, stick).unwrap();
        let root = ready(&setup.events, PanelId::Right);
        setup.engine.open_entry(PanelId::Right, id_of(&root, "DCIM")).unwrap();
        panel_event(&setup.events, PanelId::Right, |view| view.listing == ListingState::Loading);

        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        source.gate.open();
        let left =
            panel_event(&setup.events, PanelId::Left, |view| view.zone == stick && view.listing == ListingState::Ready);
        assert_eq!(left.folder.segments, ["DCIM"]);
        assert_eq!(left.folder.start, PathStart::ZoneRoot);
        assert_eq!(names(&left), ["..", "1.jpg"]);
    }

    #[test]
    fn the_path_starts_at_home_at_home_and_below_it_and_at_the_root_above_it() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        assert_eq!(left.folder.segments, ["home"]);
        assert_eq!(left.folder.start, PathStart::Home { depth: 1 });
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        let docs = ready(&setup.events, PanelId::Left);
        assert_eq!(docs.folder.segments, ["home", "docs"]);
        assert_eq!(docs.folder.start, PathStart::Home { depth: 1 });

        setup.engine.open_ancestor(PanelId::Left, 0).unwrap();
        let root = ready(&setup.events, PanelId::Left);
        assert_eq!((root.folder.segments.len(), root.folder.start), (0, PathStart::ZoneRoot));
    }

    #[test]
    fn the_old_rows_stay_on_screen_while_loading() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        let (held, _gate) = stick_source().held();
        let stick = connect_stick(&setup, Arc::new(held));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();

        let loading = panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Loading);
        assert_eq!(
            (loading.zone, loading.folder, loading.rows, loading.cursor),
            (left.zone, left.folder, left.rows, left.cursor)
        );
        assert_eq!(loading.status.key().as_str(), "core.panel.loading");
    }

    #[test]
    fn keys_still_work_after_an_open_failed() {
        let setup = engine_denying(TREE, &["home/docs"]);
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        ready(&setup.events, PanelId::Left);
        next_event(&setup.events, |event| matches!(event, Event::OpenFailed { .. }));

        assert_eq!(setup.engine.move_cursor(PanelId::Left, CursorMove::Next), Ok(()));
        let moved = panel_event(&setup.events, PanelId::Left, |_| true);
        assert_eq!(moved.cursor.map(|at| at.index), Some(1));
    }

    #[test]
    fn a_command_on_the_old_rows_works_while_loading() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        let (held, _gate) = stick_source().held();
        let stick = connect_stick(&setup, Arc::new(held));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Loading);

        let entry = id_of(&left, "a.txt");
        assert_eq!(setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry }), Ok(()));
        let selected = panel_event(&setup.events, PanelId::Left, |_| true);
        assert_eq!((selected.listing, selected.selected), (ListingState::Loading, 1));
        assert_eq!(setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry }), Ok(()));
        let moved = panel_event(&setup.events, PanelId::Left, |_| true);
        assert_eq!(moved.cursor.map(|at| at.entry), Some(entry));
    }

    #[test]
    fn a_folder_that_opens_replaces_the_old_listing() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        let opened = ready(&setup.events, PanelId::Left);
        assert_eq!(opened.folder.segments, ["home", "docs"]);
        assert_eq!(names(&opened), ["..", "inner.txt"]);
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_folder_below_the_root_lists_the_parent_row_first() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        assert_eq!(left.rows.entries[0].kind, EntryKind::Parent);
        assert_eq!(left.total, 3);
        assert_eq!(left.cursor.map(|at| at.index), Some(0));
    }

    #[test]
    fn opening_the_parent_row_goes_up_to_the_left_folder() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        let docs = ready(&setup.events, PanelId::Left);
        setup.engine.open_entry(PanelId::Left, id_of(&docs, "..")).unwrap();
        let above = ready(&setup.events, PanelId::Left);
        assert_eq!(above.folder.segments, ["home"]);
        assert_eq!(above.cursor.map(|at| at.entry), Some(id_of(&above, "docs")));
    }

    #[test]
    fn open_parent_lands_on_the_folder_left() {
        let setup = engine_with_big_folder(200);
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "big")).unwrap();
        ready(&setup.events, PanelId::Left);
        setup.engine.open_parent(PanelId::Left).unwrap();
        let above = ready(&setup.events, PanelId::Left);
        assert_eq!(above.folder.segments, ["home"]);
        assert_eq!(above.cursor.map(|at| at.index), Some(1));
        assert_eq!(names(&above), ["..", "big"]);
    }

    #[test]
    fn a_second_open_parent_goes_up_from_the_folder_being_opened() {
        let setup = engine_on(TREE, Vec::new());
        let source = left_down_the_stick(&setup, &["a", "b"]);
        source.hold("a");
        setup.engine.open_parent(PanelId::Left).unwrap();
        loading(&setup.events);
        assert!(source.gate.wait_until_reached());

        setup.engine.open_parent(PanelId::Left).unwrap();
        let root = ready(&setup.events, PanelId::Left);
        assert_eq!(root.folder.segments, Vec::<String>::new());
        assert_eq!(root.cursor.map(|at| at.entry), Some(id_of(&root, "a")));
    }

    #[test]
    fn open_ancestor_while_an_open_is_pending_counts_in_the_folder_shown() {
        let setup = engine_on(TREE, Vec::new());
        let source = left_down_the_stick(&setup, &["a", "b", "c"]);
        source.hold("a");
        setup.engine.open_ancestor(PanelId::Left, 1).unwrap();
        loading(&setup.events);
        assert!(source.gate.wait_until_reached());

        setup.engine.open_ancestor(PanelId::Left, 2).unwrap();
        let above = ready(&setup.events, PanelId::Left);
        assert_eq!(above.folder.segments, ["a", "b"]);
        assert_eq!(above.cursor.map(|at| at.entry), Some(id_of(&above, "c")));
    }

    #[test]
    fn open_parent_lands_past_row_64() {
        let folders: Vec<String> = (0..100).map(|at| format!("home/d{at:03}")).collect();
        let tree: Vec<Node<'_>> = folders.iter().map(|path| Node::Folder(path)).collect();
        let setup = engine_on(&tree, Vec::new());
        both_ready(&setup);
        setup.engine.show_rows(PanelId::Left, 80, 30).unwrap();
        let far = panel_event(&setup.events, PanelId::Left, |_| true);
        setup.engine.open_entry(PanelId::Left, id_of(&far, "d090")).unwrap();
        ready(&setup.events, PanelId::Left);
        setup.engine.open_parent(PanelId::Left).unwrap();
        let above = ready(&setup.events, PanelId::Left);
        let at = above.cursor.unwrap();
        assert_eq!(at.index, 91);
        assert!(above.rows.first <= at.index && at.index < above.rows.first + 64);
        assert!(above.rows.entries.iter().any(|row| row.id == at.entry && row.name == "d090"));
    }

    #[test]
    fn open_ancestor_opens_the_path_segment() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        ready(&setup.events, PanelId::Left);
        setup.engine.open_ancestor(PanelId::Left, 0).unwrap();
        let root = ready(&setup.events, PanelId::Left);
        assert_eq!(root.folder.segments, Vec::<String>::new());
        assert_eq!(root.cursor.map(|at| at.entry), Some(id_of(&root, "home")));
        setup.engine.open_ancestor(PanelId::Left, 0).unwrap();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn show_rows_publishes_the_rows_asked_for() {
        let setup = engine_with_big_folder(300);
        let (left, _) = both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "big")).unwrap();
        let listed =
            panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Ready && view.total == 301);
        setup.engine.show_rows(PanelId::Left, 200, 5).unwrap();
        let shown = panel_event(&setup.events, PanelId::Left, |_| true);
        assert_eq!(
            (shown.rows.first, names(&shown)),
            (200, ["f000199", "f000200", "f000201", "f000202", "f000203"].to_vec())
        );
        assert_eq!(shown.cursor, listed.cursor);
    }

    #[test]
    fn a_new_listing_keeps_the_window_size() {
        let setup = engine_with_big_folder(300);
        let (left, _) = both_ready(&setup);
        setup.engine.show_rows(PanelId::Left, 0, 2).unwrap();
        setup.engine.open_entry(PanelId::Left, id_of(&left, "big")).unwrap();
        let listed =
            panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Ready && view.total == 301);
        assert_eq!((listed.rows.first, listed.rows.entries.len()), (0, 2));
    }

    #[test]
    fn both_panels_start_listing_the_home_folder() {
        let setup = engine_on(TREE, Vec::new());
        let disk = setup.engine.snapshot().unwrap().zones[0].id;
        let (left, right) = both_ready(&setup);
        for view in [&left, &right] {
            assert_eq!(view.zone, disk);
            assert_eq!(view.folder.segments, ["home"]);
            assert_eq!(names(view), ["..", "docs", "a.txt"]);
            assert_eq!(view.cursor.map(|at| (at.entry, at.index)), Some((view.rows.entries[0].id, 0)));
            assert_eq!(view.status.key().as_str(), "core.panel.summary");
        }
        assert!(left.rows.entries.iter().all(|entry| !right.rows.entries.iter().any(|other| other.id == entry.id)));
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
        assert_eq!(names(&docs), ["..", "inner.txt"]);
    }

    #[test]
    fn moving_the_cursor_publishes_the_panel() {
        let setup = engine_on(TREE, Vec::new());
        let (left, _) = both_ready(&setup);
        setup.engine.move_cursor(PanelId::Left, CursorMove::Next).unwrap();
        let moved = panel_event(&setup.events, PanelId::Left, |_| true);
        assert_eq!(moved.cursor.map(|at| at.entry), Some(id_of(&left, "docs")));
    }

    #[test]
    fn toggling_the_selection_publishes_the_panel() {
        let setup = engine_on(TREE, Vec::new());
        let (_, right) = both_ready(&setup);
        let file = id_of(&right, "a.txt");
        setup.engine.select(PanelId::Right, SelectRequest::Toggle { entry: file }).unwrap();
        let toggled = panel_event(&setup.events, PanelId::Right, |_| true);
        assert_eq!(toggled.selected, 1);
        assert!(toggled.rows.entries.iter().any(|row| row.id == file && row.selected));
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
        panel_event(&setup.events, PanelId::Left, |view| view.listing == ListingState::Loading);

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

    #[test]
    fn opening_a_folder_clears_the_zone_gone_status() {
        let setup = engine_on(TREE, Vec::new());
        let left = unplug_the_stick_under_both_panels(&setup);
        setup.engine.open_entry(PanelId::Left, id_of(&left, "docs")).unwrap();
        let opened = panel_event(&setup.events, PanelId::Left, |view| {
            view.listing == ListingState::Ready && view.folder.segments.len() == 2
        });
        assert_eq!(opened.status.key().as_str(), "core.panel.summary");
    }
}
