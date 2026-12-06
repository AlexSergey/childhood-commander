//! Browsing real folders end to end in the core: the engine on the real local folder source and the real local zones
//! (a temporary volumes folder and a fake probe) over a fixture tree. Folders are opened, left, paged and refused;
//! the events are compared with golden files, `UPDATE_GOLDEN=1 npm run test:e2e:core` rewrites them and the diff is
//! read before commit.
//!
//! The two start listings run on two threads, so recording starts only once both panels are ready, and an entry is
//! written by its name, never by its id.

#![cfg(test)]

mod lines;
#[path = "browse/probe.rs"]
mod probe;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use commander_core::{CursorMove, EntryId, Event, ListingState, PanelId, PanelView, Snapshot};
use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_store::{DataFolder, FileSettingsStore};
use commander_system::LocalZones;
use commander_testing::{FakeClock, FixtureTree, Node, RecordingOperations};
use lines::{Names, event_line, remember};
use probe::Probe;

/// How long a wait for an event may take before the test fails: a guard, never a timing assumption.
const GUARD: Duration = Duration::from_secs(10);

/// The engine on `disk` (the startup disk), both panels in `home`, the zones from `volumes`, the real settings file in
/// `data`; no module.
fn browse_engine(disk: &Path, home: &Path, volumes: &Path, data: &Path) -> Engine {
    let probe = Probe::new(volumes.join("USB"));
    let ports = Ports {
        zones: Arc::new(LocalZones::new(volumes.to_path_buf(), disk.to_path_buf(), Arc::new(probe))),
        clock: Arc::new(FakeClock::at(0)),
        operations: Arc::new(RecordingOperations::new()),
        settings: Arc::new(FileSettingsStore::new(DataFolder::open(data.to_path_buf()).expect("a data folder"))),
    };
    let registry = Registry::new().expect("a registry");
    Engine::new(registry, ports, EngineConfig { home: home.to_path_buf() }).expect("an engine")
}

/// The fixture's files: `big` holds a thousand of them, so one window shows a part of the listing.
fn tree_nodes() -> Vec<String> {
    let mut paths: Vec<String> = ["Documents/report.txt", "Photos/a.jpg", "locked/inside.txt", "notes.txt"]
        .iter()
        .map(|path| format!("disk/Users/me/{path}"))
        .collect();
    paths.extend((0..1_000).map(|n| format!("disk/Users/me/big/file-{n:04}.txt")));
    paths.push("Volumes/USB/readme.txt".to_owned());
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
    let paths = tree_nodes();
    let nodes: Vec<Node<'_>> =
        paths.iter().map(|path| if path == "data" { Node::Folder(path) } else { Node::File(path, 0) }).collect();
    let tree = FixtureTree::build(&nodes).unwrap();
    let root = tree.root().to_path_buf();
    symlink(root.join("disk"), root.join("Volumes/Disk")).unwrap();
    let (disk, volumes) = (root.join("disk"), root.join("Volumes"));
    let engine = browse_engine(&disk, &disk.join("Users/me"), &volumes, &root.join("data"));
    let events = engine.subscribe();
    let snapshot = settle(&engine, &events);
    let mut names = Names::new();
    remember(&mut names, &snapshot.left);
    remember(&mut names, &snapshot.right);
    Setup { engine, events, names, log: Vec::new(), root, _tree: tree }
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

    /// A command that did nothing sent no event: the next one is the barrier's own (commands publish in order).
    fn assert_no_event_before_the_barrier(&self) {
        self.engine.activate_panel(PanelId::Right).unwrap();
        let next = self.events.recv_timeout(GUARD).unwrap();
        assert!(matches!(next, Event::ActivePanelChanged { panel: PanelId::Right }), "{next:?}");
    }
}

fn is_ready(event: &Event, folder: &[&str]) -> bool {
    matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
        if view.listing == ListingState::Ready && view.folder.segments == folder)
}

/// Waits until both panels are `Ready` and everything published so far has been received.
fn settle(engine: &Engine, events: &Receiver<Event>) -> Snapshot {
    loop {
        let snapshot = engine.snapshot().expect("a snapshot");
        if snapshot.left.listing == ListingState::Ready && snapshot.right.listing == ListingState::Ready {
            break;
        }
        events.recv_timeout(GUARD).expect("a panel to become ready within the guard");
    }
    // Events reach the receiver in the order they were queued: once the barrier arrives, every earlier one has.
    engine.activate_panel(PanelId::Left).expect("the left panel activates");
    loop {
        let event = events.recv_timeout(GUARD).expect("the barrier within the guard");
        if matches!(event, Event::ActivePanelChanged { .. }) {
            break;
        }
    }
    engine.snapshot().expect("a snapshot")
}

mod negative {
    use super::*;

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
        assert_golden(&setup.log(), "browse-open-failed.txt");
    }

    #[test]
    fn going_up_at_the_zone_root_sends_nothing() {
        let mut setup = setup();
        let disk = setup.engine.snapshot().unwrap().zones.into_iter().find(|zone| zone.name == "Disk").unwrap();
        setup.engine.open_zone(PanelId::Left, disk.id).unwrap();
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
    fn down_and_up_put_the_cursor_on_the_folder_left() {
        let mut setup = setup();

        let down = setup.open("Photos", &["Users", "me", "Photos"]);
        setup.engine.open_parent(PanelId::Left).unwrap();
        let up = setup.until_ready(&["Users", "me"]);

        assert_eq!(down.rows.entries.first().map(|entry| entry.name.as_str()), Some(".."));
        assert_eq!(up.cursor.map(|at| setup.names[&at.entry].clone()), Some("Photos".to_owned()));
        assert_golden(&setup.log(), "browse-down-up.txt");
    }

    #[test]
    fn an_ancestor_opens_with_the_cursor_on_the_folder_left() {
        let mut setup = setup();
        setup.open("Photos", &["Users", "me", "Photos"]);

        setup.engine.open_ancestor(PanelId::Left, 1).unwrap();
        let up = setup.until_ready(&["Users"]);

        assert_eq!(up.cursor.map(|at| setup.names[&at.entry].clone()), Some("me".to_owned()));
        assert_golden(&setup.log(), "browse-ancestor.txt");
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
        assert_golden(&setup.log(), "browse-window.txt");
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
        assert_eq!(listed, [("Disk", Some(Probe::space())), ("USB", Some(Probe::space()))]);
    }
}

fn assert_golden(actual: &str, file: &str) {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden").join(file);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        fs::write(&golden, actual).unwrap();
    }
    assert_eq!(actual, fs::read_to_string(&golden).unwrap());
}
