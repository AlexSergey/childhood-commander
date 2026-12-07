# 004/03/01 — The modes, the public composition and the setup

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** app, docs

The app is composed in one of three modes, chosen once in `setup`: the release build on the real disk, a development
build in a dry run, a development build inside the sandbox named by `COMMANDER_SANDBOX`. The operations port of every
mode is `GuardedOperations` over `NoOperations`; a sandbox that `SandboxRoot::open` refuses stops the app and never
falls back to the dry run; a debug build under the release identifier refuses to start. The composition becomes the
app's public API so plan 04's runner composes exactly what the app runs. The design:
[`../00-design.md`](../00-design.md), "Sandbox mode of the app", "Implementation" ("The app": `compose.rs`,
`mode.rs`, `setup`, the table of the modes); agent's calls 9, 13, 14 and 15 of the design; agent's calls 1, 3, 4 and
5 of [the plan](./readme.md); rulings R2 (the dry run's log told by the composition) and R3 (the hack's **What** and
**Where**, the architecture's "No file operations yet"); review focus 1, 3 and 6 of [the global plan](../readme.md).

## Consumes

Plan 02: `SandboxRoot` (`open`, `path`, `home`, `data_folder`), `SandboxError`, `Reach` (`Sandbox`, `DryRun`,
`#[cfg(not(debug_assertions))] RealDisk`), `DryRun::new(log, log_stopped)`, `RunId::new`, `JsonlRunLog::create`,
`RunLogError`,
`GuardedOperations::new`, `OperationError::Refused`, `OperationReport.dry_run`, the key
`core.operation.refused.outside-sandbox` and `core.operation.refused.sandbox-marker`. Plan 01/01: `SandboxMarker`
(`new`, `render`), `SANDBOX_MARKER`. Plan 002/003: `compose::engine`, `Paths`, `Paths::macos`, `registry()`,
`ComposeError`, `report_unwatched_volumes` (the app's one print point, `compose.rs`), `NoOperations`
(`app/tauri/src/adapters.rs`), `setup`, `run` and `open_data_folder` (`app/tauri/src/lib.rs`),
`LocalZones::new`, `SystemProbe`, `SystemClock`, `VolumeProbe` (`commander-system`), `Clock`, `Timestamp::from_secs`
(`commander-core`), `FixtureTree`, `Node`, `FakeClock`, `tree_report` (`commander-testing`).

## Files

- `app/tauri/Cargo.toml` — `[dependencies]` gains `commander-operations = { path = "../../crates/operations" }`;
  `Cargo.lock` follows (`commander-app`'s dependency list).
- `app/tauri/src/mode.rs` (new, `mod mode;` of `lib.rs`) — `Build`, `Choice`, `choose`, `check_identity`,
  `RELEASE_IDENTIFIER`, `SANDBOX_VARIABLE`, with their tests.
- `app/tauri/src/compose.rs` — `Paths` and its fields become `pub` (`Paths::macos` becomes `Places::macos`); `Host`,
  `Mode`, `Composition`, `compose`, `module_ids` (public), `Places` and `compose_choice` (crate-private);
  `engine(paths)` is replaced by `compose`; `ComposeError` gains three variants; `report_unwatched_volumes` becomes
  `tell` (below); `#[cfg(test)] pub(crate) fn test_host()`, shared with `commands.rs`'s tests; the tests below.
- `app/tauri/src/lib.rs` — `mod mode;`,
  `pub use compose::{ComposeError, Composition, Host, Mode, Paths, compose, module_ids};`, the new `setup`,
  `sandbox_variable()` and `dev_runs_folder()`.
- `app/tauri/src/commands.rs` — the tests' `setup()` builds the engine with
  `compose(paths, test_host(), Mode::DryRun { log: None })` (its `engine`) instead of `engine(paths)`; nothing else
  changes.
- `app/tauri/tests/config.rs` — the identifiers' test below; a `support::identifier(file)` reading the value of
  `"identifier": "…"`.
- `docs/architecture/README.md`, `docs/restrictions/deletion-safety.md`, `docs/restrictions/privacy.md`,
  `docs/hacks/README.md` — below.

## Produces

```rust
// mode.rs
/// Which build this is: a debug build reads the sandbox variable and may not run as the released app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Build { Debug, Release }
impl Build {
    /// This binary's build, by `cfg!(debug_assertions)`.
    pub(crate) const CURRENT: Build;
}

/// How the app reaches the disk, chosen once at the start.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Choice { Release, DryRun, Sandbox(PathBuf) }

pub(crate) const RELEASE_IDENTIFIER: &str = "io.github.alexsergey.childhood-commander";
/// Read only by a debug build, so it exists only there (a release build would warn of an unused constant).
#[cfg(debug_assertions)]
pub(crate) const SANDBOX_VARIABLE: &str = "COMMANDER_SANDBOX";

/// The variable is read only by a debug build; a release build ignores it whatever it holds.
/// Release → `Release`; Debug and `None` or an empty value → `DryRun`; Debug and a value → `Sandbox(value)`.
pub(crate) fn choose(build: Build, sandbox: Option<OsString>) -> Choice;
/// A debug build under the release identifier refuses to start: `Err(ComposeError::ReleaseIdentity)`.
pub(crate) fn check_identity(build: Build, identifier: &str) -> Result<(), ComposeError>;

// compose.rs — public, re-exported from lib.rs
/// The places on the system the app reads and writes; the binary builds the real ones once, tests pass fixtures.
#[derive(Debug)]
pub struct Paths { pub data_folder: DataFolder, pub home: PathBuf, pub volumes: PathBuf, pub startup_root: PathBuf }
// `Paths::macos` goes: its two conventions move to `Places::macos` (below), its only caller was `setup`.

/// The system's answers a test replaces: the volumes' probe and the clock.
pub struct Host { pub probe: Arc<dyn VolumeProbe>, pub clock: Arc<dyn Clock> }
impl Host { pub fn system() -> Host; }                     // SystemProbe, SystemClock

/// How the composition reaches the disk.
pub enum Mode {
    /// Every operation is checked and logged, nothing is done.
    DryRun { log: Option<JsonlRunLog> },
    /// Every operation acts only strictly inside the sandbox.
    Sandbox { root: SandboxRoot },
    /// The real disk; only a release build has it.
    #[cfg(not(debug_assertions))]
    Release,
}

/// The composed app: the engine and the operations port it was given.
pub struct Composition { pub engine: Engine, pub operations: Arc<dyn Operations> }

/// The engine over `paths` and `host`: the registry (the demo module in a debug build only), `LocalZones` over
/// `paths.volumes` and `paths.startup_root` with `host.probe`, `host.clock`, the settings file in the data folder,
/// and `GuardedOperations::new(reach, Arc::new(NoOperations))` as the operations port, the reach made from `mode`
/// (`DryRun { log }` → `Reach::DryRun(DryRun::new(log, tell_log_stopped))`, `Sandbox { root }` →
/// `Reach::Sandbox(root)`, `Release` → `Reach::RealDisk`). A volumes folder not watched is told on stderr, as before.
pub fn compose(paths: Paths, host: Host, mode: Mode) -> Result<Composition, ComposeError>;
/// The ids of the modules this build's registry registers, in order (`["demo"]` in a debug build, none in a release).
pub fn module_ids() -> Result<Vec<ModuleId>, ComposeError>;

// compose.rs — crate-private
/// What `setup` reads from Tauri and the build: the data folder (the development identifier's in a debug build), the
/// home, the volumes' folder, the startup disk's root, and where a dry run's log goes (`None` in a release build).
pub(crate) struct Places { pub(crate) data_folder: PathBuf, pub(crate) home: PathBuf, pub(crate) volumes: PathBuf,
                           pub(crate) startup_root: PathBuf, pub(crate) dev_runs: Option<PathBuf> }
impl Places {
    /// The macOS conventions, moved here from `Paths::macos` (which has no caller left and goes): volumes in
    /// `/Volumes`, the startup disk at `/`.
    pub(crate) fn macos(data_folder: PathBuf, home: PathBuf, dev_runs: Option<PathBuf>) -> Places;
}
/// Composes `choice`, every `Paths` built from `places` (`volumes`, `startup_root`), so a test passes fixture folders
/// and never reaches `/Volumes`:
/// - `Release`: `Paths { open(places.data_folder), places.home, … }`, `Mode::Release`; in a debug build
///   `Err(ComposeError::ReleaseInDebug)`.
/// - `DryRun`: the same paths, `Mode::DryRun { log }`, the log `JsonlRunLog::create(dev_runs, &RunId::new(
///   host.clock.now(), std::process::id()))`; a log that cannot be made is told on stderr
///   (`tell(&format!("the dry run has no log: {error}"))`) and the dry run goes on with `None`.
/// - `Sandbox(path)`: `SandboxRoot::open(&path)?` first (refused: `Err(ComposeError::Sandbox(_))`, nothing opened,
///   no fall back), then `Paths { open(root.data_folder()), root.home(), places.volumes, places.startup_root }`,
///   `Mode::Sandbox { root }`.
pub(crate) fn compose_choice(choice: Choice, places: Places, host: Host) -> Result<Composition, ComposeError>;

/// The app's one output function (ruling R2): `report_unwatched_volumes` renamed and given its text by the caller.
#[expect(clippy::print_stderr, reason = "the app has no log yet; its warnings are told on stderr")]
fn tell(warning: &str);
/// The dry run's `log_stopped`: `tell(&format!("the dry run's log stopped: {error}"))`.
fn tell_log_stopped(error: &RunLogError);
/// The tests' host: `SystemProbe` (the app's tests assert no zone, as `commands.rs`'s do today) and
/// `FakeClock::at(1_700_000_000)`.
#[cfg(test)]
pub(crate) fn test_host() -> Host;

// ComposeError gains
#[error("the sandbox was refused: {0}")]                    Sandbox(#[from] SandboxError),
#[error("a development build may not run as the released app; start it with `npm run dev`")] ReleaseIdentity,
#[cfg(debug_assertions)]
#[error("a development build cannot reach the real disk")] ReleaseInDebug,
```

`setup` (`lib.rs`), in this order:

```rust
check_identity(Build::CURRENT, &app.config().identifier)?;
let choice = choose(Build::CURRENT, sandbox_variable());
let places = Places::macos(app.path().app_data_dir()?, home /* the one home_dir(), as before */, dev_runs_folder());
let composition = compose_choice(choice, places, Host::system())?;
// the forwarder from composition.engine.subscribe(), then app.manage(composition.engine), app.manage(forwarder)

#[cfg(debug_assertions)]     fn sandbox_variable() -> Option<OsString> { std::env::var_os(SANDBOX_VARIABLE) }
#[cfg(not(debug_assertions))] fn sandbox_variable() -> Option<OsString> { None }
/// `<repository>/NO_COMMIT/dev-runs`: two folders above `CARGO_MANIFEST_DIR` (`app/tauri`).
#[cfg(debug_assertions)]     fn dev_runs_folder() -> Option<PathBuf>;
#[cfg(not(debug_assertions))] fn dev_runs_folder() -> Option<PathBuf> { None }
```

A refused start returns the error from `setup`; Tauri stops and `main` reports it on stderr. Every `match` on `Mode`
or `Reach` has its release arm under `#[cfg(not(debug_assertions))]`.

## Tests

- `mode.rs`:
  - Negative: `a_release_build_ignores_the_sandbox_variable` (`choose(Build::Release, Some("/tmp/s"))` is `Release`),
    `an_empty_variable_is_a_dry_run` (`Some("")` in a debug build),
    `a_debug_build_under_the_release_identifier_is_refused` (`Err(ComposeError::ReleaseIdentity)`, its text names
    `npm run dev`).
  - Positive: `a_debug_build_without_the_variable_is_a_dry_run`, `a_debug_build_with_the_variable_is_a_sandbox`
    (`Sandbox(PathBuf::from("/tmp/s"))`), `the_development_identifier_is_accepted` (`<RELEASE_IDENTIFIER>.dev`),
    `a_release_build_under_the_release_identifier_is_accepted`.
- `compose.rs`, over one fixture tree per test: `sandbox/home/left/a.txt` (size 3), `sandbox/home/right/`,
  `outside/b.txt`, `disk/a.txt`, `disk/b/`, `Volumes/`; `places` is
  `Places { data_folder: <tree>/data, home: <tree>/disk, volumes: <tree>/Volumes, startup_root: <tree>, dev_runs }`, so
  no test reads `/Volumes` or `/`; with `sandbox/.commander-sandbox` written by the test as
  `SandboxMarker::new(Timestamp::from_secs(1_700_000_000), ["panels".to_owned()])?.render()`; the host `test_host()`;
  every path from the tree's canonical root.
  - Negative:
    - `a_folder_without_a_marker_is_not_composed_as_a_sandbox` (`Choice::Sandbox(<tree>/disk)`:
      `Err(ComposeError::Sandbox(SandboxError::NoMarker { .. }))`, and `places.data_folder` was not made: no fall
      back to the dry run);
    - `a_release_choice_is_refused_by_a_debug_build` (`#[cfg(debug_assertions)]`: `Err(ComposeError::ReleaseInDebug)`);
    - `the_dry_run_composition_refuses_to_act_and_logs` (`Choice::DryRun`, `dev_runs` `<tree>/runs`: a `Copy` of
      `disk/a.txt` into `disk/b` through `Composition::operations` gives `Ok` with `dry_run: true` and
      `items_done: 0`; `tree_report(<tree>/disk)` is the same before and after; `<tree>/runs` holds one file,
      `run-1700000000-<pid>.jsonl`, of one line starting `{"seq":1,"operation":"copy"`);
    - `a_dry_run_log_that_cannot_be_made_does_not_stop_the_start` (`dev_runs` is the file `disk/a.txt`: the
      composition is made and a `MakeFolder` still answers a dry run);
    - `the_sandbox_composition_refuses_a_path_outside` (a `MakeFolder` in `outside`:
      `Err(OperationError::Refused { reason })` with the key `core.operation.refused.outside-sandbox`; `outside`
      unchanged);
    - `a_damaged_marker_refuses_every_act_after` (review focus 1: the test writes `broken` over the marker; two
      `MakeFolder`s in `home/left`, each `Refused` with `core.operation.refused.sandbox-marker`).
  - Positive:
    - `the_sandbox_composition_starts_both_panels_in_its_home` (once both panels are ready — a wait on the engine's
      channel with a timeout — each panel's `folder.segments` is `["sandbox", "home"]`);
    - `the_sandbox_composition_keeps_its_data_in_the_sandbox` (`<tree>/sandbox/.commander-data` is a folder after
      `compose_choice`; an `update_setting` of `core.ui.locale` writes the settings file below it;
      `places.data_folder` does not exist);
    - `an_admitted_act_reaches_the_executor` (a `MakeFolder` in `home/left`: `Err(OperationError::Unavailable)` from
      `NoOperations` behind the guard; the tree unchanged);
    - `module_ids_lists_demo_in_a_debug_build` (`#[cfg(debug_assertions)]`: `[ModuleId::new("demo")?]`).
- `commands.rs`: every existing test passes on the composed engine.
- `tests/config.rs`, positive: `the_development_identifier_is_the_release_one_dot_dev` (the identifier of
  `tauri.dev.conf.json` is that of `tauri.conf.json` followed by `.dev`).
- No test reads `COMMANDER_SANDBOX`, the real home or the repository's `NO_COMMIT/`: `choose` takes the value, the
  log folder is a temporary one.

## Checks

- `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `cargo clippy -p commander-app --release -- -D warnings` (compiles the release arms: `Mode::Release`,
  `Reach::RealDisk`)
- `npm run check:crate-deps`, `npm run check:machete`
- `npm run test:e2e:core` (unchanged)

## Docs

- `docs/architecture/README.md` — a new section "Development builds and sandboxes" (this step owns it; 03/02, 03/03 and
  03/04 extend it, 04/04 checks it): the three modes and their table (paths, reach), `COMMANDER_SANDBOX` read once by a
  debug build only, a refused sandbox stops the app, the identity check, the dry run's log
  `NO_COMMIT/dev-runs/<run>.jsonl` (a log that cannot be made or stops is told on stderr by the composition), the public
  composition the sandboxes' runner uses. The bullet "No file operations yet" (ruling R3): `NoOperations` sits behind
  `GuardedOperations` in every composition, so every operation is checked by the reach and then answered `Unavailable`.
  The bullet "The app composes from injected paths": `compose(Paths { … }, Host { probe, clock }, Mode)`, the setup's
  places from `Places::macos`. The layer drawing's operations box: `GuardedOperations` (the reach) in front of the
  stand-in.
- `docs/hacks/README.md`, "No file operations until plan 005" (ruling R3): **What** — the app plugs `NoOperations`
  behind `GuardedOperations`; every operation is checked by the reach, then answered `Unavailable` (a dry run is
  answered by the guard itself); **Where** — `app/tauri/src/adapters.rs`, `app/tauri/src/compose.rs`,
  `crates/operations/src/guarded.rs`. 02/04 wrote its **Why**.
- `docs/restrictions/deletion-safety.md` — a new rule "A development build writes only inside a sandbox" (this step
  owns it; 04/01 extends "Tests never touch the real home folder"): the rule, why (a development build runs
  unfinished code), the reach (strictly inside the sandbox's `home`, never its own files), enforced by `Reach`
  (`RealDisk` exists only in a release build) and `GuardedOperations` in every composition.
- `docs/restrictions/privacy.md` — the dry run's log (this step owns the note): debug builds only, real paths, never
  a file's contents, under the git-ignored `NO_COMMIT/dev-runs/`.

## Commit

`feat(app): a development build runs in a dry run or inside a sandbox`

## Notes from the implementation

- `open_data_folder` (`app/tauri/src/lib.rs`), named under "Consumes", is gone: the new `setup` never called it, as
  `compose_choice` opens the data folder itself (`DataFolder::open`, the development identifier's folder or the
  sandbox's `.commander-data`), so the review's fix removed it (`refactor(app): one wording for a dry run without its
  log, no unused data-folder opener`).
- The same fix gave a dry run without its log one wording, `the dry run has no log: <reason>` (`tell_no_log` in
  `compose.rs`), for a log that cannot be made and for a repository that is not found.
- That the panels of a sandbox browse the rest of the disk read only follows from the composition (the zones stay
  `/Volumes` and `/`, the reach refuses every path outside the sandbox's `home`); no test opens a folder outside the
  sandbox in sandbox mode.
