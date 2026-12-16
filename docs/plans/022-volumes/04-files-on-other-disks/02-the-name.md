# 022/04/02 — The name

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, operations, scripts, docs

FAT and exFAT have no rename that never replaces. There a file takes its name by an empty file of our own, made under
that name exclusively, onto which the finished file is renamed; a folder by a look and the plain rename, which the
system refuses onto anything but an empty folder. The design: [`../00-design.md`](../00-design.md), "Files on other
disks", 1; decision 7; agent's call 17.

**After this step** a file, a link and a folder are copied to, moved to and renamed on FAT and exFAT, from a phone too.
A Replace there still fails as today, and the old file stays (03).

## Consumes

- 04/01: `Renames`, `Plain` (`another_inode`, `before`, `after`), `Itself`, `executor/test_disk.rs`, `other_disks.rs`.
- 01/02: the rows "Exclusive rename", "A plain rename onto an empty file of ours", "A plain rename of a folder" and "The
  inode of an empty file" hold. `deletion::remove` keeps its signature: the probe uses it.
- As built: `Admitted`, `RenameError`, `ZoneError`, `Acted`, `ItemFailure`, `Run::line`, `errno_error`.

## Files

- `crates/operations/src/deletion.rs`, `deletion/by_name.rs` (new) — the way round; `deletion/{plain,tests}.rs`.
- `crates/operations/src/executor/{copy,transfer,write}.rs`, `executor/copy/{file,old}.rs`, `trash.rs`,
  `zones/{copy,disk_files,place,run/tests}.rs` — each caller of `rename_new`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json`, `crates/core/src/zone_files.rs`.
- `scripts/check-crate-deps.ts` — `deletion.rs` 8 → 9; `scripts/check-crate-deps.test.ts`.
- Docs, below.

## Produces

```rust
// crates/operations/src/deletion.rs
pub(crate) enum RenameError {
    Exists,
    Io(#[from] io::Error),
    /// The rename failed with `error`, and the empty file of ours that held the name `path` could not be removed.
    #[error("an empty file was left")]
    LeftEmpty { path: PathBuf, error: io::Error },
}
/// The file systems whose missing exclusive rename has a way round: by the name `fstatfs` gives for an opened folder.
const NAMED_BY_AN_EMPTY_FILE: [&str; 2] = ["msdos", "exfat"];
/// `renameat` without a flag, both folders opened before: the one plain rename onto a name. The ninth banned call.
fn rename_plainly(from: (BorrowedFd<'_>, &OsStr), to: (BorrowedFd<'_>, &OsStr)) -> Result<(), Errno>;
/// `unlinkat` in the opened folder: the second half of `remove`, which opens it and calls this.
fn remove_at(folder: BorrowedFd<'_>, name: &OsStr, removal: Removal) -> Result<(), Errno>;

// crates/core/src/zone_files.rs, ZoneError
    /// An act failed, and an empty file of ours stays under the name `name`.
    #[error("an empty file was left")]
    LeftEmpty { name: String },
```

| Key | Arguments | English |
| --- | --- | --- |
| `core.report.left-empty` (`REPORT_LEFT_EMPTY`) | `name` | An empty file “{name}” was left on that disk. |

**`rename_new`, in this order:**

1. `RENAME_EXCL` by path, as today. Done, `Exists`, or any error but `ENOTSUP`: as today.
2. The folder of `to`, then the one of `from`, opened `O_DIRECTORY | O_NOFOLLOW`, once. `fstatfs` of the opened folder
   of `to` names no file system of the list: the error of 1. So a disk that went since, with a folder of the Mac's own
   at its path, is never written to. Everything below goes by these two descriptors, never by a path.
3. `from` looked at (`statat`, never through a link). A folder goes to 4, a file or a link to 5.
4. *A folder*: something is at `to` → `Exists`. Then `rename_plainly`; `ENOTDIR`, `ENOTEMPTY` and `EEXIST` → `Exists`,
   another error → `Io`.
5. *A file or a link*: `openat` `CREATE | EXCL | WRONLY | NOFOLLOW | CLOEXEC`, `0o600`; `EEXIST` → `Exists`. Its device
   and inode by `fstat`, then closed.
6. Looked at again by its name: the same device and inode, a file, of size 0. Else `Exists`, and it is left: somebody
   took it.
7. `rename_plainly`. Nothing comes between 6 and 7: what another program writes there in that instant is lost (decision
   7).
8. *7 failed*: the rename may have been done all the same. **`from` is looked at first**, by its opened folder: nothing
   is there, or another item → nothing is removed, `Io`: what is at the name may be the finished file, also an empty
   one, whose inode tells nothing. `from` is there as it was → the name is looked at as in 6. Still ours and empty:
   `remove_at`; removed → `Io`. Not removed, or one of the two cannot be looked at → `LeftEmpty`. Not ours any more, or
   not empty: left alone, `Io`.

- The rename is refused before it does anything, so step 1 costs the user nothing on FAT. A name taken by the item
  itself in another case is `EEXIST` in 1: `rename_case` follows as today.
- `rename_case` is a plain rename already and works there. Its free name goes through `rename_new`.

**The callers.** `LeftEmpty` is never tried again: a second try would meet our own empty file and ask the user about it.

| Caller | On `LeftEmpty` |
| --- | --- |
| `rename_existing` (`copy.rs`), `rename_into_place` (`copy/file.rs`), `move_item` (`transfer.rs`) | the line `left-empty`, then the item fails with the words of `error`; no question, no Retry |
| `keep` (`copy/old.rs`) | the line, then the old item is said at its hidden path, as after any failure |
| `rename` (`transfer.rs`), `place` (`write.rs`) | the line, then the run fails with the words of `error` |
| `DiskFiles::rename` | `ZoneError::LeftEmpty`; `acted` takes it for `Refused`, `again` for a failed item without a question |
| `renamed_into` (`trash.rs`) | `TrashError::Failed { kind: "left-empty" }` |

One function writes it in the disk's executor, `Run::left_empty(&mut self, path: &Path)`: the line, `LineKind::Failed`,
and `has_changed`.

**`Plain`** gains: `Plain::fat()` (`ENOTSUP` to both flags, but `EEXIST` to the first when the name is taken;
`another_inode` too; its file system is `msdos`), `Plain::named(file_system)`, `failing(nth, Errno)` for the nth plain
rename, `failing_once_done(nth, Errno)` (the rename is made and answered as failed), `no_removal()` (the clean-up is
refused with `EIO`). `before(nth, act)` counts the exclusive create and the plain rename as one call each, so a test can
put a file between 5 and 6 and between the look and the rename of a folder. `calls()` lists them in order.

## Tests

`crates/operations/src/deletion/tests.rs`, over `Plain::fat()`, negative:

- `a_name_that_is_taken_is_never_replaced` (a file, an empty file, a link, a folder; each way round)
- `a_file_system_that_was_not_measured_keeps_its_error` (`Plain::named("smbfs")`, `"hfs"`, `"apfs"`: nothing is made)
- `an_error_that_is_not_enotsup_goes_no_way_round`
- `a_folder_that_became_another_disks_is_not_written_to`
- `a_file_that_takes_the_place_of_our_empty_one_is_left` (between 5 and 6)
- `what_is_written_into_our_empty_file_before_the_look_is_left`
- `a_failed_rename_removes_our_empty_file`
- `a_failed_rename_never_removes_a_file_that_was_written_to`
- `a_rename_that_was_done_and_answered_as_failed_removes_nothing` (a full file; an **empty** one, the only copy there
  is)
- `the_clean_up_never_reaches_a_folder_put_at_the_path_meanwhile` (the folder's path is another folder by then, with an
  empty file of that name: it stays)
- `an_empty_file_that_cannot_be_removed_is_told`
- `a_folder_never_lands_on_a_file_or_a_full_folder_made_meanwhile`

Positive: `a_file_takes_a_free_name`, `an_empty_file_takes_a_free_name`, `a_link_is_renamed_as_itself`,
`a_folder_takes_a_free_name_with_all_in_it`, `a_change_of_case_is_a_rename`, `a_rename_into_another_folder`.

`crates/operations/src/executor/other_disks.rs`, over `Plain::fat()`, negative:

- `an_empty_file_that_was_left_has_its_line_and_is_never_asked_about` (each caller of the table)
- `a_run_that_left_an_empty_file_never_ends_refused`
- `a_name_taken_meanwhile_is_asked_about` (a copy, a move, a rename, a saved list fails)
- `no_half_file_ever_has_a_real_name` (the tree before every call: the name holds nothing, an empty file or all bytes)
- `a_copy_that_gets_no_name_leaves_nothing`

Positive: `copies_a_tree`, `copies_an_empty_file`, `moves_a_tree_from_another_volume`, `moves_within_the_volume`,
`renames`, `keeps_both`, `saves_a_list`.

`crates/operations/src/zones/tests.rs`, negative: `an_empty_file_left_on_the_disk_is_said_and_not_tried_again`.
Positive: `a_file_of_a_phone_gets_its_name_on_a_fat_disk`.

`crates/core/src/zone_files.rs`: `LeftEmpty` in the tables of every error. `scripts/check-crate-deps.test.ts`, negative:
a tenth `expect` in `deletion.rs` is refused.

## Checks

- `cargo nextest run -p commander-operations -p commander-core -p commander-mtp`, `npm run test:e2e:core` (every golden
  unchanged)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo clippy --release -p commander-operations
  --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps` (`deletion.rs` 9), `npm run test:scripts`

## Docs

- `docs/restrictions/deletion-safety.md`. "No half file under a real name": the exception, an empty file of ours on FAT
  and exFAT; what is lost in the instant (what another program writes into our empty file, or the whole file that it
  saves by a rename onto it), and what a pulled cable or the app's end leaves (decision 7). "One single deletion point":
  the plain rename, when it is reached, nine.
- `docs/known-issues/operations-nothing-is-copied-to-fat-exfat-smb.md`: what works now, what waits for 03 and 06/03.
- `docs/testing.md`: `Plain::fat()`.

## Commit

`feat(operations): a name on FAT and exFAT`

## Pre-flight

- `deletion::remove` keeps its signature for its callers and the probe; only its inner half is shared. `deletion.rs`
  ends with nine `expect`s: the tenth is refused by the guard's test.
- This step alone does not look for a lone `._x`: until 04/04 a copy to a FAT disk may lose one, as any program does.
  Nothing of 04 is released in between.
- A Replace on FAT still fails with the swap's own error and the old file stays.

## Notes from the implementation

- **Our empty file is held open** until the rename is done or failed, not closed: measured on FAT32 and exFAT, the
  handle and the name show one inode, also of an empty file, so the handle tells it and no other file gets its inode
  meanwhile.
- **Setting the flags of an empty file on FAT and exFAT gives it another inode too**, also when they are the same as
  before. A copy sets them right after the rename, so an empty file that was moved there kept its source ("not
  settled"). Found by whole runs on images. The copy is looked at again after its flags, by the rule of a rename
  (`renamed_to`), in `place` (`copy/file.rs`); an old file that waits for it is told (`Dues::looked_again`). 04/03 has
  to mind the same for a lock that is taken off an empty old file and set back.
- **More is said than the text asks for, and nothing more is removed.** A source that went, or changed, while the
  rename failed: nothing is removed, as written; but when it had something in it, the empty file at the name is surely
  ours, so it is `LeftEmpty`, not silent. Our empty file that cannot be looked at before the rename is `LeftEmpty` too,
  not `Exists`: that would ask the user about it. With the source gone and a name that cannot be looked at it is `Io`,
  as the finished file may be there.
- What was left is remembered as the run's own (`Placed`, `Acting::remember_left`): a later item of the same name
  fails.
- `LeftEmpty` in `make_visible` (`zones/place.rs`) has its line, as `keep` has in the disk's executor.
- The way round is `deletion/by_name.rs`; `Plain` has `refusing(errno)` and `gone_after(nth)` besides.
- With it, from the reviews of 04/01: a handle that cannot be asked no longer calls our file another's (`ours.rs`).
- From its review: an existing item (Rename the existing), and an old one that gets a visible name, may have been
  renamed though the disk answered an error. They are looked for (`became`; for a zone's run in `DiskFiles::rename`,
  which says `OnlySaid`), remembered as the run's own and said where they are.
- An empty file that was made though the create answered an error is `LeftEmpty`; one that is gone though its removal
  answered an error is not told.
- `Dues::looked_again` tells only the old item that waits for that very copy, by all that is known of it, not by its
  path.
