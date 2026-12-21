//! The root and the Mac's folders, through the engine's public API.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_on, home, next_event, ports, root, wait_both_ready, zones_where,
};
use commander_core::{
    CommandError, Event, ListingState, PanelId, PanelView, Place, SourceError, Text, ZoneInfo, ZoneKey, ZoneKind,
    ZoneState,
};
use commander_engine::{Engine, EngineConfig, Registry};
use commander_testing::{FakeFolderSource, FakeZones, Node, startup_disk};

const LEFT: PanelId = PanelId::Left;
const STICK: &str = "/stick";

/// The home folder with the Mac's folders, `a` and a folder in the Applications folder.
const TREE: &[Node<'_>] = &[
    Node::Folder("home/a"),
    Node::Folder("home/Desktop"),
    Node::Folder("home/Documents"),
    Node::Folder("home/Downloads"),
    Node::Folder("Applications/Tool.app"),
];

fn listed(tree: &[Node<'_>]) -> Setup {
    let setup = engine_on(tree, Vec::new());
    wait_both_ready(&setup);
    setup
}

fn view_of(setup: &Setup, panel: PanelId) -> PanelView {
    let shown = setup.engine.snapshot().unwrap();
    if panel == PanelId::Left { shown.left } else { shown.right }
}

/// The name of the folder `view` shows.
fn folder(view: &PanelView) -> &str {
    view.folder.segments.last().map_or("", String::as_str)
}

/// `panel` once it is ready in the folder named `name`.
fn ready_in(setup: &Setup, panel: PanelId, name: &str) -> PanelView {
    let Event::PanelChanged { view, .. } = next_event(&setup.events, |event| {
        matches!(event, Event::PanelChanged { panel: changed, view }
            if *changed == panel && view.listing == ListingState::Ready && folder(view) == name)
    }) else {
        unreachable!("only a panel is awaited")
    };
    view
}

/// Opens `place` in the left panel and returns it once listed in `name`.
fn open_place(setup: &Setup, place: Place, name: &str) -> PanelView {
    setup.engine.open_place(LEFT, place).unwrap();
    ready_in(setup, LEFT, name)
}

fn stick_info() -> ZoneInfo {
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

mod negative {
    use super::*;

    #[test]
    fn a_missing_place_fails_as_an_open() {
        let setup = listed(&[Node::Folder("home/a")]);

        setup.engine.open_place(LEFT, Place::Desktop).unwrap();

        let Event::OpenFailed { panel, reason } =
            next_event(&setup.events, |event| matches!(event, Event::OpenFailed { .. }))
        else {
            unreachable!("only a failed open is awaited")
        };
        assert_eq!((panel, reason), (LEFT, Text::new(SourceError::NotFound.text())));
        let view = view_of(&setup, LEFT);
        assert_eq!((folder(&view), view.listing), ("home", ListingState::Ready));
    }

    #[test]
    fn a_place_in_no_zone_is_refused() {
        let zones = Arc::new(
            FakeZones::new()
                .with(startup_disk(&root(), "Disk"), Arc::new(FakeFolderSource::new(&root(), TREE).unwrap())),
        );
        let config = EngineConfig { home: home(), applications: PathBuf::from("/elsewhere/Applications") };
        let engine = Engine::new(Registry::new().unwrap(), ports(&zones), config).unwrap();

        assert_eq!(engine.open_place(LEFT, Place::Applications), Err(CommandError::Source(SourceError::NotFound)));
    }
}

mod positive {
    use super::*;

    #[test]
    fn each_place_opens_its_folder() {
        let setup = listed(TREE);

        open_place(&setup, Place::Desktop, "Desktop");
        open_place(&setup, Place::Documents, "Documents");
        open_place(&setup, Place::Downloads, "Downloads");
        let view = open_place(&setup, Place::Applications, "Applications");
        assert_eq!(view.rows.entries.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), ["..", "Tool.app"]);
        open_place(&setup, Place::Home, "home");
        let view = open_place(&setup, Place::Root, "");
        assert_eq!(view.folder.segments.len(), 0);
    }

    #[test]
    fn the_root_is_the_zones_root() {
        let setup = listed(TREE);
        setup.zones.add(
            stick_info(),
            Arc::new(FakeFolderSource::new(Path::new(STICK), &[Node::Folder("sub/inner")]).unwrap()),
        );
        let stick = zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.kind == ZoneKind::Volume))
            .iter()
            .find(|zone| zone.kind == ZoneKind::Volume)
            .unwrap()
            .id;
        setup.engine.open_zone(LEFT, stick).unwrap();
        ready_in(&setup, LEFT, "");
        let sub = view_of(&setup, LEFT).rows.entries.iter().find(|entry| entry.name == "sub").unwrap().id;
        setup.engine.open_entry(LEFT, sub).unwrap();
        ready_in(&setup, LEFT, "sub");

        let view = open_place(&setup, Place::Root, "");

        assert_eq!((view.zone, view.folder.segments.len()), (stick, 0));
    }

    #[test]
    fn a_place_is_history() {
        let setup = listed(TREE);
        let sub = view_of(&setup, LEFT).rows.entries.iter().find(|entry| entry.name == "a").unwrap().id;
        setup.engine.open_entry(LEFT, sub).unwrap();
        ready_in(&setup, LEFT, "a");

        open_place(&setup, Place::Home, "home");
        setup.engine.go_back(LEFT).unwrap();

        ready_in(&setup, LEFT, "a");
        setup.engine.go_forward(LEFT).unwrap();
        ready_in(&setup, LEFT, "home");
        assert_no_event_before_the_barrier(&setup);
    }
}
