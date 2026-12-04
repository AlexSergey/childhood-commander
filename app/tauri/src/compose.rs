//! The composition root: the registry and the real adapters, built into one engine.

use std::path::PathBuf;
use std::sync::Arc;

use commander_core::DescriptorError;
use commander_engine::{Engine, EngineConfig, EngineError, Ports, Registry, RegistryError};
use commander_store::{DataFolder, DataFolderError, FileSettingsStore};
use commander_system::{StartupDiskZones, SystemClock};

use crate::adapters::NoOperations;

/// Why the app could not be put together.
#[derive(Debug, thiserror::Error)]
pub enum ComposeError {
    /// The app's data folder was refused.
    #[error("the data folder was refused: {0}")]
    DataFolder(#[from] DataFolderError),
    /// The registry refused a module.
    #[error("the module registry was refused: {0}")]
    Registry(#[from] RegistryError),
    /// A module's own description is malformed.
    #[error("a module's description is malformed: {0}")]
    Module(#[from] DescriptorError),
    /// The engine did not start.
    #[error("the engine did not start: {0}")]
    Engine(#[from] EngineError),
    /// The thread that forwards events could not start.
    #[error("the event thread did not start: {0}")]
    EventThread(#[from] std::io::Error),
}

/// The places on the system the app reads and writes; the binary builds the real ones once, tests pass fixtures.
#[derive(Debug)]
pub(crate) struct Paths {
    /// The app's own data folder.
    pub(crate) data_folder: DataFolder,
    /// The user's home folder, where both panels start.
    pub(crate) home: PathBuf,
    /// The folder that lists the mounted volumes.
    pub(crate) volumes: PathBuf,
    /// The startup disk's root.
    pub(crate) startup_root: PathBuf,
}

impl Paths {
    /// The macOS conventions: volumes in `/Volumes`, the startup disk at `/`.
    pub(crate) fn macos(data_folder: DataFolder, home: PathBuf) -> Self {
        Self { data_folder, home, volumes: PathBuf::from("/Volumes"), startup_root: PathBuf::from("/") }
    }
}

/// Builds the engine from the real adapters over `paths`: the registry (the demo module in debug builds only), the
/// startup disk, the system clock, the settings file in the data folder, and no file operations yet.
pub(crate) fn engine(paths: Paths) -> Result<Engine, ComposeError> {
    let ports = Ports {
        zones: Arc::new(StartupDiskZones::new(paths.volumes, paths.startup_root)),
        clock: Arc::new(SystemClock),
        operations: Arc::new(NoOperations),
        settings: Arc::new(FileSettingsStore::new(paths.data_folder)),
    };
    Ok(Engine::new(registry()?, ports, EngineConfig { home: paths.home })?)
}

#[cfg_attr(not(debug_assertions), expect(unused_mut, reason = "no module is registered in a release build"))]
fn registry() -> Result<Registry, ComposeError> {
    let mut registry = Registry::new()?;
    #[cfg(debug_assertions)]
    registry.register(Box::new(commander_module_demo::DemoModule::new()?))?;
    Ok(registry)
}
