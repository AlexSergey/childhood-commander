# 005/03/05 — The copy's acts

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** operations, core, docs

The confirmed copy, item by item, in the plan's order: each source read again and compared with the plan; a file cloned
within one APFS volume, else its data copied into a temporary name, its metadata copied, the size or (with verify) the
BLAKE3 hash of the uncached copy compared, then the exclusive rename into place, the flags after it, and the metadata
read back — what was lost a report line; a link copied as a link; a folder made `0700` while filled, its own metadata
last; an existing folder merged. A conflict asks `RunPolicies` (a locked or read-only existing item the protected
question first) and applies Skip, Replace (the atomic swap, then the old item removed), Keep both, Rename the existing,
Resume (the prefix checked again right before the append); an error asks the error policy; a cancel or a failure removes
the temporary file through the deletion point, so no half file ever has a real name. The temporary names (with the
executor's run number) and the deletion point's atomic `swap` arrive here, with their first user; `blake3` joins the
workspace. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The executor": phase 3, "Copy", "A
conflict", "An error"; "What plan 006 hands this plan"); decisions 3, 7, 8 and 11; agent's calls 4–6, 11, 15, 20 and 23
of the design; agent's calls 4, 5, 10 and 13 of [the plan](./readme.md); review focus 2, 3, 6 and 8 of [the global
plan](../readme.md).

## Consumes

Step 03/04: `plan::{confirm, Confirmed, TransferPlan, PlannedAct}`, `copy::run`. Step 03/03: `deletion::{remove,
Removal, RemoveError}`, `walk::{Found, unchanged}`, `Run::{line, policies}`, `tests/support::run_cancelling`. Step
03/02: `Executor`, `Run`, `tests/support` (`sandbox`, `fakes`, `run`, `confirm`, `Meanwhile`). Step 03/01:
`deletion::{rename_new, RenameError}`. Plan 01: `OperationProgress.phase` (`Acting`, `Verifying`), `ReportLine`,
`LineKind::{Failed, Skipped, KeptPartly}`. Plan 02: `Copier::{clone_file, copy_data, copy_metadata, copy_flags,
read_metadata, open_uncached}` (`open_uncached` syncs before it reads past the cache), `CopyError` (`text`), `Metadata`
(`ALL`), `MetadataFacts`, `Kept::{of, text}`, `DestinationLimits::check_name`, `DiskCopier`, `FakeCopier` (`losing`,
`corrupting_byte`, `failing_at(bytes, error)`, `no_clones`, `owned_by`, `calls`), `CopierCall`,
`commander_macos::{set_flags, UF_IMMUTABLE, is_locked, effective_uid}`. Plan 006: `RunPolicies::{conflict, protected,
error}`, `ConflictPair`, `ItemFacts`, `Prefix`, `ConflictDecision`, `SkipReason::text`, `ProtectedDecision`, `Why`,
`ErrorDecision`, `free_name`, `NameSet`, `is_prefix_of`.

## Files

- `Cargo.toml` — `[workspace.dependencies]` gains `blake3 = { version = "=<the current 1.x>", default-features =
  false, features = ["std"] }`; `crates/operations/Cargo.toml` — `blake3.workspace = true`; `Cargo.lock` follows.
- `crates/operations/src/deletion.rs` (+ `deletion/tests.rs`) — `swap` (below).
- `crates/operations/src/executor.rs` — `Executor` gains `runs: AtomicU64` (from 1), `Run` gains `number` (taken at
  the run's start) (plan's call 4).
- `crates/operations/src/executor/temp_name.rs` (new) — the temporary names.
- `crates/operations/src/executor/plan.rs` — `PlannedAct.target` and `Confirmed.options`, if step 04 left them out
  (they are read here first).
- `crates/operations/src/executor/copy.rs` — the acts of a copy (replacing step 04's `Unavailable`).
- `crates/operations/src/executor/conflict.rs` (new) — a conflict asked and applied.
- `crates/operations/src/executor/verify.rs` (new) — the hash of the source and of the uncached copy.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `core.report.failed.verify` ("“{name}” was not copied:
  the copy did not match the original."), `core.report.failed.no-free-name` ("“{name}” was not copied: no free name is
  left."), `core.report.failed.changed` ("“{name}” changed while it was copied and was not copied."),
  `core.report.skipped.not-owner` ("“{name}” was skipped: it belongs to another user."), `core.report.skipped.answered`
  ("“{name}” was skipped.") — a key beyond the design's list ([the plan](./readme.md)'s call 13).
- `crates/operations/tests/copy.rs` (new), `crates/operations/tests/conflict.rs` (new).
- `docs/dependencies.md`, `docs/restrictions/deletion-safety.md`, `docs/architecture/README.md` — below.

## Produces

```rust
// crates/operations/src/deletion.rs — added to the single deletion point
/// `renameat_with(.., RenameFlags::EXCHANGE)` (`RENAME_SWAP`): `from` and `to` swap atomically.
pub(crate) fn swap(from: &Admitted, to: &Admitted) -> Result<(), RenameError>;

// crates/operations/src/executor/temp_name.rs
/// `.<name>.ccpart-<run>-<n>`, the name part cut until `limits.check_name` accepts the whole (at a character
/// boundary when `name` is UTF-8, at a byte otherwise); never empty, always hidden.
pub(crate) fn temp_name(name: &OsStr, run: u64, n: u32, limits: &DestinationLimits) -> OsString;

// crates/operations/src/executor/copy.rs
/// Acts a confirmed plan; `remove_source` is set by a move across volumes (step 05).
pub(crate) fn act(run: &mut Run, plan: &TransferPlan, options: &CopyOptions, remove_source: bool)
    -> Result<(), OperationError>;
/// One file into the temporary name, checked, renamed into place; the temporary file removed on any failure.
fn copy_file(run: &mut Run, act: &PlannedAct, verify: bool, same_apfs: bool) -> Result<Copied, ItemFailure>;
enum Copied { New, Replaced }
enum ItemFailure { Skip(Text), Fail(Text), Cancelled }

// crates/operations/src/executor/verify.rs
/// BLAKE3 of `source` (read normally) and of `copy` (through `open_uncached`), in 1 MiB blocks, `cancel` between them.
pub(crate) fn same_content(copier: &dyn Copier, source: &Path, copy: &Path, cancel: &CancelToken)
    -> Result<bool, CopyError>;

// crates/operations/src/executor/conflict.rs
/// Asks (or applies a stored answer) and returns what to do with one existing target.
pub(crate) fn decide(run: &mut Run, act: &PlannedAct, existing: &Found, more: bool)
    -> Result<Resolution, OperationError>;
pub(crate) enum Resolution { Skip(Text), Replace, KeepBoth(OsString), RenameExisting(OsString), Resume(u64), Merge }
```

**A file** (`tell(Acting, name)`; `bytes_done` grows with each block the copier tells):

1. `stop_if_cancelled`; the source not `unchanged` → `Skip(core.report.skipped.changed)`.
2. The target's folder admitted; the temporary path `temp_name(name, run.number, n, limits)` admitted `Role::New`
   (`n` from 1, grown while the exclusive create meets `Exists`).
3. Within one APFS volume (`same_volume && facts.clones`): `clone_file(source, temp)`; `CloneUnsupported` falls back
   to step 4. Else `copy_data(source, temp, 0, cancel, written)`, then `copy_metadata(source, temp, <all but
   Flags>)`.
4. Checked: with `verify`, `tell(Verifying)` and `same_content`; `false` → the temporary file removed,
   `Fail(core.report.failed.verify)`; without it, the temporary file's size equals the plan's (else removed,
   `Fail(core.report.failed.changed)`).
5. `rename_new(temp, target)`: `Exists` (a name taken meanwhile) → asked as a conflict (below) with the temporary file
   kept, then applied to it.
6. `copy_flags(source, target)` after the rename (a locked copy would refuse the rename).
7. `read_metadata` of both; `Kept::of(source, copy, owner_settable)`, `owner_settable` true only when the source's
   owner is the effective user (`commander_macos::effective_uid()`): the app never elevates, so a foreign owner is
   never reported lost; `Partly` → a `KeptPartly` line `Kept::text(name)`.
8. `items_done += 1` for a top item when all its content is done.

Any `CopyError` from steps 3–6: `Cancelled` → the temporary file removed, the run ends `Cancelled`; `NoSpace` →
removed, a `Failed` line `CopyError::NoSpace.text(name)`, the item ends (the run goes on); `PermissionDenied` or
`Failed` → `RunPolicies::error(source, error.text(name), more, questions)`: Retry starts the item again, Skip a
`Skipped` line, Cancel ends `Cancelled`. Every removal of a temporary file is `deletion::remove(…, File)` on its
admitted path.

**A link**: `readlinkat` and `symlinkat` on the temporary name, `rename_new`, its dates set with `utimensat(…,
AT_SYMLINK_NOFOLLOW)`; its target is never read.

**A folder**: a new target → `mkdirat(<real name>, 0o700)` (an empty folder is no half item, so it takes its real
name at once; `EEXIST` meanwhile → merge); its content acted; then `copy_metadata(source, target,
<all but Flags>)`, `copy_flags`, `read_metadata` and `Kept::of` (call 23). An existing folder of the same name is
merged: no question, each item inside asked on its own (`Resolution::Merge`).

**A conflict** (`decide`), for an existing target:

1. `existing` read with `Copier::read_metadata` (plan's call 10): `commander_macos::is_locked(flags)` → `Why::Locked`;
   the owner's write bit clear → `Why::ReadOnly`; `owner.0 != commander_macos::effective_uid()` → `Why::NotOwner`. A
   protected item asks `RunPolicies::protected(target, why, more, questions)` first: `Skip` → `Skip(why's text)`
   (`core.report.skipped.not-owner` for `NotOwner`, skipped without a question).
2. `ItemFacts` of both (name lossy, kind, size, modified); for an existing `File` shorter than the incoming one,
   `is_prefix_of(<existing opened>, <source opened>, <existing length>, cancel)` (both opened without following a
   link; in blocks, cancellable) → `Prefix::Matches` or `Differs`, else `NotChecked`.
3. `RunPolicies::conflict(&pair, more, questions)` → `ConflictDecision`:
   - `Skip(reason)` → `Skip(reason.text(name))` for a stored rule's reason, else
     `Skip(core.report.skipped.answered)`: every skip is a `Skipped` line (plan 006: "listing every skip").
   - `Replace` → the new file written in full to its temporary name, then (a locked existing item: its
     `UF_IMMUTABLE` cleared with `commander_macos::set_flags` only now, after the Replace answer, call 15) `swap(temp,
     target)`, then `remove(temp, File)` or `remove(temp, Link)` of the old item now at the temporary name (call 11);
     an existing folder is never offered Replace for a file (plan 006's `offered`), so the old item is never a
     folder.
   - `KeepBoth` → written under `free_name(name, kind, taken)` with `taken` the folder's names read now;
     `None` → `Fail(core.report.failed.no-free-name)`.
   - `RenameExisting` → the existing item `rename_new`d to `free_name(…)`, then written as new.
   - `Resume` → right before appending, `is_prefix_of` again; `Differs` now → asked again as a conflict with
     `Prefix::Differs` (Resume no longer offered); `Matches` → `copy_data(source, target, existing_len, …)` appends
     in place (no temporary file: the existing bytes are the user's and stay), then the size checked.

## Tests

`crates/operations/tests/copy.rs` and `conflict.rs`, on `support::sandbox`; `FakeVolumes` gives the destination
another device unless named (so the data path runs), `FakeCopier` over `DiskCopier`; every file test ends with
`TreeSnapshot` of the sandbox and a check that no `.ccpart-` name is left anywhere.

- `crates/operations/src/deletion/tests.rs`: positive `swap_exchanges_two_files` (`a.txt` "1" and `docs/b.txt` "2"
  swapped: contents exchanged); negative `swap_refuses_a_missing_target` (`Io`, the source unchanged).
- `crates/operations/src/executor/temp_name.rs`: negative `a_255_byte_name_is_cut_to_fit` (`"a".repeat(255)` → at
  most 255 bytes, starts with `.`), `a_utf16_limit_counts_units` (a FAT limit of 255 units, a name of 200 `é`),
  `a_non_utf8_name_is_cut_at_a_byte` (`b"bad\xff"` through `OsStrExt::from_bytes`); positive
  `the_temporary_name_is_hidden_and_numbered` (`a.txt`, run 3, n 1 → `.a.txt.ccpart-3-1`).
- `copy.rs`, negative:
  - `a_cancelled_copy_leaves_no_half_file` (a 3 MiB sparse file; `run_cancelling` at the first `Acting` progress past
    1 MiB: `Cancelled`, the target absent, no temporary name left).
  - `a_cancel_during_the_verify_leaves_no_half_file` (verify on; `run_cancelling` at the first `Verifying`
    progress).
  - `a_verify_mismatch_never_takes_the_real_name` (`FakeCopier::corrupting_byte(10)`, verify on: a `Failed` line
    `core.report.failed.verify`, the target absent).
  - `a_failure_mid_file_removes_the_temporary_file` (`failing_at(1 << 20)` with `CopyError::Failed`: the error
    question asked; Skip → a `Skipped` line, nothing left).
  - `a_full_disk_fails_the_item_and_goes_on` (`failing_at` with `NoSpace` on the first of two: one `Failed` line, the
    second copied).
  - `a_changed_source_is_skipped` (a `Meanwhile` at the confirmation replaces `home/a.txt` with another file of the
    same name: `core.report.skipped.changed`, nothing written).
  - `a_link_on_the_way_refuses_the_act` (a `Meanwhile` replaces `home/dst` by a link to `home/elsewhere` after the
    plan: the act's admit refuses, `Refused` with `core.operation.refused.through-link`, `elsewhere` unchanged).
  - `a_link_is_copied_never_followed` (`home/l` → `<tree>/outside/x.txt`: the copy is a link with the same target,
    `x.txt` never read — `FakeCopier::calls()` holds no `CopierCall::Data` for it).
  - `lost_metadata_is_reported` (`FakeCopier::losing(Metadata::Tags)` and `losing(Metadata::Quarantine)`: two kept
    items, a `KeptPartly` line each naming `tags` / `quarantine`, the copies kept).
  - `a_foreign_owner_is_not_lost_when_unsettable` (`FakeCopier::owned_by(<source>, <another uid>)`: the owner
    differs after the copy and cannot be set: no `owner` in `lost`).
- `copy.rs`, positive:
  - `copies_a_tree_keeping_metadata` (`home/t/{a.txt "1", sub/b.txt "22"}` with an extended attribute
    `user.note` and a modification time set: the tree copied, the attribute and the time equal, no line).
  - `clones_within_apfs` (same device, `clones`: `calls()` holds `CopierCall::Clone` and no `CopierCall::Data`).
  - `no_clones_falls_back_to_data` (`FakeCopier::no_clones()` on the same device: a `CopierCall::Data` follows the
    refused clone).
  - `copies_by_mask_without_empty_folders` (`only = "*.txt"`: only `t/a.txt` and `t/sub/c.txt`, no `t/empty`).
  - `a_read_only_folder_is_copied` (`home/ro` mode `0o555` with a file: the copy's folder ends `0o555`, its file
    inside — call 23).
  - `a_locked_source_makes_a_locked_copy` (`UF_IMMUTABLE` on the source: the copy has it, set after the rename).
  - `verify_on_passes_an_equal_copy` (the `Verifying` phase told, no line).
  - `bytes_and_items_are_told` (the last progress: `items_done` 2, `bytes_done` the sum).
- `conflict.rs`, negative:
  - `skip_keeps_the_existing_file` (`home/dst/a.txt` "old": Skip → "old", one `Skipped` line
    `core.report.skipped.answered`).
  - `replace_if_older_for_all_skips_a_newer_item` (two conflicts, the first older, the second newer; Replace if older
    with "for all": the first replaced, the second kept with `core.report.skipped.not-older`, one question asked).
  - `resume_is_not_offered_on_a_file_that_is_not_a_prefix` (existing "abX", incoming "abcd": the conflict question
    offers no Resume).
  - `resume_rechecks_the_prefix` (existing "ab", incoming "abcd": Resume answered; a `Meanwhile` at the conflict
    question changes the existing file to "aX": asked again without Resume; Skip → "aX" unchanged).
  - `a_locked_existing_item_is_asked_before_replace` (existing locked: the protected question is asked first, before
    the conflict; Skip → untouched and still locked).
  - `a_protected_for_all_is_kept_per_why` (a locked then a read-only existing item: Replace "for all" on the locked
    one still asks the read-only one).
  - `not_owner_is_skipped` (`FakeCopier::owned_by(<existing target>, <another uid>)`: no question,
    `core.report.skipped.not-owner`).
  - `cancel_on_a_conflict_keeps_what_was_done` (two files, the second conflicts: Cancel on its question → `Cancelled`,
    `items_done` 1, the first copied whole, the second's target unchanged, no temporary name).
  - `replace_on_a_full_disk_keeps_the_existing_file` (`failing_at` with `NoSpace` while writing the replacement: the
    existing file unchanged, a `Failed` line).
  - `keep_both_past_9999_fails_the_item` (existing `a.txt`, `a 2.txt` … through a `taken` that makes `free_name`
    `None`: `core.report.failed.no-free-name`).
- `conflict.rs`, positive:
  - `replace_swaps_atomically` (the existing file's inode is gone, the target holds the new bytes, no temporary name).
  - `replace_clears_a_lock_only_after_its_answer` (locked existing, protected Replace, conflict Replace: replaced; a
    second locked item answered Skip keeps its flag).
  - `keep_both_numbers` (`a.txt` → `a 2.txt`).
  - `rename_existing_then_writes` (the old `a.txt` → `a 2.txt` keeping its bytes, the new one at `a.txt`).
  - `resume_appends` (existing "ab", incoming "abcd": "abcd", the inode kept).
  - `merges_two_folders` (`dst/t/x.txt` exists, `t/y.txt` incoming: both in `dst/t`, no question for the folder).
  - `a_name_taken_meanwhile_is_asked_as_a_conflict` (a `Meanwhile` writes the target after the confirmation: the
    exclusive rename meets `Exists`; the conflict question is asked; Keep both writes `a 2.txt`).

## Checks

- `cargo nextest run -p commander-operations`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`, `npm run check:machete`, `npm run check:deny`, `npm run check:locks`

## Docs

- `docs/dependencies.md`: `blake3` (version, CC0-1.0 OR Apache-2.0, used by `commander-operations` for the verify),
  the tree's package count.
- `docs/restrictions/deletion-safety.md`: "No half file under a real name" (the temporary names, the exclusive rename,
  the swap for Replace, a cancel or a failure removing the temporary file); "An existing item is never replaced
  without asking" enforced by the executor (the conflict and the protected question, the lock cleared only after the
  Replace answer); the "review, until the file-operations plan" lines of the conflict and the protected item replaced.
- `docs/architecture/README.md`, "Modules and operations": the copy's acts and what a copy keeps.

## Commit

`feat(operations): the copy's acts — clone, data, metadata, verify, conflicts and Resume`
