# 029/05/01 — The port and the file

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core, store, testing, operations,
app, scripts, docs

The journal's port in the core, its file in the store, its recording fake for the tests, and the port handed to both
executors and to the engine by `compose`. Nothing calls it yet: no operation writes a step until 05/02, and nothing
turns it on until 05/04. The design: [`../00-design.md`](../00-design.md), "The debug journal" (the code, "The file",
"Rotation", "Never written", "Composed"), "Limits", "Test doubles and fixtures"; agent's calls 30 to 32.

**After this step** a `FileJournal` turned on by a test writes one file per run in `<data folder>/journal/`, rotates
them and reads them back; the app composes it, off.

## Consumes

- 01/02: `crates/core/src/trace.rs` with `Journal` (`set_on`, `is_on`, `read`), `JournalRead { run, from, limit }`,
  `JournalPage { on, runs, run, lines, next }` (no `Serialize` yet: 05/04 derives it), `JournalError { Unreadable {
  detail }, NoRun { run } }` and `NullTrace` (`Journal`: always off, `set_on(false)` is `Ok`, `set_on(true)` is
  `Unreadable { detail: "no journal" }`, every page empty), exported from `commander_core`; `Ports.journal: Arc<dyn
  Journal>`, `NullTrace` in `compose` and in every `Ports` of the tests; `State.agent.journal` (made by 01/02 under
  `#[expect(dead_code)]`, which 05/04 removes). Ruling C6: this step adds only the writer's half and makes none of
  these again.
- As built: `commander_store::DataFolder` (`path`, `file`), `DataFolderError`; `OperationKind` (`Serialize`, kebab
  case), `OperationReport`, `OperationError`; `DiskPorts { trash, copier, volumes }`
  (`crates/operations/src/executor.rs`); `compose` (`app/tauri/src/compose.rs`); `DELETION_POINT_ALLOWLIST`
  (`scripts/check-crate-deps.ts`).

## Files

- `crates/core/src/trace.rs` — the writer's half, beside 01/02's reader's half; `crates/core/src/lib.rs` (exports).
- `crates/store/src/journal.rs` (new), `crates/store/src/journal/{line,rotate,read}.rs` (new),
  `crates/store/src/journal/tests.rs` (new); `crates/store/src/lib.rs` (`mod journal`, exports).
- `crates/testing/src/recording_trace.rs` (new), `crates/testing/src/lib.rs`.
- `crates/operations/src/executor.rs` — `DiskPorts.trace`.
- Every `DiskPorts { … }` literal gains `trace: Arc::new(NullTrace)`: `crates/operations/src/executor/{test_disk,
  test_run}.rs`, `executor/copy/settle/tests.rs`, `zones/{contract,side,tests}.rs`, `zones/{disk_files,place,
  transfer}/tests.rs`, `zones/plan/confirm/tests.rs`, `crates/operations/tests/it/{copy_plan,copy,delete,make,
  move_to_new_folder,transfer,write_text}.rs`, `tests/it/{copying,support}/mod.rs`, `tests/it/zones/{parity,
  support}.rs` (37 literals at `c4e3c601`; `grep -rn "DiskPorts {" crates app` finds them all).
- `app/tauri/src/compose.rs` — one `FileJournal` for both ports.
- `scripts/check-crate-deps.ts` — the allowlist's row.
- Docs, below.

## Produces

```rust
// crates/core/src/trace.rs, beside 01/02's half

/// The journal's writer. `begin` is `None` when it is off: nothing of that run is ever written.
pub trait Trace: Send + Sync {
    fn begin(&self, kind: OperationKind, items: u64) -> Option<TraceRun>;
    fn step(&self, run: TraceRun, step: TraceStep);
    fn end(&self, run: TraceRun, end: TraceEnd);
}

/// The number of a run in the journal: the number of its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct TraceRun(u64);
impl TraceRun {
    pub fn new(number: u64) -> TraceRun;
    pub fn get(self) -> u64;
}

/// One step of a run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceStep {
    /// The item at hand, from 1 in the run (`RunTrace::next_item`); `None` before the first item and for a step of the
    /// whole run. `RunTrace::step` sets it: the caller leaves it `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<u64>,
    pub act: TraceAct,
    /// The run's own paths, as admitted; written as UTF-8, a byte that is not replaced (`to_string_lossy`).
    #[serde(serialize_with = "lossy_paths")]
    pub paths: Vec<PathBuf>,
    pub result: TraceResult,
}
impl TraceStep {
    /// `act` on `paths`, answered `result`; `item` `None`.
    pub fn new(act: TraceAct, paths: Vec<PathBuf>, result: TraceResult) -> TraceStep;
}

/// What a step is: a call of the system, a way chosen, a look at an item, a sync. Each name is one of the lists of
/// 05/02 and 05/03, in kebab case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TraceAct { Call(&'static str), Way(&'static str), Look(&'static str), Sync(&'static str) }

/// What it answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum TraceResult {
    Ok,
    /// The system's error number.
    Errno { errno: i32 },
    /// An error without a number: its kind in kebab case (`permission-denied`, `unavailable`, `gone`), never a message
    /// or a path.
    Failed { error: String },
    Chose { way: &'static str, why: &'static str },
    Same { same: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TraceEnd { Done, Failed, Cancelled, Refused }
impl TraceEnd {
    /// `Ok` → `Done`; `OperationError::Failed` → `Failed`, `Cancelled` → `Cancelled`, `Refused` → `Refused`.
    pub fn of(result: &Result<OperationReport, OperationError>) -> TraceEnd;
}

/// One run's handle, held by the run. Off, it builds no step. Its clones are the same run (a disk's files in a zones'
/// run hold one); only the executor that began it calls `end`.
#[derive(Clone)]
pub struct RunTrace { /* Option<Arc<OnRun { trace: Arc<dyn Trace>, run: TraceRun, item: AtomicU64 }>> */ }
impl RunTrace {
    /// `trace.begin(kind, items)`: `off()` when it answers `None`.
    pub fn begin(trace: &Arc<dyn Trace>, kind: OperationKind, items: u64) -> RunTrace;
    pub fn off() -> RunTrace;
    /// The next item of the run begins: the steps from here carry its number (1 for the first).
    pub fn next_item(&self);
    /// Calls `step` only when on, sets its `item`, and hands it to the trace.
    pub fn step(&self, step: impl FnOnce() -> TraceStep);
    /// Off: nothing.
    pub fn end(self, end: TraceEnd);
}
impl fmt::Debug for RunTrace; // `RunTrace(off)` or `RunTrace(<run>)`

impl Trace for NullTrace; // `begin` → `None`
```

`lossy_paths` is a private serializer of the module. `trace.rs` stays pure: no IO, no clock.

```rust
// crates/store/src/journal.rs
/// The journal's folder in the data folder.
pub const JOURNAL_FOLDER: &str = "journal";
/// The most files kept: before a run's file is made, the oldest go until one fewer is left.
pub const JOURNAL_FILES: usize = 20;
/// A file stops at this size with its `cut` line.
pub const JOURNAL_FILE_BYTES: u64 = 4 * 1024 * 1024;
/// The most lines one read gives.
pub const JOURNAL_READ_LINES: u32 = 500;

/// The debug journal in `<data folder>/journal/`: one `NNNNNN.jsonl` per run. Off when made; nothing is made on the
/// disk before `set_on(true)`.
pub struct FileJournal { /* folder: PathBuf, state: Mutex<…> (on, the open runs by `TraceRun`) */ }
impl FileJournal {
    pub fn new(data: DataFolder) -> FileJournal;
}
impl Trace for FileJournal;
impl Journal for FileJournal;
impl fmt::Debug for FileJournal;
```

- **`set_on(true)`**: the folder is looked at by `symlink_metadata`, never followed. Missing: made with mode `0700`
  (`DirBuilder::mode`, then `set_permissions`, as `DataFolder` does). A link: `Unreadable { detail: "a-link" }`; not a
  folder: `Unreadable { detail: "not-a-folder" }`; any IO error: `Unreadable { detail: <the io kind in kebab case> }`.
  Then on. `set_on(false)`: off, every open run dropped (its file closed, nothing more written to it, its `end` too).
- **`begin`** (only while on, else `None`): the folder looked at again as above (a refusal answers `None`); the
  rotation (`rotate.rs`); the file `NNNNNN.jsonl`, six digits, one more than the highest number there (1 with none;
  past `999999` `None`), made with `create_new(true)` and mode `0600` (`OpenOptionsExt::mode`); its first line, the
  `begin`; the run is that number.
- **`step` / `end`** of a run not open (never begun, cut, dropped by `set_on(false)`): nothing. Each line is written by
  one `write_all` of the line and its `\n`, unbuffered, so a run that the app's end stops keeps every line before it.
  A write that fails ends that run's file: nothing more is written to it.
- **The cut**: a line that would take the file past `JOURNAL_FILE_BYTES` is not written; `{"n":…,"kind":"cut"}` is,
  and the run writes nothing more (not its end either).

**The line** (`line.rs`), one JSON object, `n` from 1 in the file, written by `serde_json` from:

```rust
#[derive(Serialize)]
struct Line<'a> { n: u64, #[serde(flatten)] body: Body<'a> }
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Body<'a> {
    Begin { run: TraceRun, operation: OperationKind, items: u64 },
    Step(&'a TraceStep),
    End { outcome: TraceEnd },
    Cut,
}
```

which gives, verbatim from the design: `{"n":1,"kind":"begin","run":12,"operation":"copy","items":2}`,
`{"n":2,"kind":"step","item":1,"act":{"call":"rename-swap"},"paths":["…/a.txt","…/.a.txt.ccpart-1-1"],"result":
{"kind":"errno","errno":45}}`, `{"n":3,"kind":"step","item":1,"act":{"way":"three-renames"},"paths":[],"result":
{"kind":"chose","way":"three-renames","why":"swap-unsupported"}}`, `{"n":9,"kind":"end","outcome":"done"}`, and
`{"n":10,"kind":"cut"}`.

**The rotation** (`rotate.rs`), before a run's file is made: the entries of the folder whose name is six ASCII digits
and `.jsonl`, and that `symlink_metadata` says are regular files, by number; the oldest are removed until
`JOURNAL_FILES - 1` are left. Nothing else in the folder is ever removed: another name, a folder, a link. The one
removal:

```rust
#[expect(clippy::disallowed_methods, reason = "the journal's own file in the app's data folder, never a user file")]
let removed = fs::remove_file(&path);
```

**The read** (`read.rs`), allowed on or off (the files are the app's own, written only while the user had it on):
`runs` the numbers of the files there, ascending; the file of `read.run`, else the newest; a `run` asked that is not
there `NoRun { run }`; no file at all: `{ on, runs: [], run: None, lines: [], next: None }`. `lines` are the file's
lines whose `n` is at least `from` (0 reads from 1), at most `limit` clamped to `1..=JOURNAL_READ_LINES`, each without
its `\n`; a last line without its `\n` (being written) is not given. `next` is the `n` after the last line given when
more follow, else `None`. A file that is not a regular file is not read (`Unreadable { detail: "not-a-file" }`).

```rust
// crates/testing/src/recording_trace.rs
/// A `Trace` and a `Journal` in memory: on or off, every step kept with its run.
pub struct RecordingTrace { /* on: AtomicBool, next run, steps, ends */ }
impl RecordingTrace {
    pub fn new(on: bool) -> RecordingTrace;
    pub fn steps(&self) -> Vec<(TraceRun, TraceStep)>;
    /// Every run begun: its kind, its items and its end, once ended.
    pub fn runs(&self) -> Vec<(TraceRun, OperationKind, u64, Option<TraceEnd>)>;
}
impl Trace for RecordingTrace;   // runs from 1
impl Journal for RecordingTrace; // `read`: the steps of the run as `serde_json` lines, from `from`, at most `limit`
```

```rust
// crates/operations/src/executor.rs
pub struct DiskPorts {
    pub trash: Arc<dyn Trash>,
    pub copier: Arc<dyn Copier>,
    pub volumes: Arc<dyn Volumes>,
    /// The debug journal's writer: every run of both executors begins its `RunTrace` from it.
    pub trace: Arc<dyn Trace>,
}
```

**Composed** (`compose`): `let journal = Arc::new(FileJournal::new(paths.data_folder.clone()));` before `disk`;
`DiskPorts.trace` is `Arc::clone(&journal) as Arc<dyn Trace>` in both executors' ports, and `Ports.journal` is
`journal` in place of 01/02's `NullTrace`. A sandbox's journal is in the sandbox's data folder by `paths`. Off at every
start: nothing turns it on here.

**The guard**: `DELETION_POINT_ALLOWLIST` gains `['crates/store/src/journal/rotate.rs', 1]`.

## Tests

`crates/core/src/trace.rs`, a test fake of its own (`Trace` into a `Mutex<Vec<…>>`). Negative:
`a_run_trace_that_is_off_builds_no_step` (the closure would panic), `a_trace_that_is_off_begins_no_run`
(`NullTrace`). Positive: `a_step_carries_the_item_at_hand` (none before `next_item`, then 1, 2),
`a_step_is_written_in_its_wire_form` (the design's `step` lines, by `serde_json::to_value`, and a path that is not
UTF-8 written lossily), `the_end_follows_the_operations_result`.

`crates/store/src/journal/tests.rs`, every journal on a `FixtureTree`'s data folder. Negative:

- `nothing_is_written_while_off` (no folder made; `begin` is `None`)
- `a_journal_folder_that_is_a_link_is_refused` (and nothing is written through it)
- `a_journal_folder_that_is_a_file_is_refused`
- `a_file_over_4_mib_is_cut_with_its_line` (steps until it is cut: the file at most `JOURNAL_FILE_BYTES` and its
  `cut` line, then neither a step nor the end written)
- `rotation_removes_nothing_but_journal_files` (`notes.txt`, a folder `000001.jsonl`, a link `000002.jsonl` to a file
  outside, `1.jsonl`, `0000001.jsonl`: all stay, the link's target too)
- `turning_the_journal_off_stops_its_runs_at_once` (a step after `set_on(false)` is not written)
- `a_run_not_kept_is_no_run`

Positive:

- `each_run_is_a_file_numbered_after_the_last` (with `000007.jsonl` there, the next is `000008.jsonl`)
- `the_newest_20_files_are_kept` (25 runs: `000006` to `000025` left)
- `a_run_is_read_from_a_line_on` (`from`, `limit`, `next`; the newest by default; a line being written is not given)
- `a_line_holds_a_counter_and_no_time` (every line has `n` from 1 and no key but `n`, `kind` and the kind's own)
- `the_folder_is_0700_and_each_file_0600`

`crates/testing/src/recording_trace.rs`: negative `nothing_is_recorded_while_off`; positive
`each_step_is_kept_with_its_run`.

## Checks

- `cargo nextest run -p commander-core -p commander-store -p commander-testing -p commander-operations -p
  commander-app`, `npm run test:e2e:core` (every golden unchanged)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`,
  `npm run check:crate-deps` (the new row, 1)

## Docs

- `docs/restrictions/deletion-safety.md`, "One single deletion point": the journal's rotation joins the app's own
  files of the data folder (`crates/store/src/journal/rotate.rs`, one call, only a `NNNNNN.jsonl` of the journal's
  folder, never a link or a folder).
- `docs/architecture/README.md`: the row of `commander-store` gains `FileJournal` (`journal/`, the debug journal);
  "The app's data folder and settings" gains `journal/`: one `NNNNNN.jsonl` per run, `0600` in a `0700` folder, at most
  20 files of 4 MiB, off by default (05/04 turns it on); "Modules and operations": the `Trace` port in `DiskPorts`.

## Commit

`feat(store): the debug journal's port and its file`

## Pre-flight

- **Ruling C6**: `trace.rs` exists from 01/02 with the reader's half; this step adds the writer's half beside it and
  re-creates nothing. `NullTrace` gains `impl Trace` here (`begin` → `None`).
- `FileJournal::set_on(true)` never follows a link and makes nothing outside `<data folder>/journal/`; its one removal
  (`rotate.rs`) is the allowlist's row, and `rotation_removes_nothing_but_journal_files` proves a link, a folder and
  another name are left. The tests' `FileJournal`s are on a `FixtureTree`, never the real data folder.
- Each line is one `write_all`; a lock held while a line is written is the journal's own `Mutex`, never the engine's
  state: a run's step never waits on the engine.
