# 002/01/04 — Operations as data and their port

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core

A module never writes: it describes an operation as data, and the engine hands it to the `Operations` port, which
only `commander-operations` (plan 005) implements for real. The design: [`../00-design.md`](../00-design.md), "A
module", "Ports", "Events and commands"; plan [005](../../005-first-operations/00-design.md), "Where the code lives".

## Consumes

Step 01: `ByteSize`, `Text`; step 02: `Location`, `CancelToken`.

## Files

- `crates/core/src/operation.rs` — `Operation`, `DeleteMode`, the `Operations` port, `ProgressSink`,
  `OperationProgress`, `OperationReport`, `OperationOutcome`, `OperationError`.
- `crates/core/src/lib.rs` — `mod` and `pub use`.

## Produces

```rust
/// What a module asks for; the engine checks every item is one it listed before it runs (step 02/06).
pub enum Operation {
    MakeFolder { parent: Location, name: String },
    Copy { items: Vec<Location>, to: Location },
    Move { items: Vec<Location>, to: Location },
    Delete { items: Vec<Location>, mode: DeleteMode },
}
impl Operation {
    /// Every location the operation reads or changes (sources, then the parent or destination), for the engine's
    /// check.
    pub fn locations(&self) -> Vec<&Location>;
}
/// The Trash by default; a permanent delete is a separate, explicit choice (deletion-safety.md).
pub enum DeleteMode { Trash, Permanent }

/// Executes an operation item by item, checking `cancel` between items.
pub trait Operations: Send + Sync {
    fn run(&self, operation: &Operation, cancel: &CancelToken, progress: &mut dyn ProgressSink)
        -> Result<OperationReport, OperationError>;
}
pub trait ProgressSink { fn progress(&mut self, progress: OperationProgress); }
impl ProgressSink for Vec<OperationProgress> { /* records */ }

pub struct OperationProgress { pub items_done: u64, pub items_total: Option<u64>,
                               pub bytes_done: ByteSize, pub bytes_total: Option<ByteSize> }
/// What was done; `failures` holds the core's text for each item that failed, in order. `Clone`, so a fake can give
/// the same answer more than once (step 02/01).
#[derive(Clone, Debug, PartialEq)]
pub struct OperationReport { pub items_done: u64, pub failures: Vec<Text> }

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum OperationError {
    Cancelled { report: OperationReport },          // stopped between items; the report says what was done
    Unavailable,                                    // no adapter can run it (until plan 005)
    Failed { reason: Text, report: OperationReport },
}

/// How an operation ended, as the UI is told; internally tagged `kind`.
pub enum OperationOutcome {
    Done { report: OperationReport },
    Cancelled { report: OperationReport },
    Failed { reason: Text, report: OperationReport },
    Refused { reason: Text },                       // never started: busy, not listed, unavailable
}
impl From<Result<OperationReport, OperationError>> for OperationOutcome { /* Unavailable → Refused with
    `core.operation.unavailable` */ }
```

`Operation` and `Location` do not cross the IPC (the UI never sends paths); `OperationProgress`, `OperationReport` and
`OperationOutcome` do.

## Tests

- Negative: `an_unavailable_operation_is_refused_with_its_text`, `a_cancelled_run_keeps_its_report`,
  `a_failed_run_keeps_its_reason_and_report`.
- Positive: `locations_lists_every_source_then_the_destination`, `a_finished_run_is_done`,
  `outcome_serializes_tagged_kebab`, `a_vec_sink_records_progress_in_order`.
- A test `Operations` in `#[cfg(test)]` proves the trait is object safe.

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None.

## Commit

`feat(core): operations as data and the operations port`

## Notes from the implementation

- Added the crate-private `TextKey::core(&'static str)`, an infallible constructor for the core's own keys, outside the
  step's file list: the outcome texts needed it without `unwrap`. Step 04/01 later replaced its callers with the typed
  catalog (`CoreKey`).
- Only `OperationProgress`, `OperationReport` and `OperationOutcome` cross the IPC; `Operation` and `Location` do not.
  Cleanup 9a split the operation tests per variant (`Move` was not exercised).
