//! Browsing real folders end to end in the core: the engine on the real local folder source and the real local zones
//! (disks in memory and a fake space) over a fixture tree. Folders are opened, left, paged and refused; the events are
//! compared with golden files, `UPDATE_GOLDEN=1 npm run test:e2e:core` rewrites them and the diff is read before
//! commit.
//!
//! The two start listings run on two threads, so recording starts only once both panels are ready, and an entry is
//! written by its name, never by its id.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use crate::lines::{Names, event_line, remember};
use crate::support::{GUARD, NO_LIMIT, assert_golden, settle, settle_with_space, space, spaces, wait_for};
use commander_core::{
    ByteSize, CursorMove, EntryId, Event, FunctionKeys, ListingState, NoZoneOperations, NullTrace, PanelId, PanelView,
    PreviewError, Space, VolumeKind,
};
use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_store::{DataFolder, FileSettingsStore};
use commander_system::{LocalContent, LocalZones};
use commander_testing::{
    FakeClock, FakeDesktop, FakeDisks, FakePreviews, FakePrograms, FakeSpace, FixedKeyboard, FixtureTree,
    MemoryNavigation, MemoryRecent, MemorySelectionList, Node, RecordingOperations, disk, startup_volume,
};

/// The engine on the startup disk "Disk" at `root` and the volume "USB" at `usb`, both panels in `home`, the real
/// settings file in `data`, the volumes' space read through `spaces`; no module.
fn browse_engine(root: &Path, home: &Path, usb: &Path, data: &Path, spaces: Arc<FakeSpace>) -> Engine {
    let disks = FakeDisks::new().with(startup_volume(root, "Disk")).with(disk(usb, "USB", VolumeKind::Removable));
    let ports = Ports {
        zones: Arc::new(LocalZones::new(Arc::new(disks), spaces, NO_LIMIT)),
        clock: Arc::new(FakeClock::at(0)),
        operations: Arc::new(RecordingOperations::new()),
        zone_operations: Arc::new(NoZoneOperations),
        settings: Arc::new(FileSettingsStore::new(DataFolder::open(data.to_path_buf()).expect("a data folder"))),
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
    let registry = Registry::new().expect("a registry");
    Engine::new(registry, ports, EngineConfig { home: home.to_path_buf(), applications: home.join("Applications") })
        .expect("an engine")
}

/// The fixture's files: `big` holds a thousand of them, so one window shows a part of the listing.
fn tree_nodes() -> Vec<String> {
    let mut paths: Vec<String> = ["Documents/report.txt", "Photos/a.jpg", "locked/inside.txt", "notes.txt"]
        .iter()
        .map(|path| format!("disk/Users/me/{path}"))
        .collect();
    paths.extend((0..1_000).map(|n| format!("disk/Users/me/big/file-{n:04}.txt")));
    paths.push("usb/readme.txt".to_owned());
    paths.push("data".to_owned());
    paths
}

/// Puts back the mode of a folder when dropped, so the tree can always be removed.
struct Mode(PathBuf);

impl Drop for Mode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

/// The tree and the engine on it; the tree is removed when this is dropped.
struct Setup {
    engine: Engine,
    events: Receiver<Event>,
    names: Names,
    log: Vec<String>,
    root: PathBuf,
    _tree: FixtureTree,
}

fn setup() -> Setup {
    let mut setup = started_over(Arc::new(spaces()));
    let snapshot = settle_with_space(&setup.engine, &setup.events);
    remember(&mut setup.names, &snapshot.left);
    remember(&mut setup.names, &snapshot.right);
    setup
}

/// The engine just started, its volumes' space read through `spaces`; nothing was waited for.
fn started_over(spaces: Arc<FakeSpace>) -> Setup {
    let paths = tree_nodes();
    let nodes: Vec<Node<'_>> =
        paths.iter().map(|path| if path == "data" { Node::Folder(path) } else { Node::File(path, 0) }).collect();
    let tree = FixtureTree::build(&nodes).unwrap();
    let root = tree.root().to_path_buf();
    let startup = root.join("disk");
    let engine = browse_engine(&startup, &startup.join("Users/me"), &root.join("usb"), &root.join("data"), spaces);
    let events = engine.subscribe();
    Setup { engine, events, names: Names::new(), log: Vec::new(), root, _tree: tree }
}

impl Setup {
    /// The id the left panel gives `name` now.
    fn id_of(&self, name: &str) -> EntryId {
        let left = self.engine.snapshot().unwrap().left;
        left.rows.entries.iter().find(|entry| entry.name == name).map(|entry| entry.id).unwrap()
    }

    /// Receives events up to and including the first `wanted` accepts, writing each one to the log.
    fn record_until(&mut self, wanted: impl Fn(&Event) -> bool) -> Event {
        loop {
            let event = self.events.recv_timeout(GUARD).expect("the awaited event within the guard");
            if matches!(event, Event::MenuChanged { .. }) {
                continue;
            }
            if let Event::PanelChanged { view, .. } = &event {
                remember(&mut self.names, view);
            }
            self.log.push(event_line(&event, &self.names, &self.root));
            if wanted(&event) {
                return event;
            }
        }
    }

    /// Opens `name` in the left panel and records up to its listing in `folder`.
    fn open(&mut self, name: &str, folder: &[&str]) -> PanelView {
        self.engine.open_entry(PanelId::Left, self.id_of(name)).unwrap();
        self.until_ready(folder)
    }

    /// Records up to the left panel's complete listing of `folder`.
    fn until_ready(&mut self, folder: &[&str]) -> PanelView {
        let event = self.record_until(|event| is_ready(event, folder));
        let Event::PanelChanged { view, .. } = event else { unreachable!("only a panel is awaited") };
        view
    }

    /// Records up to the left panel's cursor on row `index`.
    fn until_cursor(&mut self, index: u32) -> PanelView {
        let event = self.record_until(|event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.cursor.is_some_and(|at| at.index == index))
        });
        let Event::PanelChanged { view, .. } = event else { unreachable!("only a panel is awaited") };
        view
    }

    fn log(&self) -> String {
        self.log.join("\n") + "\n"
    }

    /// A command that did nothing sent no event: the next one is the barrier's own (commands publish in order); the
    /// menu bar's availability is not recorded.
    fn assert_no_event_before_the_barrier(&self) {
        self.engine.activate_panel(PanelId::Right).unwrap();
        let next = loop {
            let event = self.events.recv_timeout(GUARD).unwrap();
            if !matches!(event, Event::MenuChanged { .. }) {
                break event;
            }
        };
        assert!(matches!(next, Event::ActivePanelChanged { panel: PanelId::Right }), "{next:?}");
    }
}

fn is_ready(event: &Event, folder: &[&str]) -> bool {
    matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
        if view.listing == ListingState::Ready && view.folder.segments == folder)
}

mod negative {
    use super::*;

    #[test]
    fn the_engine_starts_lists_and_quits_while_every_space_hangs() {
        // The gate never opens: whoever waited for a space would wait for good.
        let (held, gate) = spaces().held(Path::new("/"));

        let setup = started_over(Arc::new(held));

        assert!(gate.wait_until_reached());
        settle(&setup.engine, &setup.events);
        setup.engine.open_entry(PanelId::Left, setup.id_of("Photos")).unwrap();
        wait_for(&setup.events, |event| is_ready(event, &["Users", "me", "Photos"]));
        let zones = setup.engine.snapshot().unwrap().zones;
        let listed: Vec<_> = zones.iter().map(|zone| (zone.name.as_str(), zone.space)).collect();
        assert_eq!(listed, [("Disk", None), ("USB", None)]);
        setup.engine.shutdown();
    }

    #[test]
    fn an_unreadable_folder_keeps_the_panel_and_says_why() {
        let mut setup = setup();
        let locked = setup.root.join("disk/Users/me/locked");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let _restore = Mode(locked.clone());
        if fs::read_dir(&locked).is_ok() {
            println!("skipped: root reads a folder of mode 000");
            return;
        }

        setup.engine.open_entry(PanelId::Left, setup.id_of("locked")).unwrap();
        setup.record_until(|event| matches!(event, Event::OpenFailed { .. }));
        setup.engine.move_cursor(PanelId::Left, CursorMove::Next).unwrap();
        let view = setup.until_cursor(1);

        assert_eq!(view.folder.segments, ["Users", "me"]);
        assert_golden(&setup.log(), "golden/browse-open-failed.txt");
    }

    #[test]
    fn going_up_at_the_zone_root_sends_nothing() {
        let mut setup = setup();
        setup.engine.open_ancestor(PanelId::Left, 0).unwrap();
        setup.until_ready(&[]);

        assert_eq!(setup.engine.open_parent(PanelId::Left), Ok(()));

        setup.assert_no_event_before_the_barrier();
    }

    #[test]
    fn an_ancestor_at_the_current_depth_sends_nothing() {
        let setup = setup();

        assert_eq!(setup.engine.open_ancestor(PanelId::Left, 2), Ok(()));

        setup.assert_no_event_before_the_barrier();
    }

    #[test]
    fn show_rows_past_the_end_is_clamped() {
        let mut setup = setup();
        setup.open("big", &["Users", "me", "big"]);

        setup.engine.show_rows(PanelId::Left, 5_000, 1_000).unwrap();
        let past = setup.until_cursor(0);
        setup.engine.show_rows(PanelId::Left, 0, 1_000).unwrap();
        let wide = setup.until_cursor(0);

        assert_eq!(past.rows.first, 1_000);
        assert!(past.rows.first as usize + past.rows.entries.len() <= 1_001);
        assert_eq!(wide.rows.entries.len(), 256);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_listing_brings_the_new_space_to_the_tabs() {
        let spaces = Arc::new(spaces());
        let setup = started_over(Arc::clone(&spaces));
        settle_with_space(&setup.engine, &setup.events);
        let fuller = Space { free: ByteSize::new(1), ..space() };
        spaces.set(Path::new("/"), Some(fuller));

        setup.engine.open_entry(PanelId::Left, setup.id_of("Photos")).unwrap();

        // The disk's alone: nobody listed the volume, so nobody asked for its space.
        let changed = wait_for(&setup.events, |event| matches!(event, Event::ZonesChanged { .. }));
        let Event::ZonesChanged { zones } = changed else { unreachable!("only zones are awaited") };
        assert_eq!(zones.iter().map(|zone| zone.space).collect::<Vec<_>>(), [Some(fuller), Some(space())]);
    }

    #[test]
    fn down_and_up_put_the_cursor_on_the_folder_left() {
        let mut setup = setup();

        let down = setup.open("Photos", &["Users", "me", "Photos"]);
        setup.engine.open_parent(PanelId::Left).unwrap();
        let up = setup.until_ready(&["Users", "me"]);

        assert_eq!(down.rows.entries.first().map(|entry| entry.name.as_str()), Some(".."));
        assert_eq!(up.cursor.map(|at| setup.names[&at.entry].clone()), Some("Photos".to_owned()));
        assert_golden(&setup.log(), "golden/browse-down-up.txt");
    }

    #[test]
    fn an_ancestor_opens_with_the_cursor_on_the_folder_left() {
        let mut setup = setup();
        setup.open("Photos", &["Users", "me", "Photos"]);

        setup.engine.open_ancestor(PanelId::Left, 1).unwrap();
        let up = setup.until_ready(&["Users"]);

        assert_eq!(up.cursor.map(|at| setup.names[&at.entry].clone()), Some("me".to_owned()));
        assert_golden(&setup.log(), "golden/browse-ancestor.txt");
    }

    #[test]
    fn paging_moves_the_window_with_the_cursor() {
        let mut setup = setup();
        let big = setup.open("big", &["Users", "me", "big"]);
        assert_eq!((big.total, big.rows.entries.len()), (1_001, 64));

        setup.engine.move_cursor(PanelId::Left, CursorMove::PageDown).unwrap();
        let first = setup.until_cursor(63);
        setup.engine.move_cursor(PanelId::Left, CursorMove::PageDown).unwrap();
        let second = setup.until_cursor(126);

        assert_eq!((first.cursor.map(|at| at.index), second.cursor.map(|at| at.index)), (Some(63), Some(126)));
        assert_golden(&setup.log(), "golden/browse-window.txt");
    }

    #[test]
    fn the_panel_event_carries_the_window_not_the_listing() {
        let mut setup = setup();
        let event = {
            setup.engine.open_entry(PanelId::Left, setup.id_of("big")).unwrap();
            setup.record_until(|event| is_ready(event, &["Users", "me", "big"]))
        };
        let Event::PanelChanged { view, .. } = &event else { unreachable!("only a panel is awaited") };

        println!("a PanelChanged of 64 rows of 1001: {} bytes of JSON", serde_json::to_string(&event).unwrap().len());

        assert_eq!((view.rows.entries.len(), view.total), (64, 1_001));
    }

    #[test]
    fn the_zones_list_the_disk_and_the_usb_volume() {
        let setup = setup();

        let zones = setup.engine.snapshot().unwrap().zones;

        let listed: Vec<_> = zones.iter().map(|zone| (zone.name.as_str(), zone.space)).collect();
        assert_eq!(listed, [("Disk", Some(space())), ("USB", Some(space()))]);
    }
}
