# 005/03 — The executor

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** operations, core, engine, testing,
store, sandbox, macos, app, docs

The code that changes the user's files, and the only one. `deletion.rs` of `commander-operations` becomes the single
deletion point (the exclusive rename first, then remove, the Trash, the atomic swap and the case-only rename, each
with its first caller), the `clippy.toml` ban widens to every call that removes, replaces or renames, and
`scripts/check-crate-deps.ts` fails on any `#[expect(clippy::disallowed_methods` outside its allowlist. On top of it
the executor (`Executor`, `DiskPorts`) runs every operation in four phases — plan, confirm, act, report — on the three
ports of plan 02: a new folder and a new file, the delete to the Trash with the no-Trash question and the permanent
delete post-order, the copy's plan (the walk, the mask, special files, the destination's limits, conflicts, space,
the transfer question asked again on an edited destination), the copy's acts (the temporary names, clone, data,
metadata, flags, verify, `Kept`, the conflict decisions, the protected item, Resume, errors, cancel), the move within
and across volumes, the merge, the rename and the copy under a new name. The last step composes it behind the guard
in every mode and removes the stand-in. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The
single deletion point", "The executor", "The questions this plan adds", "The app and the UI": `compose`, "Tests":
operations, app); decisions 3, 5–8, 11 and 12; agent's calls 1–3, 5, 6, 9–17, 20, 22–24 of the design; review focus
1–8 of [the global plan](../readme.md).

**Depends on:** plan [01](../01-contracts/readme.md) (the grown `Operation`, `Destination`, `CopyOptions`,
`OperationKind`, `NamePattern`, `Entry::os_name`, the grown `OperationProgress` with `Phase`, `OperationReport.lines`,
`land_on` and `written_to`, `ReportLine`, `LineKind`, `name_question`, `transfer_fields`, `no_trash_question`,
`destination_answer`, `conflicts_note`, `space_note`, `TransferFacts`, `RefusedView`, the protected policy per `Why`)
and plan [02](../02-macos-and-ports/readme.md) (the core's `Trash`, `TrashError` with its `text`, `Copier`,
`CopyError`, `Metadata`, `MetadataFacts`, `Kept`, `Volumes`, `VolumeFacts`, `DestinationLimits`, `LimitProblem`;
`SandboxTrash`, `RefusingTrash`, `MacTrash`, `LocalVolumes`, `DiskCopier`, `Host.volumes`; `FakeTrash`, `FakeCopier`,
`CopierCall`, `FakeVolumes`, `apfs_volume`; `commander-macos`' safe functions, `UF_IMMUTABLE` and `is_locked`). Plan
04 runs, draws and proves what it builds.

## Steps

| #   | Step                                                                             | Status      | Consumes           |
| --- | -------------------------------------------------------------------------------- | ----------- | ------------------ |
| 01  | [The single deletion point and the widened ban](./01-the-deletion-point.md)      | ✔️ done     | plan 02            |
| 02  | [The executor's frame and new items](./02-the-executors-frame-and-new-items.md)  | ✔️ done     | plans 01, 02       |
| 03  | [Delete: the Trash, the no-Trash question, the permanent delete](./03-delete.md) | ✔️ done     | 03/01, 03/02       |
| 04  | [The copy's plan and its question](./04-the-copy-plan.md)                        | ✔️ done     | 03/02, 03/03       |
| 05  | [The copy's acts](./05-the-copy-acts.md)                                         | ✔️ done     | 03/01–03/04        |
| 06  | [Move, merge, rename and copy under a new name](./06-move-and-rename.md)         | ✔️ done     | 03/01–03/05        |
| 07  | [The composition](./07-the-composition.md)                                       | ✔️ done     | 03/01–03/06, 02/03 |

The steps run in the order of the table: from 02 on, each one grows `executor.rs` and
`crates/operations/tests/support/`. Until step 07 the executor was built and tested on fixture sandboxes but composed
nowhere: every composition kept `NoOperations` until step 07 replaced it, so no step before 07 could change a file
through the app. No step of
this plan changes an IPC type (`written_to` comes with plan 01).

Every commit builds and passes clippy on its own: a function of `deletion.rs`, a field or method of the executor's
`Run`, or a helper of `tests/support/` lands with the step that first calls it (dead code is a warning under
`-D warnings`). A test file of `crates/operations/tests/` that leaves a helper of `support` unused declares it as the
existing test crates do, `#[expect(dead_code, reason = "a shared test module; this crate uses part of it")] mod
support;`; one that uses every helper declares it without the expectation (an unfulfilled expectation is a warning
too). Each step that grows `support` runs clippy over every test file.

## Agent's calls (to check)

1. **The ban on `std::fs::rename` meets one more production call**: `crates/store/src/settings_file.rs`
   (`keep_aside`, which moves a damaged settings file aside inside the app's own data folder). It joins the
   allowlist of `#[expect(clippy::disallowed_methods`, with the reason "the app's own data folder, never a user
   file"; the design's allowlist records it (03/01). Alternative: rewrite `keep_aside` through `tempfile` (it would
   still rename). Cost if wrong: one line of the allowlist.
2. **The tests' own renames go through `FixtureTree::rename`** — the six `fs::rename` calls of today's tests
   (`crates/operations/src/{guarded/tests.rs, reach/tests.rs, trash.rs}`, `crates/sandbox/src/{cli.rs,
   generate/tests.rs}`) move to it in 03/01, so the ban holds in tests too without a second `#[expect]`.
3. **`SandboxTrash` renames through the deletion point**: it admits the item (`Role::Existing`) and its place in
   `home/.Trash` (`Role::New`) with its own `Reach::Sandbox(root)` and calls `deletion::rename_new`, taking the next
   free name on `Exists`; no `renameat_with` is left in `trash.rs`. The one `trashItemAtURL` call of
   `commander-macos/src/trash.rs` gets its `#[expect(clippy::disallowed_methods, …)]` in the same step, when the ban
   that makes it necessary lands (03/01).
4. **The temporary name's `<run>` is the executor's run number** (an `AtomicU64` of `Executor`, from 1), not the
   engine's `OperationId`, which `Operations::run` does not receive; `<n>` grows until the exclusive create succeeds,
   and the name is cut (at a character boundary when it is UTF-8) until `DestinationLimits::check_name` accepts it.
   Both arrive with their first user, the copy's acts (03/05).
5. **The integration tests build their sandbox from public parts**: `crates/operations/tests/support/mod.rs` makes a
   `FixtureTree` with the marker (`SandboxMarker::render`), opens `SandboxRoot` and composes `Executor` with the
   fakes; the crate's private `test_sandbox` stays for the unit tests. "Meanwhile" changes (a source renamed, a link
   put on the way, an item added before the act) are made by a `Questions` wrapper (`Meanwhile`) that changes the
   tree when a given question is asked, then answers by script; a cancel inside a file or the verify is made by a
   `ProgressSink` that cancels the run's token at the first progress a test names (`run_cancelling`) (03/02, 03/03).
6. **A new item's name is checked against the volume before it is made**: the make step reads the parent's
   `VolumeFacts` (a read-only volume refuses the run with `core.operation.refused.read-only`) and checks the answered
   name with `DestinationLimits::check_name` (a refused name is asked again under the field), so a new folder named
   `a:b` on a FAT disk is refused like a copied one (03/02).
7. **Nothing to confirm, nothing asked**: when the plan refuses every item (the destination's limits, special files),
   no question is asked and the run ends `Done` with the refused lines (03/04).
8. **Special files are refused in every operation's plan**, the delete included: a FIFO, a socket or a device is a
   `Refused` line `core.report.failed.special`, never opened, never unlinked (03/03).
9. **A folder that keeps a child is kept silently**: a permanent delete reports `core.report.kept.new-items` only
   when every listed child was removed and the folder still holds something; a folder whose child failed or was
   skipped is kept without a second line (03/03).
10. **The protection facts come from the copier**: the executor reads an existing target's owner, mode and flags with
    `Copier::read_metadata`, so `FakeCopier::owned_by` can stand in for a foreign owner, which a test cannot make
    without root (03/05).
11. **A case-only rename is a rename of the same inode**: `deletion.rs` gains `rename_case(from, to)`, which checks
    right before the call that `to` resolves to the same device and inode as `from` and only then renames without
    `RENAME_EXCL`; any other existing `to` is `Exists` (03/06).
12. **The engine's end-to-end path waits for plan 04**: the module that requests operations is registered in 04/04,
    so 03/07 proves the composition through `Composition.operations` on a sandbox; the engine's commands play the
    same operations in 04/04's cases.
13. **The executor's keys land with the code that emits them**: `core.operation.refused.read-only` (03/02),
    `core.report.failed.locked|special`, `core.report.skipped.changed`, `core.report.kept.new-items` (03/03),
    `core.operation.refused.into-itself|same-folder` (03/04), `core.report.failed.verify|no-free-name|changed`,
    `core.report.skipped.not-owner` and one key beyond the design's first list, `core.report.skipped.answered` (a Skip
    the user chose: every skip is listed) (03/05), each added to `crates/core/locales/en.json` and the catalog of
    `texts.rs` by that step (the core's test `english_has_no_key_the_core_never_emits`). The Trash's
    `core.report.trash-unavailable` and `core.report.failed.failed` come with `TrashError::text` (plan 02).
14. **Every source is admitted in the plan too**: the executor admits each item before its question (a refusal
    refuses the run before anything is asked, as the guard would) and again right before its act (03/03, 03/04).

## Conclusions

Built in 7 steps, 12 commits (steps 01, 03, 04, 05 and 06 with their review's fixes), on `feat/005-first-operations`
(`b99ec8d`, `68a3db1`, `531b3bf`, `5feacf0`, `35ff4ef`, `e81ba84`, `3cdd184`, `63debb7`, `e9ea901`, `8bf884b`,
`1dfd6d9`, `32b620e`).

- **Built**: `deletion.rs` (`rename_new`, `remove`, `trash`, `swap`, `rename_case`), the widened ban in `clippy.toml`
  and its allowlist guard in `scripts/check-crate-deps.ts`, `FixtureTree::rename` (01); `Executor` on `DiskPorts`, the
  phases told in the progress, the new folder and the new file (02); the delete to the Trash with the no-Trash
  question and the permanent delete post-order (03); the copy's plan (`plan/select.rs`, `plan/confirm.rs`: the walk,
  the mask, specials, the destination's limits, conflicts, space, the transfer question asked again on an edited
  destination or mask) (04); the copy's acts (`temp_name.rs`, clone, data, metadata, flags, `verify.rs` with BLAKE3,
  `Kept`, the conflict decisions, the protected item, Resume, errors, cancel) (05); the move within and across volumes,
  the merge, the rename and the copy under a new name (06); the executor composed behind the guard in every mode with
  the Trash of the mode, `NoOperations`, `adapters.rs` and the hack removed (07). The integration tests live in
  `crates/operations/tests/`.
- **Decided** (the rulings of the reviews):
  - the guard also sees `cfg_attr` and the lint groups (`clippy::all`, `clippy::style`, `warnings`); `libc`'s
    removals and renames and `tempfile`'s `persist` are banned, the store's `atomic.rs` allowlisted; truncating calls
    stay unbanned, held by review (01);
  - a new item's planned path is `parent.join(<start name>)` admitted `Role::New`: the reach never admits `home`
    itself (02);
  - the no-Trash path walks the items before it asks, and a Retry admits the item again; a per-act refusal of the
    reach is that item's line, while `make.rs`, with one item, refuses the run (03);
  - `NamePattern::excludes`: an excluded folder is dropped with its content and the exclusions apply under a folder
    kept whole; an incoming name that matches an existing entry only by case is a conflict (folders merge), and case
    clashes are counted among the incoming names only; the plan is split into `select` and `confirm` (04);
  - an old item a Replace could not remove is renamed back to a visible free name with `core.report.kept.replaced`,
    never left hidden; a folder the run itself made fails like a file instead of merging; Rename the existing never
    renames a name that is not UTF-8 (`core.report.failed.not-renamed`); the loops that look again at a taken name are
    bounded (05, 06);
  - a move never offers Resume; a moved source is removed only if its stamp (device, inode, mode, size, modification
    and change times) still matches the one taken before its copy, else kept with `core.report.kept.source-changed`;
    a copy under a new name asks a taken name again under its field (06);
  - the guard's test of an `As` or `MakeFile` target outside the sandbox came with the composition (07).
- **Parked** (review minors, none a breach): no guard against a nested `clippy.toml` or a crate-level lint override; raw
  strings are not blanked by the guard; a `make.rs` problem dropped on an invalid field id (it cannot be today); the new
  file's `EEXIST` path and a cancel before the create untested; `Confirming` told after `Acting` on the no-Trash path; a
  FIFO inside a walked folder reported at the act, not in the plan; the no-Trash Cancel line names the first root; a
  failed `volumes.facts` loses its error kind; a failed read-back writes no `KeptPartly` line; a Resume's Retry after a
  partial append repeats until Skip; a failed `free()` ends the run instead of the item; `rename_case` accepts any
  same-inode target (a hard link renamed onto its twin is a no-op reported done); no test of a one-volume merge with a
  skipped child, of the three-attempt limit or of the copy under a new name's folder branch; the composition's wildcard
  arm answers a refusing Trash; the release-only test `the_release_composition_uses_the_mac_trash` runs under
  `--release` only (run once by 04/05); the walk lists a folder with `read_dir`, which would follow a folder swapped for
  a link between its look and its read (every act still refuses the link on the way); the Trash's `Failed` answer and
  its Retry's second check are untested (step 03's review).
- **Fixed by the final review** (once parked here): the allowlist's `#[expect]`s are counted per file and an inner
  `#![...]` naming the lint is refused; a folder emptied by the limits under a mask is not made
  (`without_emptied_folders`, fixed by step 05 already); an existing item whose metadata cannot be read is asked the
  protected question; a Replace, within one volume too, swaps only the item the user answered about. And, found by
  it: a temporary name already taken is never written to nor removed, a temporary file that cannot be removed is a
  report line, a masked move within one volume moves the kept entries one by one, a refused run still sets its made
  folders' metadata, and a permanent delete after the no-Trash question is reported as such (the global plan, "The
  final review").
- **Left for later**: nothing deferred.
