# 005/03/06 — Move, merge, rename and copy under a new name

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** operations, docs

The move: within one volume each top item takes its new name by the exclusive rename, a conflict asked as for a
copy, two folders merged item by item and the emptied source folder removed; across volumes each item copied as in
step 05 and its source removed by the deletion point only after that item's check passed, a folder's source removed
post-order only when everything inside moved. Rename and copy under a new name are `Move` and `Copy` with
`Destination::As` in the item's own folder, asked by `name_question` (never the transfer question), the item's own
name left out of `taken`, a case-only rename renaming the same inode. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The executor": "Move", "Rename and copy under a new name");
decision 5; agent's calls 1, 10 and 24 of the design; agent's call 11 of [the plan](./readme.md); review focus 1, 2,
6 and 7 of [the global plan](../readme.md).

## Consumes

Steps 03/04–03/05: `plan::{plan, confirm, TransferPlan}`, `copy::act(run, plan, options, remove_source)`,
`conflict::decide`, `Resolution`. Steps 03/01–03/05: `deletion::{rename_new, remove, swap, Removal, RenameError}`,
`walk::{look, walk, unchanged}`, `Run`, `tests/support` (`sandbox`, `fakes`, `run`, `run_cancelling`, `confirm`,
`Meanwhile`). Plan 01: `Destination::{As, is_rename_of, target_of}`, `name_question`, `NamePurpose::{Rename,
CopyAs}`, `OperationReport.land_on`. Plan 02: `VolumeFacts.device`, `FakeVolumes::with`, `apfs_volume`,
`FakeCopier::{corrupting_byte, calls}`, `CopierCall`. Plan 006: `NameProblem::Taken`, `FieldProblem`,
`Question::with_problems`.

## Files

- `crates/operations/src/executor/transfer.rs` (new) — the move, and the `As` dispatch.
- `crates/operations/src/deletion.rs` — `rename_case` (plan's call 11) and its tests in `deletion/tests.rs`.
- `crates/operations/src/executor.rs` — `Move` with `Into` to `transfer::run_move`; `Copy` and `Move` with `As` to
  `transfer::run_as`.
- `crates/operations/tests/transfer.rs` (new), `crates/operations/tests/rename.rs` (new).

## Produces

```rust
// crates/operations/src/deletion.rs
/// A change of case only: `to` must resolve to the same device and inode as `from`, checked right before the
/// rename (`renameat` without `RENAME_EXCL`); anything else at `to` is `Exists`.
pub(crate) fn rename_case(from: &Admitted, to: &Admitted) -> Result<(), RenameError>;

// crates/operations/src/executor/transfer.rs
pub(crate) fn run_move(run: &mut Run, items: &[Location], to: &Location, options: &CopyOptions)
    -> Result<OperationReport, OperationError>;
/// `Copy` or `Move` with `Destination::As`: one item, asked by the name question.
pub(crate) fn run_as(run: &mut Run, item: &Location, folder: &Location, name: &OsStr, options: &CopyOptions,
                     purpose: NamePurpose) -> Result<OperationReport, OperationError>;
```

**A move** (`run_move`): `plan::confirm(…, Transfer::Move)`, then:

- **One volume** (`plan.same_volume`): per top item, `stop_if_cancelled`, `unchanged` or skipped; source and target
  admitted; `rename_new(source, target)`; a target that exists (found in the plan or `Exists` meanwhile) →
  `conflict::decide`: `Merge` (two folders) → each child moved the same way, recursively, then the emptied source
  folder `remove(EmptyFolder)` (`NotEmpty` → kept silently: a child was skipped); `Replace` → `swap(source, target)`,
  then the old item, now at the source's path, removed (a file or a link; a folder never offered); `KeepBoth` /
  `RenameExisting` as for a copy; `Resume` is never offered for a move, on one volume or across (as built: a
  move's conflict is asked without it). The inode is kept.
- **Across volumes**: `copy::act(run, &plan, &options, remove_source = true)`: each file, link or folder copied as in
  step 05; right after an item's check passed (the size and the metadata read back, the hash when `verify`), its source
  is admitted and `remove`d (`File` / `Link`) only if its stamp (device, inode, mode, size, modification and change
  times) still matches the one taken right before its copy, else kept with `core.report.kept.source-changed` (as built);
  a folder's source `remove(EmptyFolder)` post-order only when every item inside was moved (call 24: permanently, the
  item exists at the destination); a skipped, failed or cancelled item keeps its source.
- `items_done` counts the top items moved whole.

**Rename and copy under a new name** (`run_as`; `Destination::is_rename_of(item)` holds, else `Refused`
`.not-plain` — the module never builds another `As`):

1. `tell(Planning)`; the item `look`ed (a special refused); `taken` = the folder's names now, the item's own name left
   out (so a change of case only passes `NewName`).
2. `tell(Confirming)`; `name_question(purpose, <own name, lossy>, kind, taken)` (`Rename` or `CopyAs`, selected up
   to the extension); the answered name unchanged → `Done`, nothing done (review focus 6).
3. Rename: `rename_new(item, folder/<name>)`; `Exists` → if `to` is the same inode (a case-only rename on a
   case-insensitive volume) `rename_case`, else the question asked again `with_problems` (`core.field.problem.taken`).
   Copy under a new name: the item planned as a copy into its own folder with the target `folder/<name>` (the
   `.same-folder` refusal does not apply: the name differs) and acted by `copy::act`; a name taken meanwhile is asked
   again under the field, not as a conflict (as built, by the review's fix).
4. `land_on = Some(<new name>)`.

## Tests

`crates/operations/tests/transfer.rs` and `rename.rs`, on `support::sandbox`; `FakeVolumes::with(<home/far>,
apfs_volume(2))` makes `home/far` another volume where named.

- `transfer.rs`, negative:
  - `cancel_on_the_question_moves_nothing`.
  - `a_move_into_its_own_child_is_refused` (`.into-itself`).
  - `a_move_to_its_own_folder_does_nothing` (`home/a.txt` into `home`: `Done`, `items_done` 0, the inode unchanged).
  - `a_cancelled_cross_volume_move_keeps_its_source` (3 MiB file to `home/far`, `run_cancelling` past 1 MiB: the
    source whole, no target, no temporary name).
  - `a_failed_check_keeps_the_source` (`corrupting_byte`, verify on, across volumes: a `Failed` line, the source
    still there, no target).
  - `a_folder_source_is_kept_when_a_child_was_skipped` (across volumes, the second child conflicts and is skipped:
    the first child's source removed, the folder and the skipped child kept).
  - `a_changed_source_is_never_moved` (`Meanwhile` replaces the source: skipped, the new file stays).
- `transfer.rs`, positive:
  - `a_move_within_a_volume_renames` (the target's inode equals the source's before; the source gone).
  - `a_move_across_volumes_deletes_the_source_after_the_check` (`FakeCopier::calls()` holds `CopierCall::Read` of
    the target; the source absent, the target whole; `a_failed_check_keeps_the_source` proves the removal waits for
    the check).
  - `merges_two_folders_on_one_volume` (`dst/t/x.txt` and `t/y.txt`: both in `dst/t`, `home/t` removed).
  - `replace_on_one_volume_swaps_then_removes_the_old` (the target holds the moved bytes, the old one gone).
  - `a_move_of_a_link_moves_the_link` (its target untouched).
- `rename.rs`, negative:
  - `a_rename_to_a_taken_name_is_refused_under_its_field` (`b.txt` exists: `check` refuses `b.txt`; the next
    answer `c.txt` renames).
  - `a_rename_to_its_own_name_does_nothing` (`Done`, `items_done` 0, the tree unchanged).
  - `a_name_taken_meanwhile_is_asked_again` (`Meanwhile` makes `c.txt` after the question: asked again with
    `core.field.problem.taken`; the answer `d.txt` renames).
  - `rename_case_refuses_another_item` (unit, `deletion/tests.rs`: `to` an existing other file → `Exists`, both kept).
  - `copy_as_never_asks_the_transfer_question` (the asked question is `name_question(CopyAs, …)`; no `Transfer` body).
- `rename.rs`, positive:
  - `rename_is_a_move_as_in_its_own_folder` (`a.txt` → `b.txt`, the inode kept, `land_on` `b.txt`).
  - `a_case_only_rename_renames_the_same_inode` (`photo.jpg` → `Photo.jpg` on the case-insensitive sandbox: the
    listing shows `Photo.jpg`, the inode kept).
  - `the_name_is_selected_up_to_its_extension` (the question's field selection is `Stem(File)`).
  - `copy_under_a_new_name_stays_in_its_folder` (`a.txt` → `a copy.txt` in `home`, `a.txt` unchanged, `land_on`
    `a copy.txt`).
  - `copy_as_of_a_folder_copies_its_tree` (`t` → `t2` with its content).

## Checks

- `cargo nextest run -p commander-operations`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/restrictions/deletion-safety.md`: "A move across volumes removes a source only after its copy is checked"
  (enforced by the executor, permanently since the item exists at the destination); the rename through the exclusive
  rename, a case-only rename only onto the same inode.
- `docs/architecture/README.md`, "Modules and operations": the move (one volume a rename, across volumes copy then
  remove), the rename and the copy under a new name as `Destination::As`.

## Commit

`feat(operations): move within and across volumes, merge, rename and copy under a new name`
