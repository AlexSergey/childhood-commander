//! The composition root: the registry and the real adapters, built into one engine whose operations pass the reach.

use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use commander_core::{
    BuildMode, Clock, DescriptorError, JoinedZones, KeyboardSettings, ModuleId, Operations, Programs, UsbBus, Volumes,
    Zones,
};
use commander_engine::{Engine, EngineConfig, EngineError, Ports, Registry, RegistryError};
use commander_macos::MacKeyboard;
use commander_mtp::{HostRules, NusbBus, PhoneZones};
use commander_operations::{
    DiskCopier, DiskPorts, DryRun, Executor, GuardedOperations, GuardedPrograms, JsonlRunLog, Reach, RunId,
    RunLogError, SandboxError, SandboxRoot, ZoneExecutor, ZoneReach, ZoneRule,
};
use commander_store::{DataFolder, DataFolderError, FileRecentStore, FileSelectionList, FileSettingsStore};
use commander_system::{LocalContent, LocalVolumes, LocalZones, SystemClock, SystemProbe, SystemPrograms, VolumeProbe};
use tauri::RunEvent;

use crate::compose::trash::trash_for;
use crate::mode::Choice;

mod trash;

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
    /// The folder named as the sandbox is not one.
    #[error("the sandbox was refused: {0}")]
    Sandbox(#[from] SandboxError),
    /// A development build was started under the released app's identifier.
    #[error("a development build may not run as the released app; start it with `npm run dev`")]
    ReleaseIdentity,
    /// A development build was asked for the real disk.
    #[cfg(debug_assertions)]
    #[error("a development build cannot reach the real disk")]
    ReleaseInDebug,
}

/// The places on the system the app reads and writes; the binary builds the real ones once, tests pass fixtures.
#[derive(Debug)]
pub struct Paths {
    /// The app's own data folder.
    pub data_folder: DataFolder,
    /// The home folder, where both panels start.
    pub home: PathBuf,
    /// The folder that lists the mounted volumes.
    pub volumes: PathBuf,
    /// The startup disk's root.
    pub startup_root: PathBuf,
}

/// The phones' bus, and whether its phones are real: only a simulated one's may ever be written by a debug build.
pub enum Usb {
    /// The Mac's own.
    Real(Arc<dyn UsbBus>),
    /// One in memory.
    Simulated(Arc<dyn UsbBus>),
}

impl fmt::Debug for Usb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Real(_) => "Real",
            Self::Simulated(_) => "Simulated",
        })
    }
}

/// The system's answers a test replaces: the volumes' probe, the clock, the volumes, the keyboard's preferences, the
/// user's programs and the phones' bus.
pub struct Host {
    /// Tells a volume's name, capacity and kind.
    pub probe: Arc<dyn VolumeProbe>,
    /// The current time.
    pub clock: Arc<dyn Clock>,
    /// Tells a volume's device, file system, limits and free space.
    pub volumes: Arc<dyn Volumes>,
    /// Tells whether F1 to F12 reach the app.
    pub keyboard: Arc<dyn KeyboardSettings>,
    /// Runs the user's programs: `SystemPrograms` in the app, a fake in the shell's tests.
    pub programs: Arc<dyn Programs>,
    /// The USB bus the phones are on.
    pub usb: Usb,
    /// What the phones' crate needs of the Mac: composed names and the local time.
    pub phone_rules: HostRules,
}

impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Host").finish_non_exhaustive()
    }
}

impl Host {
    /// The real system: `SystemProbe`, `SystemClock`, `LocalVolumes`, `MacKeyboard`, `SystemPrograms` and `NusbBus`. For
    /// the app's `setup` alone: whoever composes it opens the phones plugged into this Mac.
    pub fn system() -> Host {
        Host {
            probe: Arc::new(SystemProbe),
            clock: Arc::new(SystemClock),
            volumes: Arc::new(LocalVolumes),
            keyboard: Arc::new(MacKeyboard),
            programs: Arc::new(SystemPrograms),
            usb: Usb::Real(Arc::new(NusbBus::new())),
            phone_rules: HostRules {
                composed: commander_macos::composed,
                utc_of: commander_macos::local_time_to_utc,
                wait_event: |events, limit| events.next(limit),
            },
        }
    }
}

/// How the composition reaches the disk.
#[derive(Debug)]
pub enum Mode {
    /// Every operation is checked and logged, nothing is done.
    DryRun {
        /// Where the checked operations are written; `None` writes nowhere.
        log: Option<JsonlRunLog>,
    },
    /// Every operation acts only strictly inside the sandbox.
    Sandbox {
        /// The opened sandbox.
        root: SandboxRoot,
    },
    /// The real disk; only a release build has it.
    #[cfg(not(debug_assertions))]
    Release,
}

/// The composed app: the engine, the phones, the operations port the engine was given and the build's mode.
pub struct Composition {
    /// The engine.
    pub engine: Engine,
    /// The phones among the engine's zones, for the end of the app (`PhoneZones::close`).
    pub phones: Arc<PhoneZones>,
    /// The engine's operations port: `GuardedOperations` in front of the `Executor`.
    pub operations: Arc<dyn Operations>,
    /// How this build reaches the disk, as `app_info` tells the UI.
    pub build: BuildMode,
}

impl fmt::Debug for Composition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Composition").field("engine", &self.engine).field("build", &self.build).finish_non_exhaustive()
    }
}

/// The engine over `paths` and `host`: the registry (`hotkeys`, `file-operations`, `commands`, and the demo module in a
/// debug build only), `JoinedZones` of `LocalZones` over `paths.volumes` and `paths.startup_root` with `host.probe` and
/// of `PhoneZones` over `host.usb` with `host.phone_rules`, `host.clock`, the settings file in the data folder, and
/// `GuardedOperations` with the reach made from `mode` in front of the `Executor` on the same reach as the operations
/// port; the executor's ports are the Trash of `mode` (`trash_for`), `DiskCopier` and `host.volumes`. The operations
/// that touch a zone off the disk go to the `ZoneExecutor`, on the same reach and ports and the `zone_rule` of `mode`
/// and `host.usb`. The programs' port is `GuardedPrograms` with the same reach in front of `host.programs`, and the
/// selection's list file is `FileSelectionList` in the data folder, and the remembered masks are `FileRecentStore`
/// (`recent.json`) in it. A volumes folder that cannot be watched is told on stderr: the zones are listed, without live
/// updates. The composition's build names `mode`: a sandbox by its canonical folder.
pub fn compose(paths: Paths, host: Host, mode: Mode) -> Result<Composition, ComposeError> {
    let trash = trash_for(&mode, &host.volumes);
    let rule = zone_rule(&mode, &host.usb);
    let (reach, build) = match mode {
        Mode::DryRun { log } => (Reach::DryRun(DryRun::new(log, tell_log_stopped)), BuildMode::DryRun),
        Mode::Sandbox { root } => {
            let build = BuildMode::Sandbox { path: root.path().display().to_string() };
            (Reach::Sandbox(root), build)
        }
        #[cfg(not(debug_assertions))]
        Mode::Release => (Reach::RealDisk, BuildMode::Release),
    };
    let disk =
        || DiskPorts { trash: Arc::clone(&trash), copier: Arc::new(DiskCopier), volumes: Arc::clone(&host.volumes) };
    let executor: Arc<dyn Operations> = Arc::new(Executor::new(reach.clone(), disk()));
    let programs: Arc<dyn Programs> = Arc::new(GuardedPrograms::new(reach.clone(), host.programs));
    let operations: Arc<dyn Operations> = Arc::new(GuardedOperations::new(reach.clone(), executor));
    let zones = Arc::new(LocalZones::new(paths.volumes, paths.startup_root, host.probe));
    let (Usb::Real(bus) | Usb::Simulated(bus)) = host.usb;
    let phones = Arc::new(PhoneZones::new(bus, host.phone_rules));
    let joined: Arc<dyn Zones> = Arc::new(JoinedZones::new(vec![Arc::clone(&zones) as _, Arc::clone(&phones) as _]));
    let zone_operations = ZoneExecutor::new(ZoneReach::new(reach, rule), Arc::clone(&joined), disk());
    let selection_list = Arc::new(FileSelectionList::new(paths.data_folder.clone()));
    let ports = Ports {
        zones: joined,
        clock: host.clock,
        operations: Arc::clone(&operations),
        zone_operations: Arc::new(zone_operations),
        settings: Arc::new(FileSettingsStore::new(paths.data_folder.clone())),
        programs,
        selection_list,
        keyboard: host.keyboard,
        recent: Arc::new(FileRecentStore::new(paths.data_folder)),
        content: Arc::new(LocalContent),
    };
    let engine = Engine::new(registry()?, ports, EngineConfig { home: paths.home })?;
    if !zones.live() {
        tell("the volumes folder is not watched: mounted and ejected volumes show up after the next listing");
    }
    Ok(Composition { engine, phones, operations, build })
}

/// What this build may change off the disk: a development build only the phone a test simulates, whose keys start with
/// `phone:`; a release build every zone. No variable and no setting widens it.
fn zone_rule(mode: &Mode, usb: &Usb) -> ZoneRule {
    match (mode, usb) {
        (Mode::DryRun { .. }, _) | (Mode::Sandbox { .. }, Usb::Real(_)) => ZoneRule::ReadOnly,
        (_, Usb::Simulated(_)) => ZoneRule::Only(Arc::new(|key| key.as_str().starts_with("phone:"))),
        #[cfg(not(debug_assertions))]
        (Mode::Release, Usb::Real(_)) => ZoneRule::All,
    }
}

/// The longest a quit waits, for the engine's threads and the phones together: as long as the engine's own shutdown.
const QUIT: Duration = Duration::from_secs(5);

/// Ends the engine, then the phones, which may still be needed to undo what a cancelled operation began. A phone that
/// hangs does not hold the quit past its limit: the process ends without a goodbye to it.
pub(crate) fn shut_down(engine: &Engine, phones: &PhoneZones) {
    let end = Instant::now() + QUIT;
    engine.shutdown();
    phones.close(end.saturating_duration_since(Instant::now()));
}

/// Whether `event` tells the app's end, and so `shut_down` is due: `ExitRequested` for a quit asked of the run loop
/// (F10's answer, the last window's close), `Exit` alone for the system's Quit (`⌘Q`, the App menu, the Dock). Where
/// both come, the second finds nothing left to end.
pub(crate) fn tells_the_end(event: &RunEvent) -> bool {
    matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit)
}

/// The ids of the modules this build's registry registers, in order: `hotkeys`, `file-operations` and `commands` in
/// every build, then `demo` in a debug build.
pub fn module_ids() -> Result<Vec<ModuleId>, ComposeError> {
    Ok(registry()?.modules().map(|module| module.descriptor().id().clone()).collect())
}

/// What `setup` reads from Tauri and the build: the data folder (the development identifier's in a debug build), the
/// home, the volumes' folder, the startup disk's root, and where a dry run's log goes (`None` in a release build).
pub(crate) struct Places {
    pub(crate) data_folder: PathBuf,
    pub(crate) home: PathBuf,
    pub(crate) volumes: PathBuf,
    pub(crate) startup_root: PathBuf,
    pub(crate) dev_runs: Option<PathBuf>,
}

impl Places {
    /// The macOS conventions: volumes in `/Volumes`, the startup disk at `/`.
    pub(crate) fn macos(data_folder: PathBuf, home: PathBuf, dev_runs: Option<PathBuf>) -> Places {
        Places { data_folder, home, volumes: PathBuf::from("/Volumes"), startup_root: PathBuf::from("/"), dev_runs }
    }
}

/// Composes `choice` over `places`: the real disk (refused by a debug build), the dry run with its log, or the
/// sandbox, opened before anything else so a refused one stops the start and never falls back to the dry run.
pub(crate) fn compose_choice(choice: Choice, places: Places, host: Host) -> Result<Composition, ComposeError> {
    let Places { data_folder, home, volumes, startup_root, dev_runs } = places;
    let (paths, mode) = match choice {
        #[cfg(debug_assertions)]
        Choice::Release => return Err(ComposeError::ReleaseInDebug),
        #[cfg(not(debug_assertions))]
        Choice::Release => {
            (Paths { data_folder: DataFolder::open(data_folder)?, home, volumes, startup_root }, Mode::Release)
        }
        Choice::DryRun => {
            let log = dev_runs.and_then(|folder| dry_run_log(&folder, host.clock.as_ref()));
            (Paths { data_folder: DataFolder::open(data_folder)?, home, volumes, startup_root }, Mode::DryRun { log })
        }
        Choice::Sandbox(path) => {
            let root = SandboxRoot::open(&path)?;
            let paths =
                Paths { data_folder: DataFolder::open(root.data_folder())?, home: root.home(), volumes, startup_root };
            (paths, Mode::Sandbox { root })
        }
    };
    compose(paths, host, mode)
}

/// The dry run's log in `folder`, named by the start's time and the process; one that cannot be made is told on
/// stderr and the dry run goes on without it.
fn dry_run_log(folder: &Path, clock: &dyn Clock) -> Option<JsonlRunLog> {
    match JsonlRunLog::create(folder, &RunId::new(clock.now(), std::process::id())) {
        Ok(log) => Some(log),
        Err(error) => {
            tell_no_log(&error);
            None
        }
    }
}

/// The app's one output function: a warning told on stderr.
fn tell(warning: &str) {
    write_warning(&mut std::io::stderr(), warning);
}

/// One line. A development build's output may be closed before the app ends, and nothing fails for that.
fn write_warning(out: &mut dyn Write, warning: &str) {
    let _ = writeln!(out, "{warning}");
}

/// A dry run that goes on without its log, and why.
pub(crate) fn tell_no_log(reason: &dyn fmt::Display) {
    tell(&format!("the dry run has no log: {reason}"));
}

/// The dry run's `log_stopped`.
fn tell_log_stopped(error: &RunLogError) {
    tell(&format!("the dry run's log stopped: {error}"));
}

fn registry() -> Result<Registry, ComposeError> {
    let mut registry = Registry::new()?;
    registry.register(Box::new(commander_module_hotkeys::HotkeysModule::new()?))?;
    registry.register(Box::new(commander_module_file_operations::FileOperationsModule::new()?))?;
    registry.register(Box::new(commander_module_commands::CommandsModule::new()?))?;
    #[cfg(debug_assertions)]
    registry.register(Box::new(commander_module_demo::DemoModule::new()?))?;
    Ok(registry)
}

/// The tests' host: `SystemProbe` (the app's tests assert no zone), `FakeClock::at(1_700_000_000)`, the function
/// keys `Standard`, `FakePrograms` and a USB bus in memory without a phone.
#[cfg(test)]
pub(crate) fn test_host() -> Host {
    host_with(&commander_testing::FakeUsbBus::new())
}

/// `test_host` with the phones of `bus`; its rules never wait and take the local time for UTC.
#[cfg(test)]
pub(crate) fn host_with(bus: &commander_testing::FakeUsbBus) -> Host {
    Host {
        probe: Arc::new(SystemProbe),
        clock: Arc::new(commander_testing::FakeClock::at(1_700_000_000)),
        volumes: Arc::new(LocalVolumes),
        keyboard: Arc::new(commander_testing::FixedKeyboard::new(commander_core::FunctionKeys::Standard)),
        programs: Arc::new(commander_testing::FakePrograms::new()),
        usb: Usb::Simulated(Arc::new(bus.clone())),
        phone_rules: HostRules {
            composed: str::to_owned,
            utc_of: commander_core::LocalTime::as_utc,
            wait_event: |events, _limit| events.next(Duration::ZERO),
        },
    }
}

#[cfg(test)]
mod tests;
