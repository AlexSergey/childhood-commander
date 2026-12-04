# 002/02/01 — Fakes of the ports

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** testing

The fakes the engine, the modules and the e2e tests run on, in `commander-testing`: no disk, no wall clock, every slow
or failing behaviour of a real source scriptable. The design: [`../00-design.md`](../00-design.md), "Ports" (the
"Fake for tests" column). The in-memory settings store comes with the engine's settings (step 03/04), the module
harness with plan 06.

## Consumes

Plan 01: `Clock`, `Timestamp`, `FolderSource`, `Capabilities`, `ListingSink`, `SourceError`, `CancelToken`, `Zones`,
`ZoneInfo`, `ZoneKey`, `ZonesWatcher`, `Operations`, `Operation`, `ProgressSink`, `OperationProgress`,
`OperationReport`, `OperationError`, `Entry`, `EntryKind`; plan 001's `Node`.

## Files

- `crates/testing/src/gate.rs` — `Gate`: a `Mutex<bool>` and a `Condvar`; `open()`, `wait_or_cancel(&CancelToken)`
  (wakes on either; a cancel is checked every 10 ms of `Condvar::wait_timeout`, never a sleep).
- `crates/testing/src/fake_clock.rs` — `FakeClock`.
- `crates/testing/src/fake_source.rs` — `FakeFolderSource`.
- `crates/testing/src/fake_zones.rs` — `FakeZones`.
- `crates/testing/src/recording_operations.rs` — `RecordingOperations`.
- `crates/testing/src/lib.rs` — `mod` and `pub use`; the crate's doc names the fakes.

The fakes hold their state in a `Mutex` (the ports are `Send + Sync`). They are library code, so no `unwrap` or
`expect`: a poisoned lock is recovered with `PoisonError::into_inner`. `answering` keeps the result and clones it for
each run (`OperationReport` and `OperationError` are `Clone`, step 01/04).
- **Debug**: the workspace lints `missing_debug_implementations` under `-D warnings`; a public type holding a trait
  object gets a hand-written `Debug` (`f.debug_struct(..).finish_non_exhaustive()`), never an `#[allow]`. Here:
  `FakeZones`, `FakeFolderSource` (if it holds a non-`Debug` field), `RecordingOperations`.

## Produces

```rust
pub struct FakeClock { .. }                        // implements Clock
impl FakeClock { pub fn at(secs: u64) -> Self; pub fn set(&self, secs: u64); pub fn advance(&self, secs: u64); }

/// A folder tree in memory, built from the fixture tree's vocabulary; implements `FolderSource`.
pub struct FakeFolderSource { .. }
impl FakeFolderSource {
    /// Paths are relative to `root`; refuses what `FixtureTree::build` refuses (`FixtureError`).
    pub fn new(root: &Path, nodes: &[Node<'_>]) -> Result<Self, FixtureError>;
    pub fn with_links(self, links: &[&str]) -> Self;           // entries listed as `EntryKind::Link`
    pub fn with_page_size(self, entries: usize) -> Self;       // pages of this many entries (default: one page)
    pub fn with_capabilities(self, capabilities: Capabilities) -> Self;
    /// The listing waits on the gate (or a cancel) before its first page: a slow source.
    pub fn held(self) -> (Self, Arc<Gate>);
    /// From now on every listing answers `SourceError::Gone`.
    pub fn disappear(&self);
    /// How many listings were started (to prove a cancelled one is not repeated).
    pub fn listings(&self) -> usize;
}

/// A zone list in memory; implements `Zones`. `add` and `remove` call the watcher.
pub struct FakeZones { .. }
impl FakeZones {
    pub fn new() -> Self;
    pub fn with(self, info: ZoneInfo, source: Arc<dyn FolderSource>) -> Self;   // no watcher call
    pub fn add(&self, info: ZoneInfo, source: Arc<dyn FolderSource>);
    pub fn remove(&self, key: &ZoneKey);
}
/// A startup-disk `ZoneInfo` named `name` with its root at `root`.
pub fn startup_disk(root: &Path, name: &str) -> ZoneInfo;

/// Records every operation; answers by script. Implements `Operations`.
pub struct RecordingOperations { .. }
impl RecordingOperations {
    pub fn new() -> Self;                                       // answers Ok with an empty report
    pub fn answering(self, result: Result<OperationReport, OperationError>) -> Self;
    pub fn with_progress(self, steps: Vec<OperationProgress>) -> Self;   // sent in order before answering
    pub fn held(self) -> (Self, Arc<Gate>);                     // waits on the gate (or a cancel) before answering;
                                                                // a cancel answers `Cancelled` with the report so far
    pub fn recorded(&self) -> Vec<Operation>;
}
```

## Tests

In each file's `mod tests`:

- Negative: `a_fake_source_refuses_a_path_outside_its_root`, `listing_a_missing_folder_is_not_found`,
  `listing_a_file_is_not_a_folder`, `a_held_listing_ends_cancelled_when_cancelled`,
  `a_vanished_source_answers_gone`, `a_held_operation_ends_cancelled_when_cancelled`,
  `removing_an_unknown_zone_changes_nothing`.
- Positive: `lists_a_folder_in_pages_of_the_given_size`, `lists_links_as_links`,
  `a_held_listing_runs_when_the_gate_opens`, `adding_a_zone_calls_the_watcher`, `the_fake_clock_advances`,
  `records_operations_and_sends_scripted_progress`.

## Checks

- `cargo nextest run -p commander-testing`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `npm run check:crate-deps` (testing still depends on core only)

## Docs

- [`../../../testing.md`](../../../testing.md), "Where things live": the fakes of `commander-testing`, one line each.

## Commit

`feat(testing): fakes of the clock, folder source, zones and operations ports`

## Notes from the implementation

- The review asked for tests without sleeps and for a watcher never called under the fake's lock: the held-cancel tests
  cancel the token first, `FakeZones` calls its watcher outside the lock (a watcher may read the zones), and one
  crate-private `lock::locked` handles a poisoned lock for every fake.
- `Gate::wait_or_cancel` returns whether the gate opened; its blocking path is tested with a worker that signals before
  it waits. A stronger proof that the worker was inside the wait was judged over-engineering for a test-only fake.
