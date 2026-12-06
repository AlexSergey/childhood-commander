//! Helpers of the engine's integration tests, on its public API and the fakes; `src/testing.rs` holds the same
//! engine helpers for the unit tests.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use commander_core::{Event, Module, Zones};
use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_testing::{
    FakeClock, FakeFolderSource, FakeZones, MemorySettingsStore, Node, RecordingOperations, startup_disk,
};

/// How long `next_event` waits before the test fails: a guard, never a timing assumption.
pub(crate) const GUARD: Duration = Duration::from_secs(10);

/// The startup disk's root in the fakes.
pub(crate) fn root() -> PathBuf {
    PathBuf::from("/disk")
}

/// The home folder both panels start in: `home` under the root.
pub(crate) fn home() -> PathBuf {
    root().join("home")
}

/// An engine and the fakes it runs on.
pub(crate) struct Setup {
    pub(crate) engine: Engine,
    /// Subscribed before the first listings could end, so their `PanelChanged` are in it.
    pub(crate) events: Receiver<Event>,
    pub(crate) zones: Arc<FakeZones>,
    /// The settings file the engine runs on.
    pub(crate) store: Arc<MemorySettingsStore>,
}

/// The ports over `zones`, with a `FakeClock`, `RecordingOperations` and an empty `MemorySettingsStore`.
pub(crate) fn ports(zones: &Arc<FakeZones>) -> Ports {
    ports_with(zones, Arc::new(MemorySettingsStore::new()))
}

/// `ports` over the given settings store.
pub(crate) fn ports_with(zones: &Arc<FakeZones>, store: Arc<MemorySettingsStore>) -> Ports {
    Ports {
        zones: Arc::clone(zones) as Arc<dyn Zones>,
        clock: Arc::new(FakeClock::at(0)),
        operations: Arc::new(RecordingOperations::new()),
        settings: store,
    }
}

/// An engine over `FakeZones` with one startup disk at `root()` holding `tree` (paths relative to the root),
/// a `FakeClock`, `RecordingOperations` and `modules` registered.
pub(crate) fn engine_on(tree: &[Node<'_>], modules: Vec<Box<dyn Module>>) -> Setup {
    engine_with_settings(tree, modules, MemorySettingsStore::new())
}

/// `engine_on` over the given settings store.
pub(crate) fn engine_with_settings(
    tree: &[Node<'_>],
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
) -> Setup {
    engine_over(FakeFolderSource::new(&root(), tree).expect("a fake tree"), modules, store)
}

/// `engine_on` where listing the given folders (relative to the root) is denied.
pub(crate) fn engine_denying(tree: &[Node<'_>], denied: &[&str]) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree").with_denied(denied);
    engine_over(source, Vec::new(), MemorySettingsStore::new())
}

fn engine_over(source: FakeFolderSource, modules: Vec<Box<dyn Module>>, store: MemorySettingsStore) -> Setup {
    let store = Arc::new(store);
    let (source, gate) = source.held();
    let source = Arc::new(source);
    let zones = Arc::new(FakeZones::new().with(startup_disk(&root(), "Disk"), Arc::clone(&source) as _));
    let mut registry = Registry::new().expect("a registry");
    for module in modules {
        registry.register(module).expect("a registrable module");
    }
    let engine = Engine::new(registry, ports_with(&zones, Arc::clone(&store)), EngineConfig { home: home() })
        .expect("an engine");
    let events = engine.subscribe();
    gate.open();
    Setup { engine, events, zones, store }
}

/// Waits for the first event that `wanted` accepts, skipping the others; fails the test after `GUARD`.
pub(crate) fn next_event(events: &Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event {
    let deadline = Instant::now() + GUARD;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let event = events.recv_timeout(left).expect("the awaited event within the guard");
        if wanted(&event) {
            return event;
        }
    }
}
