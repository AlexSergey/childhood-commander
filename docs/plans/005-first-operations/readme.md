# 005 — The first operations: new folder, copy, move, delete

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** operations, core, engine, system,
macos, modules, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-07 — additions from the feature catalogue; plan 006 hands this plan the question port, the
question builders, the run policies and the name checks ([`00-design.md`](./00-design.md), "What plan 006 hands this
plan"). 2026-12-08 — a volume without a Trash, names and sizes a destination refuses; the design's "Implementation",
the proposed plans, the global constraints and the review focus; the four plans and their step files, the rulings on
them and their cross-check; the plans built, the docs checked and the conclusions; the final review of the whole
branch and its fixes.

## Goal

New folder, copy, move and delete, planned before they act, confirmed by the user, executed only by
`commander-operations`, with progress, cancel and a report. The design: [`00-design.md`](./00-design.md).

## Plans

Proposed in the design's "Implementation" ([`00-design.md`](./00-design.md), "Plans (proposed)"); each folder holds
its readme and one file per step.

| #   | Plan                 | Status   | Steps | Depends on | What                                                                                   |
| --- | -------------------- | -------- | ----- | ---------- | -------------------------------------------------------------------------------------- |
| 01  | [`01-contracts`](./01-contracts/readme.md)             | ✔️ done     | 4     | —          | the operation grown, the exact names, the progress and the report, the questions added |
| 02  | [`02-macos-and-ports`](./02-macos-and-ports/readme.md) | ✔️ done     | 4     | 01         | `commander-macos`; the Trash, the volumes and the copier with real and fake adapters   |
| 03  | [`03-executor`](./03-executor/readme.md)               | ✔️ done     | 7     | 01, 02     | the deletion point, make, delete, the copy's plan and acts, move and rename, composed  |
| 04  | [`04-module-ui-cases`](./04-module-ui-cases/readme.md) | ✔️ done        | 5     | 03         | the module and its keys, progress and outcome in every kit, the cases, e2e, the docs   |

20 steps, one commit each, in the order of the table; each step names what it consumes. Every doc is written by the
step whose change makes it true; 04/05 checks and completes.

## Global constraints

Every step's requirements include these:

- **One deletion point**: nothing removes, replaces or renames onto an existing name but `deletion.rs` of
  `commander-operations` (and the one Trash call of `commander-macos`); the widened `clippy.toml` ban and the guard of
  `scripts/check-crate-deps.ts` hold it, whose allowlist names every other silenced call (the tests' `FixtureTree`,
  the settings file's move aside in the app's own data folder, the one home lookup); every function there takes an
  `Admitted` path, admitted right before the act.
- **Nothing destructive without its answer**: the delete, the transfer, the name, the conflict and the protected item
  are asked before the act they cover; the default answer is never destructive (`Question::new`); a Trash that cannot
  take an item never becomes a permanent delete without the no-Trash question; Escape is always Cancel.
- **No half file under a real name**: every write goes to a temporary name in the target's folder and takes the real
  name by an exclusive rename (`RENAME_EXCL`) or, for Replace, an atomic swap (`RENAME_SWAP`); a cancel, a failure or a
  verify mismatch removes the temporary file and leaves the real name as it was (a new empty file is created
  exclusively under its name, and a Resume appends in place to the prefix checked right before).
- **Links are items**: no walk, copy, move or delete follows a link; a FIFO, a socket or a device is refused, never
  opened.
- **Exact names**: paths come from the system's `OsStr` (`Entry::os_name`, `Path::file_name`); a lossy display name is
  never joined into a path.
- **Tests never touch the real home or the real Trash**: every file test runs in a temporary fixture tree or sandbox;
  `MacTrash` is composed only in a release build and no test calls it; the Trash, the copier and the volumes are ports
  with fakes in `commander-testing`; no `thread::sleep`, no wall clock (`FakeClock`, channels with timeouts).
- **`unsafe` only in `commander-macos`' `mod ffi`**, one operation per block with its `// SAFETY:`; every other crate
  root keeps `#![forbid(unsafe_code)]`. Typed errors with `thiserror`; no `unwrap`, `expect`, `panic!` or printing
  outside tests.
- **The UI decides nothing**: titles, summaries, report lines, refused names, notes, the time left and every answer
  are the core's; components never call `invoke`; every text on screen is the core's `Text` or a `ui.*` key.
- **A step that changes an IPC contract** (`Event`, `Snapshot`, `OperationProgress`, `OperationReport`, `QuestionBody`,
  `ActionView`, `TextArg`) does the whole change in its commit: the core, the engine, the regenerated bindings
  (`UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`), the UI's `ipc/`, `state/`, `logic/`, both
  kits and the e2e fixtures.
- **Dependencies**: only `libc`, `objc2`, `objc2-foundation` (already in the tree) and `blake3` are added, each with
  its row in `docs/dependencies.md` in the step that adds it; `cargo deny check` passes; any other need stops the
  step and asks.
- **Every commit builds and passes on its own**, `cargo clippy --workspace --all-targets -- -D warnings` included:
  a function, a field or a variant lands with the step that first uses it, never earlier (dead code is a warning).
- A golden file is rewritten only by its variable (`UPDATE_GOLDEN=1 npm run test:e2e:core`) and its diff read; a
  screenshot only by `npx playwright test --update-snapshots=all` in `app/ui`, every new image looked at.
- The reference project is studied for its ideas only and never named in the repository. Coverage stays at 90 % or
  more; every commit passes the hooks; `npm run pre-push` passes at the end of each plan; Conventional Commits with
  the existing scopes (`operations` and `macos` included) and no AI attribution.

## Review focus

The cases no step's own feature asks for and a person meets first. Each gets its test in the step that builds it.

1. **The tree changes between the plan and the act**: a source renamed, replaced by a link or by a folder, a link put
   on the way to the destination, a new file in a folder being deleted permanently, a target name taken after the
   question — each act checks again and skips, refuses or asks; nothing acts on what the user did not confirm.
2. **Cancel at every moment**: on the question, during the walk, between two items, inside a 5 GB file, during the
   verify, while a conflict question waits — the run ends `Cancelled` with its done part, no temporary file left, no
   real name touched, the source of a cross-volume move never removed for an item not checked.
3. **Replace under pressure**: a locked existing file answered Replace for one item and then a read-only one; Replace
   on a file the disk cannot fit; Replace where the existing item is a folder (never offered); "replace if older" for
   all meeting a newer item; Resume meeting a file that changed after the check.
4. **The Trash says no**: the first of ten items refused by a volume without a Trash; Cancel on the no-Trash question
   leaves all ten; Delete removes exactly the ten listed; the sandbox's own `.Trash` and the sandbox's files are never
   items.
5. **A foreign volume**: `a:b.txt`, `CON?`, a trailing dot, `Photo` and `photo` together, a 255-character name in
   UTF-16 units, a 4 GB file on FAT32, a read-only mount — all found in the plan, listed in the question, never
   halfway through the copy.
6. **Names at the edge**: a non-UTF-8 name (through the fakes), a case-only rename, a rename to its own name, a new
   folder named `.`, `a/b` or a taken name, "keep both" past `name 9999`, a temporary name for a 255-byte name.
7. **Moving onto itself**: a folder copied or moved into its own child, a copy `Into` its own folder, a move to the
   folder it is already in, two panels showing the same folder.
8. **Metadata lost on the way**: a destination without extended attributes (the fake copier), a foreign owner, the
   quarantine mark and the Finder tags — each loss a report line, the copy kept.

## Acceptance

- Every operation's cases pass in the sandbox, negatives first.
- A delete goes to the Trash by default; nothing is replaced without asking.
- A cancelled operation leaves no half-written file under a real name.
- A new file never replaces an existing item; a copy under a new name stays in its folder.
- A copy by mask copies only the matching files and creates no empty folder.
- A copy keeps dates, permissions, extended attributes and Finder tags; what a destination cannot keep is reported.
- With verify on, a written file whose hash differs is failed and never takes the real name.
- A delete the Trash cannot take deletes nothing until the user chooses the permanent delete and confirms it.
- A name, a case clash or a size the destination refuses is listed in the plan before anything is written.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built on 2026-12-08 in 20 steps (29 commits, with the review fixes and this record) on `feat/005-first-operations`,
each step implemented and reviewed by subagents; then the whole branch was reviewed twice and fixed in 3 more commits
("The final review", below). Done on 2026-12-09, after the user's look (below).

### Built

- **The contracts** (plan [01](./01-contracts/readme.md)): the operation grown (`MakeFile`, `Destination` `Into` or
  `As`, `CopyOptions` with the mask `NamePattern` and the verify, `Operation::kind()` and `OperationKind` in the
  core); the exact names (`Entry::from_os`, `exact`, `os_name`), so no path is joined from a lossy name; the progress
  (phase, current item, time left), the report's typed lines with `land_on` and `written_to`, `OperationStarted`,
  the summary and `Snapshot.operation` through the whole stack; the name, transfer and no-Trash questions, the
  answered destination, the refused names and the notes, the protected "for all" per reason, and several default keys
  per action.
- **`commander-macos` and the three ports** (plan [02](./02-macos-and-ports/readme.md)): the crate with the only
  `unsafe` of the workspace in its `ffi` (pathconf, the ACL, the creation date, the flags, the file URL); the `Trash`
  port in the core with `MacTrash` (Put Back), `SandboxTrash`, `RefusingTrash` and `FakeTrash`; the `Volumes` port
  with `DestinationLimits` (characters, length, case, file size), `LocalVolumes` and `FakeVolumes`; the `Copier` port
  with `DiskCopier` (clone, data in cancellable blocks, each kind of metadata on its own, flags, read-back, the
  uncached reader) and `FakeCopier`, and `Kept::of`, what a copy kept.
- **The single deletion point and the executor** (plan [03](./03-executor/readme.md)): `deletion.rs`, the only code
  that removes, replaces or renames onto a name, on `Admitted` paths; the `clippy.toml` ban widened to every such call
  and its allowlist guard in `scripts/check-crate-deps.ts`; the executor's four phases (plan, confirm, act, report)
  for every operation: the new folder and file, the delete to the Trash with the no-Trash question and the permanent
  delete post-order, the copy's plan (walk, mask, specials, limits, conflicts, space) and acts (temporary names,
  clone, data, metadata, flags, verify with BLAKE3, the conflict decisions, the protected item, Resume, errors,
  cancel), the move within and across volumes, the merge, the rename and the copy under a new name; composed behind
  the guard in every mode, the stand-in and its hack removed.
- **The module, the UI and the cases** (plan [04](./04-module-ui-cases/readme.md)): `commander-module-file-operations`
  with its eight actions on their keys (F5, Shift+F5, F6, Shift+F6, F7, Shift+F4, F8 and Delete, Shift+F8 and
  Shift+Delete), registered in every build; the progress and the outcome in every kit (`useOperation`, `useOutcome`,
  the kit's `Outcome`, the new screenshots); the case file's simulated volume, locked files, FIFOs and permission
  checks; `fixtures/sandboxes/file-operations.toml` (16 negative and 19 positive cases) with its goldens, played by
  the engine and by the UI.
- **At the end**: 1439 Rust tests (40 in `commander-e2e`), line coverage 96.1 %; 662 UI unit tests, 99.2 % lines,
  94.9 % branches; 344 Playwright tests (172 in each of WebKit and Chromium); 93 tests of the scripts.
  `npm run pre-push` and `npm run test:e2e` pass (every golden and screenshot unchanged); `cargo check -p
  commander-app --release` and `npm run build` pass, and the release-only test
  `the_release_composition_uses_the_mac_trash` passes under `--release`.

### Acceptance

- **Every operation's cases pass in the sandbox, negatives first**: `the_file_operations_cases_hold`
  (`crates/e2e/tests/sandboxes.rs`) against `fixtures/sandboxes/golden/file-operations.txt`, and
  `app/ui/e2e/sandboxes.spec.ts` playing the same 35 cases on the screen.
- **A delete goes to the Trash by default; nothing is replaced without asking**: F8 and Delete are the Trash, the
  permanent delete is its own action (`the_trash_and_the_permanent_delete_have_their_keys`) whose question defaults to
  Cancel (`the_permanent_delete_defaults_to_cancel`); a conflict is always asked, defaulting to Skip
  (`replace_swaps_atomically` after its answer; the cases "a copy onto an existing file answered Skip keeps it" and
  "a locked item is never replaced without its own answer").
- **A cancelled operation leaves no half-written file under a real name**: `a_cancelled_copy_leaves_no_half_file`,
  and every copy and cross-volume move test ends by checking that no `.ccpart-` name is left; the case "Cancel on a
  conflict question leaves no half file".
- **A new file never replaces an existing item; a copy under a new name stays in its folder**:
  `a_new_file_never_replaces` (`crates/operations/tests/make.rs`), the cases "a new file never replaces" and "a copy
  under a new name stays in its folder".
- **A copy by mask copies only the matching files and creates no empty folder**: `copies_by_mask_without_empty_folders`
  and the case "a copy by mask *.txt creates no empty folder".
- **A copy keeps dates, permissions, extended attributes and Finder tags; what a destination cannot keep is
  reported**: `copies_a_tree_keeping_metadata` (an extended attribute and the modification date, end to end),
  `lost_metadata_is_reported` (`crates/operations/tests/copy.rs`), the copier's own tests of each kind of metadata
  (permissions, the ACL, the creation date, the tags, `crates/operations/src/disk_copier.rs`) and `Kept::of`'s tests
  (`crates/core/src/disk.rs`).
- **With verify on, a written file whose hash differs is failed and never takes the real name**:
  `a_verify_mismatch_never_takes_the_real_name`; the case "a copy with verify on writes the file".
- **A delete the Trash cannot take deletes nothing until the user chooses the permanent delete and confirms it**:
  `a_trash_unavailable_deletes_nothing_on_cancel`, `a_trash_unavailable_after_three_asks_for_the_seven_left`
  (`crates/operations/tests/delete.rs`) and the two no-Trash cases of the case file.
- **A name, a case clash or a size the destination refuses is listed in the plan before anything is written**:
  `refused_names_are_listed_before_anything_is_written` and the case-clash tests (`crates/operations/tests/
  copy_plan.rs`); the cases `a:b.txt` on `msdos`, the 5 GB file on 32-bit file sizes and the FIFO. One gap is a known
  issue: two incoming names that differ only in Unicode normalisation
  ([`core-case-clash-without-normalisation.md`](../../known-issues/core-case-clash-without-normalisation.md)).
- **`npm run pre-push` passes; the docs describe what was built**: `npm run pre-push` and `npm run test:e2e` passed on
  2026-12-08 at the last commit before this record; the docs were written by each step that made them true and
  checked by step [04/05](./04-module-ui-cases/05-docs-and-conclusions.md).

### The user's look

Done on 2026-12-09: the user followed all 35 cases of `sandbox/file-operations/EXPECTED.md`, negatives first, and
every case behaved as expected (the hand checks on a disk without a Trash stay parked). The changes the user asked
for during the look were made on `main` the same day:

- an operation that did nothing and has a reason (a copy into itself, a FIFO, a read-only volume) ends in a dialog
  with OK instead of the strip; the rule is the core's (`OperationOutcome::display`);
- "Keep both", "Rename the existing", the sandbox's Trash and a new folder's proposed name number as `a (2).txt`;
- a locked or read-only item asks "“a.txt” is locked. Replace it anyway?" with "Yes, replace" and "No", Escape and
  the × stopping the run (plan [006](../006-dialogs/readme.md), decision 9);
- the copy's own mask goes with plan [026](../026-select-by-mask/readme.md), and copy and move in the background
  come with plan [027](../027-background-copy/readme.md).

The check as it was written: `npm run dev:sandbox --
file-operations`, `sandbox/file-operations/EXPECTED.md` followed negatives first: F7 makes a folder and the cursor
lands on it; F5 copies with its question, progress and outcome; Shift+F6 renames; F8 moves to the sandbox's Trash;
Shift+F8 asks with Cancel as the default; a conflict offers its answers; a case marked as proved by the runner only is
skipped by hand. Two checks need what a sandbox cannot give, and `EXPECTED.md` asks for them by hand: the system's
Trash on a volume without one answers `MacTrash` with `NSFeatureUnsupportedError` and the no-Trash question is asked
(parked until someone has such a disk), and the Trash takes a link itself, never its target. A change the user asks
for is made in the plan and step it belongs to; then this plan, plan 04 and step 04/05 become ✔️ done.

### Decided

- The design's decisions stand ([`00-design.md`](./00-design.md), "Decisions"). The controller's rulings R0–R7 were
  folded into the step files before the first step: every agent's call 7–24 of the design taken as recommended (the
  user's word: work autonomously, take the recommended), call 9 overriding plan 006's call 15 (the new folder's name
  is asked by the executor); 03/01 split in two (the deletion point, then the executor's frame); a new item always has
  a plain start name; the verify syncs before its uncached read; reserved Windows names not refused; `pattern.rs` of
  plan 012's design renamed `name_pattern.rs`. The agent's calls of each plan were taken as written, with the changes
  each plan's conclusions name, and wait for the user's confirm.
- Changes to the design's "Implementation", each written into `00-design.md` and the step's text by this step:
  `OperationError::Failed.report` is a `Box<OperationReport>`, the wire unchanged (01/03); `ffi::file_url` returns an
  `Option`, a NUL in a path being `MacTrash`'s `Failed { kind: "invalid-input" }` (02/02); APFS reports 56 file size
  bits and `apfs_volume` too (02/03); `MetadataFacts::USER_FLAGS` is `0x0000_ff1f`, the modification date is set
  before the creation date, `acl` is an `Option<Acl>` with `Unreadable`, and `Metadata::of_attribute` leaves out the
  system's `com.apple.provenance` (02/04); a new item's path, never `home` itself, is admitted `Role::New` (03/02);
  `NamePattern::excludes`, an excluded folder dropped with its content, and a case-only match with an existing entry a
  conflict, not a refusal (03/04); a move never offers Resume, its source removed only when its stamp still matches
  (else kept with `core.report.kept.source-changed`), and a copy under a new name re-asks a taken name under its field
  (03/06); the goldens hold the actions, the keymap and `home` once per feature (04/04).
- The review fixes that changed behaviour, each in its plan's conclusions: the deletion guard sees `cfg_attr` and the
  lint groups, and bans `libc`'s removals and `tempfile`'s `persist` (03/01); the no-Trash path walks before it asks,
  and a Retry admits the item again (03/03); a replaced item is never left hidden in silence, a folder made by the run
  is never merged, and Rename the existing never renames a name that is not UTF-8 (03/05); a dialog is never taller
  than the window, a report line names its kind in words and a failure shows its reason without a click (04/02); a
  locked sandbox can be started again (04/04).
- A typed destination's `~` is not expanded: it is reported missing under its field, nothing is written (plan 010's
  `expand_path` will serve it).
- Outside the plans: `CLAUDE.md`'s repository map names `commander-macos` and the module `file-operations` as built.

### The final review

Two reviews of the whole branch (the executor, `commander-macos`, `clippy.toml` and the guard; then the core, the
engine, the module, the app, the UI and the docs) found nothing critical. Fixed in three commits, each behaviour with
its test written failing first:

- **The protected item**: an existing item's owner, flags and mode are read with `symlink_metadata`, so one the user
  cannot read (mode `000`, another user's) is still asked the protected question (or skipped as another user's); one
  whose metadata cannot be read at all is asked as read-only. It was parked; the extended attributes' read needed read
  access and failed open.
- **Replace swaps only the answered item**: right before the swap, the item at the name must be the one the user
  answered about (kind, device, inode); another item put there since is asked about again (the copy and the move
  within one volume).
- **The temporary names**: a temporary name already taken is never written to nor removed (a leftover, an old item
  kept hidden, another run's); a temporary file that cannot be removed is a report line naming its hidden path
  (`core.report.kept.temporary`).
- **A masked move within one volume** walks the folders like a copy and renames each kept entry on its own, folders
  made as for a copy; a source folder still holding what the mask left out stays. Before, it moved nothing silently.
- **A refused run** still sets the metadata of the folders it made (they were left `0700`).
- **The guard** counts each allowlisted file's `#[expect]`s (one per banned call; the deletion point's four) and
  refuses an inner `#![...]` naming the lint in any file, which would lift the ban for a whole crate.
- **The Trash's outcome**: a permanent delete after the no-Trash question is a line of its own kind
  (`deleted-permanently`, `core.report.deleted-permanently`), and the summary says it: "Moved 2 items to the Trash; 1
  deleted permanently." or, when none went to the Trash, "Deleted 1 item permanently." (golden case 30).
- **Rename and copy under a new name** act on the cursor's entry while another entry is selected (`check_listed`;
  the module test `a_new_name_is_asked_for_the_cursor_while_another_entry_is_selected` and the case "a rename takes
  the cursor's entry while another entry is selected").
- **The panels after an operation**: a refused run or one cancelled before its acting phase lists nothing again; a
  re-listing keeps each cursor on its name (a name to land on wins) and the selection by name, unless the run
  completed (the goldens' cursors no longer jump to `..`).
- **The UI's Escape test** gets the cancelled outcome the core always sends; the step text that said "no outcome is
  shown" is corrected.
- **The docs**: `PathLimits::file_size_bits` (APFS answers 56), the plans' conclusions (above and in each plan), the
  architecture, deletion safety, testing and quality docs, and three known issues (below).

After it: 1463 Rust tests (40 in `commander-e2e`), line coverage 96.2 %; 663 UI unit tests, 99.2 % lines, 94.9 %
branches; 346 Playwright tests (173 in each browser); 96 tests of the scripts. `npm run pre-push`, `npm run
test:e2e:core`, `npm run test:e2e:ui` and `cargo clippy --workspace --all-targets --release -- -D warnings` pass; the
goldens changed only where a ruling changed what happens (the panels kept after an operation, case 30's line, the new
case 35), no screenshot changed.

### Parked

Each plan's conclusions list its review minors, none a breach. The ones a person meets first:

- The UI's sandbox spec cannot see the cursor land on a new item (the mocked re-listing puts it on `..`); the core's
  golden proves it (04/04).
- The system's Trash on a volume without a Trash, and a link trashed as itself, are checked by hand only
  (`EXPECTED.md`), until someone has such a disk; a sandbox always composes the sandbox's Trash, so these two checks
  need a release build.
- From the final review, each a known issue: a walk goes on into a volume mounted inside a folder
  ([`operations-walk-crosses-mount-points.md`](../../known-issues/fixed/operations-walk-crosses-mount-points.md)); a change
  of case may replace an item put at the new name in the instant before the rename
  ([`operations-rename-case-race.md`](../../known-issues/operations-rename-case-race.md)); on the real disk, paths
  under `/tmp`, `/var` and `/etc` are refused
  ([`operations-real-disk-refuses-system-links.md`](../../known-issues/operations-real-disk-refuses-system-links.md)).
- From the final review, minors: Resume on a protected item ignores the protected answer and fails at the append;
  Resume opens the existing file for writing before it checks its type; a failed read of the folder's names for a free
  name ends the run instead of the item; the no-Trash Cancel line names the first item, even a skipped one; a move
  across volumes removes the source even when the copy kept its metadata in part (the design's rule); the guard does
  not blank raw strings nor see a nested `clippy.toml`; `MacTrash` takes a relative path; a request refused `Busy`
  while another runs is not seen; a panel showing a folder inside a deleted or moved item is not listed again; the
  re-listing matches a panel by path, not zone; the dry run's note key is the UI's; the test
  `move_cursor_publishes_the_panel` (`app/tauri/src/commands.rs`) flaked once under load (step 01/03's run).
- Recorded from the steps' ledger: step 03/03's review noted that the walk lists a folder with `read_dir` (a folder
  swapped for a link between its look and its read is followed for the listing, every act still refusing the link)
  and that the Trash's `Failed` answer with its Retry's second check is untested; step 04/04 fixed the release
  build's unused test imports inherited from plan 006 (`cargo clippy --release` passes).

### Left for later

- Deferred: "Exact names for non-UTF-8 entries" and "Showing an operation's outcome in the UI" are done, their files
  and rows removed; the known issue of non-UTF-8 names is fixed and moved to `fixed/`; the hack "No file operations
  until plan 005" is gone. No new deferred item.
- A new known issue:
  [`core-case-clash-without-normalisation.md`](../../known-issues/core-case-clash-without-normalisation.md) (case
  clashes among incoming names have no NFC/NFD normalisation; a clash the plan misses fails the item at the exclusive
  rename, never replaces).
- The next plan in the agreed order is 009 (selection and folder sizes), which reuses `NamePattern` as built.
