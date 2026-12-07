# 004/02/04 — The guard and the refused outcome

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** operations, core, engine, testing,
app, ui, docs

`GuardedOperations` is the operations port every composition will use: in a sandbox (and on the real disk of a
release build) every path of an operation is admitted before the executor sees it, and the first refusal ends the
run as `Refused` with the reach's text; in a dry run every act is checked and logged, the executor is never called,
and the report says it was a dry run. The core gains `OperationError::Refused` and `OperationReport.dry_run`, the one
IPC change of this plan: the bindings, the UI's fixtures and every report of the engine and the tests follow in this
commit. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The guard", "The core changes", the
`guarded.rs` and `operation.rs` tests); agent's call 12 of the design; agent's calls 9 and 10 of
[the plan](./readme.md); review focus 1 and 7 of [the global plan](../readme.md).

## Consumes

02/01: `Reach`, `Role`, `ReachError` (`text`, `code`), `test_sandbox`. 02/02: `DryRun` (`next_seq`, `record`),
`DryRunRecord`, `ActRecord`, `Check`, `OperationKind`, `would_be_acts`, `JsonlRunLog`, `RunId`. Plan 002:
`Operations`, `Operation`, `OperationReport`, `OperationError`, `OperationOutcome`, `CancelToken`, `ProgressSink`,
`RecordingOperations`, `FixtureTree`.

## Files

- `crates/operations/src/guarded.rs` (new) — `GuardedOperations`.
- `crates/operations/src/dry_run.rs` — `pub(crate) fn operation_kind(operation: &Operation) -> OperationKind` (a
  delete by its mode), with its only caller here, and its test.
- `crates/operations/src/lib.rs` — `pub use guarded::GuardedOperations;`.
- `crates/core/src/operation.rs` — `OperationReport.dry_run`, `OperationError::Refused`, the `From` arm; the tests.
- `crates/engine/src/operations.rs` — `failed()` and the tests' `report()` gain `dry_run: false`.
- `crates/testing/src/recording_operations.rs` — every `OperationReport` gains `dry_run: false`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated (`OperationReport.dryRun: boolean`).
- `app/ui/src/test/fixtures.ts` — the `operationFinished` outcome's report gains `dryRun: false`.
- `docs/hacks/README.md`, `docs/deferred/operation-outcome-in-ui.md` — below.

## Produces

```rust
// guarded.rs — as the design spells it
/// The operations port of every composition: each item checked by the reach before the executor sees it.
pub struct GuardedOperations { reach: Reach, executor: Arc<dyn Operations> }
impl GuardedOperations { pub fn new(reach: Reach, executor: Arc<dyn Operations>) -> GuardedOperations; }
impl Operations for GuardedOperations { fn run(&self, operation, cancel, progress)
                                            -> Result<OperationReport, OperationError>; }
impl std::fmt::Debug for GuardedOperations { … }   // the reach only (the workspace warns on a missing Debug)

// commander-core, operation.rs
pub struct OperationReport { pub items_done: u64, pub failures: Vec<Text>,
    /// Checked and logged, nothing done: a development build outside a sandbox.
    pub dry_run: bool }                                   // serialized `dryRun`
pub enum OperationError { …,
    /// Never started: a path was refused before anything was done.
    #[error("the operation was refused")]
    Refused { reason: Text } }
// From<Result<…>> for OperationOutcome: Err(Refused { reason }) → OperationOutcome::Refused { reason }
```

`run`, by the reach:

- **`Sandbox`** (and **`RealDisk`**, under `#[cfg(not(debug_assertions))]`): for each `would_be_acts(operation)` in
  order, `admit(from, Existing)`, then `admit(to, New)`; a copy or a move act without a `to` is
  `ReachError::NotPlain { path: from }`. The first refusal returns
  `Err(OperationError::Refused { reason: error.text() })` and the executor is not called. When every path is admitted,
  the tokens are dropped and `executor.run(operation, cancel, progress)` is returned as it is (in this plan
  `NoOperations`: `Unavailable`; plan 005's executor admits each path again right before each act).
- **`DryRun`**: `seq = dry_run.next_seq()`; for each would-be act, its first refusal of `check(from, Existing)`,
  `check(to, New)` (or the `NotPlain` above); an `ActRecord { act, from, to, check: Ok | Refused, reason: code }` and,
  for a refusal, its `text()` appended to `failures`; then
  `dry_run.record(&DryRunRecord { seq, operation: operation_kind(operation), acts })`; the executor is never called,
  `progress` never told, `cancel` not read; the result is
  `Ok(OperationReport { items_done: 0, failures, dry_run: true })`.

## Tests

On `test_sandbox()` (02/01) with `RecordingOperations::new()` as the executor; a dry run is
`Reach::DryRun(DryRun::new(Some(log), |_| {}))` with its log in a folder of the tree, the run id
`RunId::new(Timestamp::from_secs(1), 1)`.

- `guarded.rs` — negative `a_sandbox_refuses_an_item_outside_and_never_calls_the_executor` (a copy of
  `<tree>/outside/a.txt` into `home/`: `Err(Refused { reason })` with the `outside-sandbox` text and its path;
  `recorded()` empty; `outside/a.txt` unchanged), `a_sandbox_refuses_a_destination_through_a_link` (a copy of
  `home/a.txt` into `home/via`, a link to `home/docs`: the `through-link` text),
  `a_lost_marker_refuses_the_next_operation` (the marker moved aside after the guard was made: the `sandbox-marker`
  text, the executor not called), `a_dry_run_never_calls_the_executor`, `a_dry_run_lists_each_refusal_as_a_failure` (a
  delete of an item that is gone, one behind a link, one inside a `0o000` folder and one that is there: `failures` the
  `missing`, `through-link` and `unreadable` texts in order, `items_done` 0, `dry_run` true; the log's line holds four
  acts, three `refused` with their codes and one `ok`; the folder's mode given back before the tree is dropped; skipped
  with a printed line when the folder can still be read, as root, like `crates/e2e/tests/browse.rs`); positive
  `a_sandbox_hands_an_admitted_operation_to_the_executor` (a copy of `home/a.txt` into `home/docs`: `recorded()` is that
  operation, the result is the executor's), `a_dry_run_logs_each_operation_and_reports_dry_run` (a make-folder and a
  move: two lines, `seq` 1 and 2, `Ok(OperationReport { items_done: 0, failures: [], dry_run: true })` for the first).
- `crates/operations/src/dry_run.rs` — positive `the_record_names_each_operations_kind` (`MakeFolder` →
  `make-folder`, `Copy`, `Move`, `Delete` in each mode → `trash`, `delete-permanently`).
- `crates/core/src/operation.rs` — negative `a_refused_run_becomes_a_refused_outcome` (`Err(Refused { reason })` →
  `OperationOutcome::Refused { reason }`); positive `a_report_serializes_dry_run_as_camel_case`
  (`{"itemsDone":0, "failures":[],"dryRun":true}`); `outcome_serializes_tagged_kebab` expects `"dryRun": false`.
- Every existing test of the engine, `commander-testing`, the app and the UI passes with `dry_run: false`.

## Checks

- `cargo nextest run -p commander-operations -p commander-core -p commander-engine -p commander-testing`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo nextest run -p commander-e2e`
- `cargo check -p commander-operations --release`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/state src/logic src/test` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`,
  `npm run test:e2e:ui`

## Docs

- `docs/hacks/README.md`, "No file operations until plan 005": **Why** only (ruling R3) — `commander-operations` now
  holds the reach, the dry run, the Trash port and `GuardedOperations`, and the executor (copy, move, delete) comes
  with plan 005; **What** and **Where** are 03/01's, when the composition puts `NoOperations` behind the guard.
- `docs/deferred/operation-outcome-in-ui.md`, "What doing it needs": "a report with `dryRun` ends with
  `core.operation.dry-run`", and a refused outcome shows its reason (the reach's texts). Added here only, once;
  04/04 checks it and does not add it again.
- `docs/architecture/README.md` — the `commander-operations` row (owned by 02/01) adds `GuardedOperations`; "The
  core's model", "Modules and operations", the **Operations** bullet: a run refused by the guard ends `Refused` with
  the reach's reason, and a dry run's report carries `dryRun`.

## Commit

`feat(operations): the guard admits every path before the executor and reports a dry run`
