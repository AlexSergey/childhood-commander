# 022/04/01 — Itself after a rename

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** operations, docs

FAT and exFAT give an empty file another inode at every rename (measured). Today both executors compare the inode from
before a rename of their own with the one after it. So an empty file moved to a stick would keep its source and say that
the disk did not confirm it, and a later item could replace one that the run just placed. From here on the item is
looked at right after the rename, and that look is what is kept. The rule holds on every file system. The design:
[`../00-design.md`](../00-design.md), "Files on other disks", 5.

**After this step** nothing new can be done. A FAT disk still refuses the rename itself (02).

## Consumes

01/02: an empty file's inode changes at a rename, a folder's does not, and a date reads the same before and after a
rename. As built: `walk::{look, Found, FoundKind, Identity}`, `transfer::{stamp, Stamp}`, `copy::{Placed, remember,
OldItem}`, `settle::Dues`, `deletion::{rename_new, swap}`, `zones::check::{same_facts, same_item, still}`, `DiskFiles`.

## Files

- `crates/operations/src/executor/walk.rs` — `Itself`, `is_renamed`, `renamed_to`.
- `crates/operations/src/deletion.rs`, `deletion/plain.rs` (new, `#[cfg(test)]`), `deletion/tests.rs` — `Renames`.
- `crates/operations/src/executor.rs` (`Executor.renames`, `Run.renames`), `executor/test_run.rs`,
  `executor/{copy,transfer,write}.rs`, `executor/copy/{file,old}.rs`.
- `crates/operations/src/zones.rs` (`ZoneExecutor.renames`, handed to each `DiskFiles`), `zones/{check,disk_files,place,
  direct}.rs`, `trash.rs`.
- `crates/operations/src/executor/test_disk.rs` (new, `#[cfg(test)]`) — the `Disk` and `Ran` of
  `executor/copy/settle/tests.rs`, moved as they are, with `renaming(Renames)`; its users import them.
- `crates/operations/src/executor/other_disks.rs` (new, `#[cfg(test)] mod other_disks;`) — this plan's tests of whole
  runs.
- `docs/restrictions/deletion-safety.md`, `docs/testing.md`.

## Produces

```rust
// crates/operations/src/executor/walk.rs
/// What tells one item, read in one call and never through a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Itself { kind: FoundKind, device: u64, inode: u64, /// As `Found::size`.
    size: u64, /// Seconds and nanoseconds.
    modified: (i64, i64) }
impl Itself {
    pub(crate) fn at(path: &Path) -> io::Result<Itself>;
    pub(crate) fn kind(&self) -> FoundKind;
    pub(crate) fn identity(&self) -> Identity;
    /// `self`, looked at right after a rename of our own, is `before`, looked at right before it.
    pub(crate) fn is_renamed_from(&self, before: &Itself) -> bool;
}

/// The one rule of both executors. The kind, the size and the date are as they were (`same_facts`), and the inode too,
/// unless it is an empty file: FAT and exFAT give that one another inode at every rename.
pub(crate) fn is_renamed(same_facts: bool, same_inode: bool, is_empty_file: bool) -> bool {
    same_facts && (same_inode || is_empty_file)
}

/// What a rename of ours put at `path`, as it is there now. When that is not `before` any more: `before` at that path,
/// which no later look equals unless it is that very item, so nothing goes on its word.
pub(crate) fn renamed_to(path: &Path, before: &Itself) -> Found;

// crates/operations/src/deletion.rs
/// How this disk is asked to rename. `System` outside the tests.
#[derive(Clone, Debug)]
pub(crate) enum Renames { /// The calls of the Mac's own.
    System, /// The system's calls as another file system answers them.
    #[cfg(test)] Plain(Arc<plain::Plain>) }
pub(crate) fn rename_new(renames: &Renames, from: &Admitted, to: &Admitted) -> Result<(), RenameError>;
pub(crate) fn swap(renames: &Renames, from: &Admitted, to: &Admitted) -> Result<(), RenameError>;
pub(crate) fn rename_case(renames: &Renames, from: &Admitted, to: &Admitted) -> Result<(), RenameError>;

// crates/operations/src/executor/copy/old.rs
impl OldItem {
    /// What the swap just put at `hidden`, `was` at `target` right before. Another item there has no stamp: it is never
    /// removed, and gets a visible name.
    pub(in crate::executor) fn swapped(hidden: &Path, target: &Path, was: &Itself, locked: Option<u32>) -> OldItem;
}

// crates/operations/src/zones/check.rs
/// As `is_renamed`, of two looks at an item of `files`.
pub(crate) fn is_renamed_item(files: &dyn ZoneFiles, was: &ZoneItem, now: &ZoneItem) -> bool;

// crates/operations/src/zones/place.rs
pub(super) enum Named {
    New(Box<ZoneItem>),
    /// `old`: the one the user answered about, as it was looked at right after the swap. `None` when another one, or
    /// nothing, is there: nothing is removed then.
    Swapped { new: Box<ZoneItem>, old: Option<Box<ZoneItem>> },
    PutAside(Box<ZoneItem>, Box<Old>),
    Taken,
}
```

- **An empty file is a `File` of size 0.** `Found::size` is 0 for a link and a folder too: these are always told by
  their inode.
- `before` is read right before the rename, after the sync: a date read before it may be one that the disk had not
  rounded yet.
- `Plain` in this step: `Plain::as_the_mac()` passes each call on; `Plain::another_inode()` too and, when it moved an
  empty file, puts a new empty file with the same date in its place. `Plain::before(nth, act)` runs `act` right before
  the nth call, from 1; `Plain::after(nth, act)` right after it. Its renames go through `deletion.rs`'s own functions:
  no second `#[expect]`.
- `SandboxTrash` passes `&Renames::System`.

**Every place, and what it does now:**

| Place | Today | From here on |
| --- | --- | --- |
| `place` (`copy/file.rs`) | returns the look at the temporary name with another path; `Due::Source` is held against it | `Itself::at(temp)` right before the rename, `renamed_to(target, …)` after it |
| `swap_into_place` (`copy/file.rs`) | gives `Dues::old` that same look | `renamed_to(target, …)` after the swap, for `Dues::old` and for what it returns |
| `OldItem::swapped` (`copy/old.rs`) | stamps whatever lies at the hidden name | stamps it only when it is `was` |
| `keep` (`copy/old.rs`) | after its rename, sets the lock back when the inode is that of the stamp | by `is_renamed_from`: an empty locked file gets its lock back too |
| `move_item` (`transfer.rs`) | `placed` gets the inode the source had | the one of `renamed_to(target, …)` |
| `replace` (`transfer.rs`) | the same; then removes what is at the source's path, unlooked | the same as `move_item`; what is there goes only when it is the old item, else `remember` and `kept_at` |
| `place` (`write.rs`) | `new` is the look at the temporary name | `renamed_to(target, …)` after the swap |
| `renamed_item` (`zones/disk_files.rs`) | asks for the same inode | `is_renamed_item` |
| `take_free_name`, `at_its_name` (`zones/place.rs`) | the written item with another path | the item `rename_once` gave; `at_its_name` goes |
| `swap_names` (`zones/place.rs`) | the same, and nothing of the old one | both names looked at right after the swap, each held by `is_renamed_item`; a new one that is not ours is the written item at that path, which nothing equals |
| `finish` (`zones/place.rs`) | finds ours by the inode of the written item | by `same_place` with the item `named` holds |
| `put_away` (`zones/place.rs`) | holds the hidden one against `answered` | against `old` of `Named::Swapped`; `None` is made visible |
| `make_visible` (`zones/place.rs`) | remembers the item with the id it had before its rename | the item the rename gave: else a later item could replace the one the report just named |

Looked at and right as they are: `unchanged`, `same_item`, `case_of` and `rename_case` (two looks at one name),
`rename_existing` and `remember` (they look after the rename), `discard` (a file that was never renamed), `make_room`
(keeps what the rename gave), `remove_moved` (a source keeps its name), `is_untouched` (both looks are after the swap).
The zones of `Placing::Rename` and `Placing::Direct` prove by bytes: nothing of theirs changes.

**Two looks are new on every disk**, and they only keep more. Between the look at the item the user answered about and
the swap another program may put a file there. Today that file is swapped out, stamped and removed. Now the stamp is
held against the look, and the file stays, visible and said. The same holds in `replace` before its removal.

## Tests

`crates/operations/src/executor/walk.rs`, negative: `an_item_of_another_size_date_or_kind_is_not_the_one_renamed`,
`a_full_file_with_another_inode_is_not_the_one_renamed`, `a_link_or_a_folder_with_another_inode_is_not_the_one_renamed`,
`what_is_not_ours_after_a_rename_never_equals_a_later_look`. Positive:
`an_empty_file_with_another_inode_is_the_one_renamed`.

`crates/operations/src/executor/other_disks.rs`, each over `Plain::another_inode()` unless it says otherwise, negative:

- `an_empty_file_this_run_moved_is_never_replaced_by_a_later_item` (within one volume, Replace for all)
- `an_empty_file_this_run_swapped_in_is_never_replaced_by_a_later_item`
- `a_file_put_in_place_of_an_empty_copy_keeps_the_source` (`after`: another empty file with another date)
- `a_file_put_at_the_name_right_before_the_swap_is_never_removed` (`Plain::as_the_mac()`; a copy, a move
  within a volume and a saved list): it stays, and its line says where
- `an_empty_locked_old_file_that_is_kept_is_locked_again`

Positive: `an_empty_file_moved_to_another_volume_leaves_its_source`,
`an_empty_old_file_goes_once_the_new_one_is_settled`, `an_empty_file_replaces_an_empty_one`,
`an_empty_saved_list_replaces_the_old_one`.

`crates/operations/src/zones/disk_files/tests.rs`, negative: `an_act_that_was_done_is_never_told_as_not_done` (as
today). Positive: `an_empty_file_is_known_after_its_rename`.

`crates/operations/src/zones/place/tests.rs`, negative:
`an_empty_old_file_made_visible_is_never_replaced_by_a_later_item`,
`another_file_where_the_old_one_was_put_is_made_visible`. Positive: `an_empty_old_file_is_removed_after_the_swap`.

`crates/operations/src/zones/tests.rs`, positive: `an_empty_file_moved_from_a_phone_goes_there` (the disk over
`another_inode`).

## Checks

- `cargo nextest run -p commander-operations`, `npm run test:e2e:core` (every golden unchanged)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo clippy --release -p commander-operations
  --all-targets --locked -- -D warnings` (the probe of 01/02), `cargo fmt --all --check`
- `npm run check:crate-deps` (`deletion.rs` still 8)

## Docs

- `docs/restrictions/deletion-safety.md`: "Overwrite is asked, never assumed" and "Nothing old goes before its copy is
  on the disk": what tells an item after a rename of our own; that what a swap put aside goes only when it is the item
  that was looked at right before; what an inode can not tell on FAT (below).
- `docs/testing.md`: `Renames::Plain`, `executor/test_disk.rs`, `executor/other_disks.rs`.

## Commit

`fix(operations): an item is looked at again after each rename of our own`

## Pre-flight

- `OldItem::swapped` loses its `removal`: it is `was.kind().removal()`.
- **`settle.rs` keeps every look, and has one fact more.** `stands` compares the same five facts as today (path, kind,
  size, device, inode), with a copy that was looked at after its rename, and of a file or a link the date too, as FAT
  gives the inode of a removed file to the next one. A folder is told by its kind, device and inode alone: its date
  changes with its content. This text first left the date out, for two reasons that do not hold: the date reads the same
  before and after a sync (measured by 01/02), and a Resume is never among the dues (a move never offers it, and a
  Replace is none). A file of another program of the same size and date that FAT gave the inode of our removed copy
  would still pass for it: named in the deletion safety by this step.
- `Plain` keeps its renames inside the functions of `deletion.rs`: the guard still counts eight.

## Notes from the implementation

- `Found` has the date too (`modified`), so `renamed_to` hands it on and `Found::is_still` compares it: in `settle.rs`
  and for a saved list.
- **The temporary file is told by the handle the run keeps on it** (`executor/ours.rs`). Read right before the rename
  alone, `before` would take a file that another program put at the hidden name, while a question waited, for our copy.
  Such a file is neither renamed nor removed: the item fails, and a line names it (ruling C33). `Copier::copy_data`
  tells 0 bytes right after it made its file, so the handle is there before the first block.
- `replace` (`transfer.rs`) asks for the new file in its place right before the old one goes, and for the planned source
  right before the swap. "Rename the existing" renames only the item that was answered about.
- A swap may be done and answer an error (`was_swapped`): both files stay then, and no other try follows.
- `Itself::of(metadata)`: `OldItem::swapped` compares and stamps by one look, so nothing comes between the two.
- `keep` gives the lock back to the item that was put aside, told by its inode right before the rename and by
  `is_renamed_from` right after it: one that was written to meanwhile keeps its lock, as before.
- `finish` (`zones/place.rs`) needs no `Way` any more: what was swapped out comes with `Named::Swapped`.
- `Plain` gives the new empty file the dates and the permissions of the one before; else every copy would report a lost
  date. It does so once after a change of case, where both names are one file.
