# 029/05/03 — The zones' steps

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** operations, docs

Every run of the zones' executor begins its `RunTrace`: each request that changes a zone, with its answer, the way the
run takes and why, the proof that an item has its file, and on the Mac's side of such a run the same steps as 05/02's,
through its `DiskFiles`. The design: [`../00-design.md`](../00-design.md), "The debug journal" ("Written": "on a zone
(`zones/`) each request with its answer"); agent's call 32.

**After this step** a copy from a phone, to it or within it leaves its story in the journal too.

## Consumes

- 05/01: `RunTrace`, `TraceStep::new`, `TraceAct`, `TraceResult`, `TraceEnd::of`, `DiskPorts.trace`,
  `RecordingTrace`.
- 05/02: `steps.rs` (`of_io`, `of_rename`, `of_copy`, `items_of`), `Traced`, the deletion point's `trace: &RunTrace`
  on the disk's five functions, the table of 05/02 (its acts are written by a `DiskFiles` the same way).
- As built: `ZoneExecutor::run`, `ZoneExecutor::side`, `ZoneRun` and `ZoneRun::next_item` (`zones/run.rs`), `Route`
  and `route` (`zones/route.rs`), `direct.rs`, `within.rs` (`delete_first`), `replace.rs`, `proof.rs`, `DiskFiles`
  (`new`, `over`, `renaming`, `at`), `remove_in_zone`, `rename_in_zone`, `move_in_zone`, `swap_in_zone`
  (`deletion.rs`); the tests' `run_on_volumes` (`zones/tests.rs`), `MemoryZoneFiles::failing`.

## Files

- `crates/operations/src/zones.rs` — the run begun before its sides, ended after them; `side(end, trace)`.
- `crates/operations/src/zones/run.rs` — `ZoneRun.trace`; `next_item` tells it.
- `crates/operations/src/deletion.rs` — the four functions on a zone take `trace: &RunTrace` and write their call.
- `crates/operations/src/steps.rs` — `of_zone`.
- `crates/operations/src/zones/{copy,make,place,direct,within,replace,plan,proof}.rs` — the requests and ways below.
- `crates/operations/src/zones/disk_files.rs` (`trace: RunTrace`, `tracing`), `zones/disk_files/bytes.rs`.
- The other callers of the four zone functions and of `DiskFiles::new`: `zones/{place,contract,side}.rs`,
  `zones/place/tests.rs`, `deletion/zone_tests.rs` (`&RunTrace::off()` where no run is).
- Tests: `crates/operations/src/zones/tests/traced.rs` (new; `mod traced;` at the end of `zones/tests.rs`), and
  `zones/run/tests.rs` (`trace: RunTrace::off()` in its `ZoneRun`).
- Docs, below.

## Produces

```rust
// crates/operations/src/zones/run.rs
pub(crate) struct ZoneRun<'a> { /* as built, and: */ pub(super) trace: RunTrace }
// `next_item` also calls `self.trace.next_item()`.

// crates/operations/src/zones/disk_files.rs
pub(crate) struct DiskFiles { /* as built, and: */ trace: RunTrace } // `RunTrace::off()` from `new`
impl DiskFiles {
    /// The same disk, writing its steps to the run's journal.
    pub(crate) fn tracing(self, trace: RunTrace) -> DiskFiles;
}
// `at` keeps the trace; every call of `deletion::{rename_new, swap, rename_case, remove}`, of `became`,
// `swap_became` and of its system passes `&self.trace` (its system wrapped in `Traced` as the disk's run does).

// crates/operations/src/deletion.rs
pub(crate) fn remove_in_zone(trace: &RunTrace, item: &ZoneAdmitted) -> Result<(), ZoneError>;
pub(crate) fn rename_in_zone(trace: &RunTrace, item: &ZoneAdmitted, to: &ZoneAdmitted) -> Result<ZoneItem, ZoneError>;
pub(crate) fn move_in_zone(trace: &RunTrace, item: &ZoneAdmitted, folder: &ZoneItem, to: &ZoneAdmitted)
    -> Result<ZoneItem, ZoneError>;
pub(crate) fn swap_in_zone(trace: &RunTrace, new: &ZoneAdmitted, old: &ZoneAdmitted) -> Result<(), ZoneError>;

// crates/operations/src/steps.rs
/// `Ok`, else `Failed { error }` with the zone's error in kebab case: `cancelled`, `gone`, `silent`, `unconfirmed`,
/// `busy`, `locked`, `not-found`, `changed`, `exists`, `not-empty`, `no-space`, `too-large`, `permission-denied`,
/// `unsupported`, `only-said`, `left-empty`, `left-aside`, `sidecar-of`, `beside-sidecar`, or the kind of `Failed`.
pub(crate) fn of_zone<T>(answer: &Result<T, ZoneError>) -> TraceResult;
```

`ZoneExecutor::run`: after the dry run's early return, `let trace = RunTrace::begin(&self.disk.trace,
operation.kind(), items_of(operation));`; the sides are made with it (`self.side(end, &trace)` gives a `DiskFiles` its
`tracing(trace.clone())`); `ZoneRun.trace` is `trace.clone()`; the run's result, a side refused too, is followed by
`trace.end(TraceEnd::of(&result))`. A dry run begins nothing.

**What is written** (beside every act of 05/02's table that a `DiskFiles` makes):

| Act | Where | Paths | Result |
| --- | --- | --- | --- |
| `Call("zone-remove")`, `Call("zone-rename")`, `Call("zone-move")`, `Call("zone-swap")` | the four zone functions of `deletion.rs` | the item, then its new path (`zone-swap`: new, old) | `of_zone` |
| `Call("zone-write")` | each `ZoneFiles::write_new` (`place.rs`, `make.rs`, `direct.rs`, `write.rs`) | the path written | `of_zone` |
| `Call("zone-make-folder")` | each `ZoneFiles::make_folder` (`copy.rs`, `make.rs`) | the folder | `of_zone` |
| `Call("zone-copy-within")` | `ZoneFiles::copy_within` (`place.rs`) | source, path | `of_zone` |
| `Way("route")` | where `route` chose, once a run (`plan.rs`) | none | `Chose { way, why }`: `stream` `other-device`, `move` `zone-moves-itself`, `within` `zone-copies-within` |
| `Way("hidden-name")` | `place.rs`, a file written under a hidden name, then named | the hidden path, the name | `Chose { way: "hidden-name", why: "zone-renames" }` |
| `Way("direct")` | `direct.rs`, a file written under its real name | the name | `Chose { way: "direct", why: "zone-cannot-rename" }` |
| `Way("delete-first")` | `direct.rs` and `within::delete_first`, the old file deleted before the new one, as the user was asked | the old file | `Chose { way: "delete-first", why: "zone-cannot-replace" }` |
| `Way("two-renames")` | `replace.rs`, a Replace on a zone without a swap | new, old | `Chose { way: "two-renames", why: "zone-without-swap" }` |
| `Look("proof")` | `proof.rs`, the first bytes read under the item's name | the path | `Same { same }` |

The words `way` and `why` are only those of this table and of 05/02's. A zone's reads (`look`, `children`, `open`,
`facts`) are not written: some forty calls each run, none of which changes anything, and the proof is the look that
decides.

## Tests

`crates/operations/src/zones/tests/traced.rs`, over the helpers of `zones/tests.rs` (`run_on_volumes` gains the trace
through its `DiskPorts`; `traced_run(sandbox, phone, operation, trace, questions)` beside it). Negative:

- `a_zone_run_with_the_journal_off_writes_nothing`
- `a_failed_request_writes_its_error` (`MemoryZoneFiles::failing(ZoneCallKind::WriteNew, ZoneError::NoSpace)`: its
  `Call("zone-write")` is `Failed { error: "no-space" }`; as built the run ends `done`, as `TraceEnd::of` maps only the
  run's error, the item's failure being its step's result: the controller's ruling, agent's call 70)
- `no_contents_of_a_phone_are_ever_written` (a file holding the canary `CANARY-5c1e` copied both ways)

Positive:

- `a_copy_to_a_phone_writes_its_requests` (`Way("route")` `stream`, `Way("hidden-name")`, `Call("zone-write")`,
  `Call("zone-rename")`, then `Look("proof")` `same: true`: as built the proof is written after the rename, the order
  in which they run; the run's `copy`, its end `done`)
- `a_copy_from_a_phone_writes_the_disks_steps` (the Mac's side: `Call("rename-exclusive")` and its syncs)
- `a_replace_where_a_phone_cannot_rename_writes_the_delete_first`

## Checks

- `cargo nextest run -p commander-operations`, `npm run test:e2e:core` (every golden unchanged, the phones' too)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run
  check:crate-deps` (`deletion.rs` still 9)

## Docs

- `docs/restrictions/deletion-safety.md`, "On a phone": each request that changes a phone is written to the debug
  journal while the user has it on, with its answer.

## Commit

`feat(operations): the zones' executor writes its steps to the debug journal`
