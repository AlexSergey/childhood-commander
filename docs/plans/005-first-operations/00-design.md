# 005 — The first operations: new folder, copy, move, delete: design

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** operations, core, engine, system,
modules, testing, sandbox, app, ui, docs

**Updated:** 2026-12-07 — additions from the feature catalogue; what plan 006 hands this plan. 2026-12-08 — a volume
without a Trash, names and sizes a destination refuses.

## Intent

The user's task (translated): "Draft plan 005: the first modules of operations — creating folders, copying, moving,
deleting."

## Goals

1. **Four operations**: a new folder, copy, move (and rename, a move within a folder), delete — on the entry under the
   cursor or on the selection, from the active panel to the other one.
2. **Safe by construction** ([`../../restrictions/deletion-safety.md`](../../restrictions/deletion-safety.md)):
   nothing destructive without the user's explicit action and a confirmation; delete to the Trash by default, a
   permanent delete separate; an existing item never replaced without asking; links copied as links, never followed.
3. **Fast and visible**: a long operation runs off the UI's thread, streams its progress (items, bytes, the current
   file, the time left), can be cancelled and ends in a defined state with a report.
4. **Every case tested in the sandbox** (plan [004](../004-sandbox/readme.md)) before anything runs on a real disk.

Added on 2026-12-07 from the feature catalogue:

5. **A new empty file** (Shift+F4 in the classic layout): asks for the name, creates the file empty in the active
   panel's folder and puts the cursor on it. Opening it in the editor is plan
   [014](../014-editor-and-text-compare/00-design.md)'s; until then the file is only created.
6. **Copy under a new name in the same folder** (Shift+F5 in the classic layout): the copy dialog opens with the
   destination set to the entry's own folder and its name selected for editing.
7. **Copy or move only the files matching a mask**: an option of the copy and move dialog, "Only files matching",
   `*` by default.
8. **What a copy keeps**: the dates (modified and created), the permissions, the owner when the user may set it, the
   ACLs, the extended attributes and with them the Finder tags and the quarantine mark. What a destination cannot
   keep (a volume without extended attributes, an owner the user may not set) is reported per item, never silently
   dropped.
9. **Verify the copy after writing**: an option of the copy and move dialog, off by default, that compares the hash
   of each written file with its source's.

Added on 2026-12-08 (the user, asking whether copying to an NTFS drive with a third-party driver works):

10. **A volume without a Trash**: when the Trash cannot take an item (a volume of another file system, a network
    share, a drive macOS gives no Trash), the item is never deleted for good on its own; the user is offered the
    permanent delete as a separate, explicit choice, with its own confirmation naming the items.
11. **What a destination refuses is found in the plan**: a name its file system cannot hold (`:`, `?` and the like on
    NTFS or FAT), two names that differ only in case on a case-insensitive destination, a file over FAT32's 4 GB;
    each is listed per item before anything is written, never found halfway through the copy.

## Non-goals

- The dialogs' design (plan [006](../006-dialogs/readme.md)): this plan uses its confirmation and its conflict
  question.
- Queues of operations, background operations while browsing other folders, resuming an interrupted operation, the
  journal: plan [020](../020-background-operations/00-design.md).
- Copying to a remote place: plan [022](../022-connections/00-design.md); archives: plan
  [016](../016-archives/00-design.md).
- Creating symbolic links and Finder aliases: plan [018](../018-properties-and-columns/00-design.md).
- Choosing and saving the selection: plan [009](../009-selection-and-folder-sizes/00-design.md).

## Design

### Where the code lives

- **`commander-operations`** (plan 002): the only crate that writes to the user's files. It executes an `Operation`
  the engine hands it: `MakeFolder { in, name }`, `Copy { items, to }`, `Move { items, to }`, `Delete { items, mode:
  Trash | Permanent }`. The single deletion point is here; `clippy.toml` lets nothing else delete or overwrite, and a
  test checks that it is the only one.
- **The modules** (`commander-module-folders`, `commander-module-copy-move`, `commander-module-delete`, or one module
  `file-operations` — open question 1) declare the actions (their texts, where they apply) and turn the target into an
  `Operation` as data; they never write.
- **`commander-macos`** is created if a call needs it (the Trash with Put Back support, `clonefile` for an instant
  copy on APFS, keeping extended attributes and ACLs); every call behind a port, `unsafe` only in its `ffi`.

### How an operation runs

1. The user runs an action (F5, F6, F7, F8 or ⌘ keys; the keymap of plan 002 until the hotkeys module).
2. The module builds the `Operation`; the engine **plans** it: walks the sources (links not followed), sums the items
   and bytes, finds conflicts at the destination, checks free space and permissions — nothing written yet.
3. The UI shows the confirmation with the plan's summary (plan 006); for a copy or a move with conflicts, the conflict
   question per item or for all.
4. `commander-operations` executes it item by item: each act checked again right before it (the path is still what the
   plan saw); a copy is written to a temporary name and renamed into place, so a cancelled copy leaves no half file
   under the real name; a move within a volume is a rename, across volumes a copy then a delete of the source only
   after the copy is verified.
5. Progress events; cancel stops between items (inside a big file at the next block) and reports what was done.

### The additions of 2026-12-07

- **`Operation` grows** (`crates/core/src/operation.rs`): `MakeFile { parent, name }`; `Copy` and `Move` take a
  `Destination` instead of a bare folder — `Into(Location)` (a folder, the names kept) or `As { folder, name }` (one
  item under a new name; rename is `Move` with `As` in the same folder) — and `CopyOptions { only: Option<NamePattern>,
  verify: bool }`.
- **A new file** is created with `O_CREAT | O_EXCL`: an existing item of that name is never replaced, the name dialog
  of plan 006 says the name is taken. The name is checked by the core like a folder's.
- **The mask** (`NamePattern` in `commander-core`, no IO, its syntax set by plan
  [017](../017-compare-sync-and-file-tools/00-design.md)): masks with `*` and `?`, `;` between masks, those after `|`
  excluding, a trailing `/` for folders only, a mask without wildcards matching part of a name; case ignored, as the
  file system is. One parser serves this option, the selection of plan 009 and the search of plan 012. Under a mask, folders are walked and only the
  matching files copied; a folder that would end up empty is not created. The plan step counts only what matches.
- **Keeping the metadata**: within an APFS volume `clonefile`; otherwise `copyfile` with its "all" flags (data,
  permissions and ACLs, extended attributes, dates), both behind a port of `commander-macos`. After each item the
  executor reads back what was kept; a difference becomes a `Kept::Partly { lost: Vec<Metadata> }` line of the report
  (`Metadata`: dates, permissions, owner, acl, extended attributes, tags), worded by the core.
- **Verify**: after a file is written and before it is renamed into place, the executor hashes the source and the
  written file (BLAKE3, a dependency of `commander-operations`, recorded in `docs/dependencies.md` when built) and
  reads the written one past the system's cache (`F_NOCACHE`, through `commander-macos`), so the check reads the
  disk, not memory. A mismatch leaves the temporary file removed, the real name untouched and the item failed in the
  report. Without the option, a copy is checked by its size and the metadata read back; a move across volumes deletes
  its source only after that check (and the hash, when asked).

### The additions of 2026-12-08

- **Any mounted volume is a folder tree**: the operations use only the system's file calls, so a volume served by a
  third-party file system driver (NTFS with write support, exFAT, FAT) is copied to and from like any other; `clonefile`
  is tried only within APFS, `copyfile` serves the rest. A volume macOS mounts read only is refused in the plan step.
- **No Trash**: the Trash port answers `TrashUnavailable` (the system's own refusal, kept in the report) instead of
  failing the item; the delete stops before that item and asks plan 006's `delete_question` again with the permanent
  delete as its only destructive answer and the items named; Cancel leaves them in place. Nothing falls back to a
  permanent delete by itself.
- **The destination's limits** come from the volume (`pathconf`'s name length and case sensitivity, the file system's
  name from `statfs`), read once in the plan step through `commander-system`; the core checks each target name and
  size against them (`DestinationLimits`, no IO) and the plan lists `Refused { item, reason }` per item: an invalid
  character, a name too long, a case clash, a file too large. The user sees them in the confirmation and the report;
  the rest of the operation proceeds only after that confirmation.

### Safety, checked by tests

- A delete acts only on the entries the plan listed and the user confirmed; an entry that appeared since is not part
  of it.
- Never through a link out of the selection; never into the source itself (copying a folder into its own child is
  refused).
- In a development build only inside a sandbox (plan 004).

### What plan 006 hands this plan

Added on 2026-12-07 with plan 006's "Implementation" ([`../006-dialogs/00-design.md`](../006-dialogs/00-design.md),
"What plan 005 wires"). Plan 006 is built first and leaves these interfaces, which this plan's executor and module
use and does not redefine:

- **The port**: `Operations::run` takes `questions: &dyn Questions`; `Questions::ask(Question) -> Result<Reply,
  Unanswered>` blocks the operation's thread until the answer; Cancel ends the run `Cancelled` with its done part.
- **The builders** (`commander-core`): `delete_question`, `transfer_question` (the destination, "Only files matching"
  and "Verify" passed as its fields), `conflict_question`, `error_question`, `protected_question`, `form_question`;
  `transfer_question` and `form_question` return `Result<Question, QuestionError>` (their fields are checked: a field
  twice, a choice selecting no option). The engine skips a confirmation whose setting
  (`core.confirm.trash|copy|move|drop`) is off; the permanent delete, the conflict and the protected item are always
  asked.
- **The destination's label**: plan 006 adds no text for the transfer's destination field, so this plan adds its key
  to `crates/core/locales/en.json` (and the catalog of `texts.rs`) with the field; then the UI e2e's invented
  `e2e.destination.label` (`app/ui/e2e/fixtures/questions.ts`, which builds the copy and move questions with it) is
  replaced by that key.
- **The policies**: `RunPolicies` (one per run) with `conflict`, `error` and `protected`, each taking the item, whether
  more items remain (the "for all" box) and the port; `ConflictPair`, `ItemFacts`, `Prefix`, `ConflictDecision`,
  `SkipReason::text` for the report; `is_prefix_of` (`commander-operations`) for Resume.
- **The names**: `check_new_name` and `NameSet` (a text field's `TextRule::NewName { taken }`) for a new folder, a new
  file and a rename; `free_name(name, kind, taken)` for "keep both" and "rename the existing" (`None` past
  `name 9999` or past the longest name); `Question::with_problems` to ask again when a create finds the name taken.
- **What stays this plan's**: reading flags and permissions in the plan step, applying Replace, Keep both, Rename the
  existing and Resume (the prefix checked again right before the append), clearing the locked flag only on the item
  answered and only after the answer, listing every skip in the report, and the sandbox cases on real files that
  plan 006's design lists under "Testing".

### Repository

The commit scope `operations` is added to `.commitlintrc.cjs` and `docs/quality.md`.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-04 (the recommended ones, and one addition on plan 004):

1. **One module, `file-operations`**, with four actions sharing the planning, the progress and the report.
2. **Plan 006 is built before plan 005**, so 005 never ships a temporary dialog; the priority list orders them so.
3. **Instant copies on APFS** (`clonefile`), as Finder does.

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

4. **A new empty file in this plan** (Shift+F4), created and selected; the editor comes with plan 014.
5. **Copy under a new name** (Shift+F5) is the copy dialog with the destination in the same folder, not a separate
   action; `Destination::As` serves it and rename alike.
6. **Copy or move by mask** is an option of the copy and move dialog, with the one `NamePattern` of the core; empty folders
   are not created.
7. **Everything the system lets a copy keep is kept** (dates, permissions, owner, ACLs, extended attributes, Finder
   tags, the quarantine mark), and what was lost is reported per item.
8. **Verify by hash is an option, off by default**, reading the written file from the disk, not the cache.
9. **The queue, background operations, resume and the journal are plan 020**; this plan keeps one operation at a
   time.
10. **Symbolic links and aliases are created by plan 018**; this plan only copies, moves and deletes them as
    themselves.

The user's answers of 2026-12-08:

11. **A failed move to the Trash never becomes a permanent delete on its own**: the permanent delete is offered as a
    separate choice with its own confirmation.
12. **A destination's file system limits are checked in the plan**, per item, before anything is written.

## Agent's calls (to check)

1. Rename is a move within a folder (Shift+F6 in the classic layout), in this plan.
2. A permanent delete is offered only with an explicit modifier (Shift+Delete or Shift+F8) and its own confirmation.
3. The report after an operation lists what failed and why, with the core's texts; nothing is retried silently.
4. BLAKE3 for the verify: the fastest of the permissive hashes; plan 017's checksum files may add others.
5. The quarantine mark is kept on a copy (as Finder does), so a downloaded file stays checked by Gatekeeper.
6. The access date is not kept: reading the source already changes it.
