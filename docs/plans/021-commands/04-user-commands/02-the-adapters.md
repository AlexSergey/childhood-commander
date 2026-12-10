# 021/04/02 — The adapters

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** system, operations, store, engine,
app, e2e, docs

The three adapters behind 04/01's ports and their place in the composition: `SystemPrograms` runs a program with
`std::process` (an absolute path checked again, the argument vector as given, never a shell); `GuardedPrograms` puts
the mode's reach in front of it (a sandbox admits only a program inside its `home` that is not a link and does not
resolve outside it, and a folder and path arguments that are `home` itself or inside it; a dry run logs one `program`
line and starts nothing; the real disk passes it on); `FileSelectionList` writes the list file
of `SelectedListFile` in the app's data folder and empties it, never removing it. The engine's `Ports` gain the two
ports; nothing calls them yet (04/03). The design: [`../00-design.md`](../00-design.md), "Implementation" ("The
adapters", "Where the code lives", "The shell": composition); decision 12; agent's call 11.

## Consumes

- 04/01: `Programs`, `ProgramEnd`, `ProgramError`, `OUTPUT_LIMIT`, `SelectionList`, `Invocation`, `InvocationArg`,
  `Output`, `FakePrograms`, `MemorySelectionList`.
- The code as built: `Reach` (`Sandbox`, `DryRun`, `RealDisk` in a release build), `Reach::check`, `Reach::admit`,
  `Role::Existing`, `ReachError::{code, text}`, `DryRun::{next_seq, record}`, `Check`, `JsonlRunLog::append`,
  `crate::test_sandbox` (`crates/operations/src/*`); `DataFolder`, `write_atomic`
  (`crates/store/src/{data_folder,atomic}.rs`); `Ports` (`crates/engine/src/engine.rs`) and every place that builds
  one: `crates/engine/src/testing.rs` (`assemble`), `crates/engine/tests/support/mod.rs` (`ports_over`),
  `crates/e2e/tests/browse.rs`, `crates/e2e/tests/support/mod.rs`, `app/tauri/src/compose.rs`; `Host`,
  `Host::system`, `test_host`, `compose` (`app/tauri/src/compose.rs`); the sandboxes' `Host`
  (`crates/e2e/tests/sandboxes/run.rs`, `run_case`). `Ports` already holds 01/05's `keyboard`: the two new fields go
  before it (the design's order); `Host` already holds 01/05's `keyboard`: `programs` goes after it.

## Files

- `crates/system/src/programs.rs` (new) — `SystemPrograms` and its tests; `crates/system/src/lib.rs` — `mod
  programs; pub use programs::SystemPrograms;`.
- `crates/operations/src/guarded_programs.rs` (new) — `GuardedPrograms`;
  `crates/operations/src/guarded_programs/tests.rs` (new).
- `crates/operations/src/dry_run.rs` — `ProgramRecord`, `DryRun::record_program`; its test in
  `crates/operations/src/dry_run/tests.rs`.
- `crates/operations/src/run_log.rs` — `JsonlRunLog::append` takes any serialisable record.
- `crates/operations/src/lib.rs` — `mod guarded_programs;`, the exports (`GuardedPrograms`, `ProgramRecord`); the
  crate's doc line names the programs' guard.
- `crates/store/src/selection_list.rs` (new) — `FileSelectionList`, `SELECTION_FILE` and its tests;
  `crates/store/src/lib.rs` — the export.
- `crates/engine/src/engine.rs` — `Ports.programs`, `Ports.selection_list`.
- `crates/engine/src/testing.rs`, `crates/engine/tests/support/mod.rs`, `crates/e2e/tests/browse.rs`,
  `crates/e2e/tests/support/mod.rs` — `programs: Arc::new(FakePrograms::new())`, `selection_list:
  Arc::new(MemorySelectionList::new())`.
- `app/tauri/src/compose.rs` — `Host.programs`; `Host::system()` gives `SystemPrograms`; `test_host()` gives
  `FakePrograms::new()`; `compose` wraps it.
- `crates/e2e/tests/sandboxes/run.rs` — the sandboxes' `Host` gives `SystemPrograms` (the case's fixture script runs
  for real, inside the sandbox).

## Produces

```rust
// crates/system/src/programs.rs
/// Runs a program with `std::process`: no shell, the argument vector as given.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemPrograms;
impl Programs for SystemPrograms {
    /// A program that is not absolute or not there → `NotFound`; not a regular file, or without an execute bit
    /// (`mode & 0o111 == 0`) → `NotExecutable` (both from the metadata, before the start; another metadata error →
    /// `Io`). Then `Command::new(&invocation.program)`, each argument as its `OsStr` (a literal, a path or the app's
    /// file alike), `current_dir(&invocation.folder)`, the three variables added to the app's environment, stdin
    /// null. `Output::Hidden`: stdout and stderr null. `Output::Shown`: both piped and read on two scoped threads up to
    /// `OUTPUT_LIMIT` bytes each, the rest read and dropped; `output` is stdout then stderr, lossy UTF-8. It waits for
    /// the exit, with no time limit; `code` is the exit code, `None` for a signal. A spawn or wait error →
    /// `Io { kind }`.
    fn run(&self, invocation: &Invocation) -> Result<ProgramEnd, ProgramError>;
}
```

```rust
// crates/operations/src/guarded_programs.rs
/// The programs port of every composition: the reach checks a user command's program, its folder and every
/// `InvocationArg::Path` before the program runs. A `Literal` is never a path and the `AppFile` is the app's own.
pub struct GuardedPrograms { reach: Reach, programs: Arc<dyn Programs> }
impl GuardedPrograms {
    pub fn new(reach: Reach, programs: Arc<dyn Programs>) -> GuardedPrograms;
}
impl Programs for GuardedPrograms {
    /// `Sandbox`: `reach.admit(path, Role::Existing)` for the program; then the folder and each path argument in
    /// order, each `home` itself (the marker valid, a folder, not a link) or admitted by the reach; every admitted path
    /// must also not be a link (`ThroughLink`) nor resolve outside `home` (`OutsideSandbox`); the first refusal →
    /// `ProgramError::Refused { reason: error.text() }` and the program is not run; else `programs.run`.
    /// `DryRun`: `reach.check(path, Role::Existing)` for the same paths, all of them; one `ProgramRecord` logged
    /// (`check: Refused` and the first refusal's code when one refused); answers `Refused` with the first refusal's
    /// text, else `ProgramEnd { code: None, output: None, dry_run: true }`; `programs` is never called.
    /// `RealDisk`: `programs.run` as it is (the user's own program, chosen by an absolute path).
    fn run(&self, invocation: &Invocation) -> Result<ProgramEnd, ProgramError>;
}

// crates/operations/src/dry_run.rs
/// A user command's line of the dry run's log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct ProgramRecord {
    /// The record's number in the run, shared with the operations' records.
    pub seq: u64,
    /// The program's path.
    pub program: String,
    /// Every argument as text, in order.
    pub args: Vec<String>,
    /// The folder it would run in.
    pub folder: String,
    pub check: Check,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
impl DryRun {
    /// Logs a program's line as `record` logs an operation's: the first failed append stops the log.
    pub fn record_program(&self, record: &ProgramRecord);
}
// JSONL: {"seq":4,"program":"/…/write-args.sh","args":["a b"],"folder":"/…/home","check":"ok"}

// crates/operations/src/run_log.rs
impl JsonlRunLog { pub fn append<T: Serialize>(&self, record: &T) -> Result<(), RunLogError>; }
```

```rust
// crates/store/src/selection_list.rs
/// The list file's name in the data folder.
pub const SELECTION_FILE: &str = "selection.txt";
/// `SelectedListFile`'s list: `<data folder>/selection.txt`, written atomically (`0600`), one path per line as its
/// exact bytes, each followed by `\n`; `clear` writes it empty. Nothing is ever removed: the single deletion point
/// stays the only code that removes a file.
#[derive(Clone, Debug)]
pub struct FileSelectionList { folder: DataFolder }
impl FileSelectionList { pub fn new(folder: DataFolder) -> FileSelectionList; }
impl SelectionList for FileSelectionList {
    fn write(&self, paths: &[PathBuf]) -> Result<PathBuf, StoreError>;   // answers <data folder>/selection.txt
    fn clear(&self) -> Result<(), StoreError>;
}
```

```rust
// crates/engine/src/engine.rs
pub struct Ports {
    /* zones, clock, operations, settings as today, then: */
    /// The user's programs, behind the mode's reach.
    pub programs: Arc<dyn Programs>,
    /// The list file of `SelectedListFile`.
    pub selection_list: Arc<dyn SelectionList>,
}

// app/tauri/src/compose.rs
pub struct Host { /* probe, clock, volumes as today, then: */
    /// Runs the user's programs: `SystemPrograms` in the app, a fake in the shell's tests.
    pub programs: Arc<dyn Programs>,
}
// compose: `let programs: Arc<dyn Programs> = Arc::new(GuardedPrograms::new(reach.clone(), host.programs));` before
// the reach moves into `GuardedOperations`;
// `selection_list: Arc::new(FileSelectionList::new(paths.data_folder.clone()))` before the data folder moves into
// `FileSettingsStore`.
```

The doc comment of `compose` names the programs' guard and the list file.

## Tests

- `crates/system/src/programs.rs` (each test writes its `#!/bin/sh` script into a fixture tree and sets its mode),
  negative: `a_relative_program_is_not_found`, `a_missing_program_is_not_found`,
  `a_file_without_the_execute_bit_cannot_be_run`, `a_folder_cannot_be_run`; positive: `each_argument_arrives_whole`
  (arguments `a b`, `"q"`, `x\ny` → the script's file reads `a b\n--\n"q"\n--\nx\ny\n--\n`),
  `the_program_runs_in_the_folder_with_the_three_variables` (the script writes `$PWD` and the three variables),
  `a_shown_output_is_stdout_then_stderr`, `a_shown_output_is_cut_at_the_limit` (70 000 bytes on stdout →
  `OUTPUT_LIMIT` of them, the program still ends), `a_hidden_output_is_dropped` (`output` is `None`),
  `the_exit_code_is_returned` (`exit 3` → `Some(3)`), `a_signal_leaves_no_code` (`kill -TERM $$` → `None`).
- `crates/operations/src/guarded_programs/tests.rs` (`test_sandbox()`; the inner port a `FakePrograms`), negative:
  `a_sandbox_refuses_a_program_outside_home` (`/bin/echo` → `Refused` with
  `core.operation.refused.outside-sandbox`, the fake records nothing), `a_sandbox_refuses_a_path_argument_outside_home`,
  `a_sandbox_refuses_a_folder_outside_home`, `a_sandbox_refuses_a_program_reached_through_a_link`,
  `a_sandbox_refuses_a_path_argument_escaping_home_by_dot_dot` (`NotPlain`), `a_sandbox_refuses_a_sibling_of_home`
  (`.commander-data` as the folder or an argument → `SandboxOwn`), `a_sandbox_refuses_home_itself_as_the_program`,
  `a_sandbox_refuses_a_program_that_is_a_link_to_a_script_outside` (`ThroughLink`),
  `a_dry_run_refuses_a_missing_program_and_logs_it_refused` (the line's `check` is `refused`, `reason` `missing`, the
  fake records nothing); positive: `a_sandbox_runs_a_program_inside_home` (the fake records the invocation),
  `a_sandbox_admits_home_itself_and_a_folder_in_it` (`home` and `home/docs` as the folder and as arguments),
  `a_dry_run_admits_home_itself_as_the_sandbox_does`,
  `a_literal_and_the_app_file_are_not_checked` (a literal `/etc/hosts` and an `AppFile` outside `home` pass),
  `a_dry_run_logs_one_program_line_and_starts_nothing` (the JSONL line above, `dry_run: true`, the fake records
  nothing).
- `crates/operations/src/dry_run/tests.rs`, positive `a_program_record_is_one_kebab_line`.
- `crates/store/src/selection_list.rs`, negative `clearing_never_removes_the_file` (after `clear` the file is there,
  empty); positive `the_paths_are_written_one_per_line_as_their_bytes` (a path holding a line break and a non-UTF-8
  byte is written as it is), `a_second_write_replaces_the_first`, `the_file_is_private` (`0600`),
  `the_answer_is_the_files_path`.
- Every existing test of the engine, the shell and `commander-e2e` passes on the new ports.

## Checks

- `cargo nextest run -p commander-system -p commander-operations -p commander-store -p commander-engine
  -p commander-app`
- `cargo nextest run -p commander-e2e`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps` (`commander-system` runs a program by a path it is handed, never by a bare name)

## Docs

- `docs/architecture/README.md`: "Ports" and the crates table — `SystemPrograms` (`commander-system`),
  `GuardedPrograms` (`commander-operations`: the reach in front of every program), `FileSelectionList`
  (`commander-store`); "The app's data folder and settings" — `selection.txt`, written for a run and emptied after
  it; "Development builds and sandboxes" — a sandbox runs only a program inside its `home`, a dry run logs a
  `program` line and starts nothing.
- `docs/restrictions/privacy.md`: a user command runs only the program the user set, by its absolute path, never
  through a shell; nothing else starts a program.

## Commit

`feat(system): the programs port, its guard and the selection list file`

## Pre-flight

- The list file is `<data folder>/selection.txt` (`DataFolder::file` takes a plain name; the design's `runs/` went),
  overwritten and emptied, never removed: `crates/operations/src/deletion.rs` stays the only code that removes a file.
- `std::process` is used only in `commander-system` with the absolute path it is handed; the crate guard's rules (no
  bare program name, no `std::process` in a module) hold.
- In the sandboxes' runner the list file lands in the sandbox's data folder, which the runner leaves out of the
  judged tree since 01/04.
- Controller rulings (2026-12-10, after the first implementation): in a sandbox the program guard admits `home` itself
  as the working folder and as a path argument (`SandboxOwn` guards operations on `home` itself, not a program's
  arguments), so a command run from the panel's start folder works; a program that is a link, or whose resolved path
  leaves `home`, is refused. Fix round 1: the same rule (not a link, resolved strictly inside `home`) applies to the
  folder and every path argument, since `current_dir` and the program follow a link the reach does not
  (`a_sandbox_refuses_a_folder_that_is_a_link_outside_home`,
  `a_sandbox_refuses_a_path_argument_that_is_a_link_outside_home`). The guard limits what the app hands a program,
  not what the program does. Outside a sandbox nothing changes.
