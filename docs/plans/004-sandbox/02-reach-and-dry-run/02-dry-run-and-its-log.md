# 004/02/02 — The dry run and its log

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** operations, core, docs

The reach of a development build outside a sandbox: the dry run checks everything an operation would do, never
admits a path, and writes each operation's would-be acts, with the reason each one would stop, as one JSON line of
the run's log. A log that cannot be made or written never stops the dry run, and the crate never prints: the log
that stopped is handed, as a typed `RunLogError`, to the function the composition gave (plan 03 tells it on stderr).
The design:
[`../00-design.md`](../00-design.md), "Sandbox mode of the app", "Decisions" 1, "Implementation" ("The reach": `DryRun`,
"The dry run and its log", the `reach.rs` dry-run tests and the `dry_run.rs` tests); agent's calls 10 and 13 of the
design; agent's calls 1, 2 and 6–9 of [the plan](./readme.md); ruling R2 (no print function in this crate); review
focus 7 (the log's half) of
[the global plan](../readme.md).

## Consumes

02/01: `Reach`, `Role`, `ReachError` (`code`, `text`), the link walk and the plain check of `reach.rs`,
`test_sandbox`. Plan 002: `Operation`, `Location`, `DeleteMode`, `Timestamp`, `core_text`, `FixtureTree`.

## Files

- `crates/operations/Cargo.toml` — dependencies `serde`, `serde_json` (workspace); `Cargo.lock` follows (the
  package's dependency list only).
- `crates/operations/src/dry_run.rs` (new) — `DryRun`, `DryRunRecord`, `OperationKind`, `ActRecord`, `Check`,
  `would_be_acts`, `WouldBe`.
- `crates/operations/src/run_log.rs` (new) — `RunId`, `JsonlRunLog`, `RunLogError`.
- `crates/operations/src/reach.rs` — `Reach::DryRun(DryRun)`, `ReachError::DryRun` (code `dry-run`); `check` walks
  from `/`, `admit` always refuses.
- `crates/operations/src/lib.rs` — the exports.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `OPERATION_DRY_RUN = "core.operation.dry-run"`, "A dry
  run: everything was checked and nothing was changed."

## Produces

```rust
// dry_run.rs — as the design spells them
#[derive(Clone, Debug)]
pub struct DryRun(Arc<DryRunInner>);
// DryRunInner { log: Option<JsonlRunLog>, seq: AtomicU64, failed: AtomicBool, log_stopped: fn(&RunLogError) }
impl DryRun {
    /// `log_stopped` is the composition's: it is handed the error of the append that stopped the log, once.
    pub fn new(log: Option<JsonlRunLog>, log_stopped: fn(&RunLogError)) -> DryRun;
    /// The next record's number: 1, 2, …, shared by every clone.
    pub fn next_seq(&self) -> u64;
    /// Logs one operation's would-be acts; the first append that fails stops the log and goes to `log_stopped`.
    pub fn record(&self, record: &DryRunRecord);
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)] #[serde(rename_all = "kebab-case")]
pub struct DryRunRecord { pub seq: u64, pub operation: OperationKind, pub acts: Vec<ActRecord> }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)] #[serde(rename_all = "kebab-case")]
pub enum OperationKind { MakeFolder, Copy, Move, Trash, DeletePermanently }
#[derive(Clone, Debug, PartialEq, Eq, Serialize)] #[serde(rename_all = "kebab-case")]
pub struct ActRecord {
    pub act: OperationKind,
    #[serde(skip_serializing_if = "Option::is_none")] pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub to: Option<String>,
    pub check: Check,
    #[serde(skip_serializing_if = "Option::is_none")] pub reason: Option<String>,   // ReachError::code
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)] #[serde(rename_all = "kebab-case")]
pub enum Check { Ok, Refused }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WouldBe { pub act: OperationKind, pub from: Option<PathBuf>, pub to: Option<PathBuf> }
pub fn would_be_acts(operation: &Operation) -> Vec<WouldBe>;
// `operation_kind` (the record's kind of an operation) comes with its only caller, the guard of 02/04: here it would
// be dead code outside the tests and fail Clippy.

// run_log.rs — as the design spells them, plus `append`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunId(String);
impl RunId { pub fn new(started: Timestamp, process: u32) -> RunId; pub fn as_str(&self) -> &str; }  // run-<secs>-<pid>
#[derive(Debug)]
pub struct JsonlRunLog { file: Mutex<File>, path: PathBuf }
impl JsonlRunLog {
    pub fn create(folder: &Path, run: &RunId) -> Result<JsonlRunLog, RunLogError>;
    pub fn path(&self) -> &Path;
    /// Appends `record` as one line of JSON and flushes it.
    pub fn append(&self, record: &DryRunRecord) -> Result<(), RunLogError>;
}
#[derive(Debug, thiserror::Error)]
pub enum RunLogError { Write { path: PathBuf, source: std::io::Error } }

// reach.rs
pub enum Reach { Sandbox(SandboxRoot), DryRun(DryRun), #[cfg(not(debug_assertions))] RealDisk }
pub enum ReachError { …, #[error("a dry run acts on nothing")] DryRun }   // code "dry-run", text OPERATION_DRY_RUN

// lib.rs: pub use dry_run::{ActRecord, Check, DryRun, DryRunRecord, OperationKind, WouldBe, would_be_acts};
//         pub use run_log::{JsonlRunLog, RunId, RunLogError};
```

- `would_be_acts`: `MakeFolder { parent, name }` → one `make-folder`, `to: parent.path.join(name)`; `Copy` and
  `Move` → one act per item, `from: item.path`, `to: to.path.join(<item's file name>)`, `to: None` when the item has
  no file name; `Delete` → one act per item, `trash` (`DeleteMode::Trash`) or `delete-permanently`
  (`DeleteMode::Permanent`), `from: item.path`, no `to`. A `from` has the role `Existing`, a `to` the role `New`.
- `DryRunRecord.operation`: the operation's kind (`make-folder`, `copy`, `move`, `trash`, `delete-permanently`); in
  this step only the tests build records.
- Paths are written with `to_string_lossy`, never a file's contents.
- `JsonlRunLog::create`: `folder` and each missing folder above it made by `fs::create_dir` from the nearest existing
  ancestor down, each existing component read with `symlink_metadata` (a link or a non-folder is
  `Write { path, source: io::Error::new(InvalidInput, …) }`); then `<folder>/<run>.jsonl` opened with
  `OpenOptions::new().append(true).create_new(true)`; any IO error is `Write { path, source }`.
- `append`: `serde_json::to_vec(record)` plus `\n`, `write_all` and `flush` under the lock; a poisoned lock is
  taken as it is (the line is whole or the write failed).
- `record`: when `failed` is set or there is no log, nothing; otherwise `append`, and on its first error `failed` is
  set (`swap(true)`, so only one clone ever sees `false`) and `log_stopped(&error)` is called once. Nothing in this
  crate prints: no `#[expect(clippy::print_*)]` here (ruling R2).
- `Reach::DryRun`: `check` walks from `/` (plain → no link on the way → there); `admit` runs `check` and then is
  always `Err(ReachError::DryRun)`: no `Admitted` is ever made by a dry run.

One line, exactly (`seq` 1, a copy of one item):

<!-- prettier-ignore -->
```json
{"seq":1,"operation":"copy","acts":[{"act":"copy","from":"/Users/me/a.txt","to":"/Users/me/b/a.txt","check":"ok"}]}
```

## Tests

Paths under a `FixtureTree` canonicalized first (`/var` is a link); the run id is
`RunId::new(Timestamp::from_secs(1), 1)`; logs go to a folder of the tree, never to `NO_COMMIT/`.

- `run_log.rs` / `dry_run.rs` — negative `a_log_that_cannot_be_made_is_refused` (the folder's parent is a file:
  `Write`), `an_existing_log_is_never_overwritten` (`create` twice with one id: the second is `Write` with
  `AlreadyExists`, the first file's bytes unchanged), `a_failing_log_does_not_stop_the_dry_run` (a `DryRun` over a log
  whose file was opened read-only through a `#[cfg(test)] pub(crate) fn JsonlRunLog::over(file, path)`, with a
  `log_stopped` that counts its calls in a `static AtomicUsize` local to the test: two `record`s return, nothing is
  written, `log_stopped` was called exactly once with a `RunLogError::Write`), `a_log_folder_through_a_link_is_refused`
  (`create` into a folder whose parent is a link: `Write`, nothing made behind the link); positive
  `the_run_id_is_run_seconds_pid` (`RunId::new(Timestamp::from_secs(1_700_000_000), 42)` is `run-1700000000-42`),
  `writes_one_line_per_operation_in_sequence` (two clones of one `DryRun::new(Some(log), |_| {})`, `next_seq` 1 then 2,
  two records: two lines, the first equal to the line above with the tree's paths), `would_be_acts_of_each_operation`
  (`MakeFolder`, `Copy` of two items, `Move`, `Delete` in each mode, an item `/` without a `to`),
  `a_record_carries_paths_never_contents` (a file holding `secret-words` copied: its line holds the path and no
  `secret-words`).
- `reach.rs` — negative `a_dry_run_admits_nothing` (an item that is there: `admit` is `DryRun`); positive
  `a_dry_run_checks_like_the_sandbox_without_a_root` (`check`: a file of the tree `Ok`, a missing one `Missing`, one
  behind a link `ThroughLink`, a relative path `NotPlain`, a destination in a missing folder `Missing`);
  `each_error_has_its_code_and_text` gains `DryRun` (`dry-run`, `core.operation.dry-run`).

## Checks

- `cargo nextest run -p commander-operations -p commander-core`
- `cargo check -p commander-operations --release`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:machete`, `npm run check:locks`
- `npm run test:e2e:ui` (the core's `en.json` grew)

## Docs

- `docs/dependencies.md` — `serde` and `serde_json` name `operations` in their "Used by".
- `docs/architecture/README.md` — the `commander-operations` row (owned by 02/01) adds "the dry run (`DryRun`, its
  JSON-lines log)".

## Commit

`feat(operations): the dry run checks every act and logs it`
