# 029/05/02 — The disk's steps

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** operations, docs

Every run of the disk's executor begins its `RunTrace` and writes, where it acts: each rename, removal and Trash call
of the single deletion point with its answer, each way chosen and why, each identity look of `became.rs` and `ours.rs`
with its answer, each sync, the copy's way and the room asked of the disk; then its end. With the journal off nothing
of it is built. The design: [`../00-design.md`](../00-design.md), "The debug journal" ("Written", "Never written"),
"Risks" (the journal's cost); agent's call 32.

**After this step** a run of the disk's executor on a journal that is on leaves its whole story in it; the zones'
executor still writes nothing (05/03).

## Consumes

- 05/01: `RunTrace` (`begin`, `off`, `next_item`, `step`, `end`), `TraceStep::new`, `TraceAct`, `TraceResult`,
  `TraceEnd::of`, `DiskPorts.trace`, `NullTrace`, `commander_testing::RecordingTrace` (`new`, `steps`, `runs`).
- As built: `Executor::run`, `Run` (`crates/operations/src/executor.rs`); `deletion.rs` and `deletion/{by_name,
  by_renames,by_case}.rs`; `became.rs`, `ours.rs`; `System`, `settled` (`crates/operations/src/system.rs`);
  `write_file` (`executor/copy/file.rs`); `no_room` (`executor/plan.rs`); `io_kind`; the tests' `Disk`, `Ran`
  (`executor/test_disk.rs`), `Plain::{fat, hfs}`, `Watched`.

## Files

- `crates/operations/src/steps.rs` (new) — what the journal is told: the results and the items of a run.
- `crates/operations/src/system/traced.rs` (new) — the run's system, its calls written; `system.rs` (`mod traced`).
- `crates/operations/src/executor.rs` — `Run.trace`, the run begun and ended, `Traced` under `Run.system`.
- `crates/operations/src/deletion.rs`, `deletion/{by_name,by_renames,by_case}.rs` — `trace: &RunTrace`, the steps.
- `crates/operations/src/executor/{became,ours}.rs` — the looks written.
- `crates/operations/src/executor/make.rs`, `executor/copy.rs` (`make_new_folder`) — the folders and files made.
- The callers, each passing its run's trace: `executor/{copy,delete,make,transfer,write,conflict}.rs`,
  `executor/copy/{file,old}.rs`, `executor/plan.rs` (the room); the callers outside a run pass `&RunTrace::off()`:
  `crates/operations/src/trash.rs` (`SandboxTrash`), `volume_probe/ground.rs`, `zones/disk_files.rs` (until 05/03).
- Tests: `crates/operations/src/executor/traced.rs` (new, `#[cfg(test)] mod traced;` in `executor.rs`),
  `executor/test_disk.rs` (`Disk.trace`), `executor/test_run.rs` (`trace: RunTrace::off()`), every test of
  `deletion/tests.rs` and `deletion/tests/` (`&RunTrace::off()`); `crates/operations/tests/it/measure.rs` (new) and
  `tests/it/main.rs`.
- Docs, below.

## Produces

```rust
// crates/operations/src/steps.rs
/// The answer of a call that returns an `io::Result`: `Ok`, `Errno` when it has a number, else `Failed` with its kind.
pub(crate) fn of_io<T>(answer: &io::Result<T>) -> TraceResult;
/// `Ok`, or `Errno` of the number.
pub(crate) fn of_errno<T>(answer: &Result<T, Errno>) -> TraceResult;
/// `Exists` → `Errno { errno: 17 }`; `Io` → `of_io`; `LeftEmpty` → `Failed { error: "left-empty" }`, `Sidecar` →
/// `"sidecar"`, `LeftAside` → `"left-aside"`, `CaseNotTaken` → `"case-not-taken"`.
pub(crate) fn of_rename<T>(answer: &Result<T, RenameError>) -> TraceResult;
/// `Failed { error }` of a copy's error: `cancelled`, `clone-unsupported`, `exists`, `no-space`, `permission-denied`,
/// `gone`, or the kind of `CopyError::Failed`.
pub(crate) fn of_copy<T>(answer: &Result<T, CopyError>) -> TraceResult;
/// The items an operation names: those of a copy, a move, a delete and a move into a new folder; 1 for the others.
pub(crate) fn items_of(operation: &Operation) -> u64;

// crates/operations/src/system/traced.rs
/// The run's system: each call made by the system under it and written to the run's journal.
pub(crate) struct Traced<'a> { system: &'a dyn System, trace: RunTrace, within: Within<'a> }
impl<'a> Traced<'a> {
    pub(crate) fn new(system: &'a dyn System, trace: RunTrace, within: Within<'a>) -> Traced<'a>;
}
/// The run's own places (fix round 1): each location of the operation, or one folder of a disk's files, and the
/// folder that holds it. A synced file's path is written only when it lies there.
pub(crate) enum Within<'a> { Run(&'a Operation), Folder(&'a Path) }
impl System for Traced<'_>; // `full_sync` → `Sync("full")`, `plain_sync` → `Sync("plain")`, the file's path by
                            // `rustix::fs::getpath` inside the closure (none when it cannot be read; none, then
                            // `Look("elsewhere")`, when it lies outside `within`); `clear_lock` →
                            // `Call("clear-lock")`, `restore_flags` → `Call("restore-flags")`, each with `[path]`.
```

```rust
// crates/operations/src/executor.rs
struct Run<'a> { /* as built, and: */ trace: RunTrace }
```

`Executor::run`: `let trace = RunTrace::begin(&self.ports.trace, operation.kind(), items_of(operation));`, `Run.system`
is `&Traced::new(self.system.as_ref(), trace.clone(), Within::Run(operation))` and `Run.trace` is `trace.clone()`;
after the `match`, `trace.end(TraceEnd::of(&result))`, then the result as before. `Run::item`, none: the loops call
`run.trace.next_item()` at the top of each item they act on — `act_each` (`copy.rs`), `move_within` and `merge`
(`transfer.rs`), the three loops of `delete.rs` (to the Trash, the no-Trash delete, the permanent delete),
`run_into_new_folder` (`make.rs`, each item moved, by the loops of `move_planned`), and once before the act in
`make::run` and `write::run`. The no-Trash delete does not count again the item the Trash could not take: the Trash's
loop numbered it. Never in `Run::tell`: it is told every block.

**The deletion point's signatures** (each gains `trace: &RunTrace`, right after `renames` where it has one):

```rust
pub(crate) fn rename_new(renames: &Renames, trace: &RunTrace, from: &Admitted, to: &Admitted, sidecars: bool)
    -> Result<(), RenameError>;
pub(crate) fn swap(renames: &Renames, trace: &RunTrace, new: &Admitted, old: &Admitted, answered: &Itself,
    sidecars: bool, aside: impl FnOnce() -> Option<Admitted>) -> Result<Swapped, RenameError>;
pub(crate) fn rename_case(renames: &Renames, trace: &RunTrace, from: &Admitted, to: &Admitted, sidecars: bool,
    aside: impl FnOnce() -> Option<Admitted>) -> Result<(), RenameError>;
pub(crate) fn remove(trace: &RunTrace, item: &Admitted, removal: Removal) -> Result<(), RemoveError>;
pub(crate) fn trash(trace: &RunTrace, item: &Admitted, trash: &dyn Trash) -> Result<PathBuf, TrashError>;
```

The four functions on a zone (`remove_in_zone`, `rename_in_zone`, `move_in_zone`, `swap_in_zone`) are 05/03's.
`by_renames::Replace` and `by_name`'s functions carry the same `&RunTrace`.

**What is written** (`paths` the admitted paths, in the order given; `result` by `steps.rs`):

| Act | Where | Paths | Result |
| --- | --- | --- | --- |
| `Call("rename-exclusive")` | `rename_looking`, the system's or `Plain`'s answer | from, to | `of_rename` |
| `Call("rename-swap")` | `swap`, the system's or `Plain`'s answer | new, old | `of_rename` |
| `Call("rename-case")` | `rename_case`, its plain rename | from, to | `of_rename` |
| `Call("rename-plain")` | `by_name`, each `rename_plainly` | from, to | `of_errno` |
| `Call("make-empty")` | `by_name`, the empty file of ours that holds a name | the name's path | `of_errno` |
| `Call("remove")`, `Call("remove-folder")` | `remove`, the `unlinkat` (`EmptyFolder`: the second); `by_name`, the removal of our empty file and of the `._` file of marks of a hidden name of ours | item; the empty file's path; the marks' path beside the admitted one | `of_errno` |
| `Call("trash")` | `trash` | item | `Ok`, else `Failed { error }`: `unavailable`, `refused`, or the kind of `TrashError::Failed` |
| `Call("make-folder")`, `Call("make-file")` | `make.rs` (its `mkdirat` and its exclusive `openat`), `copy.rs`'s `make_new_folder` | the new path | `of_errno` |
| `Call("clone")` | `write_file`, `Copier::clone_file` | source, temporary | `Ok` or `of_copy` |
| `Call("copy-bytes")` | `write_file` and the Resume's append, `Copier::copy_data` | source, target | `Ok` or `of_copy` |
| `Call("clear-lock")`, `Call("restore-flags")` | `Traced` | path | `of_io` |
| `Way("swap")` | `swap`, before the system's call | new, old | `Chose { way: "swap", why: "file-system-has-swap" }` |
| `Way("three-renames")` | `swap`, before `by_renames::replace` | new, old | `Chose { way: "three-renames", why }`: `file-system-without-swap` (`msdos`, `exfat`, `hfs`: the swap never asked), `swap-unsupported` (after its `ENOTSUP`) |
| `Way("plain-rename")` | `by_name::take_name` | from, to | `Chose { way: "plain-rename", why: "exclusive-unsupported" }` |
| `Way("case-by-hidden-name")` | `by_case::read_back`, when the disk kept the old case | from, to | `Chose { way: "case-by-hidden-name", why: "case-not-taken" }` |
| `Way("clone")`, `Way("bytes")` | `write_file` | source, temporary | `Chose { way, why }`: `clone` `same-apfs-volume`; `bytes` `other-volume` or `clone-unsupported` |
| `Way("append")` | the Resume's append (`copy/file.rs`) | source, target | `Chose { way: "append", why: "resume" }` |
| `Look("answered")` | `by_renames`, what is at the name against the item answered about | old | `Same { same }` |
| `Look("became")`, `Look("swap-became")` | `became`, `what_became`, `swap_became` | their paths | `Chose { way, why: "after-an-error" }`, `way` `done`, `not-done`, `another` or `unknown` |
| `Look("ours")`, `Look("other-than-ours")` | `Ours::is`, `Ours::is_other_than` | the temporary path looked at, kept in `Ours` (`made_at(path)`, `of(file, path)`), never where the held file is now | `Same { same }` |
| `Look("room")` | `plan.rs`, `no_room` of the run | the destination | `Chose { way, why: "free-space" }`, `way` `fits` or `too-little` |
| `Sync("full")`, `Sync("plain")` | `Traced` | the file's path when it lies within the run, or none | `of_io` |
| `Look("elsewhere")` | `Traced`, right after a sync whose file lies outside the run | none | `Chose { way: "elsewhere", why: "outside-the-run" }` |

`became`, `what_became` and `swap_became` gain `trace: &RunTrace` as their first parameter; `Ours::is` and
`Ours::is_other_than` gain `trace: &RunTrace` as their last. The words `way` and `why` are only those of the table: a
new one is a change of this table first. The room is a `Look`: no size is written.

**Never written**: a file's contents, a size, a name outside the run's paths, an error's message. A `Failed` carries a
kind in kebab case, never `io::Error`'s words.

**The cost** (rule 3): `measures_a_copy_of_1000_files_with_the_journal_off` (`crates/operations/tests/it/measure.rs`,
`#[ignore = "a measurement, run by hand in release"]`, prints each round's time and whether it ended done, asserts
nothing): 1 000 files of 4 KiB copied within
one temporary APFS folder, three rounds, by `Executor` with `NullTrace`. It uses only 05/01's API, so it is written
first and run on 05/01's commit (the file alone added), then on this step's; both numbers go to the plan's
conclusions. A difference over 5 % stops the step.

## Tests

`crates/operations/src/executor/traced.rs`, whole runs on the tests' `Disk` with `Disk { trace }` a
`RecordingTrace::new(true)` (`Disk.trace: Arc<dyn Trace>`, `NullTrace` by `disk()`; `Disk::tracing(self, trace)`).
Negative:

- `a_run_with_the_journal_off_writes_nothing` (`RecordingTrace::new(false)`: no run, no step)
- `no_contents_are_ever_written` (a copy, a Replace and a delete of files holding the canary `CANARY-5c1e`: no
  step's JSON holds it, and every path of every step is below the sandbox's `home`)
- `a_failed_call_writes_its_errno` (`Plain::fat()` answering `EIO` to the second rename: its step has `errno` 5)
- `a_run_refused_before_any_act_ends_refused` (a copy into a folder the reach refuses: `begin`, then the end
  `refused`, no step)

Positive:

- `a_replace_on_a_disk_without_the_swap_writes_the_three_renames_and_why` (`Plain::fat()`: `Way("three-renames")`
  with `file-system-without-swap`, three `Call("rename-exclusive")` answered `Ok`, no `Call("rename-swap")`)
- `a_replace_writes_the_systems_swap` (the Mac's own disk: `Way("swap")`, one `Call("rename-swap")` answered `Ok`)
- `each_identity_look_is_written_with_its_answer` (a Replace whose old file changed between the question and the act:
  `Look("answered")` `same: false`; a temporary file of ours discarded: `Look("ours")` `same: true`)
- `each_sync_is_written` (a move to another volume: the syncs of `Watched`, in their order, each a `Sync` step)
- `a_copy_writes_its_way_its_items_and_its_end` (`Way("clone")` on one volume, `Way("bytes")` across two; `item` 1
  and 2; the run's `operation` `copy`, `items` 2, its end `done`)
- `a_delete_writes_each_removal_and_the_trash_call`
- `the_room_is_written`

Every test of `deletion/tests.rs`, `deletion/tests/` and the executor's other tests passes unchanged but for the new
argument (`&RunTrace::off()`).

## Checks

- `cargo nextest run -p commander-operations`, `npm run test:e2e:core` (every golden unchanged)
- `git diff -U0 HEAD -- crates/operations/src/executor/copy/settle.rs` changes no line but the callers' new argument
- `cargo nextest run --release -p commander-operations --run-ignored only --no-capture measures_a_copy_of_1000_files`
  (before, on 05/01's commit, and after)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo clippy --release -p commander-operations
  --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run check:crate-deps` (`deletion.rs` still 9)

## Docs

- `docs/restrictions/deletion-safety.md`, "One single deletion point": every call of the deletion point is written to
  the debug journal while the user has it on, with its answer, and nothing else of the file.
- `docs/testing.md`: the measurement `measures_a_copy_of_1000_files_with_the_journal_off` beside the others of
  "Measurements"; `RecordingTrace` among the fakes.

## Commit

`feat(operations): the disk's executor writes its steps to the debug journal`
