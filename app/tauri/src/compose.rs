//! The composition root: the registry and the real adapters, built into one engine whose operations pass the reach.

use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use commander_core::{
    AgentPlace, BuildMode, Clock, DescriptorError, Desktop, Disks, JoinedZones, KeyboardSettings, ModuleId, Operations,
    Previews, Programs, SpaceProbe, Trace, UsbBus, Volumes, Zones,
};
use commander_engine::{Engine, EngineConfig, EngineError, Ports, Registry, RegistryError};
use commander_macos::{MacDisks, MacKeyboard, MacPreviews};
use commander_mtp::{HostRules, NusbBus, PhoneZones};
use commander_operations::{
    DiskCopier, DiskPorts, DiskRule, DryRun, Executor, GuardedDisks, GuardedOperations, GuardedPrograms, JsonlRunLog,
    Reach, RunId, RunLogError, SandboxError, SandboxRoot, ZoneExecutor, ZoneReach, ZoneRule,
};
use commander_store::{
    DataFolder, DataFolderError, FileJournal, FileNavigationStore, FileRecentStore, FileSelectionList,
    FileSettingsStore,
};
use commander_system::{LocalContent, LocalVolumes, LocalZones, SlowLimits, SystemClock, SystemPrograms, SystemSpace};
use tauri::{AppHandle, RunEvent};

use crate::compose::trash::trash_for;
use crate::desktop::{AppDesktop, desktop_for};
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
    EventThread(#[from] io::Error),
    /// The Mac's disks could not be read.
    #[error("the disks could not be read: {0}")]
    Disks(#[source] io::Error),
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
    /// The Applications folder the Go menu opens.
    pub applications: PathBuf,
}

/// The Mac's Applications folder, for the real disk and the dry run.
const MAC_APPLICATIONS: &str = "/Applications";

/// The Mac's disks, and whether they are real.
pub enum HostDisks {
    /// The Mac's own.
    Real(Arc<MacDisks>),
    /// Those in memory.
    Simulated(Arc<dyn Disks>),
}

impl fmt::Debug for HostDisks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Real(_) => "Real",
            Self::Simulated(_) => "Simulated",
        })
    }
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

/// The system's answers a test replaces: the disks, their space and how long a slow one is waited for, the clock, the
/// volumes, the keyboard's preferences, the user's programs, the decoder of pictures and the phones' bus.
pub struct Host {
    /// The disks and the volumes on them.
    pub disks: HostDisks,
    /// Tells a volume's free and total space.
    pub space: Arc<dyn SpaceProbe>,
    /// How long a network volume is waited for: `SLOW` in the app, no limit in a test whose volumes answer.
    pub slow: SlowLimits,
    /// The current time.
    pub clock: Arc<dyn Clock>,
    /// Tells a volume's device, file system, limits and free space.
    pub volumes: Arc<dyn Volumes>,
    /// Tells whether F1 to F12 reach the app.
    pub keyboard: Arc<dyn KeyboardSettings>,
    /// Runs the user's programs: `SystemPrograms` in the app, a fake in the shell's tests.
    pub programs: Arc<dyn Programs>,
    /// Decodes the pictures the window does not draw itself.
    pub previews: Arc<dyn Previews>,
    /// What the viewer asks of the Mac: the clipboard. It works in every mode: it is the user's own act and no file.
    pub desktop: Arc<dyn Desktop>,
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

/// How long the app waits for a network volume.
const SLOW: SlowLimits = SlowLimits { listing: Duration::from_secs(5) };

impl Host {
    /// The real system: `MacDisks`, `SystemSpace`, `SystemClock`, `LocalVolumes` over the same `MacDisks` (the epoch
    /// of a device), `MacKeyboard`, `SystemPrograms`, `MacPreviews`, `AppDesktop` and `NusbBus`. For the app's `setup`
    /// alone, on the main thread, which `AppDesktop` takes for its own: it lists the disks of this Mac, and whoever
    /// composes it opens the phones plugged in. An error: the disks cannot be read.
    pub fn system(app: &AppHandle) -> io::Result<Host> {
        let disks = Arc::new(MacDisks::new(tell_disks_unheard)?);
        Ok(Host {
            volumes: Arc::new(LocalVolumes::over(Arc::clone(&disks) as _)),
            disks: HostDisks::Real(disks),
            space: Arc::new(SystemSpace),
            slow: SLOW,
            clock: Arc::new(SystemClock),
            keyboard: Arc::new(MacKeyboard),
            programs: Arc::new(SystemPrograms),
            previews: Arc::new(MacPreviews),
            desktop: Arc::new(AppDesktop::new(app)),
            usb: Usb::Real(Arc::new(NusbBus::new())),
            phone_rules: HostRules {
                composed: commander_macos::composed,
                utc_of: commander_macos::local_time_to_utc,
                wait_event: |events, limit| events.next(limit),
            },
        })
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

/// The composed app: the engine, the phones, the operations port the engine was given, the build's mode and the disks.
pub struct Composition {
    /// The engine.
    pub engine: Engine,
    /// The phones among the engine's zones, for the end of the app (`PhoneZones::close`).
    pub phones: Arc<PhoneZones>,
    /// The engine's operations port: `GuardedOperations` in front of the `Executor`.
    pub operations: Arc<dyn Operations>,
    /// How this build reaches the disk, as `app_info` tells the UI.
    pub build: BuildMode,
    /// The Mac's own disks, for the end of the app (`MacDisks::close`); `None` for simulated ones.
    pub disks: Option<Arc<MacDisks>>,
    /// Where an agent's session acts: `Sandbox` for `Mode::Sandbox`, `RealDisk` for a dry run and a release build.
    pub agent_place: AgentPlace,
}

impl fmt::Debug for Composition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Composition").field("engine", &self.engine).field("build", &self.build).finish_non_exhaustive()
    }
}

/// The engine over `paths` and `host`: the registry (`hotkeys`, `file-operations`, `commands`, and the demo module in a
/// debug build only), `JoinedZones` of `LocalZones` over `host.disks` (their acts behind `GuardedDisks` and the
/// `disk_rule` of `mode` and `host.disks`) with `host.space` and `host.slow` and of `PhoneZones` over `host.usb` with
/// `host.phone_rules`, `host.clock`, the settings file in the data folder, and `GuardedOperations` with the reach made
/// from `mode` in front of the `Executor` on the same reach as the operations port; the executor's ports are the Trash
/// of `mode` (`trash_for`), `DiskCopier`, `host.volumes` and the debug journal, `FileJournal` in the data folder (off at
/// every start; the engine's `journal` too). The operations that touch a zone off the disk go to the
/// `ZoneExecutor`, on the same reach and ports and the `zone_rule` of `mode` and `host.usb`. The programs' port is
/// `GuardedPrograms` with the same reach in front of `host.programs`, and the selection's list file is
/// `FileSelectionList` in the data folder, the remembered masks are `FileRecentStore` (`recent.json`) in it, and the
/// navigation kept between launches is `FileNavigationStore` (`session.json`) in it. The desktop opens an
/// address in a release build alone (`desktop_for`). The composition's build names `mode`: a sandbox by its canonical
/// folder.
pub fn compose(paths: Paths, host: Host, mode: Mode) -> Result<Composition, ComposeError> {
    let trash = trash_for(&mode, &host.volumes);
    let rule = zone_rule(&mode, &host.usb);
    let disk_rule = disk_rule(&mode, &host.disks);
    let agent_place = match mode {
        Mode::Sandbox { .. } => AgentPlace::Sandbox,
        Mode::DryRun { .. } => AgentPlace::RealDisk,
        #[cfg(not(debug_assertions))]
        Mode::Release => AgentPlace::RealDisk,
    };
    let (reach, build) = match mode {
        Mode::DryRun { log } => (Reach::DryRun(DryRun::new(log, tell_log_stopped)), BuildMode::DryRun),
        Mode::Sandbox { root } => {
            let build = BuildMode::Sandbox { path: root.path().display().to_string() };
            (Reach::Sandbox(root), build)
        }
        #[cfg(not(debug_assertions))]
        Mode::Release => (Reach::RealDisk, BuildMode::Release),
    };
    let journal = Arc::new(FileJournal::new(paths.data_folder.clone()));
    let disk = || DiskPorts {
        trash: Arc::clone(&trash),
        copier: Arc::new(DiskCopier),
        volumes: Arc::clone(&host.volumes),
        trace: Arc::clone(&journal) as Arc<dyn Trace>,
    };
    let executor: Arc<dyn Operations> = Arc::new(Executor::new(reach.clone(), disk()));
    let programs: Arc<dyn Programs> = Arc::new(GuardedPrograms::new(reach.clone(), host.programs));
    let operations: Arc<dyn Operations> = Arc::new(GuardedOperations::new(reach.clone(), executor));
    let (disks, real_disks): (Arc<dyn Disks>, _) = match host.disks {
        HostDisks::Real(disks) => (Arc::clone(&disks) as _, Some(disks)),
        HostDisks::Simulated(disks) => (disks, None),
    };
    let guarded_disks = Arc::new(GuardedDisks::new(disk_rule, disks));
    let zones = Arc::new(LocalZones::new(guarded_disks, host.space, host.slow));
    let (Usb::Real(bus) | Usb::Simulated(bus)) = host.usb;
    let phones = Arc::new(PhoneZones::new(bus, host.phone_rules));
    let joined: Arc<dyn Zones> = Arc::new(JoinedZones::new(vec![zones, Arc::clone(&phones) as _]));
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
        recent: Arc::new(FileRecentStore::new(paths.data_folder.clone())),
        navigation: Arc::new(FileNavigationStore::new(paths.data_folder)),
        content: Arc::new(LocalContent),
        previews: host.previews,
        desktop: desktop_for(&build, host.desktop),
        journal,
    };
    let engine = Engine::new(registry()?, ports, EngineConfig { home: paths.home, applications: paths.applications })?;
    Ok(Composition { engine, phones, operations, build, disks: real_disks, agent_place })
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

/// Which disks this build acts on, by the mode and by whether the disks are real. No variable and no setting widens it.
fn disk_rule(mode: &Mode, disks: &HostDisks) -> DiskRule {
    disk_rule_of(mode, matches!(disks, HostDisks::Real(_)))
}

/// `disk_rule` of disks that are the Mac's own when `real`: a dry run acts on none, a sandbox on the disk images alone
/// of the Mac's, a release build on every one; disks in memory take every act but in a dry run.
fn disk_rule_of(mode: &Mode, real: bool) -> DiskRule {
    match (mode, real) {
        (Mode::DryRun { .. }, _) => DiskRule::Nothing,
        (Mode::Sandbox { .. }, true) => DiskRule::ImagesOnly,
        (_, false) => DiskRule::Simulated,
        #[cfg(not(debug_assertions))]
        (Mode::Release, true) => DiskRule::All,
    }
}

/// The longest a quit waits, for the engine's threads, the phones and the disks together: as long as the engine's own
/// shutdown.
const QUIT: Duration = Duration::from_secs(5);

/// Ends the engine, then the phones, which may still be needed to undo what a cancelled operation began. A phone that
/// hangs does not hold the quit past its limit: the process ends without a goodbye to it. The disks' notices end last,
/// with what is left of the limit.
pub(crate) fn shut_down(engine: &Engine, phones: &PhoneZones, disks: Option<&MacDisks>) {
    let end = Instant::now() + QUIT;
    engine.shutdown();
    phones.close(end.saturating_duration_since(Instant::now()));
    if let Some(disks) = disks {
        disks.close(end.saturating_duration_since(Instant::now()));
    }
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
/// home, and where a dry run's log goes (`None` in a release build).
pub(crate) struct Places {
    pub(crate) data_folder: PathBuf,
    pub(crate) home: PathBuf,
    pub(crate) dev_runs: Option<PathBuf>,
}

/// Composes `choice` over `places`: the real disk (refused by a debug build), the dry run with its log, or the
/// sandbox, opened before anything else so a refused one stops the start and never falls back to the dry run.
pub(crate) fn compose_choice(choice: Choice, places: Places, host: Host) -> Result<Composition, ComposeError> {
    let Places { data_folder, home, dev_runs } = places;
    let (paths, mode) = match choice {
        #[cfg(debug_assertions)]
        Choice::Release => return Err(ComposeError::ReleaseInDebug),
        #[cfg(not(debug_assertions))]
        Choice::Release => (
            Paths { data_folder: DataFolder::open(data_folder)?, home, applications: PathBuf::from(MAC_APPLICATIONS) },
            Mode::Release,
        ),
        Choice::DryRun => {
            let log = dev_runs.and_then(|folder| dry_run_log(&folder, host.clock.as_ref()));
            (
                Paths {
                    data_folder: DataFolder::open(data_folder)?,
                    home,
                    applications: PathBuf::from(MAC_APPLICATIONS),
                },
                Mode::DryRun { log },
            )
        }
        Choice::Sandbox(path) => {
            let root = SandboxRoot::open(&path)?;
            let paths = Paths {
                data_folder: DataFolder::open(root.data_folder())?,
                home: root.home(),
                applications: root.applications(),
            };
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
pub(crate) fn tell(warning: &str) {
    write_warning(&mut io::stderr(), warning);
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

/// The session of the disks' notices could not be opened, or ended by itself.
#[expect(clippy::needless_pass_by_value, reason = "called by MacDisks::new with an error of its own")]
fn tell_disks_unheard(error: io::Error) {
    tell(&disks_unheard(&error));
}

fn disks_unheard(error: &io::Error) -> String {
    format!("the disks are not heard: {error}; one plugged in or taken out shows up after the next start")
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

/// The tests' host: one startup disk at `root`, without a space, `FakeClock::at(1_700_000_000)`, the function keys
/// `Standard`, `FakePrograms`, no limit on a slow volume and a USB bus in memory without a phone.
#[cfg(test)]
pub(crate) fn test_host(root: &Path) -> Host {
    host_with(root, &commander_testing::FakeUsbBus::new())
}

/// `test_host` with the phones of `bus`; its rules never wait and take the local time for UTC.
#[cfg(test)]
pub(crate) fn host_with(root: &Path, bus: &commander_testing::FakeUsbBus) -> Host {
    let disks = commander_testing::FakeDisks::new().with(commander_testing::startup_volume(root, "Disk"));
    Host {
        disks: HostDisks::Simulated(Arc::new(disks)),
        space: Arc::new(commander_testing::FakeSpace::new()),
        slow: SlowLimits { listing: Duration::MAX },
        clock: Arc::new(commander_testing::FakeClock::at(1_700_000_000)),
        volumes: Arc::new(LocalVolumes::default()),
        keyboard: Arc::new(commander_testing::FixedKeyboard::new(commander_core::FunctionKeys::Standard)),
        programs: Arc::new(commander_testing::FakePrograms::new()),
        previews: Arc::new(commander_testing::FakePreviews::refusing(commander_core::PreviewError::Unreadable)),
        desktop: Arc::new(commander_testing::FakeDesktop::new()),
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
