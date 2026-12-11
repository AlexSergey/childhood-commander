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
  (`core.report.skipped.changed`). A name that is not valid UTF-8 keeps its exact name and path
  ([fixed](../known-issues/fixed/system-non-utf8-names.md)).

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
  user answered about (its kind, device and inode checked right before the swap): another item put at the name since
  is asked about again, never swapped out. A name taken after the question meets the exclusive rename and is asked as
  a conflict; two folders are merged, each item inside asked on its own.
  Rename the existing numbers the user's item's exact name: one that is not UTF-8 is never renamed to a numbered lossy
  text (`core.report.failed.not-renamed`). Resume reads the existing file's start again right before it appends, and
  asks again without Resume when it changed. A move asks the same questions, Resume never offered; within one volume
  a Replace swaps the moved item with the existing one, then removes the old one, now at the source's path. A rename
  goes through the exclusive rename: a name taken meanwhile is asked again under the name field, never replaced, as
  is the name of a copy under a new name taken right before its act; a change of case only (`rename_case`) renames
  only onto the same item under another case of its name (the same device and inode, checked right before the
  rename), anything else there is a taken name (`crates/operations/src/executor/transfer.rs`).
  A move into a new folder (`MoveToNewFolder`) makes its folder exclusively (`mkdirat`; a name taken meanwhile is
  asked again under the name field), so nothing is moved onto an existing item; the items then move into the empty
  folder as a move does, each admitted and checked unchanged right before its act
  (`crates/operations/src/executor/make.rs`).
  A saved selection list (`WriteText`) is written to a hidden temporary file and renamed into place exclusively; an
  existing file of its name is replaced only after the conflict question (the protected question first), swapped
  through the single deletion point as the copy's Replace is (`crates/operations/src/executor/write.rs`).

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

## One single deletion point

- **Rule:** nothing in the code removes a file or a folder except one single deletion point, in the crate of the file
  operations; every delete, permanent or as part of an overwrite, goes through it.
- **Why:** one place to check, test and audit; a stray removal elsewhere could delete the user's files.
- **Enforced by (now):** the single deletion point is `crates/operations/src/deletion.rs`, the only code that
  removes, replaces or renames onto a name; each of its functions takes `Admitted` paths (the reach's token): the
  exclusive rename (`rename_new`, never replacing, through which the sandbox's Trash renames), the atomic swap of a
  Replace (`swap`, `RENAME_SWAP`), the change of case of a rename (`rename_case`, only onto the same device and
  inode), the removal of one entry (`remove`: a file, a link or an empty folder) and the one call of the `Trash` port
  (`trash`). Clippy
  `disallowed-methods` in `clippy.toml` forbids everywhere else
  `std::fs::{remove_file, remove_dir, remove_dir_all, rename, copy}`,
  `rustix::fs::{unlink, unlinkat, rmdir, rename, renameat, renameat_with}`,
  `libc::{unlink, unlinkat, rmdir, rename, renameat, renamex_np, renameatx_np, copyfile, fcopyfile}`,
  `tempfile`'s `NamedTempFile::persist` and `TempPath::persist` (they rename over a name) and `NSFileManager`'s
  `removeItemAtURL_error`, `removeItemAtPath_error`, `trashItemAtURL_resultingItemURL_error`,
  `moveItemAtURL_toURL_error` and `replaceItemAtURL_withItemAtURL_backupItemName_options_resultingItemURL_error`.
  Only the files of an allowlist may silence the ban with a reasoned `#[expect(clippy::disallowed_methods, ...)]`:
  `deletion.rs`, the one Trash call of `crates/macos/src/trash.rs`, the ACL copy of `crates/macos/src/ffi.rs`
  (`fcopyfile` with `COPYFILE_ACL` only), `FixtureTree::rename` of the tests (`crates/testing/src/fixture_tree.rs`),
  the settings file moved aside and the atomic write, both in the app's own data folder
  (`crates/store/src/settings_file.rs`, `crates/store/src/atomic.rs`), and the app's one lookup of the home folder
  (`app/tauri/src/lib.rs`). `scripts/check-crate-deps.ts` fails on such an `#[expect]` anywhere else, and anywhere on
  an `#[allow]` of the lint or an `allow`/`expect` of a group that holds it (`clippy::all`, `clippy::style`,
  `warnings`), inside `cfg_attr` too. A `NamedTempFile` that removes its own temporary file when dropped removes no
  user file: only the store uses it, in the app's own data folder. The list file of a user command's selection
  (`selection.txt`, `crates/store/src/selection_list.rs`) is overwritten by the store's atomic write and emptied the
  same way after the run, never removed, so the single deletion point stays the only code that removes a file.
  **Not covered yet:** calls that truncate an existing file (`std::fs::write`, `File::create`, `File::set_len`,
  `OpenOptions::truncate`, `rustix::fs::ftruncate`) stay unbanned: the tests and the app's own files use them widely.
  The executor writes a user's file only under a new temporary name, created exclusively (see "No half file under a
  real name"), and review checks it. An async file system crate is held by review too.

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
  with the existing one (`swap`) and only then removes the old one, now under the temporary name; an old item that
  cannot be removed is never left hidden in silence: it gets back a visible free name of its own and a report line
  (`core.report.kept.replaced`) says where it is, or names its hidden path when even that fails. A name that keeps
  being taken and gone again is looked at a few times only, then the item fails (`core.report.failed.exists`). A
  cancel, a full disk, a failed check or any other failure removes the temporary file through the deletion point. A
  folder takes its real name at once (an empty folder is no half item), made `0700` while filled. Tests:
  `crates/operations/tests/copy.rs` and `conflict.rs` end each case, and `transfer.rs` each move across volumes, by
  checking that no `.ccpart-` name is left.
- **A written list** (`WriteText`, `crates/operations/src/executor/write.rs`) follows the same rule: its text is written
  and synced under a temporary name created exclusively (`O_EXCL | O_NOFOLLOW`) in its folder opened as itself, then
  takes its name by `rename_new`. It replaces an existing file only after the conflict question (and, for a locked,
  read-only or another user's file, the protected question first) answered Replace, by `swap`, the old file then put
  away through the single deletion point as a copy's is. A folder or a link at the name refuses the run; the link is
  never followed. Tests: `crates/operations/tests/write_text.rs`.

## A move across volumes removes a source only after its copy is checked

- **Rule:** a move to another volume copies each item first and removes its source only once the copy is checked
  (its size and metadata read back, its hash when the verify is on); a folder's source is removed only when everything
  inside was moved. A skipped, failed or cancelled item keeps its source.
- **Why:** a source removed before its copy is whole and checked could be lost with the copy.
- **Enforced by:** the executor (`crates/operations/src/executor/copy.rs`, `transfer.rs`): a move's conflict never
  offers Resume, so each copy is written whole and checked. Right after an item's checked copy took its name, the
  source is removed through the deletion point permanently, not to the Trash (the item exists at the destination), only
  when it is as it was when its copy began: the same item (device, inode, type) with the same size, modification and
  status-change times. A source replaced or written since is kept, and a line says its copy exists
  (`core.report.kept.source-changed`). A folder's source is removed post-order as an empty folder, only when no item
  inside failed or was skipped. Tests: `crates/operations/tests/transfer.rs`.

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

## Tests never touch the real home folder

- **Rule:** a test works on fixture trees it builds in a temporary folder and never on the developer's real home. The
  home folder is looked up once, in the app's setup; everything else is given its roots.
- **Why:** a test of a destructive operation that reaches the real home can delete the developer's own files.
- **Enforced by (now):** Clippy `disallowed-methods` in `clippy.toml` forbids `std::env::home_dir` and Tauri's
  `PathResolver::home_dir`; the fixture trees are built by `commander-testing`. That a test never builds a path to the
  home by other means is held by review. The sandboxes' runner (`crates/e2e/tests/sandboxes.rs`) makes every sandbox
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
