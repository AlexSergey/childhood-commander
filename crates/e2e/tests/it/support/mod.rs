//! The core on real adapters over fixture trees: no real home folder, no `/Volumes`, no Application Support. With the
//! wait on the engine's events and the golden files every end-to-end test shares.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use commander_core::{Event, FunctionKeys, ListingState, NoZoneOperations, PanelId, PanelView, Snapshot};
use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_module_demo::DemoModule;
use commander_store::{DataFolder, FileSettingsStore};
use commander_system::{LocalContent, LocalFolderSource};
use commander_testing::{
    FakeClock, FakePrograms, FakeZones, FixedKeyboard, MemoryRecent, MemorySelectionList, RecordingOperations,
    startup_disk,
};

/// How long a wait for an event may take before the test fails: a guard, never a timing assumption.
pub(crate) const GUARD: Duration = Duration::from_secs(10);

/// An engine with the demo module, a startup disk read from `home` by the real local source, and the real settings
/// file in `data`; both panels start in `home`.
pub(crate) fn engine(home: &Path, data: &Path) -> Engine {
    engine_below(home, home, data)
}

/// As `engine`, with the startup disk's root at `root`: `home` below it shows the `..` row.
pub(crate) fn engine_below(root: &Path, home: &Path, data: &Path) -> Engine {
    let zones = FakeZones::new().with(startup_disk(root, "Disk"), Arc::new(LocalFolderSource));
    let ports = Ports {
        zones: Arc::new(zones),
        clock: Arc::new(FakeClock::at(0)),
        operations: Arc::new(RecordingOperations::new()),
        zone_operations: Arc::new(NoZoneOperations),
        settings: Arc::new(FileSettingsStore::new(DataFolder::open(data.to_path_buf()).expect("a data folder"))),
        programs: Arc::new(FakePrograms::new()),
        selection_list: Arc::new(MemorySelectionList::new()),
        keyboard: Arc::new(FixedKeyboard::new(FunctionKeys::Standard)),
        recent: Arc::new(MemoryRecent::new()),
        content: Arc::new(LocalContent),
    };
    let mut registry = Registry::new().expect("a registry");
    registry.register(Box::new(DemoModule::new().expect("the demo module"))).expect("the demo module registers");
    Engine::new(registry, ports, EngineConfig { home: home.to_path_buf() }).expect("an engine")
}

/// Waits until both panels are `Ready` and everything published so far has been received. The two listings run on
/// two threads, so the order of their events is not fixed; this returns only after the state is settled.
pub(crate) fn settle(engine: &Engine, events: &Receiver<Event>) -> Snapshot {
    loop {
        let snapshot = engine.snapshot().expect("a snapshot");
        if snapshot.left.listing == ListingState::Ready && snapshot.right.listing == ListingState::Ready {
            break;
        }
        events.recv_timeout(GUARD).expect("a panel to become ready within the guard");
    }
    // Events reach the receiver in the order they were queued: once the barrier arrives, every earlier one has.
    engine.activate_panel(PanelId::Left).expect("the left panel activates");
    wait_for(events, |event| matches!(event, Event::ActivePanelChanged { .. }));
    engine.snapshot().expect("a snapshot")
}

/// What `panel` shows in `snapshot`.
pub(crate) fn view_of(snapshot: &Snapshot, panel: PanelId) -> &PanelView {
    match panel {
        PanelId::Left => &snapshot.left,
        PanelId::Right => &snapshot.right,
    }
}

/// The first event `wanted` accepts, skipping the others; fails the test after the guard.
pub(crate) fn wait_for(events: &Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event {
    loop {
        let event = events.recv_timeout(GUARD).expect("the awaited event within the guard");
        if wanted(&event) {
            return event;
        }
    }
}

/// Compares `actual` with `fixtures/<golden>`; `UPDATE_GOLDEN` set rewrites the file first.
pub(crate) fn assert_golden(actual: &str, golden: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(golden);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, actual).unwrap();
    }
    assert_eq!(actual, std::fs::read_to_string(&path).unwrap());
}
