//! The core on real adapters over fixture trees: no real home folder, no `/Volumes`, no Application Support. With the
//! wait on the engine's events and the golden files every end-to-end test shares.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use commander_core::{
    ByteSize, Event, FunctionKeys, ListingState, NoZoneOperations, NullTrace, PanelId, PanelView, PreviewError,
    Snapshot, Space, ZoneView,
};
use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_module_demo::DemoModule;
use commander_module_file_operations::FileOperationsModule;
use commander_store::{DataFolder, FileSettingsStore};
use commander_system::{LocalContent, LocalFolderSource, SlowLimits};
use commander_testing::{
    FakeClock, FakeDesktop, FakeFolderSource, FakePreviews, FakePrograms, FakeSpace, FakeZones, FixedKeyboard,
    MemoryNavigation, MemoryRecent, MemorySelectionList, MemorySettingsStore, RecordingOperations, startup_disk,
};

/// How long a wait for an event may take before the test fails: a guard, never a timing assumption.
pub(crate) const GUARD: Duration = Duration::from_secs(10);

/// The space every path has.
pub(crate) fn space() -> Space {
    Space { free: ByteSize::new(59_870_000_000), total: ByteSize::new(494_380_000_000) }
}

/// A probe that never asks the system: `space` for every path.
pub(crate) fn spaces() -> FakeSpace {
    FakeSpace::new().with(Path::new("/"), space())
}

/// No limit on a slow volume: every one here answers, and a limit of zero might call it silent.
pub(crate) const NO_LIMIT: SlowLimits = SlowLimits { listing: Duration::MAX };

/// An engine with the demo module, a startup disk read from `home` by the real local source, and the real settings
/// file in `data`; both panels start in `home`.
pub(crate) fn engine(home: &Path, data: &Path) -> Engine {
    engine_below(home, home, data)
}

/// As `engine`, with the startup disk's root at `root`: `home` below it shows the `..` row.
pub(crate) fn engine_below(root: &Path, home: &Path, data: &Path) -> Engine {
    let mut registry = Registry::new().expect("a registry");
    registry.register(Box::new(DemoModule::new().expect("the demo module"))).expect("the demo module registers");
    engine_of(root, home, data, registry, Arc::new(RecordingOperations::new()))
}

/// As `engine`, with the file-operations module instead of the demo module, its operations run by `operations`.
pub(crate) fn engine_operating(home: &Path, data: &Path, operations: Arc<RecordingOperations>) -> Engine {
    let mut registry = Registry::new().expect("a registry");
    registry
        .register(Box::new(FileOperationsModule::new().expect("the file-operations module")))
        .expect("the file-operations module registers");
    engine_of(home, home, data, registry, operations)
}

/// The engine of `registry` on a startup disk at `root` read by the real local source, both panels in `home`, the
/// real settings file in `data`, the operations run by `operations`.
fn engine_of(
    root: &Path,
    home: &Path,
    data: &Path,
    registry: Registry,
    operations: Arc<RecordingOperations>,
) -> Engine {
    let zones = FakeZones::new().with(startup_disk(root, "Disk"), Arc::new(LocalFolderSource));
    let ports = Ports {
        zones: Arc::new(zones),
        clock: Arc::new(FakeClock::at(0)),
        operations,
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
    Engine::new(registry, ports, EngineConfig { home: home.to_path_buf(), applications: home.join("Applications") })
        .expect("an engine")
}

/// The root of the startup disk `engine_over_source` lists: both panels start there.
pub(crate) const SOURCE_ROOT: &str = "/disk";

/// An engine with no module whose startup disk, rooted at `SOURCE_ROOT`, lists `source`; its settings in memory.
pub(crate) fn engine_over_source(source: FakeFolderSource) -> Engine {
    let registry = Registry::new().expect("a registry");
    engine_of_source(source, registry, Arc::new(RecordingOperations::new()))
}

/// As `engine_over_source`, with the file-operations module, its operations run by `operations`.
pub(crate) fn engine_operating_over_source(source: FakeFolderSource, operations: Arc<RecordingOperations>) -> Engine {
    let mut registry = Registry::new().expect("a registry");
    registry
        .register(Box::new(FileOperationsModule::new().expect("the file-operations module")))
        .expect("the file-operations module registers");
    engine_of_source(source, registry, operations)
}

/// The engine of `registry` whose startup disk, rooted at `SOURCE_ROOT`, lists `source`, its operations run by
/// `operations`, its settings in memory.
fn engine_of_source(source: FakeFolderSource, registry: Registry, operations: Arc<RecordingOperations>) -> Engine {
    let root = Path::new(SOURCE_ROOT);
    let zones = FakeZones::new().with(startup_disk(root, "Disk"), Arc::new(source));
    let ports = Ports {
        zones: Arc::new(zones),
        clock: Arc::new(FakeClock::at(0)),
        operations,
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
    Engine::new(registry, ports, EngineConfig { home: root.to_path_buf(), applications: root.join("Applications") })
        .expect("an engine")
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

/// `settle`, once every mounted zone on the disk has its space too: `LocalZones` reads it beside the list, and the
/// probe is `spaces`, which answers for every path. A volume that is not mounted never has one. The space is the same
/// from then on, so no later reading of it sends an event.
pub(crate) fn settle_with_space(engine: &Engine, events: &Receiver<Event>) -> Snapshot {
    let is_mounted = |zone: &ZoneView| zone.volume.as_ref().is_none_or(|volume| volume.mounted);
    let mut snapshot = settle(engine, events);
    while snapshot.zones.iter().any(|zone| zone.kind.is_on_disk() && is_mounted(zone) && zone.space.is_none()) {
        events.recv_timeout(GUARD).expect("the space of every volume within the guard");
        snapshot = engine.snapshot().expect("a snapshot");
    }
    settle(engine, events)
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
