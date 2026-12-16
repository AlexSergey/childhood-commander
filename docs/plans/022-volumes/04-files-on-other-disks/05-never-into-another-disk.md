# 022/04/05 — Never into another disk

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, system, operations, testing,
docs

A volume mounted inside a folder is none of that folder's: a copy, a move and a permanent delete leave it alone, with a
line. And when a disk goes while it is written to, the folder left at its mount point, which is the Mac's own, is never
written into. The design: [`../00-design.md`](../00-design.md), "Files on other disks", 4.

**After this step** a delete never reaches the files of a disk mounted inside a folder, and a run whose disk went ends
"the place of the operation is gone".

**It lands as two commits, each a task of its own**: part A, the walk (`Volumes::is_mounted_at`, `FoundKind::Mounted`,
the key); part B, the device before each make (`Volumes::device` is extended, born in 02/03; `Run.device`, `ItemFailure::Gone`, `now_on`).

## Consumes

- 04/01: `executor/test_disk.rs`, `other_disks.rs`. 04/04: `walk(root, sidecars, cancel)`, `fat_volume`.
- As built: `Volumes`, `LocalVolumes`, `FakeVolumes`, `walk`, `FoundKind`, `remove_tree`, `with_existing`, `Resolution`,
  `ItemFailure`, `ended`, `OPERATION_ZONE_GONE`, `ZoneError::Gone`, `ItemEnd::of_run`.

## Files

- `crates/core/src/volume.rs`, `crates/core/src/texts.rs`, `crates/core/locales/en.json`;
  `crates/system/src/local_volumes.rs`; `crates/testing/src/fake_volumes.rs`.
- Part A: `crates/operations/src/executor/{walk,plan,delete,transfer,copy}.rs`, `executor/plan/select.rs`,
  `zones/{plan,side,disk_files}.rs`.
- Part B: `crates/operations/src/executor.rs`, `executor/{copy,make,transfer,write,plan}.rs`, `executor/copy/file.rs`,
  `zones/disk_files.rs`.
- `crates/operations/src/zones/plan/confirm/tests.rs` (its own `Volumes`). Docs, below.

## Produces

```rust
// crates/core/src/volume.rs, Volumes gains `is_mounted_at`; `device` is there since 02/03:
    /// The device of the folder `path`, nothing else asked of its volume.
    fn device(&self, path: &Path) -> Result<u64, VolumeError>;
    /// Whether another volume is mounted at `folder`, which is on `device` and lies in a folder on `above`. Folders
    /// that the system joins are no other volume. What cannot be told is one.
    fn is_mounted_at(&self, folder: &Path, device: u64, above: u64) -> bool;

// crates/operations/src/executor/walk.rs
pub(crate) enum FoundKind { /* as today, then: */
    /// A folder at which another volume is mounted: never entered, never removed.
    Mounted }
pub(crate) fn walk(root: &Path, volumes: &dyn Volumes, sidecars: bool, cancel: &CancelToken)
    -> Result<Vec<Found>, WalkError>;

// crates/operations/src/executor.rs, Run gains
    /// The device of the folder the run writes into, once it is planned.
    device: Option<u64>,
impl Run<'_> {
    /// `folder` is on the disk that was planned for; else the run ends `core.operation.zone-gone`.
    fn still_on_the_disk(&self, folder: &Path) -> Result<(), OperationError>; }
// executor/copy.rs, ItemFailure gains
    /// The disk that is written to went: the run ends `Failed` with `core.operation.zone-gone` and its report.
    Gone,

// crates/testing/src/fake_volumes.rs
impl FakeVolumes {
    /// Another volume is mounted at `folder`.
    pub fn mounted(self, folder: &Path) -> Self;
    /// From now on every path under `prefix` is on `device`: its disk went, or another one came.
    pub fn now_on(&self, prefix: &Path, device: u64); }
```

| Key | Arguments | English |
| --- | --- | --- |
| `core.report.refused.mount-point` (`REPORT_REFUSED_MOUNT_POINT`) | `name` | “{name}” is another disk, and was left alone. |

**`LocalVolumes`.** `device` is as built in 02/03 (the folder opened without following a link, its device). `is_mounted_at`: `false` at once when the devices are equal, so an
ordinary folder costs nothing. Else `statfs` of the folder gives the mount point of its volume: the folder is mounted at
when the two are one item (device and inode). A folder that the system joins to its sealed volume has the mount point of
the data volume, which is another item. An error: `true`.

**Part A, the walk.** `walk` gets `&dyn Volumes` and asks for each folder, the item itself too, against the device of
the folder it is in. A `Mounted` entry is in the list and nothing of it is read.

| Where | What it does with one |
| --- | --- |
| `plan` (`executor/plan.rs`) | as with a special file: in `refused`, line `refused.mount-point`; the folders above it stay after a move, as they are not empty. Also for an item that a move within a volume does not walk |
| `remove_entry` (`delete.rs`) | the line, `Refused`; `remove_tree` keeps the folders above it. An item that is one itself: refused before the question, as a special file |
| `merge` (`transfer.rs`) | a child that is one: the line, the folder is not whole |
| `with_existing`, `resolve` of `copy.rs`, `move_item` | **an existing folder that is one**: nothing is merged into it. The item and all in it are left out, with the line |
| `plan::walk`, `judged`, `with_existing` (`zones/plan.rs`), `one_folder` (`zones/copy.rs`) | the same on a side that is the disk, by `Side::is_mounted_at`; off the disk `false` |

To the Trash an item goes unwalked, as today: macOS moves it or refuses.

**Part B, the device.** `Run.device` is the facts' device of the plan that was confirmed, of `make` and `write` the one
read before their question. `still_on_the_disk(folder)` asks `Volumes::device`; another one, or none, ends the run. It
is asked right before: a temporary file (`temporary`, both), a folder (`make_folder`), a new folder or file (`made`),
each `rename_new` and `swap` of a new name (`rename_into_place`, `rename_existing`, `swap_into_place`, `move_item`,
`replace`, `rename`, `place`), an append (`resume`). The look and the act are two calls by a path: a file that is
written in that instant lies in a folder of the Mac's own, under a hidden name.

- **The way back after a failure is not asked**: `discard`, `settle`, `put_away` and `left_aside` look at their item
  itself, whose device is part of what they compare.
- The run ends as after a cancel: what waits is settled or kept, each with its line, then `Failed` with
  `OPERATION_ZONE_GONE` and the report. An engine that saw the disk go first cancels the run, as today.
- `DiskFiles` reads the device of its folder in `new` and `at`; `create`, `make_folder`, `rename` and `swap` answer
  `ZoneError::Gone` when the folder of the name is on another one or cannot be read. `ItemEnd::of_run` ends the run.
- No write goes on from the sealed system volume into a folder joined to it: that volume is read only, and refused.

## Tests

`crates/system/src/local_volumes.rs`, negative: `a_missing_folder_has_no_device` (as built in 02/03),
`a_folder_that_cannot_be_asked_is_taken_for_a_mounted_one`, `a_folder_of_one_device_is_never_asked`. Positive:
`a_folder_on_the_same_volume_is_no_mount_point` (other devices are given, so the system is asked).

`crates/operations/src/executor/walk.rs`, negative: `a_mounted_volume_is_listed_and_never_read`,
`an_item_that_is_a_mounted_volume_is_never_read`.

`crates/operations/src/executor/other_disks.rs`, negative:

- `a_delete_leaves_a_mounted_volume_and_the_folders_above_it`, `a_delete_of_a_mounted_volume_is_refused`
- `a_delete_after_the_trash_refused_leaves_a_mounted_volume`
- `a_copy_leaves_a_mounted_volume_out`, `a_move_keeps_the_folder_that_holds_a_mounted_volume`
- `nothing_is_merged_into_a_mounted_volume` (a copy, a move within a volume, a move across)
- `a_disk_that_went_is_never_written_to`: `now_on` in the question, after the temporary file, before the rename, before
  a folder, before a new folder or file, before a saved list; the folder stays as it was
- `a_disk_that_went_ends_the_run_with_its_report`, `what_was_copied_before_it_went_keeps_its_source`
- `another_disk_at_the_same_path_is_never_written_to`

The first four lines are part A's, with the tests of `walk.rs`, of `is_mounted_at` and
`a_mounted_volume_is_not_copied_to_a_phone`; all others are part B's.

Positive, part A: `a_folder_beside_a_mounted_volume_goes`.

`crates/operations/src/zones/disk_files/tests.rs`, negative: `a_disk_that_went_answers_gone` (every act).
`zones/tests.rs`, negative: `a_mounted_volume_is_not_copied_to_a_phone`,
`a_disk_that_went_while_a_phone_is_read_ends_the_run`.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-testing -p commander-operations`,
  `npm run test:e2e:core` (every golden unchanged)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo clippy --release -p commander-operations
  --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run check:crate-deps`
- The time of a copy of 10 000 files of 4 KiB, before and after, in release, written in the plan's conclusions (rule 3):
  one look more for each act

## Docs

- `docs/restrictions/deletion-safety.md`: a section "Never into another disk", with the instant that is left.
- `docs/known-issues/operations-walk-crosses-mount-points.md` → `fixed/`, with its row.
- `docs/architecture/README.md`: the port `Volumes`. `docs/testing.md`: `FakeVolumes::{mounted, now_on}`.

## Commit

Part A: `fix(operations): an operation never enters a disk mounted inside a folder`. Part B:
`fix(operations): a disk that went is never written to`.

## Pre-flight

- `look` never answers `Mounted`, only `walk` does, so an item planned so is never taken for `unchanged`, and no act on
  it can follow.
- The looks of `is_mounted_at` and `device` go by a path and never wait on a lock; a disk that went answers an error,
  which is "mounted" for the one and "gone" for the other: both do nothing.
