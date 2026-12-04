//! The core on real adapters over fixture trees: no real home folder, no `/Volumes`, no Application Support.

use std::path::Path;
use std::sync::Arc;

use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_module_demo::DemoModule;
use commander_store::{DataFolder, FileSettingsStore};
use commander_system::LocalFolderSource;
use commander_testing::{FakeClock, FakeZones, RecordingOperations, startup_disk};

/// An engine with the demo module, a startup disk read from `home` by the real local source, and the real settings
/// file in `data`; both panels start in `home`.
pub(crate) fn engine(home: &Path, data: &Path) -> Engine {
    let zones = FakeZones::new().with(startup_disk(home, "Disk"), Arc::new(LocalFolderSource));
    let ports = Ports {
        zones: Arc::new(zones),
        clock: Arc::new(FakeClock::at(0)),
        operations: Arc::new(RecordingOperations::new()),
        settings: Arc::new(FileSettingsStore::new(DataFolder::open(data.to_path_buf()).expect("a data folder"))),
    };
    let mut registry = Registry::new().expect("a registry");
    registry.register(Box::new(DemoModule::new().expect("the demo module"))).expect("the demo module registers");
    Engine::new(registry, ports, EngineConfig { home: home.to_path_buf() }).expect("an engine")
}
