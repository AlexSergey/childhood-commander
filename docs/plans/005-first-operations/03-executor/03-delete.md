# 005/03/03 — Delete: the Trash, the no-Trash question, the permanent delete

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** operations, core, docs

The executor's delete, and with it the deletion point's `remove` and `trash`. To the Trash: the items counted without
a walk, `delete_question(Trash, …)`, each item checked
again and handed to the deletion point's `trash`; a Trash that answers `Unavailable` stops before that item and asks
`no_trash_question` for it and every item left — the permanent delete of exactly those items, or Cancel, which leaves
them in place. Permanently: the walk lists every entry without following a link, `delete_question(Permanent, …)`, and
the deletion runs post-order, removing a folder only when it is empty, so an entry that appeared after the
confirmation keeps its folder; a locked item fails and is never unlocked; a permission error asks the error policy.
The walk (`walk.rs`) is built here and grown by the copy's plan in step 04. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The executor": phase 1 for a delete, "Delete"); decision
11; agent's calls 2, 3, 12, 14 and 16 of the design; agent's calls 5, 8 and 9 of [the plan](./readme.md); review
focus 1, 2 and 4 of [the global plan](../readme.md).

## Consumes

Step 03/01: `deletion.rs` (`rename_new`, `RenameError`, the `#[expect]` of a banned call). Step 03/02: `Executor`,
`Run` (`admit`, `tell`, `stop_if_cancelled`, `ask`), `tests/support` (`sandbox`, `fakes`, `run`, `confirm`,
`Meanwhile`). Plan 01: `Operation::Delete`, `DeleteMode`, `no_trash_question(count, size, names, detail)`,
`ReportLine`, `LineKind`, `Phase`. Plan 02: `TrashError::{Unavailable, Refused, Failed}` and `TrashError::text(name)`,
`CopyError::text`, `FakeTrash` (`unavailable_for(items, detail)`, `trashed`), `SandboxTrash::new(root, volumes)`,
`commander_macos::{set_flags, UF_IMMUTABLE, is_locked}`. Plan 006: `delete_question`, `RunPolicies::error`,
`ErrorDecision`. Plan 004: `TreeSnapshot` (plan 01 taught it to record a FIFO unopened), `ReachError::text`.

## Files

- `crates/operations/src/deletion.rs` (+ `deletion/tests.rs`) — `Removal`, `remove`, `RemoveError`, `trash`
  (below), each banned call with its `#[expect]`.
- `crates/operations/src/executor/walk.rs` (new) — the walk.
- `crates/operations/src/executor/delete.rs` (new) — `pub(crate) fn run(run: &mut Run, items: &[Location], mode:
  DeleteMode) -> Result<OperationReport, OperationError>`.
- `crates/operations/src/executor.rs` — `Delete` dispatched to `delete::run`; `mod walk; mod delete;`; `Run` gains
  `policies: RunPolicies` (one per run) and `line(kind, text)`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the keys this step emits first (plan's call 13):
  `core.report.failed.locked` ("“{name}” is locked and was not deleted."), `core.report.failed.special` ("“{name}”
  is not a file, a folder or a link and was left alone."), `core.report.skipped.changed` ("“{name}” changed after it
  was checked and was skipped."), `core.report.kept.new-items` ("“{name}” was kept: something was added to it after
  you confirmed."). `core.report.trash-unavailable` and `core.report.failed.failed` exist (plan 02's
  `TrashError::text`).
- `crates/operations/tests/support/mod.rs` — `run_cancelling` (below); `crates/operations/tests/delete.rs` (new).

## Produces

```rust
// crates/operations/src/deletion.rs — added to the single deletion point
pub(crate) enum Removal { File, Link, EmptyFolder }
/// `unlinkat` on the item's folder (opened `O_DIRECTORY | O_NOFOLLOW`) with the item's file name, `AT_REMOVEDIR` for
/// `EmptyFolder`; a link is removed as itself, never followed.
pub(crate) fn remove(item: &Admitted, removal: Removal) -> Result<(), RemoveError>;
/// The only call of `Trash::trash`.
pub(crate) fn trash(item: &Admitted, trash: &dyn Trash) -> Result<PathBuf, TrashError>;
#[derive(Debug, thiserror::Error)]
pub(crate) enum RemoveError {
    #[error("the folder is not empty")]       NotEmpty,                 // ENOTEMPTY, EEXIST
    #[error("the item is locked")]            Locked,                   // EPERM and `is_locked(st_flags)`
    #[error("the item could not be removed")] Io(#[from] std::io::Error),
}

// crates/operations/tests/support/mod.rs
/// As `run`, but the sink cancels the run's token at the first progress for which `when` holds (plan's call 5).
pub fn run_cancelling(executor: &Executor, operation: &Operation, questions: &dyn Questions,
                      when: impl FnMut(&OperationProgress) -> bool) -> Ran;
```

`Locked` is told from `std::os::macos::fs::MetadataExt::st_flags` of `symlink_metadata` through
`commander_macos::is_locked` (no `unsafe`, one rule).

```rust
// crates/operations/src/executor/walk.rs
/// What the walk found at one path, read with `symlink_metadata` (a link is an item, never followed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found { pub path: PathBuf, pub kind: FoundKind, pub size: u64, pub device: u64, pub inode: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FoundKind { File, Link, Folder, Special }   // FIFO, socket, block or character device
/// One item, unwalked.
pub(crate) fn look(path: &Path) -> io::Result<Found>;
/// `root` and, for a folder, everything below it depth first (a folder before its content, names in byte order),
/// no link followed, a special never opened; `cancel` checked between entries.
pub(crate) fn walk(root: &Path, cancel: &CancelToken) -> Result<Vec<Found>, WalkError>;
pub(crate) enum WalkError { Cancelled, Io { path: PathBuf, error: io::Error } }
/// `found` is still what the plan saw: the same kind, device and inode.
pub(crate) fn unchanged(found: &Found) -> bool;
```

**To the Trash** (call 12: no walk):

1. `tell(Planning)`; each item admitted `Role::Existing` (a refusal refuses the run before any question, as the guard
   does: plan's call 14) and `look`ed; a `Special` is a `Refused` line `core.report.failed.special` and left out
   (plan's call 8); `size` is `Some(sum)` only when every item kept is a `File`.
2. `tell(Confirming)`; `delete_question(Trash, count, size, names)` (`names` the file names, lossy); Cancel ends
   `Cancelled` with nothing done.
3. `tell(Acting, item)` per item, in the plan's order: `stop_if_cancelled`; not `unchanged` → a `Skipped` line
   `core.report.skipped.changed`; admitted `Role::Existing`; `deletion::trash`:
   - `Ok(_)` → `items_done += 1`, `bytes_done += size`.
   - `Err(Unavailable { detail })` → `no_trash_question(left, left_size, left_names, &detail)` for this item and every
     item after it: Confirm → each of them deleted permanently as below (walked before the no-Trash question, only
     what that walk listed removed, post-order; a folder that gained an entry kept), the run goes on;
     Cancel → a `Failed` line `error.text(name)` (`core.report.trash-unavailable` with this item's name and the
     `detail`) and the run ends `Cancelled` with what went to the Trash before it.
   - `Err(Refused)` → a `Failed` line `error.text(name)` (`core.operation.unavailable`); the run goes on.
   - `Err(Failed { .. })` → `RunPolicies::error(item, error.text(name), more, questions)`: Retry tries the Trash
     again, Skip leaves it with a `Skipped` line (the same text), Cancel ends `Cancelled`.

**Permanently** (`Shift+F8`):

1. `tell(Planning)`; each item `walk`ed; specials as above; `count` the top items, `size` the files' bytes summed.
2. `tell(Confirming)`; `delete_question(Permanent, count, Some(size), names)` (default Cancel; never skipped by a
   setting, plan 006).
3. `tell(Acting)`; the listed entries in reverse of the walk's order (post-order): `stop_if_cancelled` before each;
   not `unchanged` → skipped with `core.report.skipped.changed`, and its folders are kept silently; a `File` or a
   `Link` → `remove`; a `Folder` → `remove(EmptyFolder)` only if no child of it was skipped or failed:
   `NotEmpty` → a `Skipped` line `core.report.kept.new-items` (plan's call 9); `Locked` → a `Failed` line
   `core.report.failed.locked`, never unlocked (call 14); `Io` with `PermissionDenied` → `RunPolicies::error` (Retry
   removes again, Skip keeps it with a `Skipped` line); other `Io` → a `Failed` line
   `CopyError::Failed { kind }.text(name)` (`core.report.failed.failed`, `kind` the IO error's kind name).
4. `items_done` counts the top items fully removed; `bytes_done` the files' bytes removed.

## Tests

- `crates/operations/src/deletion/tests.rs`, on `test_sandbox()`: negative
  `remove_refuses_a_folder_that_is_not_empty` (`home/docs` as `EmptyFolder`: `NotEmpty`, `b.txt` still there),
  `a_locked_file_is_not_removed` (`UF_IMMUTABLE` set with `commander_macos::set_flags`, cleared by a drop guard:
  `Locked`, the file still there), `remove_never_follows_a_link` (`home/l` → `home/a.txt` removed as `Link`: `a.txt`
  still there); positive `remove_deletes_an_admitted_file`, `remove_deletes_an_empty_folder`,
  `trash_hands_the_item_to_the_port` (a `FakeTrash` records the admitted path).

`crates/operations/tests/delete.rs`, on `support::sandbox` with `support::fakes` (`FakeTrash`) unless named; the tree
compared with `TreeSnapshot`. FIFOs are made with `FixtureTree::fifo` (plan 01).

- Negative:
  - `cancel_on_the_question_changes_nothing` (Trash and permanent: Cancel, `Cancelled`, the tree unchanged, the
    Trash's `trashed()` empty).
  - `the_permanent_delete_defaults_to_cancel` (the asked question's `default()` is `Cancel`; a scripted Enter, the
    default key, is Cancel: nothing removed).
  - `a_trash_unavailable_deletes_nothing_on_cancel` (ten files `f0.txt`…`f9.txt`, `FakeTrash::unavailable_for(<all
    ten>, "no Trash here")`: the first `trash` answers `Unavailable { detail: "no Trash here" }`; the second question is
    `no_trash_question(10, Some(…), names, "no Trash here")`, its default `Cancel`; Cancel → `Cancelled`, the ten
    files there, one `Failed` line `core.report.trash-unavailable`).
  - `a_trash_unavailable_after_three_asks_for_the_seven_left` (unavailable from `f3.txt`: three recorded, the
    question counts 7 and names `f3.txt`…`f9.txt`).
  - `a_permanent_delete_keeps_a_folder_that_gained_an_item` (`home/old/a.txt`; a `Meanwhile` adds `home/old/new.txt`
    when the confirmation is asked: `a.txt` removed, `home/old` and `new.txt` kept, one `Skipped` line
    `core.report.kept.new-items` naming `old`).
  - `a_changed_source_is_skipped` (a `Meanwhile` renames `home/a.txt` aside and writes a new `home/a.txt` with
    `FixtureTree::rename`: the new one is not trashed, a `Skipped` line `core.report.skipped.changed`).
  - `a_locked_file_is_never_unlocked` (`home/locked.txt` with `UF_IMMUTABLE`: a `Failed` line
    `core.report.failed.locked`, the flag still set, the file there; its folder kept without a second line).
  - `a_fifo_is_never_opened` (`home/pipe` made with `FixtureTree::fifo`: a `Refused` line
    `core.report.failed.special`, the FIFO still there; the run never blocks — the test has no timeout path to take).
  - `a_link_is_removed_never_followed` (`home/out` → `<tree>/outside/keep.txt` deleted permanently: the link gone,
    `keep.txt` untouched).
  - `the_sandboxs_trash_is_never_an_item` (`home/.Trash` as an item: `Refused` with
    `core.operation.refused.sandbox-own`, nothing moved).
  - `cancel_between_two_items_keeps_the_rest` (`run_cancelling` at the first `Acting` progress with `items_done ==
    1`: `Cancelled` with `items_done` 1, the second item there).
- Positive:
  - `moves_items_to_the_trash` (`FakeTrash::trashed()` equals the two admitted paths in order, `items_done` 2).
  - `the_trash_question_shows_a_size_only_for_files` (two files: `Some(3)`; a file and a folder: `None`).
  - `trash_then_permanent_after_the_no_trash_answer` (unavailable from the second of three: Confirm on the no-Trash
    question deletes the second and third permanently; `trashed()` holds the first; the tree has neither).
  - `deletes_a_tree_post_order` (`home/t/a/b.txt`, `home/t/c.txt`: everything gone, `items_done` 1, `bytes_done`
    their sizes).
  - `a_permission_error_asks_and_retries` (a folder of mode `0o500` holding a file, given `0o700` back by a `Meanwhile`
    at question 1, the error question: `error_question` asked once, Retry removes it).
  - `real_sandbox_trash_receives_an_item` (with `SandboxTrash::new(root, volumes)`: `home/a.txt` lands in
    `home/.Trash/a.txt`).

## Checks

- `cargo nextest run -p commander-operations -p commander-core -p commander-testing`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`

## Docs

- `docs/restrictions/deletion-safety.md`: "Move to the Trash by default" enforced by the executor (the Trash asked
  first, the no-Trash question before any permanent delete, its default Cancel); "Nothing destructive without a
  confirmation": the delete's question asked by the executor before its first act; "Acts only on the listed entries":
  the post-order removal of only what was walked, an entry added since keeping its folder; the "Not covered yet" line
  about the delete's question removed.
- `docs/architecture/README.md`, the `commander-operations` row: the delete.

## Commit

`feat(operations): delete to the Trash, the no-Trash question and the permanent delete`
