# 022/04/03 — The Replace

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, operations, docs

FAT, exFAT and HFS+ have no atomic swap. There a Replace is three renames that never replace: the old file goes aside
under a hidden name, the new one takes the name, the old one takes the path the new one came from. So the rest goes on
as after a swap. Between two renames both files are whole; where it stops, each is named. The design:
[`../00-design.md`](../00-design.md), "Files on other disks", 2; decisions 7 and 9; agent's calls 17 and 19.

**After this step** a file is replaced on FAT, exFAT and HFS+, by every operation and from a phone.

**One task; two commits may land it**: part A, the deletion point and the disk's executor; part B, `DiskFiles` and the
zones' executor. After part A a Replace from a phone on such a disk still fails as today: `DiskFiles::swap`
gives no aside (`|| None`), so nothing is renamed.

## Consumes

- 04/01: `Itself`, `is_renamed_from`, `renamed_to`, `OldItem::swapped`, `Named::Swapped`, `executor/test_disk.rs`,
  `other_disks.rs`. 04/02: `rename_new` with its way round, `rename_plainly`, `RenameError::LeftEmpty`,
  `Run::left_empty`, `Plain::{fat, before, failing, failing_once_done, no_removal, calls}`.
- 01/02: the row "Swap" holds (HFS+ refuses it with `ENOTSUP`, and has the exclusive rename).
- As built: `put_away`, `keep`, `Dues::old`, `not_on_disk`, `clear_lock`, `restore_flags`, `temp_name`, `old_name`
  (`zones/replace.rs`).

## Files

- `crates/operations/src/deletion.rs`, `deletion/by_renames.rs` (new), `deletion/{plain,tests}.rs`.
- `crates/operations/src/executor/temp_name.rs` — `old_name` (moved here from `zones/replace.rs`), `free_old_name`.
- `crates/operations/src/executor/{conflict,transfer,write}.rs`, `executor/copy/{file,old}.rs`,
  `executor/other_disks.rs`.
- Part B: `crates/operations/src/zones/{copy,disk_files,place,replace}.rs`, `zones/{disk_files,place,run}/tests.rs`,
  `zones/tests.rs`; `crates/core/src/zone_files.rs`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json`. Docs, below.

## Produces

```rust
// crates/operations/src/deletion.rs
/// How the two changed places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Swapped { /// By the system's one call.
    AtOnce, /// By three renames: the disk may have written any of them, or none.
    ByRenames }
/// `new` and `old` change places. `answered`: the old item as it was when the user was asked. `aside` gives a free
/// hidden name in the folder of `old`; it is called only where the disk has no swap.
pub(crate) fn swap(renames: &Renames, new: &Admitted, old: &Admitted, answered: &Itself,
    aside: impl FnOnce() -> Option<Admitted>) -> Result<Swapped, RenameError>;

pub(crate) enum RenameError { /* as in 04/02, then: */
    /// A Replace stopped with the old item at `path`. `placed`: the new one has the name. Never tried again, and
    /// `swap` removed nothing. `empty`: an empty file of ours that stays too.
    #[error("the old item was left aside")]
    LeftAside { path: PathBuf, placed: bool, empty: Option<PathBuf> } }

// crates/operations/src/executor/temp_name.rs
/// `.<name>.ccold-<run>-<n>`, as `temp_name`: where an old file is while its new one takes the name.
pub(crate) fn old_name(name: &OsStr, run: u64, n: u32, limits: &DestinationLimits) -> OsString;
/// The first of them beside `target` at which nothing is, of 1000; `None` when each is taken.
pub(crate) fn free_old_name(target: &Path, run: u64, limits: &DestinationLimits) -> Option<PathBuf>;

// crates/operations/src/executor/conflict.rs
Resolution::Replace { unlock: bool,
    /// As it was before the question; `None`: it could not be read, so it is asked about again.
    answered: Option<Itself> }
/// Sets `flags` back on what is at `at`, only when that is `was`.
pub(crate) fn lock_again(system: &dyn System, at: &Path, was: &Itself, flags: u32) -> bool;

// crates/operations/src/executor/copy/old.rs
/// The old item `was` of a Replace of `target` that stopped lies at `aside`: it gets a visible free name when it can,
/// its lock back, and the line that says where it is. Remembered in `placed`.
pub(in crate::executor) fn left_aside(run: &mut Run<'_>, placed: &mut Placed, target: &Path, aside: &Path,
    was: &Itself, locked: Option<u32>);

// crates/core/src/zone_files.rs, ZoneError (part B)
    /// A replacement stopped with the old item at `path`. `placed`: the new one has the name.
    #[error("the old item was left aside")]
    LeftAside { path: PathBuf, placed: bool, empty: Option<String> },
```

| Key | Arguments | English |
| --- | --- | --- |
| `core.report.left-aside` (`REPORT_LEFT_ASIDE`) | `name`, `old` (a path) | “{name}” was being replaced and that stopped: the old one is “{old}”. |

**`swap`, in this order:**

1. `RENAME_SWAP` by path, as today. Done → `AtOnce`. Any error but `ENOTSUP` → as today.
2. The folders of `old` and of `new` opened once. `fstatfs` of the first is none of `msdos`, `exfat`, `hfs`:
   the swap's own error. `aside()` is `None`: `Io` (`AlreadyExists`).
3. What is at the name is `answered`, all of it (kind, device, inode, size, date); else `Exists`, and nothing was
   renamed. FAT may give the inode of a deleted file to the next one, so the inode alone does not tell the item.
4. **First**: `old` → `aside`, by `rename_new`.
5. What went aside `is_renamed_from(answered)`; else it goes back → `Exists`.
6. **Second**: `new` → the name, by `rename_new`.
7. **Third**: `aside` → the path of `new`, by `rename_new` → `ByRenames`.

"It goes back" is `aside` → the name, by `rename_new`: it never replaces what took the name. No step removes anything
but an empty file of our own (04/02).

**A rename that failed may have been done.** After an error but `Exists` both its names are looked at, by the opened
folders: the item at the new one and nothing at the old one → it was done, and the next step follows; at the old one →
it was not. Neither can be read → the disk is gone: no more acts, `LeftAside`.

| It stops | What `swap` does | Answer |
| --- | --- | --- |
| before the first, or the first fails | nothing | `Io`, `LeftEmpty`; `Exists` when the item is another one |
| what went aside is not the item answered about | it goes back | `Exists`; not back → `LeftAside { placed: false }` |
| the second fails, or the name was taken | the old one goes back | the second's error (`Io`, `Exists`, `LeftEmpty`); not back → `LeftAside { placed: false }` |
| the third fails | nothing | `LeftAside { placed: true }` |
| the disk is gone | no more acts | `LeftAside`, `path` the hidden name |

**The callers.** `aside` is `free_old_name(target, run.number, limits)`, admitted `Role::New`.

| | `Exists` | `LeftAside { placed: false }` | `LeftAside { placed: true }` | `ByRenames` |
| --- | --- | --- | --- | --- |
| `swap_into_place` (`copy/file.rs`) | `Ok(false)`: asked again by the loop of `place` | `left_aside`; the temporary file is removed by `discard`; the item fails, no Retry | `left_aside`; the copy stands, nothing joins `Dues::old`, **nothing at the temporary name is touched** | as `AtOnce`: `Dues::old` waits for the disk |
| `replace` (`transfer.rs`) | `Ok(false)`: asked again | `left_aside`; the source stays, the item fails | `left_aside`; the item is done, what is at the source's path is not touched | the disk first, below |
| `place` (`write.rs`) | the run fails with `core.report.failed.exists`, as today | `left_aside`, `discard`, the run fails | `left_aside`; the list is saved | as `AtOnce` |
| `swap_names` (`zones/place.rs`) | `Named::Taken` | the line; the hidden new file is removed, as ours; the item fails, no Retry | the line; `Named::LeftAside(new)` (new): the file is done, and nothing is looked for at the hidden name | as `AtOnce` |

- The words of a failed item are `core.report.failed.exists`, or those of the error that stopped it. The line
  `left-aside` comes beside them. `empty` gives the line `left-empty` too.
- **The lock** taken off for the Replace goes back by `lock_again`: on the old item where it lies, at the name again or
  aside; never on another item. After a swap refused at once, as today.
- **A move within the volume removes its old item at once today**, as one file system keeps the order of its changes.
  Three renames on a disk without a journal have no such order: the old one's end may be written before the new one's
  name. So after `ByRenames` `replace` hands the new file to the disk (`plain_sync`; a link has nothing), syncs the
  folder of the name (`not_on_disk`), looks at the new one again, and the old one goes by `OldItem::swapped` and
  `put_away`: only while it is untouched, else it gets a visible name and its line. A file that cannot be opened or
  synced counts as not on the disk. `AtOnce` stays as built.
- `Dues`, `settle`, `put_away` do not change. An old item aside is never in `Dues` before the third rename.
- An empty old file that was aside and is back has another inode on FAT: a Retry asks about it again.
- `DiskFiles::swap` has no run's number: it passes 0, and the limits of its `facts`. `LEFT_UNLOCKED` stays for a swap
  that was refused.
- `acted(Err(LeftAside))` is `Acted::Refused`; `swap_names` takes it apart before any other refusal. `again` never asks
  about it.
- **Nobody tells it after the app's end** (decision 7): `.ccold-` in the name tells the old file from a half-written
  `.ccpart-`.

**`Plain`** gains `Plain::hfs()` (the exclusive rename works, the swap is `ENOTSUP`, the file system is `hfs`) and
`gone_from(nth)` (from the nth call on every call, also a look of `deletion.rs`, answers `ENXIO`).

## Tests

`crates/operations/src/deletion/tests.rs`, each over `Plain::fat()` and `Plain::hfs()`. **The table of the Replace, a
test for each line**, negative:

- `the_first_rename_fails_and_both_are_where_they_were`
- `the_first_rename_fails_once_done_and_the_replace_goes_on`
- `an_item_put_at_the_name_since_the_answer_is_not_set_aside` (another inode; the same inode with another size; with
  another date)
- `an_item_that_went_aside_and_is_not_the_one_answered_about_gets_its_name_back` (put there between the look and the
  first rename)
- `an_item_that_went_aside_and_cannot_go_back_is_told`
- `the_second_rename_fails_and_the_old_one_gets_its_name_back`
- `the_second_rename_fails_once_done_and_the_replace_goes_on`
- `a_name_taken_before_the_second_rename_is_never_replaced` (a full file of another program: it is whole, the old one
  aside, `placed: false`)
- `the_second_rename_fails_and_the_old_one_stays_aside` (its way back fails too)
- `the_third_rename_fails_and_the_old_one_stays_aside_with_the_new_one_placed`
- `a_path_taken_before_the_third_rename_is_never_replaced`
- `a_disk_that_goes_after_the_first_rename_gets_no_more_acts`, `…after_the_second…`
- `between_any_two_calls_both_files_are_whole` (the tree before every call: the only test of "the app or the Mac dies")
- `an_aside_name_that_is_taken_is_never_replaced`, `without_a_free_aside_nothing_is_renamed`
- `a_file_system_without_a_way_round_keeps_its_error` (`smbfs`), `a_swap_on_the_macs_own_disk_makes_one_call`

Positive: `three_renames_leave_what_a_swap_leaves` (two files, a link, an empty old one, an empty new one),
`hfs_makes_no_empty_file`.

`crates/operations/src/executor/other_disks.rs`, for a copy, a move from another volume, a move within the volume and a
saved list where the line applies, negative:

- `an_old_file_left_aside_gets_a_visible_name_and_its_line`, `one_that_gets_none_is_said_where_it_hides`
- `an_old_file_left_aside_is_never_replaced_by_a_later_item`
- `a_replace_left_aside_is_never_tried_again`, `it_never_ends_the_run_refused`
- `a_source_stays_when_the_new_one_was_not_placed`, `an_item_counts_when_the_new_one_was_placed`
- `a_file_put_at_the_temporary_name_is_never_removed` (before the third rename)
- `a_file_put_at_the_sources_path_is_never_removed` (a move within the volume, before the third rename, and at the sync)
- `an_item_put_at_the_name_since_the_answer_is_asked_about`
- `a_lock_goes_back_where_the_old_one_lies` (at the name, aside, visible), `a_lock_never_goes_on_another_item`
- `a_move_within_the_volume_keeps_the_old_one_when_the_disk_does_not_confirm`
- `no_old_file_goes_before_the_new_one_is_on_the_disk` (every operation: the syncs of `Watched` before each removal)

Positive: `replaces_a_file`, `replaces_an_empty_file`, `replaces_by_an_empty_file`, `replaces_a_link`,
`replaces_a_locked_file`, `replaces_all_of_a_group`.

`crates/operations/src/executor/temp_name.rs`, negative: `an_old_name_fits_the_limits`,
`no_free_old_name_is_no_name`. Positive: `the_first_free_old_name`.

Part B. `crates/operations/src/zones/disk_files/tests.rs`, negative: `a_stopped_swap_says_where_the_old_one_is`,
`a_stopped_swap_locks_the_old_one_where_it_lies`. `zones/place/tests.rs`, negative:
`a_file_at_the_hidden_name_is_not_touched_after_a_swap_that_was_left_aside`,
`an_old_file_left_aside_is_said_and_never_tried_again`. `zones/tests.rs`, positive:
`a_file_of_a_phone_replaces_one_on_a_fat_disk`. `LeftAside` in the tables of every error (`zone_files.rs`,
`zones/run/tests.rs`).

## Checks

- `cargo nextest run -p commander-operations -p commander-core -p commander-mtp`, `npm run test:e2e:core` (every golden
  unchanged)
- `git diff -U0 HEAD -- crates/operations/src/executor/copy/settle.rs` is empty
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo clippy --release -p commander-operations
  --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run check:crate-deps` (`deletion.rs` still 9)

## Docs

- `docs/restrictions/deletion-safety.md`. "Overwrite is asked, never assumed": the three renames, the table, what stays
  hidden after the app's end. "Nothing old goes before its copy is on the disk", "Not synced": a plain move within a
  volume, on FAT too, where a pulled cable may lose its entry as with any program; of a Replace in such a move only one
  that the disk swaps at once. "One single deletion point": `swap`.
- `docs/known-issues/operations-nothing-is-copied-to-fat-exfat-smb.md`: FAT, exFAT and HFS+ are closed, a network disk
  waits for 06/03; its row in the index.
- `docs/testing.md`: `Plain::hfs()`, the table of the Replace.

## Commit

Part A: `feat(operations): a Replace by three renames where a disk has no swap`. Part B:
`feat(operations): a Replace from a phone on FAT, exFAT and HFS+`. In one: the first.

## Pre-flight

- `DiskFiles::swap` has no question of its own: `answered` is `Itself::at` the old path, read right after `same(old)`
  and before the lock is taken off. The item was held against the answer just before (`answered_about`).
- `swap` of 04/01 changes its signature here; its four callers change in the same commit, `DiskFiles` too (part A gives
  it `|| None`, so a Replace there fails as before and nothing is renamed).
- After `ByRenames` in a move within the volume the order is: the sync of the new file, the sync of its folder, the look
  at the new one, the look at the old one, its removal. Any of them failing keeps the old one, visible, with its line.
- Where only the first rename is in doubt and the disk is gone, `LeftAside` names the hidden path though the old file
  may still have its name: both names are in the line.

## Notes from the implementation

- **`RenameError::LeftAside` has a fourth field, `error`**: the words of a failed item are those of the error that
  stopped it, and nothing else carries them.
- `Resolution::Replace { answered: Itself }`, not an `Option`: `Found` holds all of it, read before the question. All
  of it is compared on every disk (ruling C34). An item that is written to all the time is asked about a few times,
  then fails.
- **The lock is taken off before `swap`, and `answered` is the item as it is then** (`unlocked`, `conflict.rs`), held
  against the answer right before: on FAT an empty file gets another inode by that. An old file is remembered after its
  lock is set back, for the same reason. The executor takes locks off and sets them back by `System` now, so that the
  double of the tests renews the inode there too.
- **What became of a rename that answered an error** is one function, `what_became` (`executor/became.rs`; `became`
  by two paths): done, not done, another item there, unknown. `swap_became` is the same of a swap. When it is unknown
  the old file may be at the temporary name or still at its own: `core.report.left-either` names both, and `discard` is
  not called there, so it is never called an unfinished copy and has one line. In a move within the volume the second
  place is the source's path, where the user's new file may be. `became` answers unknown when nothing is seen at either
  path; `what_became` does not, as the second of the three renames needs its answer to send the old file back.
- When the questions about an item that changes are used up, the line is `core.report.failed.being-written`
  (`still_taken`; ruling C35), in both executors and for the saved list.
- A lock is taken off only when the opened item is the one answered about (`System::clear_lock` gets it). One whose lock
  was taken off and that left its name in the next instant stays unlocked; with a zone off the disk that is said
  (`left-unlocked`), in the disk's executor not.
- A rename that failed with another item gone aside goes on to the look, which sends it back. A hidden name that was
  taken in the instant is `Io` (`EEXIST`), not `Exists`, which would ask about the user's file. With the disk gone no
  empty file is named: what is there may be the whole new file by now.
- In a move within the volume another program's file at the source's path at the end stays there and is said there; only
  the old one gets a visible name beside the new one.
- The stops of all three callers are told apart by one function (`stopped`, `copy/old.rs`).
- Run on images of FAT32, exFAT and HFS+: a copy, a move, a move within the disk and a saved list, over a full, an empty
  and a locked file and a link, and 200 files "for all", by a throw-away test. Nothing hidden stayed.
- **The swap is never called on `msdos`, `exfat` and `hfs`** (ruling C36), where step 1 above asked for it first: `swap`
  opens the folder of the old item and asks its file system, then goes to the three renames or to the system's call.
  When the file system cannot be told it is an error, and nothing is renamed. The reason is measured: on FAT a refused
  swap makes the next one of the same name hang in the kernel for good. That was the run from a phone on FAT32 that did
  not come back. The writing probe asks FAT for no swap either (`may_swap`, `volume_probe/fence.rs`).
- **From a phone the Replace was not proved on an image** since that change. It is run again before 04 is called done.
- **With a zone off the disk** a failed item whose old file is aside has one line, `left-aside`: the error is not in
  `ZoneError::LeftAside`. The old file gets a visible name by one try there too (`shown`, `zones/place.rs`); when that
  rename was done though it answered an error, `DiskFiles::rename` says `OnlySaid` and the line names both places; a
  locked one has its lock again by then, so it keeps the hidden one. A swap of the system that was done and answered an
  error is `LeftAside { placed: true }` at the new one's hidden name: it was refused before, and the old file stayed
  there without a line. When nobody can tell, `placed` is false and the path is that hidden name: then it is not cleaned
  up.
