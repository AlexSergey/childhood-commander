# Deletion safety

The app deletes, moves, renames and overwrites files on a real person's disk. These rules hold in every version.

Each rule names what enforces it (the deletion point, the ban and its guard, the executor's questions, the reach,
the tests) and says where only **review** holds a part of it. The rules are carried over from the reference project's
setup (plan 001) and adapted to a file manager, to be confirmed by the user.

## Only on an explicit action, on exactly the shown selection

- **Rule:** a destructive operation — a delete, a copy or move that overwrites an existing item, a rename onto an
  existing name — runs only on an explicit action of the user, on exactly the items selected and shown at that
  moment, after a confirmation that names them (or their count) and the destination. No background, scheduled or
  automatic destructive operation. An operation the user started never widens its set on its own: an item that
  appears in the folder after the confirmation is not part of it.
- **Why:** a file manager acts on the user's word; one that acts on more than it showed cannot be trusted.
- **Enforced by (now):** the core's listed check (`commander-core`, used by the engine and the module harness): an
  operation a module requests names only the selection, else the cursor's entry (a rename or a copy under a new name:
  the cursor's entry, whatever is selected), and only the two shown folders as a destination; anything else is refused
  before the `Operations` port.
  The core's `delete_question` names the items (the first ten and "and N more") and their size, and `Question::new`
  refuses any question whose default writes over an item or is a permanent delete's confirm.
  The engine queues and shows every question an operation asks through its `Questions` port, and Escape or Cancel
  answers it without acting. The executor's delete (`crates/operations/src/executor/delete.rs`) asks the delete's
  question before its first act, and acts only on the listed entries: a permanent delete removes post-order only what
  its walk listed, a folder only when it is empty, so an entry added after the confirmation keeps its folder
  (`core.report.kept.new-items`); an item that changed since the plan (kind, device, inode) is skipped
  (`core.report.skipped.changed`). On FAT and exFAT, where the inode of a removed file goes to the next one, and on a
  volume that cannot be read, a file or a link is held by its size and date too (`Hold::Whole`; a folder, whose date
  changes as its content goes, by its inode): one written to since the question is left. A file that took the freed
  inode with the same size and the same date is still taken for the old one: the limit of the check. Elsewhere a file
  that is being written can be deleted. A name that is not valid UTF-8 keeps its exact name and path
  ([fixed](../known-issues/fixed/system-non-utf8-names.md)).
  The zones' delete (`crates/operations/src/zones/delete.rs`) walks every item before its question, which is always
  asked with Cancel as its default, and adds nothing to it after: what the walk named is all that may go. It goes
  entry by entry, children first, each on a token of its own, and the zone finds each still itself inside the act
  ("On a phone"). An entry that changed or went is skipped, a folder that gained something stays
  (`core.report.kept.new-items`), and an entry that stays keeps the folders above it. An item whose file another entry
  of its folder may share, when that one is not deleted too, is said in the question (`core.question.one-file`,
  `one_file_notes`; the first ten, "and N more"). An item counts as deleted by the zone's answer, put right by one look
  at the end ("On a phone"). Tests:
  `crates/operations/tests/it/zones/delete.rs`, `crates/e2e/tests/it/phones/in_place.rs`.
  **A read-only volume refuses before anything is planned or asked**: the engine refuses an operation that writes to a
  read-only zone when it is requested, before a port is called, by what the zones are at that moment
  (`refused_by_zones`, `crates/engine/src/operations.rs`; what it writes is `Operation::written`: the destination, and
  of a move, a delete and a move into a new folder the items too), as it refuses one with a zone that is leaving, not
  mounted or not answering. The disk's executor refuses, before its question, a delete and a move whose items lie on a
  read-only volume reached by another zone's path, by the read-only flag of the items' folders, asked once per device
  (`Run::on_a_read_only_volume`, `executor/read_only.rs`). Tests:
  `a_write_to_a_read_only_volume_is_refused_and_reaches_no_port`,
  `a_volume_that_became_read_only_after_it_was_shown_is_refused` (`crates/engine/src/operations.rs`),
  `a_delete_on_a_read_only_volume_is_refused_before_its_question` and
  `a_move_from_a_read_only_volume_is_refused_before_its_question`
  (`crates/operations/src/executor/other_disks/went.rs`); the cases n1 to n3 of `fixtures/sandboxes/volumes.toml`.

## Trash first

- **Rule:** a delete moves the items to the Trash by default. A permanent delete is a separate, explicit command with
  its own confirmation that says it cannot be undone; it is never a setting that turns the default into it. A volume
  with no Trash is reported, and the item is never deleted permanently instead without its own question and the
  user's answer.
- **Why:** a mistake must be recoverable.
- **Enforced by:** the executor's delete (`crates/operations/src/executor/delete.rs`): a delete to the Trash asks the
  Trash first, through the deletion point's one call of the `Trash` port; an item the Trash cannot take stops the
  delete before it and asks the no-Trash question for it and every item left (`no_trash_question`, default Cancel),
  so only the user's Delete answer deletes exactly those permanently, and Cancel leaves them in place. Each item so
  deleted is a report line of its own (`core.report.deleted-permanently`), and the outcome's summary says how many
  were deleted permanently, never counting them as moved to the Trash. A locked item
  is never unlocked (`core.report.failed.locked`). The permanent delete's question is not a setting at all
  (`ALWAYS_ASKED`), so no stored value skips it; only the Trash's, a copy's, a move's and a drop's may be turned off,
  and the engine, not the executor, answers those (`EngineQuestions::ask`).
  A zone off the disk has no Trash: a delete to it is refused before anything is asked of the zone or of the user
  (`core.operation.refused.no-trash`, `crates/operations/src/zones/delete.rs`). No question offers a permanent delete in
  its place and no setting makes one of it. Tests: `a_delete_to_the_trash_is_refused_before_any_question`,
  `the_trash_sends_nothing`.

## Overwrite is asked, never assumed

- **Rule:** a copy or a move that meets an existing item of the same name asks the user what to do (replace, skip,
  keep both, for this item or the rest); it never replaces by default. A rename onto an existing name is refused or
  asked the same way.
- **Why:** an overwrite is a delete of the item replaced.
- **Enforced by:** the core offers only the answers that fit a pair (an item of another kind is never replaced),
  defaults to Skip, and `RunPolicies` applies an answer "for all" per item, skipping with its reason an item the rule
  does not fit (`crates/core/src/conflict.rs`, `run_policies.rs`). The conflict's and the protected item's questions
  are not settings at all (`ALWAYS_ASKED`), so no stored value skips them. The copy's executor asks them
  (`crates/operations/src/executor/conflict.rs`): an existing target's owner, flags and mode are read with
  `symlink_metadata` (no read access needed; one that cannot be read is asked as read-only); another user's is
  skipped without a question (`core.report.skipped.not-owner`), a locked or read-only one asks the protected question
  first, its answer "for all" kept per reason, then the conflict's own question. A locked item's lock is cleared only
  on the item answered Replace, only after that answer, right before the swap, and set back if the swap fails. Every
  skip is a report line (`core.report.skipped.answered` for a Skip the user chose). A Replace swaps only the item the
  user answered about, all of it as it was before the question (`Itself`: kind, device, inode, size and date, as FAT
  gives the inode of a deleted file to the next one), checked right before the swap: another item put at the name since,
  or that one written to since, is asked about again, never swapped out. A name taken after the question meets the
  exclusive rename and is asked as a conflict; two folders are merged, each item inside asked on its own.
  Rename the existing numbers the user's item's exact name: one that is not UTF-8 is never renamed to a numbered lossy
  text (`core.report.failed.not-renamed`). Resume reads the existing file's start again right before it appends, and
  asks again without Resume when it changed. A move asks the same questions, Resume never offered; within one volume
  a Replace swaps the moved item with the existing one, then removes the old one, now at the source's path. A rename
  goes through the exclusive rename: a name taken meanwhile is asked again under the name field, never replaced, as
  is the name of a copy under a new name taken right before its act; a change of case only (`rename_case`) renames
  only onto the same item under another case of its name (the same device and inode, checked right before the
  rename), anything else there is a taken name (`crates/operations/src/executor/transfer.rs`). The folder's list is
  then read: a disk that answered done and kept the old case (NTFS through a driver that writes) gets the new one by a
  free hidden name of ours, each step the exclusive rename, and is read again; else the item gets its first name back
  and the run fails with `core.report.failed.case-not-taken`, with `core.report.kept.case-not-taken` and its path when
  it could not, the hidden one once it went aside and is found at neither name, and `core.report.left-empty` for an
  empty file of ours a step left (`crates/operations/src/deletion/by_case.rs`). It is never said done for a name not
  listed so.
  A move into a new folder (`MoveToNewFolder`) makes its folder exclusively (`mkdirat`; a name taken meanwhile is
  asked again under the name field), so nothing is moved onto an existing item; the items then move into the empty
  folder as a move does, each admitted and checked unchanged right before its act
  (`crates/operations/src/executor/make.rs`).
  A saved selection list (`WriteText`) is written to a hidden temporary file and renamed into place exclusively; an
  existing file of its name is replaced only after the conflict question (the protected question first), swapped
  through the single deletion point as the copy's Replace is (`crates/operations/src/executor/write.rs`).
  The disk's side of a run with a zone off the disk (`DiskFiles`, `crates/operations/src/zones/disk_files.rs`)
  clears a lock on the same terms, and sets it back only on the same item (device and inode): when that cannot be done,
  the failure says that the item was left unlocked.
  The executor of the zones (`crates/operations/src/zones/conflict.rs`, `place.rs`) asks the same questions in the same
  order. It swaps or renames an existing item only while that is the very one the user answered about (its id, kind,
  size, date and protection); another one is asked about again.
  In both executors, what the run itself placed, or gave another name to keep it, is never replaced by a later item nor
  merged into, also after an answer for all: the later item fails (`core.report.failed.exists`). The disk's tells such an
  item by its device and inode (`Placed`, `crates/operations/src/executor/copy.rs`), in a copy and in both kinds of
  move.
  **After each rename of our own the item is looked at again**, on every disk, and that look is what is kept and
  compared later, as FAT and exFAT give an empty file another inode at every rename. So is a copy once its flags were
  set, which gives an empty file there another inode too. It is taken for the one that was
  renamed when its kind, size and date are those read right before the rename, and its inode too unless the file is
  empty (`is_renamed`, `executor/walk.rs`, the one rule of both executors; a folder's date is not compared, as it
  changes with its content). Anything else there, nothing, or a look that failed is never called ours: what is kept then
  is the item from before, which a later look equals only when it is that very one, so no source and no old file goes
  for another file.
  **What a swap put aside goes only when it is the item that was looked at right before the swap** (`OldItem::swapped`,
  `executor/copy/old.rs`; `replace`, `executor/transfer.rs`; `Named::Swapped`, `zones/place.rs`). Between that look and
  the swap another program may put a file at the name, or write to the one there: it was swapped out, but nobody
  answered about it, so it stays, under a visible name or, in a move within a volume, at the source's path, and its line
  says where. Tests: `crates/operations/src/executor/other_disks.rs`, `executor/walk.rs` and `zones/place/tests.rs`.
  **In a move within a volume the old file goes only while the moved one is in its place**, looked at right before the
  removal; else it stays at the source's path, with the lock it had, remembered and said. What came to the source's
  place while a question waited, told by kind, device and inode, is neither moved nor swapped in
  (`core.report.skipped.changed`), and what came to the name of an item the user answered Rename the existing about is
  not renamed but asked about itself. A swap that was done though it answered an error removes nothing: both files stay,
  the old one visible and said, and the item fails. When nobody can look whether it was done, the old one may be at its
  name or where the new one was, and so may the new one: nothing there is touched nor called an unfinished copy, and the
  line `core.report.left-either` names both places. In a move within a volume one of them is the source's path, so a
  line that named one alone could call the user's only new file the old one.
  **An item the user answered Rename the existing about may have been renamed though the disk answered an error**, as
  may an old file that gets its visible name. Both places are looked at (`became`, `executor/became.rs`, which says that
  nobody knows when nothing is seen at either, as a disk that went away shows it). Nothing takes the name then, the item
  fails without a Retry, and the existing one is remembered, so that no later item of the run takes its place, also
  after an answer for all. Its line says where it is: `core.report.kept.renamed`, or `left-either` when nobody can tell.
  In a run with a zone off the disk the look is in `DiskFiles::rename`, which answers `ZoneError::OnlySaid` for both,
  and the line names both places. Tests: `executor/other_disks/existing.rs`, `zones/tests.rs`,
  `zones/disk_files/tests.rs`.
  **An item that is written to all the time is not replaced**: each time it changed since the answer it is asked about
  again, a few times, then the item fails, and the line says that it is being written to
  (`core.report.failed.being-written`; `still_taken`, `executor/conflict.rs` and `zones/place.rs`), not that another one
  appeared. A saved list fails at the first time.
  **A lock is taken off only the item the user answered about**, told by the opened item itself right before its flags
  are set (`clear_lock_of`, `executor/conflict.rs`): another one that came to the name keeps its own. Taken off and not
  given back, as the item went away meanwhile, it is said (`core.report.failed.left-unlocked`); one written to right
  after gets it back, by its identity, and is asked about again. An old file that is no longer anywhere it was put
  cannot get its lock back, and its line says so (`core.report.kept.replaced-unknown-unlocked`); on the Mac's side of a
  run with a phone one back at its name whose lock cannot be set back is said (`failed.left-unlocked`). A lock that
  cannot be set back on the old file of a Replace that stopped, where it is put (also when the disk's executor sets
  it again at the old file's own name), is not said yet ([a known
  issue](../known-issues/operations-lock-not-set-back-is-silent.md)).
  **On a disk without a swap a Replace is three renames that never replace** (the user's decisions 7, 9 and 12 of plan
  022; `crates/operations/src/deletion/by_renames.rs`). **The way is chosen by the disk's answer**: any disk is asked
  for the swap, its folder held open over the call, and its `ENOTSUP`, that error alone, goes the three renames, asked
  again for every item. FAT, exFAT and HFS+ alone are never asked: the file system of the opened folder of the name is
  asked first (`SWAPPED_BY_RENAMES`), and the three renames follow at once, as on FAT a swap that was refused makes the
  next one of the same name hang in the kernel for good, so the second Replace of a file would never end. A disk of a
  kind nobody measured may hang so too, the user's accepted risk ([a known
  issue](../known-issues/operations-unknown-disk-may-hang-after-a-refused-swap.md)). A folder that can be written but
  not read cannot be opened: its file system is asked by its path (`statfs`), the swap is called on any other one and
  its refusal stays the answer, and on these three nothing is renamed, as the renames need the folder opened. When the
  file system cannot be told, nothing is renamed and the item fails. The old item goes aside under a free hidden name,
  `.<name>.ccold-<run>-<n>` in its folder; the new one takes the name; the old one takes the path the new one came from.
  That is what a swap leaves, so all that follows is the same. Nothing is removed on the way, but an empty file of our
  own ("No half file under a real name"). Between any two of the renames both items are whole. A rename that answered an
  error may have been done, so both its places are looked at, in the folders opened before the first one, and only what
  is seen there is followed by an act (`what_became`, `executor/became.rs`).

  | It stops | What is there | What is done |
  | --- | --- | --- |
  | before the first rename, or the first one fails | the old one at its name, the new one where it was | nothing; the item fails, Retry is offered for a copy |
  | what went aside is not the item answered about | that one aside | it gets its name back, and is asked about itself (a saved list fails) |
  | the second fails, or another program took the name | the old one aside, the new one where it was | the old one gets its name back, if that is free; else it stays aside, and the item fails without a Retry |
  | the third fails | the new one at its name, the old one aside | nothing; the item is done, and whatever is where the new one was is not touched |
  | the old one cannot be removed at the end | both | it gets a visible free name and its line, as after a swap |
  | the disk stops answering | what it wrote last | no more acts; both places of the old one are looked at again and the line names the one that holds it, both when neither look tells, or says that where it is now is not known |
  | the app or the Mac dies | the same | **nobody tells it**: the old one may be under its hidden name alone |

  An old item left aside gets a visible free name by one try, with the lock it had, and the line
  `core.report.left-aside` says where it is, the hidden path when it gets none. It is remembered once its lock is back,
  as that gives an empty file on FAT another inode, so no later item of the run takes its place. The lock goes back on
  the old item alone, wherever it lies (`lock_again`, `executor/conflict.rs`). After the app's end the name tells:
  `.ccold-` is a whole old file; `.ccpart-` is a new one, perhaps half-written, or the old one of a Replace that waited
  for the disk. The Mac's side of a run with a zone off the disk does the same (`DiskFiles::swap`,
  `ZoneError::LeftAside`; `swap_names`, `zones/place.rs`); a zone knows no run, so `<run>` is 0 in its hidden name.
  There the old file has its lock again before it could get a visible name, so a locked one keeps the hidden name, and
  is said there. **What is left:** after a rename whose end is not known the zones' side names the hidden path alone
  (`ZoneError::LeftAside` has one place), also when both places were seen without the old file, where the disk's
  executor says `core.report.kept.replaced-unknown` (`kept.replaced-unknown-unlocked` when its lock could not be set
  back); nothing is removed then, and the line points to an empty place.
  Tests: `crates/operations/src/deletion/tests/by_renames.rs`, one for each line, and whole runs in
  `executor/other_disks/replace.rs`; `zones/disk_files/tests.rs`, `zones/place/tests.rs` and `zones/tests.rs`.
  Tests of the rest: `crates/operations/tests/it/conflict.rs`, `transfer.rs` and `zones/conflict.rs`, and
  `zones/parity.rs`, which compares both executors.
  On FAT and exFAT the files of marks (`._x`) beside an item: "The files `._x` of FAT and exFAT", below.
  Where a zone can only rename onto a free name and its answers prove nothing, as a phone's (`zones/replace.rs`,
  `proof.rs`):
  - An item that does not stand alone, one of two entries that may be one file or one of two items of exactly one name,
    is never replaced nor renamed for another, whatever was answered (`stands_alone`); the incoming one is skipped with
    that reason. It is asked again right before the item's own rename. So is an item that the zone calls otherwise than
    it is listed (a number beside a name of another): its file could lie at a name that the run does not know.
  - The whole source is read and written under a hidden name before the old item is touched.
  - The old item is renamed only while it is the very one the user answered about and gives its first bytes, and those
    bytes are read under its new name before anything takes its own.
  - The old item is removed last, after the new one gave its source's first bytes under the name, and only when it is
    still the file the user answered about, of the same size and date; any other, and one that stays, gets a visible
    name and is said.
  - A name is given back only to the item that had it, told by its id, and is the very name it had; an act that nobody
    answered is never repeated.
  - **No file lands on a name that may hide another** (`zones/shut.rs`). A phone's disk may have it otherwise than its
    list, and it replaces in silence. So both names of a rename that was sent and not proved are shut for the rest of
    the run, with all below them, in each case and form the zone takes for one name (`ZoneFiles::path_key`). Every way
    to a name asks it before its first act: a file, a folder, a number, Rename the existing.
  - **Nothing is merged into a folder that does not stand alone** (`stands_alone`, the rule for a file that would be
    replaced), in a copy and a move, whatever way the items go: one that another entry of its folder may be too, in
    another case or of exactly its name, and one listed under a number. On the disk the two may be one folder, so a file
    that only the other entry lists would be replaced in silence, and a file would have two paths in a run. The incoming
    folder is left out whole, with a line of its own (`core.report.skipped.one-folder` or
    `core.report.skipped.not-its-name-folder`). As the destination a folder with a double is refused before the question
    ("A folder that has a double gets nothing", below). One that is only listed under a number, with no other entry of
    its name, takes what is put into it, by the one path that was confirmed. Tests: `names_in_doubt.rs`,
    `move_within.rs`.

  Tests: `crates/operations/tests/it/zones/replace.rs` and `to_phone.rs`, and by every request that came,
  `crates/e2e/tests/it/phones/copy_to.rs`.
  Where a zone cannot rename at all (`zones/direct.rs`) the new file can have no other name than its real one, so the
  old one has to go first. That is **a question of its own** (`delete_first`, `RunPolicies`): it comes after a Replace,
  also after one for all, names both items and says where the only copy is if the copy stops; Skip is its default, no
  setting skips it, and only its own "for all" is reused, never the answer to a conflict or to a protected item. Rename
  the existing is not offered there. An item that does not stand alone is skipped before that question. After "Delete
  the old one" nothing is deleted until
  - the source is still the item that was planned and gave its first bytes, which the copy goes on from;
  - the zone takes a file of that size and has the room for it, the old one's counted. Where it does not say how much is
    free, only a file that is no larger than the old one goes on (`free-space-unknown`);
  - the old one was looked at again: the very one the user answered about, unchanged and alone.

  A delete that nobody answered is said as unknown and nothing is written; one that is called done while the item is
  listed on writes nothing either (`core.report.failed.still-listed`). Once an old file went and its new one was not
  written, or is listed on, no answer "for all" is kept or offered any more: each further delete of the run is asked on
  its own, as the phone may take no file at all. From the delete on the source is the only copy. An item that ends
  without its new file has a line that says that the old one was deleted (`core.report.deleted-first`), beside the one
  of the cause, whatever ended it, a Skip and a cancel too; it is never called skipped, as that means that nothing was
  touched. Tests: `crates/operations/tests/it/zones/delete_first.rs`.

## Never follow a link out

- **Rule:** an operation acts on a symbolic link or a Finder alias as on itself — it copies, moves or deletes the link,
  never what it points to — unless the user asked for the target. A recursive operation never descends through a link,
  so it never reaches outside the folder the user chose.
- **Why:** a link can point anywhere, and a delete that follows it removes files the user never selected.
- **Enforced by:** the delete: the plan reads each item with `symlink_metadata` and its walk never descends through
  a link; the deletion point removes a link as itself (`unlinkat` on its folder opened `O_NOFOLLOW`). A FIFO, a
  socket or a device is never opened (`core.report.failed.special`). Links copied as links: the copy's and the
  move's plan (`crates/operations/src/executor/plan.rs`) reads each source with `symlink_metadata` and walks without
  following a link, so a link is planned as itself (its target is never read) and a special file is a `Refused` line
  before the question; a typed destination is admitted by the reach, which refuses a link on its way. The copy's acts
  copy a link as a link (`readlinkat`, `symlinkat`, its dates set on the link itself), every path admitted again right
  before its act. A move within one volume renames a link as itself; across volumes it is copied as a link and the
  link itself removed.
  Sizing, counting and the breakdown never follow a link either: the walk (`crates/engine/src/walk.rs`) counts a link
  as itself and never lists it, tested by `a_link_to_a_folder_is_counted_as_itself_and_never_followed`. A selection
  list is read with `O_NOFOLLOW` (`crates/system/src/content.rs`), so a link is refused, never read through.

## Never into the source itself

- **Rule:** a copy or a move never writes into one of its own sources: a destination that is a source or lies inside
  one refuses the run before anything is asked or written, and a copy into the folder its items are already in is
  refused (a copy under a new name is the way).
- **Why:** a folder copied into itself grows while it is read, without end, and fills the disk.
- **Enforced by:** the copy's and the move's plan (`crates/operations/src/executor/plan.rs`): the destination and
  each source's folder are made canonical and compared by whole components; the run ends `Refused` with
  `core.operation.refused.into-itself` or `core.operation.refused.same-folder` before the question. A move into the
  folder it is already in plans nothing and ends done.

## Never into another disk

- **Rule:** a volume mounted at a folder inside the items of an operation is none of theirs: a copy, a move and a
  permanent delete never enter it, never remove it and never merge anything into one at the destination; each such
  folder is one line, `core.report.refused.mount-point`.
- **Why:** a disk image or a share mounted inside a user's folder is another disk; a delete of the folder would remove
  its files, and a move across volumes would remove them after copying them, though the user never chose them.
- **Enforced by:** the walk (`crates/operations/src/executor/walk.rs`, `walk`) asks the port `Volumes` of each folder,
  the item itself too, against the device of the folder it is in (`is_mounted_at`; `LocalVolumes` answers `false` at
  once on one device, else `statfs` of the folder names the mount point of its volume, held by device and inode, so a
  folder the system joins to its sealed volume is none, and what cannot be told is one). Such a folder is listed as
  `FoundKind::Mounted` and nothing of it is read; `look` never answers so. A folder is listed through a descriptor of
  it (`listed_as`), opened without following a link and checked by `fstat` of that very descriptor to be the folder
  looked at: one that another took the place of since, as a volume mounted between the look and the listing, is
  `Mounted` too. The plan of a copy or a move leaves it out (a top item that a move within a volume does not walk too),
  and the folders above it stay after a move, as they are not empty. A permanent delete keeps it and the folders above
  it, and refuses an item that is one before its question, also after the Trash could not take it; to the Trash an
  item goes unwalked, as before, and macOS moves it or refuses. An existing folder at the destination that is one takes
  nothing: the plan (`with_existing`), the act of a copy (`resolve`) and of a move within a volume (`move_item`,
  `merge`) leave the item and all in it out. The zones' executor does the same on a side that is the disk
  (`Side::is_mounted_at`; off the disk there is none), and lists a folder of the disk through `listed_as` too
  (`DiskFiles::children`: another folder there is `Changed`). A removal never crosses a device, whatever the walk met:
  a permanent delete (`remove_tree`) removes no entry on another device than its item's folder (or when that folder
  cannot be read), one line `core.report.refused.mount-point` for the first of such a branch, its folders kept; a move
  across volumes removes no source on another device than its top item's folder (`settle`), each with that line; and
  so does a move from the disk to another zone (`Moving::on_its_disk`, by the same rule `crosses`), the folders above
  kept. Tested in `executor/other_disks/mounted.rs`, `walk.rs`, `delete.rs`, `copy/settle/tests.rs`, `zones/tests.rs`,
  `zones/disk_files/tests.rs` and `zones/transfer/tests.rs`.
- **What is left, each on the safe side:**
  - a mount point met while acting (`resolve` in `copy.rs`, `move_item` in `transfer.rs`) is a `Skipped` line, one met
    by the plan, a merge or a removal a `Refused` one, with the same words: two kinds for one cause, by when it was
    seen;
  - a folder replaced by an ordinary one between the look and the listing is told with the mount-point words (the
    disk's executor) or ends the zones' plan as unread;
  - a top item that is itself a folder the system joins to its sealed volume (`/Applications`, `/Users`) is refused by
    the removal rule, as its folder is on the system's volume, though the walk calls it no mount point;
  - the mount point that `statfs` names is the path at the time of the mount: after a folder above it was renamed it
    may name another item, and the folder is then entered (a removal still never crosses the device);
  - a child of a volume mounted after its folder was opened is still walked and read; its removal is refused.
- **The engine's walk:** the size of a folder, its count and the space breakdown stop at a volume mounted inside the
  folder too: the engine's walk counts a folder at which another volume is mounted (the local source's mark, by the
  same rule as above) as one folder and never lists it
  ([fixed](../known-issues/fixed/engine-sizing-walks-into-mounted-volumes.md)).
- **Rule:** when the disk that is written to goes, or another one comes at its path, nothing more is written there: the
  folder left at its mount point is the Mac's own, and a disk that came in its place is not the one the user chose.
- **Enforced by:** the disk's executor keeps the disk of the folder it writes into (`Run.device`, a `SameDisk`: of the
  plan that was confirmed, of a new folder or file, a saved list and a rename the one read before their question): its
  device and the epoch the disks' table gives the volume on it (`Volumes::epoch`, from `MacDisks` in memory, another
  number at each mount). macOS gives a device number again to the next disk, mounted at the same path too (a stick with
  the default label put in the same port), so the number alone does not tell it. Right before each new name is made it
  asks the port `Volumes` for the device of the folder and that device's epoch (`Run::still_on_the_disk`, by
  `SameDisk::holds`; `LocalVolumes::device` is an `lstat`, never through a link; the epoch is read from memory, no
  call to the system): another device, another epoch, or an epoch where there was none or none where there was one is
  another disk. Where the table lists no volume on the device (the startup disk's data, a hidden mount, tests without
  disks) the device alone tells it, as before. What a run keeps of a volume (its `._` files, its read-only flag) is
  kept by the device and the epoch together. Each act: a temporary file, a folder, a new folder or file, each
  exclusive rename and swap of a new name, an append. The file an append opens is written to only while it is on the
  device it was looked at on right before the folder's device was asked (`DataTarget::Append`, compared with the `fstat`
  of the opened file; another one is `CopyError::Gone`). Another device, or none, ends the run as a cancel does: what
  waits is settled or kept, each with its line, then `Failed` with `core.operation.zone-gone` and the report. The way
  back after a failure is not asked (the removal of a temporary file, the settle, the old item put away or left aside):
  each looks at its item itself, whose device is part of what it compares, so a copy on a disk that went is not there
  and its source stays. A move's source that is no longer there counts as moved only while its folder is on the disk
  (device and epoch) it was on as its copy began (`taken_away`, `executor/transfer.rs`); on another disk, or when that
  disk was not known, it is not counted, and its line says that its disk went away and the original stays on it
  (`core.report.kept.source-disk-gone`), and an old file that hides on a disk that went is said at its hidden path
  (`core.report.kept.replaced`). A run reads the epoch before the facts of a volume (`SameDisk::read`), so facts are
  never paired with a later mount. A volume renamed during a run is mounted at another path, so it is another disk too,
  and the run ends `core.operation.zone-gone`. A folder the run made gets its metadata only while it is the one made
  (device and inode); another one at its path gets none, and a line says that the copy is without it. The zones'
  `DiskFiles` reads the device of its folder and its epoch when it is made for it and answers `ZoneError::Gone` to a new
  file, a new folder, a rename or a swap in a folder on another disk by the same rule, or one that cannot be read; the
  run ends so. An eject, an unmount and a mount go to the zone of the epoch the engine accepted them on (`Zones::act`):
  the list the disks act by must still have that disk with that epoch, else `Gone`.
- **The instant that is left:** the look and the act are two calls by a path. A disk that goes between them leaves the
  file of that one act in a folder of the Mac's own, under a hidden name (a temporary file) or its new name; nothing of
  the user's is replaced by it, and the next act ends the run. An append checks the device seen at the look against the
  one of the file it opened; only a flip to another disk and back between the look and the open is left. The epoch is
  what the disks' table knows: a stick pulled and another one put at the same path, with the same device number,
  before macOS's notice of the first reached the table (a few milliseconds) is taken for the first. Tested in
  `executor/other_disks/went.rs`, `zones/disk_files/tests.rs` and `zones/tests.rs`.

## The files `._x` of FAT and exFAT

- **Rule:** on a disk that keeps the marks of `x` in a file `._x` beside it, a `._x` beside its `x` goes with `x`, and
  one that holds no marks is a file of its own, whatever its name, never removed with an `x` of ours. A `._x` that lies
  alone stops nothing: an item `x` is made, renamed, copied or moved beside it as in Finder, and macOS removes it or
  takes it for the marks of `x` (the user's decision 13 of plan 022, which overrules decision 10; [a known
  issue](../known-issues/operations-lone-sidecar-is-lost-on-fat-and-exfat.md), parked).
- **Why:** macOS takes a `._x` without its `x` for a leftover and removes it in silence once anything named `x` is made
  there, by a new file, a new folder or a rename; and it removes or replaces a `._x` together with its `x`, marks or
  not. Measured on disk images of FAT and exFAT (plan 022, "Measured first"); HFS+ and APFS keep it. Refusing `x` for a
  `._x` the user never sees was not accepted (06/03).
- **Enforced by:** `crates/operations/src/sidecar.rs`, in both executors.
  - **Which disks**: those that do not say that they keep extended attributes themselves (`VolumeFacts::sidecars`), FAT
    and exFAT, and a network volume that may not say it. One rule, `has_sidecars` in
    `crates/system/src/local_volumes.rs`, answers `facts` and the cheaper `Volumes::sidecars` both, asked once per
    device in a run and in a `DiskFiles`, never with the free space; the device and the answer come from one look at the
    folder, by its path where it can be written in but not read. A volume that cannot be read, or that says nothing of
    it, is taken as one that has them, so the looks are made.
  - **An item `._x` is not written beside its `x`**, there or coming in the same run, as it would turn into the marks
    of `x` (`core.report.skipped.sidecar`, before any question, a merged child too; a move keeps its source). Before a
    name `._x` is made, `x` is looked for in the folder opened for the act (`sidecar::clash`; inside `rename_new`,
    before its exclusive rename and again inside its way round); a rename, a new folder and a new file ask the name
    again with those words. An old item given back the name it held a moment ago is looked at for nothing. A hidden
    name of ours (`.ccpart-`, `.ccold-`) is not looked for.
  - **One with marks** (its first bytes are `00 05 16 07`) beside its `x` goes with `x`: a walk, a merge and the items
    of a run leave it out. A delete that took it as a part of `x` keeps it whenever `x` stays, a cancel aside, and says
    so (`core.report.kept.marks`).
  - **One without marks** is a file of the user's that only has such a name: it is copied, moved and deleted as an item
    of its own, before its `x`; moved within the volume it comes after its `x`, which takes it along whole, and one that
    went so is moved, with no line. Where `x` itself would be removed or replaced (a permanent delete, a Replace, the
    source of a move to another volume or of a merge, in both executors) while such a `._x` is beside it, `x` is left
    alone with `core.report.failed.beside-sidecar`, as macOS would remove `._x` with it; a folder is looked at before
    anything in it goes. The Trash and a move within the volume carry it along whole.
  - **Our own marks**: the marks that macOS gives a hidden file of ours are removed by us only when a file of marks,
    which has none of its own, takes that file's name or gives it its own, and only when they hold marks
    (`by_name.rs`): else they would be left as `._._x`. One whose removal fails stays with no line, as the deletion
    point answers for the rename alone (a comment in `by_name.rs` says so).
  - **A folder that holds `._` files alone**: macOS removes it together with them, whatever they hold, on every disk.
    So `remove` lists a folder first and never removes one in which anything is left (`RemoveError::NotEmpty`); a moved
    folder's source that stays so says `core.report.kept.new-items`, and one that holds what the plan left out stays for
    that entry, whose line says why.
    Why the listing matters: when a folder is not empty, macOS's own removal of a folder looks into it and, when it
    holds `._` names alone, deletes them itself and removes the folder: a user's lone `._x` there would be lost. On FAT
    and exFAT that clean-up once hung in the kernel for good (an `rm -rf` of the image tests of plan 022, never the
    app), so the app never takes that path on any disk: no folder is removed while it holds anything.

  Tests: `executor/other_disks/sidecars.rs`, `sidecar.rs`, `deletion/tests.rs`, `zones/disk_files/tests.rs`,
  `zones/tests.rs`; on images by hand (plan 022, its conclusions).
- **What is left:**
  - a `._x` that lies alone may be lost when an item of its name is made, as with Finder (the user's decision);
  - the look and the act are two calls: an `x` that another program makes in that instant takes our `._x` for its
    marks, as it would with any program;
  - one without marks goes with its `x` when the user deletes or moves `x` alone with another program: macOS removes it
    or carries it along, not we;
  - ours are told by the name alone, so the marks of a file of the user's named exactly as a hidden name of ours
    (`.x.ccpart-1-1`) may be taken for ours around a rename;
  - a new folder `._d` on FAT is given marks of its own by macOS, `._._d`, which stays beside it.

## One single deletion point

- **Rule:** nothing in the code removes a file or a folder except one single deletion point, in the crate of the file
  operations; every delete, permanent or as part of an overwrite, goes through it.
- **Why:** one place to check, test and audit; a stray removal elsewhere could delete the user's files.
- **Enforced by (now):** the single deletion point is `crates/operations/src/deletion.rs`, the only code that
  removes, replaces or renames onto a name; each of its functions takes `Admitted` paths (the reach's token): the
  exclusive rename (`rename_new`, never replacing, through which the sandbox's Trash renames), the atomic swap of a
  Replace (`swap`, `RENAME_SWAP`; never called when the opened folder is on `msdos`, `exfat` or `hfs`
  (`SWAPPED_BY_RENAMES`), and after its `ENOTSUP` on any other: there it is three times `rename_new`, by
  `deletion/by_renames.rs`, with no call of its own), the change of case of a rename (`rename_case`, only onto the same
  device and inode, read back and, where the disk kept the old case, twice `rename_new` by `deletion/by_case.rs`), the
  removal of one entry (`remove`: a file, a link or an empty folder) and the one call of the `Trash` port (`trash`). **A
  plain rename onto a name** (`rename_plainly`) is the ninth call. Only `rename_new` reaches it, by
  `crates/operations/src/deletion/by_name.rs`: when the exclusive rename answered `ENOTSUP`, on any file system (the
  disk's answer chooses the way, never its name: decision 12 of plan 022). Every other error fails as before. It goes
  by the two folders that were opened right after that answer, never by a path, and only when the folder of the new
  name is on the device of the item, so a disk that went meanwhile is never a folder of the Mac's own. What comes
  before it: "No half file under a real name". On the
  files of a zone off the disk it has four functions more, each on `ZoneAdmitted` (the token of one zone and one item,
  or one new path, that only `ZoneReach` hands out): `remove_in_zone` (a file, or a folder the zone finds empty right
  before), `rename_in_zone` (a free name in the item's own folder), `move_in_zone` (into a folder under its own name)
  and `swap_in_zone`. Each checks its tokens first and calls nothing when they are of two zones, of the wrong sort or
  name another folder or another name (`Failed`, `wrong-token`); that the item is still itself is the zone's own
  check, inside the act. The `ZoneExecutor` (`crates/operations/src/zones/`) calls all four. While the user has the
  debug journal on, every call of the deletion point on the disk is written to it with its answer (an errno, or the
  kind of a failure) and its admitted paths, and nothing else of the file: never its contents, a size or another name
  (`crates/operations/src/steps.rs`). The journal is told beside each call, never changes what is done or its order
  and removes nothing; a caller outside a run (the sandbox's Trash, the writing probe) passes `RunTrace::off()`. Clippy
  `disallowed-methods` in `clippy.toml` forbids everywhere else
  `std::fs::{remove_file, remove_dir, remove_dir_all, rename, copy}`,
  `rustix::fs::{unlink, unlinkat, rmdir, rename, renameat, renameat_with}`,
  `libc::{unlink, unlinkat, rmdir, rename, renameat, renamex_np, renameatx_np, copyfile, fcopyfile}`,
  `tempfile`'s `NamedTempFile::persist` and `TempPath::persist` (they rename over a name) and `NSFileManager`'s
  `removeItemAtURL_error`, `removeItemAtPath_error`, `trashItemAtURL_resultingItemURL_error`,
  `moveItemAtURL_toURL_error` and `replaceItemAtURL_withItemAtURL_backupItemName_options_resultingItemURL_error`; and,
  for the files of a zone off the disk, the port's own `commander_core::ZoneFiles::{remove, rename, move_to, swap}` and
  the three requests behind them on a phone, `commander_mtp::acts::{delete_object, set_file_name, move_object}`; and the
  two that make an object there, `commander_mtp::acts::{announce, send_object}`, as a phone puts a new file over another
  case of its name in silence; and the three that write into one,
  `commander_mtp::acts::{begin_edit, send_part, end_edit}`, as an edit changes whatever its handle means.
  Only the files of an allowlist may silence the ban with a reasoned `#[expect(clippy::disallowed_methods, ...)]`:
  `deletion.rs` (five calls on the disk, the plain rename the fifth since plan 022, and four on a zone: nine), the one
  Trash call of `crates/macos/src/trash.rs`, the ACL copy of `crates/macos/src/ffi.rs` (`fcopyfile` with `COPYFILE_ACL`
  only), `FixtureTree::rename` of the tests (`crates/testing/src/fixture_tree.rs`), the tests' own four calls on a zone
  (`crates/testing/src/zone_acts.rs`), the files of a phone behind that port (`crates/mtp/src/files.rs`, three calls,
  each right after its checks, `crates/mtp/src/files/writing.rs`, the two that make an object, and
  `crates/mtp/src/files/within.rs`, the three that write into the one just made), the writing probe
  (`crates/mtp/src/probe/writing.rs`, three calls, each right after its fence), the writing probe of the disks
  (`crates/operations/src/volume_probe/ground.rs`, its one raw rename, a row of 1 compiled in a release build's tests
  alone), the unmount and the mount of `crates/macos/src/ffi/acts.rs` (two; the thirteen bans on unmounting, ejecting
  and mounting: "Ejecting a disk"), a broken file of the store moved aside (the settings, the session) and the atomic
  write, both in the app's own data folder (`crates/store/src/aside.rs`, `crates/store/src/atomic.rs`), the journal's
  rotation, one more of the app's own files of the data folder (`crates/store/src/journal/rotate.rs`, one call: only a
  `NNNNNN.jsonl` regular file of the journal's folder, looked at without following it, never a link or a folder), the
  removal of the socket an agent connects to (`app/tauri/src/control/socket.rs`, one call: only a socket of this user at
  our own place, looked at without following it; anything else there stays), and the app's one lookup of the home folder
  (`app/tauri/src/lib.rs`). `scripts/check-crate-deps.ts` fails on such an `#[expect]` anywhere else, and
  anywhere on an `#[allow]` of the lint or an `allow`/`expect` of a group that holds it (`clippy::all`, `clippy::style`,
  `warnings`), inside `cfg_attr` too; when `clippy.toml` no longer names one of the four calls on a zone or of the eight
  on a phone; and, as a lint cannot see the same request sent by hand, on every request that changes a phone (by
  `Op::changes`, `crates/mtp/src/codes.rs`) sent or only mentioned outside `crates/mtp/src/acts.rs`, so that none is
  handed on in a variable either. The tests and the few sources that only speak of them may mention them
  (`abilities.rs`, the probe). The writing probe and the session's own tests may send those that make or write an
  object, never the three. A `NamedTempFile` that removes its own temporary file when dropped removes no user file: only
  the store uses it, in the app's own data folder. The list file of a user command's selection (`selection.txt`,
  `crates/store/src/selection_list.rs`) is overwritten by the store's atomic write and emptied the same way after the
  run, never removed, so the single deletion point stays the only code that removes a file.
  **A path of a zone off the disk** (a phone's `/DCIM/a.jpg`) never reaches the disk's executor, which would take it for
  the Mac's: one function of the engine chooses the port of an operation by the zones it names (`run_on`,
  `crates/engine/src/operations.rs`), an operation with an unknown zone is refused, and
  `no_operation_that_names_a_phone_reaches_the_disks_port` tries every operation with a phone on every side.
  **The writing probe** (`crates/mtp/src/probe/writing.rs`) deletes on a phone outside the deletion point: a
  measurement run by hand with the user's go-ahead, never in a development build and never in the app. It deletes only
  the objects it made in the same session, by their handles, each asked about right before and a folder only when the
  phone lists nothing in it (`probe/fence.rs`); held by that fence and its tests, its three calls counted by the guard.
  **The writing probe of the disks** (`crates/operations/src/volume_probe/ground.rs`) renames outside the deletion
  point: it has to say what the disk itself answers, which a function that may learn a way round could not. It is a
  measurement run by hand, in a release build's tests alone, never in the app. It takes only an empty folder on another
  disk than the Mac's own (`volume_probe/fence.rs`) and makes one folder of its own there; every name is one plain part
  below that folder's descriptor, and before a name is made, renamed or removed the folder's path still has to lead to
  that very folder on the same device. It removes only names it gave, through `deletion::remove`; anything else stays,
  is counted, and fails the run.
  **Not covered yet:** calls that truncate an existing file (`std::fs::write`, `File::create`, `File::set_len`,
  `OpenOptions::truncate`, `rustix::fs::ftruncate`) stay unbanned: the tests and the app's own files use them widely.
  The executor writes a user's file only under a new temporary name, created exclusively (see "No half file under a
  real name"), and review checks it. An async file system crate is held by review too.

## On a phone

- **Rule:** an item of a phone is deleted, renamed or moved only right after the phone itself said, in the same turn,
  that it is still the item that was looked at. A folder is deleted only when the phone has just listed nothing in it.
  Nothing is renamed or moved onto a name that is there, in whatever case or form of its accents. An act is sent once;
  one whose end is not known is never called "not done".
- **Why:** a phone deletes a folder with all that is in it, and "empty" is what the phone lists: a file that it does not
  list would go with an emptied folder. It replaces another case of a name in silence. A handle is a number: after a
  replug it may be another file. And other programs on the phone work at the same time.
- **Enforced by:** `PhoneFiles` (`crates/mtp/src/files.rs`), the only caller of `crates/mtp/src/acts.rs`. The last
  question before each request, with nothing between the two:
  - **a delete**: the item's info (its name, folder, kind and, of a file, size and date), and of whatever the item, the
    phone or an earlier listing calls a folder the list of its handles. Any number in it keeps the folder; a list that
    is refused, or whose count and bytes disagree, is no empty folder;
  - **a rename**: the item's info, then the names of its folder;
  - **a move**: the item's info, the info of the folder it goes to, then the names there. To another storage nothing is
    sent;
  - before a delete the same is asked again when an event named the item or, of a folder, anything at all meanwhile;
    beside events without an end nothing is deleted;
  - before a rename and a move, what an event named since it was looked at is asked again, the names too; only a true
    difference refuses the act, and beside events without an end nothing is sent. On a phone that tells no change the
    item's info is asked once more after the names.

  An item is the one the panel showed: a phone finds a name in any case and form, so one found under another path is
  skipped in the plan of a rename, a move and a delete (`as_shown`, `zones/plan.rs`), and no question names it.

  The names are those the phone gave in this run and this session. They are read anew when the handles are others, when
  an event named the folder or something in it, and before every act on a phone that tells no change. An item of an
  earlier connection is refused before anything is asked. After a rename and a move the item is asked for again. Tests:
  `crates/mtp/tests/it/files/acts.rs`, each by the whole list of what was asked, and
  `crates/mtp/src/zones/keeper/tests/acts.rs`.
- **The debug journal**: while the user has it on, each request that changes a phone (a write, a new folder, a rename,
  a move, a removal, a copy within the phone) is written to it beside the request, with its answer in the journal's
  words (a kind of error in kebab case, never a message), the paths of the run's own items, the way the run took and
  why, and whether the first bytes read under the item's name were the same: never a byte of a file, a size or another
  name (`crates/operations/src/steps.rs`, `crates/operations/src/zones/`). The reads are not written. The journal never
  changes what is done or its order. Test: `crates/operations/src/zones/tests/traced.rs`.
- **A new file and a new folder** (`crates/mtp/src/files/writing.rs`) are announced right after the phone gave the names
  of the folder and none of them is this one, in whatever case or form of its accents: the phone would replace that file
  in silence. No byte follows an answer that names another storage, another folder or a handle that is known already. An
  entry of the folder whose name the phone does not say is passed over there: it may be another case of the name, but
  one dead entry would stop every write into its folder.
- **A part of ours** that a stopped send left is deleted only by its handle and only in the same session; a name proves
  nothing. It is handed to the deletion point only when the phone, asked for it anew, shows the name, the folder and the
  kind that were sent, no more bytes than were handed over, and the same first bytes (at most 64 KiB): an app may have
  written a file of that very name, and on a storage that ignores case the entry may stand for an old one. Right before
  its delete every name of the folder is read again; when another entry is one name with it, it stays, and also when the
  folder lists anything whose name is not known (no name, a refused info, an info that names another folder). So from a
  folder where the phone always lists such an entry no part of ours is ever removed. What is not surely ours is left and
  named in the report. Tests: `crates/mtp/tests/it/files/writing.rs` and `writing/left.rs`.
- **A copy within the phone** (`crates/mtp/src/files/within.rs`) makes an empty file as above, then opens it for editing
  and writes it block by block, each block read and written in one turn. An edit changes whatever its handle means, so:
  - it is begun only right after the phone said, in the same turn, that the source is still itself (an entry that stood
    for its file would have emptied it) and that the new handle, which nobody had in this session, is an empty file
    under the name and in the folder that were sent. The source is never opened for editing. An empty file needs no
    edit;
  - between two blocks an app may put a file of its own there, so when an event named the new file, or the phone tells
    no change, it is asked about once more right before the next block. It must be as long as what was handed over, or
    empty, as a phone may say the old size until the edit ends. So on such a phone an app's file that took its place is
    not told by its size there;
  - a copy is called whole only when the phone says its whole size after the edit and the source is still the one that
    was looked at, by its size and its date: one that shrank, or has another size or date by then, gives no copy. A
    date holds whole seconds, so a source written again within its second, as long as before, is not seen;
  - a stop ends the edit first, once, whatever the user wants by then, and then asks what is there. What is handed back
    as ours follows the rule of a part of ours, above. When the phone is lost, or is opened anew, nothing is sent any
    more: the edit ended with its session, and the part is named in the report.

  Tests: `crates/mtp/tests/it/files/within.rs`, among them every way to fail at every request.
- **A delete of a tree** (`crates/operations/src/zones/delete.rs`) sends one request for each entry, children first, so
  each folder is found empty in the turn that deletes it. An act whose answer did not come is said as unknown
  (`core.report.unknown`), is never sent again, and ends the run with the rest as it was. A phone may call a
  delete done and list the entry on, as it does with another entry of a file that is gone. So after the last entry the
  folder of the chosen items is listed once, for all of them that were answered as done: one that is still there is said
  as unknown and is not counted, and the run ends as it would. What lies inside a chosen folder is not looked for:
  listed on, it keeps the folder. A cancel leaves this look out, and so does a run that ends before its last entry; the
  items then count by the answers. A phone lost in the look ends the run by that word, the items answered as done still
  counted; when the folder cannot be listed for another reason, a line says so (`core.report.not-looked-again`).
  After a replug between the last delete and the look every id is another, so the look proves nothing: the items then
  count by the answers too, and no line says it.
- **A new folder and a new, empty file** (`crates/operations/src/zones/make.rs`) get their real name at once. A folder
  that the phone put elsewhere, or shows otherwise than it was sent, is never deleted: the report names where it may be
  (`core.report.left-unfinished`). Of an empty file that stopped, only what the write handed back as ours is removed,
  once; else it is named the same way. Tests: `crates/operations/tests/it/zones/make.rs`.
- **A rename** (`crates/operations/src/zones/rename.rs`) is one request, on the very item the question was about: one
  that the phone has under another path than the panel shows, or with another id, size or date by then, is skipped (of a
  folder the date is not compared, as it changes with its content). Whether the name is free the phone's names say right
  before it, so another case or another form of another item's name is asked again and that item keeps its bytes; a
  change of case of the item itself passes. The item counts as renamed only once its first bytes, of a folder those of a
  file in it, were read under the new name: a phone may change its list alone, and the next file of the old name would
  replace the item in silence. One that cannot be read before either is not renamed at all; one that cannot be read
  there is given its old name back, once, and read again. After a rename that was not proved the run has failed, and no
  summary says "Renamed."; the item is said with both names it may have (`core.report.one-of-two`), and the act is never
  sent again. A zone that cannot rename refuses before the question (`core.operation.refused.no-rename`): no copy and
  delete ever stands for a rename. An item that may have been one file with another entry is said after its rename
  (`core.report.one-file-taken`). Tests: `crates/operations/tests/it/zones/rename.rs`,
  `crates/e2e/tests/it/phones/in_place.rs`.
- **A folder that has a double gets nothing** (`stands_apart`, `crates/operations/src/zones/plan.rs`): when another
  entry beside the destination, or beside a folder above it, has the same name in another case or exactly the same name,
  the two may be one folder on the phone's disk. A name that only the other entry lists looks free then, and a new file
  of that name would replace it in silence. So a copy, a move, a rename, a new folder, a new file, a copy under a new
  name and a saved list are refused before their question (`core.operation.refused.doubled-folder`), by every route, and
  the words say to put it right on the phone. The folder, and those above it, are asked once more right after the last
  answer and before the first act (`folder_again`), as a question may wait for hours; a saved list asks after its own
  question. A folder that cannot be looked at then refuses the whole run. Of what comes during the run a double is seen
  where the run looks at the folder anyway: when a name is asked again, when the names for a number are read, and when a
  folder is merged into. Where an item first gets a name in its own folder, to be kept beside another or as it is listed
  under a number, that folder is asked the same, and the item fails. Items may leave such a folder. Between these looks
  a double is not seen. Tests: `crates/operations/tests/it/zones/doubled_folder.rs`,
  `crates/e2e/tests/it/phones/moves/within.rs`.
- **A copy to a phone** (`crates/operations/src/zones/`), each act right after its check, in this order:

  | The phone      | A Replace                                                                                                      |
  | -------------- | -------------------------------------------------------------------------------------------------------------- |
  | renames        | the new one sent under a hidden name, its size read back; the old one read, renamed, read again; the new one renamed, read under the name; the old one deleted |
  | cannot rename  | its own question; the source's first bytes read, the room asked; the old one deleted; the new one sent under the name, its size read back |

  A folder that the phone puts elsewhere, or does not show as it was sent, is named and gets
  nothing. Tests: `crates/e2e/tests/it/phones/copy_to.rs`, the order by the whole list of what was asked.
- **A saved list** (`crates/operations/src/zones/write.rs`) has its text in memory alone. On a phone that renames it is
  written under a hidden name, read back to its last byte, and takes its name as every file does; a Replace keeps the
  old list until the new one was read under the name. On a phone that cannot rename it never replaces: neither Replace
  nor Rename the existing is offered, and only a free name is written. A folder at the name refuses the run. Tests:
  `crates/operations/tests/it/zones/write_text.rs`.
- **A move within one storage** (`crates/operations/src/zones/within.rs`) is one request, and no byte is copied: the
  item that moves is the only one there is. A folder goes whole, and is not walked.
  - The source gives its first bytes, of a folder those of a file in it, before anything is touched for it, also when
    its new name is free. So an entry without its file never costs the one that has one, and does not move either.
  - After the move the item is read in its new place, always, and gives there what it gave before. A folder that held no
    file but listed something has to list something there: one that moved in the list alone may list nothing, as the
    phone finds no such folder on its disk. Only then it counts, the old file of a Replace goes and a merged folder
    goes.
  - A Replace on a phone that renames puts the old file to a hidden name and reads it there, then moves, then removes
    the old one. A refused move gives the old one its name back. After a move that was not proved the old one gets a
    visible name, never its own, as the moved one may lie there. Where a phone cannot rename, the old one goes first, by
    the question of its own; from then on the source is whole in its folder until the move, and every end says what
    went.
  - Keep both gives the source a number that is free in both folders, in its own folder first, and takes it back when
    the move is refused. A phone that cannot rename copies the source within itself under that number, reads the copy
    there, then removes the source; one that cannot copy within itself either leaves both as they are. A source listed
    under a number that is not its name gets its listed name first, as the phone would move it under the other one's; a
    phone that cannot rename does not move it.
  - A move that nobody answered, or that was called done and is not read in its new place, is said with both places
    (`core.report.one-of-two`), is never sent again and offers no Retry. Both names are shut for the rest of the run.
  - Two folders of one name are merged item by item. The emptied one is deleted only when each item in it was moved and
    read in its new place: one that moved in the list alone lies in it still, unlisted, and would go with it. It stays
    too, with a line, when it lists something by then, or when another entry of its folder may be the same folder
    (`core.report.kept.one-folder`): what is listed in that one alone would go too.

  What each stop leaves ("the old one" is the file that had the name):

  | What happens                       | The source                    | The old one                                        |
  | ---------------------------------- | ----------------------------- | -------------------------------------------------- |
  | it cannot be read, or changed      | where it was                  | as it was                                          |
  | the move is refused                | where it was                  | its name back; deleted where nothing is renamed    |
  | the phone is lost before the move  | where it was                  | at its hidden name, both named; deleted where nothing is renamed |
  | the move has no answer, or no proof | at one of two places, both said | hidden or visible, named; deleted where nothing is renamed |
  | the old one's removal is refused   | in its new place, counted     | at a visible name, said                            |

  Tests: `crates/operations/tests/it/zones/move_within.rs`, where `move_within/sweep.rs` makes every call of every way
  to move fail in every way, and `crates/e2e/tests/it/phones/moves/within.rs`.
- **A copy within a phone, and a move that is one** (`zones/bytes.rs`, `copy.rs`, `transfer.rs`), in one storage where
  the phone moves nothing itself, or between its storages. No byte passes through the app.
  - The source gives its first bytes before anything is made or touched for it, so an entry without its file never costs
    an old file. Then the phone copies it, under a hidden name or, where nothing is renamed, under the real one, and
    from there every check is that of a copy to a phone: the size, with the verify both files read back over the cable,
    the source once more, and the first bytes read under the real name before the file counts.
  - The source of a move goes last, as in a move between two devices: the copy is read in its place once more, the
    source is still the one that was copied. The date is lost, which is said before and by a line for each file: in the
    question of a copy and of a move, of a copy under a new name, of a move into a new folder, and, for Keep both on a
    phone that moves and cannot rename, in that of the move. Such a move offers the verify too, as a byte may be copied.
  - An emptied folder that another entry of its folder may be too stays (`core.report.kept.one-folder`), here, in a move
    of the phone's own and in one to the Mac (`remove_emptied`, the one function for it).

  What each stop leaves:

  | What happens                        | The source  | The copy                                  | The old one                                     |
  | ----------------------------------- | ----------- | ----------------------------------------- | ----------------------------------------------- |
  | the source cannot be read           | as it was   | none                                      | as it was                                       |
  | the copy is refused or cancelled    | as it was   | removed, or named where it may be         | as it was; deleted where nothing is renamed     |
  | the phone is lost in the copy       | as it was   | named where it may be                     | as it was; deleted where nothing is renamed     |
  | the copy is not read in its place   | as it was   | named where it may be, not counted        | at a visible name, said; deleted where nothing is renamed |
  | the source's removal is refused     | stays, said | whole, in its place, not counted          | gone, as a Replace says                         |

  Tests: `crates/operations/tests/it/zones/copy_within.rs`, `move_within/sweep.rs`, and
  `crates/e2e/tests/it/phones/moves/by_a_copy.rs` and `moves/replacement.rs`.
- **A copy under a new name** (`zones/copy_as.rs`) replaces nothing and merges nothing: a name that is taken, at the
  question or by the time the copy gets it, is asked again, and what was copied until then is removed, or named. One
  that is not there whole is never called copied: the summary says that nothing was copied, or that the copy is not
  complete (`OperationReport::partly`), on the disk too. Tests: `crates/operations/tests/it/zones/copy_as.rs`.
- **A move into a new folder** (`zones/make.rs`): what can be known of the move is looked at before the folder's name is
  asked, so no folder is made for one that cannot be: an item listed under a number is left out and said where
  nothing can be renamed, and where its own folder has a double, as it could not get its name there. Such a double that
  comes while the name is asked is found only after the folder is made: the item fails where it was, and an empty folder
  may stay. No file is at risk. The question names the first item that another entry may be one file with, and how many
  more there are, what the phone does not keep, and that the room is short. Each item is read before its move and in its
  new place; a folder that listed something before and lists nothing there does not count. Whatever stops the run after
  the folder is made, the folder stays with what was moved, and the report says it. Tests:
  `crates/operations/tests/it/zones/to_new_folder.rs`.

### What remains open on a phone

The protocol has no safer request for these, so the app cannot close them. What a phone does was seen on one phone only;
the second is measured by plan [023](../plans/023-android-devices/readme.md), step 05/03.

- **A folder on a phone.** Deleting a folder deletes what is in it. It is listed right before, and only an empty list
  lets it go. What an app on the phone adds to the folder in that instant is lost with it. So is what another entry of
  that folder lists, when the entry comes between the look at the emptied folder and its delete. "Empty" is what the
  phone lists: a file that it does not list would go with an emptied folder. The first phone listed the hidden files of
  its camera; whether a phone leaves any file out of its list is not measured on a real phone.
- **Names on a phone.** Its storage holds one file for `a.jpg` and `A.JPG`, and replaces the one by the other without a
  word. So before a run writes into a folder it reads every name there from the phone, never from the panel, and again
  when the folder's list changed or the phone told of a change. What remains: a program on the phone that gives a file
  the target's name in another case, between two acts of a run or while its question is open, without the phone telling
  us in time, can have that file replaced by ours. The protocol has no "only if free". The same holds in the instant
  between the check of the names and the rename, the move or the announcement of a new file that follows it, and for an
  entry of the folder whose name the phone would not say.
- **Two entries that may be one file.** Neither is replaced, and a delete or a move of one alone says that it may take
  both, also of two items of exactly one name. A file in a folder that is itself listed under two names that differ in
  case has no such note when it is deleted: nobody has seen such a folder on a phone.
- **A listed file may be gone.** An entry may be listed when its file is gone, and a phone may call a rename or a move
  done that its disk did not do. So the first bytes of a source are read before anything at its target is touched, of an
  old file before and after it is renamed, of the new one before the old one or the source is removed, and of every item
  moved or renamed on the phone before it is called done. What remains: an entry whose file is gone, that says it has 0
  bytes and whose read the phone calls done, looks like an empty file; when the user replaces a file by it, that file is
  replaced by an empty one. And on a phone that cannot rename, the old file is deleted before the source is moved or
  copied within the phone; a program on the phone that deletes the source in that instant, after we read it, leaves
  neither. The protocol cannot hold a file.
- **After a doubt the list and the disk may differ.** When a line says that an item may be at one of two places, or that
  it changed while it was moved or renamed, unplug the phone and plug it in again before anything there is deleted or
  that name is used again. Whether a replug puts the phone's list right is not measured.
- **What is left of a copy.** A part or an empty entry of ours is deleted only when no other entry of that name is in
  the folder, read again right before; else it stays, and the report names it.
- **A false answer.** The names that are in doubt are kept shut by their paths, for one run. Say a phone calls a rename
  done and its disk does not have it so, then an app on the phone renames the folder above, and then the same run merges
  into that folder under its new name. The run does not know that path for the old one, so a new file may land where an
  old one lies unlisted, and replace it. It takes all three in one run; no phone was seen to do it.
- **A copy within the phone.** An old file that an app gives another case of our name right before the announcement is
  emptied on a storage that ignores case, and as the new entry is then an empty file of ours by all that the phone says,
  the source's bytes are written into that file. And an edit writes into whatever its handle means: an app's file that
  takes the place of the new one between our question and the `BeginEditObject` or the `SendPartialObject` after it gets
  our bytes. Before a block nothing is asked when no event named the new file, so an event that is late or lost leaves
  more than an instant.

## No half file under a real name

- **Rule:** a file being written never carries a real name: a copy is written in full under a hidden temporary name,
  checked, and only then takes its name; a cancelled or failed write leaves nothing behind. A Replace keeps the existing
  item whole until the new one is complete.
- **Why:** a half-written file under a real name looks like the user's file and is not; a Replace that wrote over the
  existing item and failed would lose both.
- **Enforced by:** the copy's acts (`crates/operations/src/executor/copy.rs`, `copy/file.rs`): each file or link is
  written under `.<name>.ccpart-<run>-<n>` in its target's folder (`executor/temp_name.rs`: hidden, the executor's run
  number, cut to the destination's name limit), created exclusively; then its size, or with the verify its BLAKE3 hash
  read back past the system's cache (`executor/verify.rs`), is compared; then `rename_new` gives it its name
  (`RENAME_EXCL`: a name taken meanwhile is asked as a conflict, never replaced). A Replace swaps the finished file
  with the existing one (`swap`); the old one, now under the temporary name, is removed only once the new one is on the
  disk for good ("Nothing old goes before its copy is on the disk"); an old item that cannot be removed, or whose new one
  could not be synced, is never left hidden in silence: it gets back a visible free name of its own and a report line
  (`core.report.kept.replaced`) says where it is, or names its hidden path when even that fails. A name that keeps
  being taken and gone again is looked at a few times only, then the item fails (`core.report.failed.exists`, or
  `core.report.failed.being-written` when it is the item that was answered about). A
  cancel, a full disk, a failed check or any other failure removes the temporary file through the deletion point. A
  folder takes its real name at once (an empty folder is no half item), made `0700` while filled. Tests:
  `crates/operations/tests/it/copy.rs` and `conflict.rs` end each case, and `transfer.rs` each move across volumes, by
  checking that no `.ccpart-` name is left.
- **Only the file this run wrote is removed or named** (`executor/ours.rs`, one function for a copy and a saved list).
  It is held open from the moment it is made, so what is at the hidden name right before the removal or the rename is
  told by the handle, never by the name or by an inode read earlier. Another program's file that came there while the
  file was written or a question waited stays under that name and is said (`core.report.kept.another`), and the item
  fails unless it is tried again; so does one of ours that somebody wrote to, or that cannot be looked at
  (`core.report.kept.temporary`). Only a name at which nothing is needs no line. Tests:
  `crates/operations/src/executor/other_disks.rs`.
- **A written list** (`WriteText`, `crates/operations/src/executor/write.rs`) follows the same rule: its text is written
  and synced under a temporary name created exclusively (`O_EXCL | O_NOFOLLOW`) in its folder opened as itself, then
  takes its name by `rename_new`. It replaces an existing file only after the conflict question (and, for a locked,
  read-only or another user's file, the protected question first) answered Replace, by `swap`, the old file then put
  away through the single deletion point as a copy's is. A folder or a link at the name refuses the run; the link is
  never followed. Tests: `crates/operations/tests/it/write_text.rs`. On a zone off the disk: "On a phone".
- **A file copied from a zone off the disk** (`crates/operations/src/zones/place.rs`) is written under the same kind of
  hidden name, then checked: its size, with the verify its hash, and that the source is still the item that was planned.
  Only then it takes its name, by the exclusive rename or by the swap of a Replace, whose old file goes last. A cancel,
  a phone that is unplugged or silent, a full disk or a failed check removes the hidden file; one that stays is named in
  a line. An act whose end is not known is said so, and the old file of a Replace is never called an unfinished copy.
  Tests: `crates/operations/tests/it/zones/copy.rs`, a test for each stop, and
  `crates/e2e/tests/it/phones/copy_from.rs`, with a phone.
- **A file copied to a zone that renames** (`zones/place.rs`, `replace.rs`) is written and checked under such a hidden
  name too, and counts as copied only once its first bytes were read under its real name and are its source's. One that
  cannot be read there is a failure, named, never retried and never touched again. What a failed write left is removed
  only when the write itself handed it back (`zones/leftover.rs`), once, and looked for after; else it is named.
  A Replace has two renames: the old file to `.<name>.ccold-<run>-<n>`, the new one to the name, and the old one goes
  last. A cancel waits for its end. A refused second rename gives the old one its name back, or a visible one; when it
  can get neither, both stay and one line names both (`core.report.left-replacing`). When the zone is lost between the
  two, both files are whole and nothing more is sent. A file is said to be at a name only when it was read there; after
  a rename that was not answered or not proved one line names both places (`core.report.one-of-two`). Every hidden name
  that stays is said. Tests:
  `crates/operations/tests/it/zones/to_phone.rs` and `replace.rs`, a test for each stop.
- **The one exception: a file copied to a zone that cannot rename** (`zones/direct.rs`) is written under its real name
  from the first byte on, as there is no other way. A cancel, a failure or a failed check removes it, again only when
  the write itself handed it back. What may stay is named with its path (`core.report.left-unfinished`), is offered no
  other try, and its name is taken by no later item of the run. It counts as copied only once its first bytes were read
  back under the name and are its source's. Tests: `delete_first.rs` and `crates/e2e/tests/it/phones/copy_to.rs`.
- **The one exception on the disk: on FAT and exFAT an empty file of ours has the name for an instant** (the user's
  decision 7 of plan 022; `crates/operations/src/deletion/by_name.rs`). These disks have no rename that never replaces.
  There a file or a link gets its name in three acts: an empty file of ours is made under it exclusively (a taken name
  is asked about, as everywhere); it is looked at again, by the handle that is held on it, and is left alone when it is
  another one or no longer empty; the finished file is renamed onto it. So the name holds nothing, an empty file or
  every byte, never half of them. A folder needs no empty file: nothing is at the name, then the plain rename, which
  the system refuses onto a file and onto a folder with something in it. A Replace there, and on HFS+, is three renames
  that never replace ("Overwrite is asked, never assumed"); on HFS+ each is the system's own exclusive rename, with no
  empty file.
  - **What remains:** what another program writes into our empty file in that instant is lost; after a pulled cable, or
    the app's end in that moment, an empty file may be left under the real name, or the old file of a Replace under a
    hidden name, and after the app's end no report says so. A program that saves by a rename onto our empty file in
    that instant loses its whole file. For a folder, an empty folder made in that instant goes. No call of these disks
    closes it. No file that was there before is ever replaced.
  - **After a rename that failed** our empty file is removed only when it is surely ours and empty, and the finished
    file is still where it was: the rename may have been done all the same, and then the file at the name is the only
    copy. It is removed in the opened folder. Between that look and the removal there is the same instant.
  - **One that stays is said** (`core.report.left-empty`, `Run::left_empty`, and `ZoneError::LeftEmpty` in a run with a
    zone off the disk). The item fails without a question, as a Retry would ask the user about our own file, and no
    later item of the run takes its place. So is one that was made though the disk answered an error; nothing proves it
    ours, so it is not removed. A removal that answered an error is looked at: an empty file that is gone is not said.
  - **A pulled cable, or the app's end, between the first act and the last** leaves an empty file under the real name,
    beside the finished one under its hidden name or at its source.

  Tests: `crates/operations/src/deletion/tests/by_name.rs`, `executor/other_disks/fat.rs`, `zones/tests.rs`.
- **What the Mac's side of it wrote** (`DiskFiles::write_new`): a failed write names what it
  left only when that is the very file it opened, by device and inode, so another item that took the name is never
  removed for it. It says that nothing is left only when the file is gone for sure; a file that was moved meanwhile, or
  whose folder was renamed, is said to be left somewhere.

## A move across volumes removes a source only after its copy is checked

- **Rule:** a move to another volume copies each item first and removes its source only once the copy is checked
  (its size and metadata read back, its hash when the verify is on); a folder's source is removed only when everything
  inside was moved. A skipped, failed or cancelled item keeps its source.
- **Why:** a source removed before its copy is whole and checked could be lost with the copy.
- **Enforced by:** the executor (`crates/operations/src/executor/copy.rs`, `transfer.rs`): a move's conflict never
  offers Resume, so each copy is written whole and checked. Once an item's checked copy has its name and is on the disk
  for good (the next rule), the source is removed through the deletion point permanently, not to the Trash (the item exists at the destination), only when it
  is as it was when its copy began: the same item (device, inode, type) with the same size, modification and
  status-change times. A source replaced or written since is kept, and a line says its copy exists
  (`core.report.kept.source-changed`). A folder's source is removed post-order as an empty folder, only when no item
  inside failed or was skipped. Tests: `crates/operations/tests/it/transfer.rs`.
- **Between the Mac and a phone, and between two phones** (`crates/operations/src/zones/transfer.rs`): each file is
  first copied as a copy is, checked and under its name, the old one of a Replace put away. Then, with no cancel looked
  at any more:
  1. to the Mac the copy's folder is synced to the disk for good (`DiskFiles::settle`), and so is the entry of each new
     folder above it. The file was before it got its name. Only a volume that has no full sync gets a plain one; any
     other error of a sync keeps the source;
  2. the copy is looked at and opened in its place: the item that was placed, of its whole size, and it gives the first
     bytes that its source gave (`zones/proof.rs`). Always, also when that was done before the old one of a Replace
     went;
  3. the source is looked at: the very item the copy was made of, by its path, id, kind, size and date. One that changed
     is kept (`core.report.kept.source-changed`);
  4. it is removed, and the zone checks in that act that it is still itself. One that a phone lists on after that is
     said as unknown.

  A source that stays because a sync failed, it could not be looked at or its removal was refused has a line that says
  that it was copied, that the original was kept, and why (`core.report.kept.source-not-removed`; a locked one
  `core.report.failed.locked`). The disk's executor says the same after a failed sync; of a source whose removal was
  refused it still says that it could not be written.

  The item counts only after 4 was answered. Whatever is refused or not known before 4 keeps the source; a removal that
  nobody answered is said as unknown (`core.report.unknown`), is never sent again and ends the run. A folder goes after
  everything in it was moved, and only when it is found empty. One that holds more than the plan saw stays and is said
  (`core.report.kept.new-items`), the innermost alone; where the plan left something of it out, that has its line. A
  folder that was skipped stays with all that is in it. Where a phone cannot rename, the source is the only copy between
  the delete of the old file and the end of the new one, and 2 is what lets it go. An item whose file another entry may
  share is said in the question and, once it is moved, in the report. Both sides must take a change: a move from a phone
  that is read only, or that the build does not change, is refused before the question. Tests:
  `crates/operations/tests/it/zones/move_across.rs`; and `crates/e2e/tests/it/phones/moves.rs`, where one file is moved
  once for each request of its move and each way to fail there, and looked for on both sides after it.

## Nothing old goes before its copy is on the disk

- **Rule:** the source of a move to another volume, and the old file of a Replace, are removed only once the copy that
  stands for them is on the disk for good. When a sync fails, both stay and the report says so.
- **Why:** the system says that a file is written while its bytes are only in memory. A pulled cable or a power cut right
  then would lose the copy, and the file it stands for would be gone already.
- **Enforced by** the disk's executor (`crates/operations/src/executor/copy/settle.rs`), in this order:
  1. the copy, whole and with its metadata, is handed to the disk (a plain sync) before it takes its name. A failure is
     the item's: the copy is removed, the old file keeps its name, and Retry and Skip are offered;
  2. it takes its name; the old file of a Replace hides under the temporary name, the source stays where it is;
  3. the folder of the copy and each one above it, up to the destination, is handed to the disk (a destination that the
     run made, "Move to new folder", with its own folder too), then one full sync for each disk among them, which empties
     the disk's own cache. A volume that has no full sync gets a plain one (`settled`,
     `crates/operations/src/system.rs`, the one function for both executors);
  4. the copy is looked at again in its place and held against the look right after it got its name: the same item
     (device, inode, kind), as long as it was and, of a file or a link, of the same date (`Found::is_still`; a folder's
     date changes with its content). A disk that went away and came back, or a user who removed the copy, leaves none,
     and then nothing goes;
  5. the old file goes, if it is still the one that was put aside and nobody wrote to it, then the source, if it is still
     as it was when its copy began, then the emptied folders. One that somebody removed already needs nothing. The item
     counts.

  A folder that cannot be opened or synced, as it was renamed or its disk broke, holds up only what was copied into it or
  below it. Of a copy that does not stand by 3 and 4 the old file gets a visible name, with the lock it had
  (`core.report.kept.replaced`), the source stays (`core.report.kept.source-not-removed`), and the item does not count. An
  old file whose folder somebody renamed is named by the hidden path it had.

  A full sync takes about 3 ms, the copy of a small file 0.5 ms, so steps 3 to 5 are done for a group. It ends with the
  128th act of the run since the first that waits, or before the 64 MiB that are copied meanwhile (the old files count
  too), also when these acts replace nothing: so an old file hides for about the time of one such group, and a large file
  is never written while one hides. The group is settled at once before a question, so that no old file hides while the
  user is asked; before a full disk is said, as the old files that wait take room; before an act whose source or target is
  a source that waits; and at every end of the run, a cancel too. A cancel is looked at between files, and what was copied
  by then is finished. The app killed, a crash of the run, or the power gone inside a group leaves at most that many old
  files under their hidden names, each whole beside its new one, and sources beside their copies.
- **Once it changed something no copy, move or saved list ends `Refused`** (`Run::refused`, `executor.rs`), as that end
  carries no report and the panels are not listed again: a reach that refuses in the middle of one ends it `Failed`
  (`core.operation.stopped`), with every line. An emptied folder that a merge removed, an existing item that was renamed,
  a part that a failed Resume appended and a temporary file that could not be removed are changes too.
- **What an inode can not tell on FAT.** There the inode of a file that was removed goes to the next file. So another
  program's file in the place of our copy may have its inode, and is told by its size and its date alone; one that has
  all three, the date to the disk's own step, passes for our copy. An empty file is told by its kind, its size and its
  date alone right after a rename, on every disk: another empty file of the same date that came in that instant passes
  for it, and holds nothing that could be lost but its marks.
- **Not synced:**
  - a copy that replaces nothing, and a Resume: no file goes, the source stays as it is. After a power cut such a copy
    may be empty or cut, though the report called it done;
  - a move within one volume: no byte is written. On FAT and exFAT too, where a pulled cable may lose the entry of a
    file that was just moved, as with any program. Of a Replace in such a move only one that the disk swaps at once: the
    swap and the removal are changes of one volume's directory, which its file system keeps in their order.
- **A Replace by three renames in a move within a volume is synced** (`is_moved_for_good`, `executor/transfer.rs`), as a
  disk without a journal keeps no order: the end of the old file may be written before the name of the new one. The
  moved file is handed to the disk, its folder synced in full, and the moved file looked at again; only then the old one
  goes, if nobody wrote to it. When any of these fails, or the file cannot be opened, the old one gets a visible name
  beside the new one and its line. Another program's file at the source's path by then stays there.
- **A clone** (a copy within one APFS volume) writes no bytes, it shares those of its source. One that replaces a file is
  synced as any copy is: the bytes of a source that was written a moment ago may not be on the disk either, and the sync
  costs next to nothing.
- **A saved list** is synced in full before it takes its name, and its folder before the old list goes
  (`executor/write.rs`), by the same looks.
- **From a phone to the Mac** (`put_away`, `zones/place.rs`) the folder of the new file is synced in full before the old
  one of a Replace goes, and the new one looked at again; when either fails the old one gets a visible name, or, out of
  sight with its folder, a line with the hidden path it had. A move into a new folder syncs the folder that
  holds it too (`zones/transfer.rs`).
- **On other disks:** both syncs work on FAT, exFAT and HFS+ (measured on disk images, plan 022, step 01/02), so the
  rule holds there unchanged. The time of 1 000 files of 4 KiB, written alone and then with a plain sync each and a full
  one for every 128, as `settle` does: FAT32 0.7 to 1.1 s and 1.1 to 1.8 s, exFAT 0.3 to 0.5 s and 0.5 to 0.7 s, HFS+
  under 0.1 s and 0.1 to 0.3 s (images on a fast disk, so the least it takes; the design of plan 022, "Measured
  first"). A network disk was not measured: one that has no full sync gets a plain one, and one that syncs nothing at
  all is taken to answer an error, so every source of a move and every old file stays, each with its line.
- **Tests:** `crates/operations/src/executor/copy/settle/tests.rs` and `zones/tests.rs`: each sees every file of the tree
  at every sync, makes each kind of sync fail, or changes the copy, the hidden file, the source or a folder at a sync.

## Ejecting a disk

- **Rule:** a volume is ejected, unmounted or mounted only through macOS's own calls, never by force, never with
  macOS's own window, and never one of the Mac's own: the startup disk and an internal volume are refused, and so is
  the eject of a disk one of whose volumes is (`DiskError::Unsupported`). An unmount reaches a volume only while the
  mount at its root is still the one the user saw, by its device and its short name; another disk there is `Gone`. A
  development build ejects, unmounts and mounts disk images alone.
- **Why:** an eject takes every volume of a disk at once, and a forced one loses what a program had not written yet;
  a mistake of a development build must land on a disk image of its own, never on the developer's stick.
- **Enforced by (now):** one file calls the system, `crates/macos/src/ffi/acts.rs`: the unmount and the eject through
  `NSFileManager`'s `unmountVolumeAtURL:options:completionHandler:` (options `WithoutUI`, and
  `AllPartitionsAndEjectDisk` for an eject; neither is a force) and the mount through DiskArbitration's `DADisk::mount`
  at the place macOS chooses. `clippy.toml` bans every other way, each ban seen to refuse once:
  `NSFileManager::unmountVolumeAtURL_options_completionHandler`, `DADisk::{mount, mount_with_arguments, unmount, eject,
  rename}`, `DADiskMount`, `DADiskMountWithArguments`, `DADiskUnmount`, `DADiskEject`, `DADiskRename`, `libc::unmount`
  and `libc::mount`; the crate guard lets that file expect the lint twice. `MacDisks::act`
  (`crates/macos/src/disks.rs`) asks for what the pure `asked` says, waits at most 60 s and one more slice of 250 ms
  with the token looked at every 250 ms, and never holds a lock while it waits; a mount's slices keep their deadline
  whatever else the run loop handles, and no act runs on the main thread. The unmount itself still goes by the path:
  between the second reading of the mounts and the call another volume could in theory come to the root, a window of
  that reading alone, which `NSFileManager` gives no way to close. A mount goes by the system's short name, judged with
  its epoch on the list it acts by: only another disk that takes that name between that look and the call is mounted,
  which destroys nothing. The app puts `GuardedDisks` (`crates/operations/src/guarded_disks.rs`) in front of the disks,
  its `DiskRule` chosen by the mode and by whether the disks are real (`disk_rule`, `app/tauri/src/compose.rs`); no
  variable and no setting widens it, and `All` exists only in a release build. `ImagesOnly` judges the list the act
  itself resolves the disk on (`Disks::act_if`), never one read before it:

  | Mode    | Real disks                                 | Simulated ones |
  | ------- | ------------------------------------------ | -------------- |
  | dry run | `Nothing`                                  | `Nothing`      |
  | sandbox | `ImagesOnly`, every volume of the disk too | `Simulated`    |
  | release | `All` (exists only in a release build)     | `Simulated`    |

  Tests, which may never go: `a_debug_build_never_acts_on_a_real_stick` (`app/tauri/src/compose/tests.rs`),
  `a_sandbox_does_not_eject_a_stick` (`crates/operations/src/guarded_disks/tests.rs`) and
  `the_startup_disk_is_never_asked_for` (`crates/macos/src/disks/acts.rs`).
- **An operation that may have written is never cancelled for an eject:** the engine refuses an eject, an unmount or a
  mount of a zone that the running operation reads or changes, with its title (`ZoneInUse`,
  `crates/engine/src/zone_acts.rs`); the run goes on. One that only asks its question and has not told the acting phase
  has written nothing: the eject goes, and it is cancelled as by the user's Cancel, its question closed
  (`operations::let_go_of`, the user's decision at plan 022, 06/03). A folder typed in the run's question joins its
  zones once it is told (`OperationProgress.written_to`, before the first act), so its volume is refused too. A folder
  typed on a disk that is leaving gets nothing: the run ends as for a zone that is gone, before it writes there
  (`a_run_whose_typed_folder_is_leaving_writes_nothing`, `crates/engine/tests/it/zone_acts.rs`).

## An agent's commands

- **Rule:** an agent that the user lets control the window (plan 029) is a second keyboard, not a second door: every
  command it gives goes through the engine's own method, so the listed check, the reach, the guard, the executor's
  questions and the single deletion point hold as for a key. On top of them, an agent may answer a question only where
  the table below says yes; elsewhere the question waits for the user.

  | Asked by, question                                      | Answer                                                         | Sandbox | Real disk |
  | ------------------------------------------------------- | -------------------------------------------------------------- | ------- | --------- |
  | any                                                     | Cancel                                                         | yes     | yes       |
  | a user command's program, the quit                      | any other                                                      | no      | no        |
  | a permanent delete (the no-Trash question too)          | Confirm                                                        | no      | no        |
  | a delete to the Trash                                   | Confirm                                                        | yes     | no        |
  | a protected item (locked, read only, another user's)    | Skip, Skip all                                                 | yes     | yes       |
  | a protected item                                        | any other                                                      | no      | no        |
  | a conflict (the phone's "delete the old one first" too) | Replace, Replace if older, Replace if the size differs, Resume | yes     | no        |
  | a conflict                                              | Skip, Skip all, Keep both, Rename the existing, Compare        | yes     | yes       |
  | an error                                                | Retry, Skip, Skip all                                          | yes     | yes       |
  | a copy, a move, a drop, a form, notes                   | Confirm                                                        | yes     | yes       |

  "Sandbox" is a sandbox build, every write strictly inside its `home`; a dry run and a release build are "Real disk".
  A phone move's note that the file is already there is one of the notes: its Confirm is the agent's, as a move loses
  nothing. An answer for all that the queue accepted from the agent (Skip all, a Replace for all in a sandbox) applies,
  as the user's does, to the later questions of the same kind in the same run, which are not shown: the rule judged
  that answer in that place.
- **Why:** the first risks are an agent's answer passing where the user's is required, and a question skipped while an
  agent is connected. Either would let a program overwrite, delete or unlock the user's files with no one at the Mac
  having said yes.
- **Enforced by (now):**
  - **Who answers** is said with every answer: `Engine::answer_as(Answerer::Agent { session }, …)` is an agent's only
    way in, and `answer_question` (the IPC's) is always the user's (`Answerer::User`); one path answers both
    (`crates/engine/src/engine.rs`). An agent's answer is checked under the state's lock, against the shown question
    only, before anything changes (`crates/engine/src/agent.rs`, `check_answer`): `no-agent` for a session that is not
    the open one, `unknown-question` for a question that is not shown (so an answer read from an older window is never
    judged against a newer question), then `needs-the-user` when the core's pure rule `agent_may_answer`
    (`crates/core/src/agent.rs`, the table above, an arm for every kind of question and no catch-all) refuses it.
  - **A refused answer changes nothing**: the question stays shown, the same id and the same view, no event is sent,
    and the user answers it as before; a question open when the session ends stays the user's, and a running
    operation runs on.
  - **Every confirmation is asked while a session is open**, whatever the settings: the one skip of a confirmation the
    user turned off, in `EngineQuestions::ask` (`crates/engine/src/questions.rs`), applies only when no session is
    open; nothing else skips a question.
  - **The report says who answered**: each answer of the agent the queue accepted for an operation's question (Cancel
    too) is kept in the engine's state, not in the session, and becomes a `Note` line of that operation's report
    ("The agent answered “…” with “…”.", `core.report.answered-by-agent`) when it ends, even after the agent left
    (`agent::report_answers`, called in `crates/engine/src/operations.rs` before `OperationFinished`); the user's
    answers add none.
  - **A call of an ended session acts on nothing**: a tool call on a session the engine no longer holds open is refused
    `disconnected` before anything is read or played (`crates/control/src/tools.rs`, `call`), and a listening that
    ends by itself shuts the agent's stream before the switch goes off (`app/tauri/src/control.rs`).
  - **The tools reach the engine's methods only** (`crates/control/src/tools/`): each act is played by the player
    (`Player::play`) as a person would give it, an entry named by the name its row shows (and its row when two rows
    show it), a place by its tab's name, never a path. A name that no row or tab shows, a command an agent may not run
    (`NOT_EXPOSED`, looked at before any lookup, and the window's own commands), an unknown command, an answer with no
    question shown and a cancel with no operation running are refused before the engine is asked anything
    (`not-listed`, `ambiguous-name`, `no-such-zone`, `ambiguous-zone`, `not-exposed`, `unknown-command`,
    `no-question`, `no-operation`); a `select` with one such name toggles nothing. `tools/answer.rs` builds
    `Answerer::Agent { session }` from its own session alone, never from the agent's arguments, and no tool writes
    `Answerer::User`. The agent's given texts are only compared with what the window lists, or checked by the
    engine as the window's are (an answer's values by its fields); a message is at most 1 MiB, a `select` at most
    1 000 names, and every text kept of it (a detail of its line, the name or command in a refusal) is cut to 200
    characters and `…` (`agent_text`, `crates/core/src/agent.rs`).
  - **The agent reads the debug journal and cannot turn it on**: `read_trace` reads its pages through
    `Engine::journal`; `toggle-debug-journal` is not exposed (`NOT_EXPOSED`, refused `not-exposed` and never listed),
    and `Engine::set_debug_journal` is called by the app's command `set_debug_journal` alone.
  - **Rule 8 ("Nothing happens without the user")** holds as the user's own switch, for one launch and off at every
    start, the mark the window shows while an agent is connected, and Disconnect; `docs/rules.md` is left as it is. The
    switch is the Help menu's "Let an agent control this window" (`set_agent_control`), held by `AgentSwitch` in
    `app/tauri/src/control.rs`, never stored: off at every start, nothing listens and no socket exists while it is off,
    and the quit turns it off. The engine refuses a session while it is off (`control-off`) and a second one while one
    is open (`agent-connected`). The mark (`ui.agent.mark`, the kit's `AgentMark`) is drawn from `Snapshot.agent` while
    a session is open; its Disconnect (`disconnect_agent`) shuts the agent's stream and ends the session at once, the
    switch staying on; the keyboard's way is the Help menu's and the palette's `toggle-agent-control`, which turns the
    switch off.
- **Tested by:** `crates/core/src/agent/tests.rs` (the table, row by row, the six refusals' texts, and a text of 2 MiB
  kept cut); `crates/engine/tests/it/agent.rs`:
  `an_agents_replace_on_a_real_disk_needs_the_user_and_the_question_stays`,
  `a_confirmation_turned_off_is_asked_while_an_agent_is_connected`,
  `an_agents_answer_to_a_question_not_shown_is_refused`, `an_answer_of_an_ended_session_is_refused`,
  `a_question_open_when_the_agent_leaves_stays_the_users`, `an_operation_runs_on_when_the_agent_leaves`,
  `the_user_answers_what_the_agent_may_not`, `an_agents_answer_is_a_line_of_the_report`,
  `the_confirmations_are_skipped_again_after_the_session`, `a_session_is_refused_while_control_is_off` and
  `a_second_session_is_refused`; `crates/e2e/tests/it/agent/acts.rs` (the tools on the app composed in sandbox mode, "a
  real disk" as `AgentPlace::RealDisk`: a name not listed refused before the engine, the commands not exposed, a
  Replace, a permanent delete, the no-Trash Delete, a lock and a Resume refused with the question left and the tree
  unchanged, a Trash on a real disk with its confirmation off waiting for the user, a name of a mebibyte kept cut);
  `crates/e2e/tests/it/agent/session.rs` (`a_call_after_the_engine_ended_the_session_is_refused_and_plays_nothing`);
  `crates/e2e/tests/it/agent/trace.rs` (`no_tool_turns_the_journal_on`: every tool called, the journal still off and its
  folder not made). The switch, the mark and Disconnect: `app/tauri/src/control/tests.rs`
  (`control_is_off_at_every_start`, `no_socket_exists_while_control_is_off`, `a_refused_place_leaves_the_check_off`,
  `disconnect_ends_the_session_and_the_listener_stays`, `disconnect_shuts_the_open_connection`,
  `disconnect_without_an_agent_is_refused`, `turning_control_off_removes_the_socket_and_ends_the_session`,
  `the_quit_removes_the_socket`, `a_listening_ended_by_errors_shuts_the_open_connection_before_it_tells`) and
  `app/ui/e2e/agent.spec.ts` (no mark without an agent, the mark while one is connected, Disconnect from the mark, the
  list of each command and its outcome, a refused answer said to be the user's).

## A development build writes only inside a sandbox

- **Rule:** a development (debug) build never changes the real disk. Started with `COMMANDER_SANDBOX=<folder>`, it
  acts only strictly inside the sandbox's `home` (`<folder>/home`) and never on the sandbox's own files (its marker,
  its data folder, its Trash); started without it, it runs a dry run that checks and logs every operation and does
  nothing. A folder that is not a valid sandbox stops the start; it never falls back to another mode.
- **Why:** a development build runs unfinished code; a mistake in it must land on a throw-away tree, never on the
  developer's own files.
- **Enforced by (now):** `Reach` in `commander-operations`: its `RealDisk` variant exists only in a release build
  (`#[cfg(not(debug_assertions))]`), so a debug build cannot even name the real disk; `Reach::Sandbox` admits a path
  only strictly below the sandbox's `home`, with no link on the way and a valid marker read again before every act.
  The app composes `GuardedOperations` in front of the executor in every mode (`app/tauri/src/compose.rs`), so no
  operation reaches the executor without the reach's check, and the executor admits each act's path again
  (`Reach::admit`) right before it, so a marker damaged while a question is open refuses the act; a debug build under
  the released app's identifier refuses to start (`app/tauri/src/mode.rs`).
- **No development build ejects, unmounts or mounts a real disk but a disk image, and a dry run none**: `GuardedDisks`
  in front of the disks, its `DiskRule` chosen by the mode ("Ejecting a disk", its table and its tests).
- **No development build changes a phone**: `ZoneReach` (`crates/operations/src/zone_reach.rs`) joins the disk's `Reach`
  with a `ZoneRule` for the zones off the disk. `ReadOnly` refuses every change of one
  (`core.operation.refused.development`) and lets it be read; `Only` names the tests' own phone; `All` exists only in a
  release build (`#[cfg(not(debug_assertions))]`). A side on the disk is always judged by the disk's `Reach`, whatever
  the rule, and a dry run admits nothing on any side. The app chooses the rule by its mode and its USB bus (`zone_rule`,
  `app/tauri/src/compose.rs`): `ReadOnly` for the Mac's own bus in every development build, `Only` for the phones a test
  simulates (`Usb::Simulated`). Tests, which may never go: `a_development_build_never_changes_a_real_phone`
  (`app/tauri/src/compose/tests.rs`), and `the_app_on_the_macs_own_bus_refuses_a_copy_to_a_phone`
  (`crates/e2e/tests/it/phones/copy_to.rs`), by what came to the phone.

## A favourite is no file

- **Rule:** a favourite is a line of `favourites.json`. The app removes one when the app deleted its folder or when
  nothing at all is at its folder on its own volume, and never touches the folder for it: the follow of an operation
  and the look at the favourites write `favourites.json` alone. Navigation as a whole writes no file of the user's, only
  the app's own in its data folder.
- **Why:** removing a favourite is the user's word (decision 10 of plan 010) about the list, not about the disk; a
  folder is changed only by an operation the user asked for, on exactly the items shown.
- **Enforced by (now):** `navigation/favourites.rs` in `commander-engine`: `follow`, `look` and `open_failed` change the
  list through `save`, whose only write is `NavigationStore::save_favourites`; the look only asks
  `FolderSource::is_folder`. Tests: `crates/engine/tests/it/favourites.rs`
  (`a_delete_by_the_app_removes_the_favourite`, `a_favourite_whose_folder_is_gone_is_removed_with_a_notice`,
  `a_restore_from_the_trash_does_not_bring_the_favourite_back`).

## Tests never touch the real home folder

- **Rule:** a test works on fixture trees it builds in a temporary folder and never on the developer's real home. The
  home folder is looked up once, in the app's setup; everything else is given its roots.
- **Why:** a test of a destructive operation that reaches the real home can delete the developer's own files.
- **Enforced by (now):** Clippy `disallowed-methods` in `clippy.toml` forbids `std::env::home_dir` and Tauri's
  `PathResolver::home_dir`; the fixture trees are built by `commander-testing`. That a test never builds a path to the
  home by other means is held by review. The sandboxes' runner (`crates/e2e/tests/it/sandboxes.rs`) makes every sandbox
  in a temporary folder, next to an outside canary it checks unchanged after every case.

## Tests never touch the real Trash

- **Rule:** no test puts anything in the system's Trash; a test's delete to the Trash goes to a fake or to a sandbox's
  `home/.Trash`.
- **Why:** an item a test puts in the real Trash lands among the developer's own trashed files, and a mistake there
  can lose them.
- **Enforced by (now):** the Trash is a port (`Trash`); the executor's tests use `FakeTrash`, the app's use the
  sandbox's `SandboxTrash` or the dry run's `RefusingTrash` (`app/tauri/src/compose/trash.rs`). `MacTrash` is
  composed only in a release build (`#[cfg(not(debug_assertions))]`), and no test calls it: the release test checks
  only that the release mode chooses it.

## No administrator rights

- **Rule:** the app never elevates: no privileged helper, no launch daemon, no password prompt, no `sudo`. An item the
  user may not change is reported with the reason, never forced.
- **Why:** a file manager with administrator rights could break macOS or another user's data with one wrong selection.
- **Enforced by:** a `NotOwner` item is skipped without a question and never offered Replace
  (`RunPolicies::protected`); the copy's executor reads an existing item's owner with the copier and skips another
  user's (`core.report.skipped.not-owner`); a copy never reports a foreign owner lost, since it may not set it
  (`Kept::of` with `owner_settable` only for the user's own items). Nothing else in the code asks for rights; review
  holds that.
