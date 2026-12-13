# 023/04/03 — The Mac's side

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** operations, docs

`DiskFiles`: the Mac's disk as one more `ZoneFiles`, so that the executor of the zones copies between two sides without
knowing which is which. It admits every path by the disk's `Reach` right before its act and is built on what the disk's
executor is built on: the exclusive rename, the swap, the removal of the deletion point, the protection and the lock of
an item. One table of acts runs on `DiskFiles` and on `MemoryZoneFiles`, so the two sides keep one contract. The design:
[`../00-design.md`](../00-design.md), "The operations" (`DiskFiles`, "A replacement", `Swap`), "Test doubles and
fixtures" ("Parity"); agent's call 6.

**After this step** nothing new can be done: no one composes `DiskFiles` yet.

## Consumes

- 04/01: `ZoneSide`, `ZoneReach`, the four functions of `deletion.rs`, `MemoryZoneFiles` with its writes, `zone_acts`.
- 03/01: `ZoneFiles`, `ZoneItem`, `ItemId`, `ZoneFacts`, `NewFile`, `WriteFailure`, `Leftover`, `ZoneError`.
- As built: `Reach::admit`; `deletion::{rename_new, rename_case, swap, remove, Removal, RemoveError, RenameError}`;
  `executor::walk::{look, Found, FoundKind}`; `executor::conflict::{protection_of, clear_lock, restore_flags}`;
  `disk_copier::{regular_file, errno_error, io_error}`; `DiskPorts`, `Copier::open_uncached`, `Volumes::facts`.

## Files

- `crates/operations/src/zones.rs` (new) — `mod disk_files;`; `lib.rs` — `mod zones;` with the plan's
  `#[cfg_attr(not(test), expect(dead_code, reason = "the zones' executor comes with 04/04"))]`.
- `crates/operations/src/zones/disk_files.rs` (new), `zones/disk_files/tests.rs` (new).
- `crates/operations/src/zones/contract.rs` (new, `#[cfg(test)]`) — the table of acts over both sides.
- **Visibility only, not one other character**, so one rule stays in one place: `executor.rs` — `mod conflict`, `mod
  walk`, `mod temp_name`, `mod verify` become `pub(crate) mod`; `executor/conflict.rs` — `protection_of`, `clear_lock`,
  `restore_flags` become `pub(crate)`; `executor/verify.rs` — `hash` becomes `pub(crate)` (for 04/04). `said` and
  `name_of` stay private: the zones' words come from `ZoneError::text`.

## Produces

```rust
// crates/operations/src/zones/disk_files.rs
/// The Mac's disk as a zone's files, for one folder of it: each path admitted by the disk's reach right before its act.
pub(crate) struct DiskFiles { reach: Reach, ports: Arc<DiskPorts>, folder: PathBuf, system: Arc<dyn System> }
impl DiskFiles {
    /// `folder` tells which volume `facts` answers for: a run's destination, or its sources' folder.
    pub(crate) fn new(reach: Reach, ports: Arc<DiskPorts>, folder: PathBuf) -> DiskFiles;
    /// The file written back from the disk past the system's cache, for the verify.
    pub(crate) fn open_written(&self, item: &ZoneItem) -> Result<Box<dyn Read + Send>, ZoneError>;
    /// The folder's own entries on the disk for good: before a move removes its source.
    pub(crate) fn settle(&self, folder: &Path) -> Result<(), ZoneError>;
    /// Whether `path` is a FIFO, a socket or a device: never opened, refused by the plan.
    pub(crate) fn is_special(&self, path: &Path) -> bool;
}
impl ZoneFiles for DiskFiles { /* below */ }
/// A removal refused because the item is locked: `ZoneError::Failed { kind }`, said as `core.report.failed.locked`.
pub(crate) const LOCKED: &str = "locked";
/// A swap that failed and whose old item lost its lock for it: `ZoneError::Failed { kind }`.
pub(crate) const LEFT_UNLOCKED: &str = "left-unlocked";
```

**The item.** `walk::look`, never through a link; `Found` has neither the date nor the status change, so one more
`symlink_metadata` gives them; another device or inode there is looked at again, three times at most, then `Changed`.
The id is `<device>:<inode>` for a folder
and `<device>:<inode>:<status change, seconds.nanoseconds>` for a file or a link: a `Timestamp` holds whole seconds, so
without it a file rewritten in the same second with the same size would pass for the one copied, and a move would remove
it. A folder's is not in its id, as every removal inside it changes it. `modified` is the modification date; `protected`
is `protection_of(path)`. A special file is listed as a `File`; `is_special` tells it apart.

**"Still itself"** (`same`): `look` again; nothing there → `NotFound`; another kind, id, size or date → `Changed`. A
folder's date is not compared.

**"The same item"** (`same_place`): the device and the inode of the two ids. A file's id does not survive the disk's own
acts: a swap, a rename and a touched attribute each change the status change in it.

**The facts**: `Volumes::facts(folder)`, unreadable → `Failed { kind: "volume" }`; `device: None`, `placing: Swap`,
`moves` and `copies_within` false, `keeps_dates: Some(true)`; the volume's `read_only`, `free`, `limits`.

| Call                  | In this order                                                                                                                                                                                                                                                                                                                                               |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `look`, `children`    | reads, with no admission: the destination may be the sandbox's `home`, which is never admitted. `children`: `same(folder)`, `read_dir`, each `look`ed at; names in byte order; the token between two entries                                                                                                                                              |
| `open`                | 1 `admit(path, Existing)` · 2 `regular_file` (no link followed, no FIFO waited on) · 3 the opened file's device, inode, status change and size are the item's, else `Changed` · the token before each read; an end before `size` bytes is `Changed`; never more than `size` bytes                                                                         |
| `write_new`           | 1 `admit(path, New)` · 2 the folder opened `O_DIRECTORY \| O_NOFOLLOW` · 3 `openat` `CREATE \| EXCL \| WRONLY \| NOFOLLOW`, `0o666` under the umask; taken → `Exists`, `Nothing` left · 4 blocks of 1 MiB, the token before each · 5 a source that ends early is `Changed` · 6 the date on the open file · 7 **the sync** · 8 the opened file's facts: the size is `new.size` · 9 the item, as it is after the sync, by its inode |
| `make_folder`         | 1 `admit(path, New)` · 2 the folder opened as itself · 3 `mkdirat`, `0o777` under the umask; taken → `Exists` · 4 `look`: no folder there → `OnlySaid`                                                                                                                                                                                                                                             |
| `rename`              | 1 `same(item)` · 2 `admit(item, Existing)`, `admit(sibling, New)` · 3 **`rename_new`**; taken by the item itself in another case → **`rename_case`**; taken → `Exists` · 4 `look` at the new name: the same device and inode                                                                                                                              |
| `remove`              | 1 `same(item)` · 2 `admit(item, Existing)` · 3 **`deletion::remove`** (`EmptyFolder` for a folder: the system refuses one with something in it); `NotEmpty`; `Locked` → `Failed { kind: LOCKED }`                                                                                                                                                          |
| `swap(new, old)`      | 1 `same(new)`, `same(old)`, both files, else `Changed` · 2 both admitted `Existing` · 3 only for `old.protected == Some(Locked)`: `clear_lock(old)` · 4 **`deletion::swap`** · a failed swap sets the lock back, on the old item alone; else `Failed { kind: LEFT_UNLOCKED }`                                                                                                                                            |
| `move_to`             | `Unsupported`: two sides on the disk are the disk's executor's work                                                                                                                                                                                                                                                                                       |

- `write_new` leaves `Leftover::Item` (looked at after the failure) from step 4 on, also after a cancel: the executor
  removes it through the deletion point, never `DiskFiles`. It is the file that was opened, by device and inode. Where
  its path holds no item or another one, what is left is `Unknown`; `Nothing` only when the open file has no link
  left. A failure of `bytes` is `ZoneError::of`, so an unplugged source says `Gone` and not a fault of the Mac's. A
  date that cannot be set is no failure; the item says what was read back.
- **The sync before "written"**, one function (`system.rs`, `settled`) for `write_new` and `settle`. A move removes the
  phone's file on its word. It is `sync_all`, which on macOS asks the disk to empty its own cache too. A volume that has
  none (`ENOTSUP`, `EINVAL`, `ENOTTY`) gets a plain `fsync`, whose failure fails the call; any other error fails at
  once.
- `open_written` (after `same`) and `settle` admit their path too. `settle` admits a name in the folder, never made: the
  folder may be the sandbox's `home`, which is never admitted itself.
- `same` and the admission come right before the act, in this order, so the reach's walk (no link on the way) is the
  last look at the path. The instant between it and the system's call is the disk's executor's own too.
- A protected item is replaced only by `swap`, and only with the `protected` the user was asked about: another reason
  since is another id, so `Changed`.
- An `errno`: `NOSPC`, `DQUOT` → `NoSpace`; `FBIG` → `TooLarge`; `ACCESS`, `PERM` → `PermissionDenied`; `NOENT` →
  `NotFound`; another → `Failed { kind: io_kind }`. `ReachError` → `PermissionDenied`: the executor has admitted the
  same path a moment before and refuses with the reach's words; this is the second lock on the door.

**The contract table** (`contract.rs`): each row builds the same small tree on `DiskFiles` (a test sandbox, its volume
`apfs_volume(1)`) and on `MemoryZoneFiles` (`Placing::Swap`, ignoring case), runs the same acts through `deletion.rs`
and the trait, and compares what each call answered (the ids left out) and the two trees at the end.

The parity of whole operations (the disk's `Executor` beside the `ZoneExecutor`) starts in 04/04, where there is an
executor to compare, and grows with 04/08 to 04/10.

## Tests

`crates/operations/src/zones/contract.rs`, negative: `both_sides_refuse_the_same` — a write, a folder and a rename onto
a taken name, each in another case too; a write whose source ends early, its leftover named; a cancel before the first
block and between two; the removal of a folder with something in it, of an item gone, of one replaced since; a rename of
an item replaced since; a swap with an item replaced since. Positive: `both_sides_do_the_same` — a file written and read
back, an empty file, a folder, a rename, a change of case, a removal, an emptied folder's removal, a swap.

`crates/operations/src/zones/disk_files/tests.rs`, negative:

- `nothing_outside_the_sandbox_is_written_renamed_removed_or_swapped` (every act; the tree's `TreeSnapshot` unchanged)
- `a_marker_lost_between_two_acts_refuses_the_next`
- `a_link_on_the_way_is_never_followed` (a folder replaced by a link before `write_new`, `remove`, `rename`)
- `a_link_is_never_opened`, `a_fifo_is_never_opened`
- `a_file_rewritten_in_the_same_second_is_changed` (the same size, its date set back)
- `a_source_that_shrank_fails_the_write_and_leaves_its_item`, `a_source_that_grew_gives_only_the_size_planned`
- `a_failed_source_keeps_its_own_error` (a reader failing with `Gone`)
- `a_locked_file_is_not_removed_and_stays_locked`
- `a_failed_swap_sets_the_lock_back`, `an_item_locked_since_it_was_asked_about_is_not_swapped`
- `a_folder_that_gained_an_item_stays`

positive: `the_date_is_set_and_read_back`, `a_file_without_a_date_keeps_the_disks_own`,
`a_new_file_follows_the_umask`, `a_locked_item_is_swapped_after_its_answer`,
`the_written_file_is_read_past_the_cache` (`CopierCall::Uncached`), `the_facts_are_the_volumes_of_its_folder`,
`a_folder_keeps_its_id_when_its_content_changes`.

## Checks

- `cargo nextest run -p commander-operations`
- `git diff -U0 HEAD -- crates/operations/src/executor.rs crates/operations/src/executor crates/operations/src/reach.rs
  crates/operations/src/guarded.rs crates/operations/tests`: only the eight lines of "Visibility only" in the first two,
  the rest empty; written in the report
- `npm run test:e2e:core` (every golden unchanged)
- `npm run lint:rust`, `npm run check:crate-deps` (the deletion point still eight)

## Docs

`docs/architecture/README.md`, the crate table's row of `commander-operations`: `DiskFiles`, what it reuses of the
executor. `docs/testing.md`: the contract table.

## Commit

`feat(operations): the disk as one more zone of files`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- The hold of a session (04/02) is a phone's alone: `DiskFiles` has nothing to hold, and the contract's table has no row
  for it.
- Ruled: exactly eight lines of visibility here, the ninth in 04/01; no behaviour and no test of the disk changes. Any
  other line the code seems to need is reported, not made.
- `executor::verify::hash` turns a reader's error into a `CopyError` and loses the `ZoneError` inside: 04/04 keeps it by
  a wrapper, `hash` is not changed.
- `deletion.rs` stays the only file that calls `rename_new`, `swap`, `rename_case` and `remove`'s system calls;
  `DiskFiles` calls the deletion point, never the system.

## Notes from the implementation

Where the code differs from the text, or the text left it open:

- **`mod conflict` stays private**; `executor.rs` has `pub(crate) use conflict::{clear_lock, protection_of,
  restore_flags};` instead. With the module itself visible, its `decide`, `decide_moving` and `decide_written` show the
  executor's private `Run`, and the compiler's `private_interfaces` refuses that under `-D warnings`; the other way out
  was a ninth line.
- **"Still itself" does not compare a folder's date**, for the reason it is not in its id: every removal inside changes
  it, and a move could not remove the folder it has emptied.
- **Ten lines of visibility, not eight**: the rule of names that differ only in case lives in one function, so `case_of`
  (`executor/transfer.rs`) is `pub(crate)` and `executor.rs` hands it out. `rename` asks it.
- A failed `open` looks at the item again: a link or a FIFO that took the place of the file is `Changed`.
- `rename` refuses a name that is a path (`Failed { kind: "name" }`). `rename_case` is called only for names that differ
  in case: a hard link to the item has its inode too, under a name that is taken. What the new name shows otherwise
  after the rename is `OnlySaid`, as the rename was done.
- `write_new` hands back only the file it opened: where another item has its name since, the write is `Failed { kind:
  "not-as-sent" }` with `Unknown` left, as a file nobody named still lies somewhere.
- `swap` takes a FIFO, listed as a file, for no file.
- `System` (`disk_files/system.rs`) holds the two syncs and the two calls of the lock, so that a test sees or refuses
  them. No test reaches the second look at an item that is replaced between two looks.
- `look` gives the path as asked, the name in the case it was asked in; `children` gives the listed one.
- A child that went away while its folder is read is left out.
- The table's double needed no change. Its ids stay through a swap and a rename, where the disk's change: a row of the
  table asks `same_place` after both, and 04/04 compares by `same_place` alone. A write that no byte came for is an
  entry without its file there and an empty file on the disk: the table compares the entry.
