# 005 — The first operations: new folder, copy, move, delete: design

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** operations, core, engine, system,
macos, modules, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-07 — additions from the feature catalogue; what plan 006 hands this plan. 2026-12-08 — a volume
without a Trash, names and sizes a destination refuses; the section "Implementation" and its plans; the rulings on
the step files and their cross-check (the contracts below follow the steps).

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
  file system is. One parser serves this option, the selection of plan 009 and the search of plan 012. Under a mask,
  folders are walked and only the matching files copied; a folder that would end up empty is not created. The plan step
  counts only what matches.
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
  file and a rename; `free_name(name, kind, taken)` for "keep both" and "rename the existing" (`name (2).ext`, the
  user, 2026-12-09, was `name 2.ext`; `None` past `name (9999)` or past the longest name); `Question::with_problems` to ask again when a create finds the name taken.
- **What stays this plan's**: reading flags and permissions in the plan step, applying Replace, Keep both, Rename the
  existing and Resume (the prefix checked again right before the append), clearing the locked flag only on the item
  answered and only after the answer, listing every skip in the report, and the sandbox cases on real files that
  plan 006's design lists under "Testing".

### Repository

The commit scope `operations` is added to `.commitlintrc.cjs` and `docs/quality.md`.

## Implementation

Written on 2026-12-08, from what plans 002, 003, 004, 006 and 008 built (`main` at `114239d`). Every contract below is
exact: a step that needs a change to it changes it here first, in the same commit, and names it in its plan's
conclusions. The agent's calls this section takes are listed after the existing ones (7 onwards).

### What exists and this plan changes

- **The operation as data** (`crates/core/src/operation.rs`): `Operation { MakeFolder { parent, name }, Copy { items,
  to: Location }, Move { items, to: Location }, Delete { items, mode } }`, `Operations::run(&Operation, &CancelToken,
  &mut dyn ProgressSink, &dyn Questions)`, `OperationProgress { items_done, items_total, bytes_done, bytes_total }`,
  `OperationReport { items_done, failures, dry_run }`, `OperationOutcome`. No new file, no destination under a new
  name, no options, no mask.
- **The checks before the port**: `check_listed` (`crates/core/src/listed.rs`, a plain name for a new folder, the two
  shown folders as a destination), `GuardedOperations` and the dry run (`crates/operations/src/guarded.rs`,
  `dry_run.rs`: `would_be_acts`, `OperationKind`), the reach (`reach.rs`: `Reach`, `Admitted`, `Role`).
- **The Trash** (`crates/operations/src/trash.rs`): the port `Trash::trash(&Admitted)`, `SandboxTrash` (a FIFO counted
  as a folder, its own stem split instead of `split_extension`, its own `free_name`, a check then `fs::rename`, which
  is not atomic) and `RefusingTrash`.
- **The stand-in**: `NoOperations` behind `GuardedOperations` (`app/tauri/src/adapters.rs`, `compose.rs`; the hack
  "No file operations until plan 005").
- **The engine's run** (`crates/engine/src/operations.rs`): one operation at a time on the thread
  `commander-operation`, `Throttle` (the first progress at once, then one per clock second, the last kept), `end`
  (re-lists the panels showing a touched folder, the cursor on the first row).
- **The names**: `Entry.name: String`, built by `to_string_lossy` (`crates/system/src/local_source.rs`); the panel's
  path joined from that lossy name (`crates/engine/src/panels.rs`, `listed`): the known issue
  [`system-non-utf8-names.md`](../../known-issues/fixed/system-non-utf8-names.md).
- **The keys**: `ActionDescriptor.default_key: Option<KeyChord>`, one key per action; no F-key is bound.
- **The UI**: `lastOutcome` kept and never drawn (`app/ui/src/state/reduce.ts`; deferred
  `operation-outcome-in-ui.md`); `useOperation` words only "{done} of
  {total} done"; the e2e builds the transfer question with an invented label `e2e.destination.label`
  (`app/ui/e2e/fixtures/questions.ts`).
- **The deletion ban**: `clippy.toml` forbids `std::fs::remove_file`, `remove_dir` and `remove_dir_all`; a rename onto
  an existing name, `rustix`'s `unlink` or `rmdir` and a system call are held by review.

This plan adds the executor and the single deletion point to `commander-operations`, creates `commander-macos` and the
module `file-operations`, gives the executor three ports (the Trash, the copier, the volumes) with their fakes, grows
the operation, the progress and the report, fixes the exact names, draws the outcome in every kit and proves every
act on real files in the sandbox.

### Where the code lives

| Crate / folder                    | Files added or changed                                                                                     |
| --------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| `commander-core`                  | `operation.rs` (grows), `destination.rs`, `name_pattern.rs`, `volume.rs` (`Volumes`, `VolumeFacts`, `DestinationLimits`), `disk.rs` (`Trash`, `Copier`, `Metadata`, `Kept`), `report.rs` (the report's lines and the summary), `name_question.rs`; `entry.rs`, `listed.rs`, `question.rs`, `run_policies.rs`, `module.rs`, `command.rs`, `event.rs`, `texts.rs`, `locales/en.json` changed |
| `commander-macos` (new)           | `lib.rs`, `ffi.rs` (the only `unsafe`), `trash.rs` (`MacTrash`), `metadata.rs`, `volume.rs`               |
| `commander-operations`            | `executor.rs`, `executor/plan.rs`, `executor/walk.rs`, `executor/make.rs`, `executor/delete.rs`, `executor/copy.rs`, `executor/transfer.rs`, `executor/conflict.rs`, `executor/verify.rs`, `executor/temp_name.rs`, `deletion.rs` (the single deletion point), `disk_copier.rs`; `trash.rs`, `dry_run.rs`, `guarded.rs` changed |
| `commander-system`                | `local_volumes.rs` (`LocalVolumes`); `local_source.rs` (exact names, special kinds)                      |
| `commander-engine`                | `operations.rs` (`OperationStarted`, the time left, the summary, the cursor after a run); `panels.rs` (exact paths); `registry.rs` (`default_keys`) |
| `commander-testing`               | `fake_trash.rs`, `fake_copier.rs`, `fake_volumes.rs`; `fake_source.rs` (an exact name), `fixture_tree.rs` (`fifo`, `rename`), `tree_snapshot.rs` (specials unopened) |
| `commander-module-file-operations`| `modules/file-operations`: `lib.rs`, `actions.rs`, `locales/en.json`, its tests                           |
| `commander-sandbox`               | `Case.volume` (`VolumeSpec`), `[[case.fifo]]`, `FileSpec.locked`, `Expected.mode` and `.locked`, their checks, the checklist's runner-only mark |
| `commander-e2e`                   | the runner's `FakeVolumes`, the operation lines, `fixtures/sandboxes/file-operations.toml` and its goldens |
| `commander-app`                   | `compose.rs` (the executor, `Host.volumes`), the module registered, `adapters.rs` and `NoOperations` removed, the bindings |
| `app/ui`                          | `ipc/` types, `state/` (`operation.title`, `lastOutcome` with its summary), `logic/use-operation.ts`, `logic/use-outcome.ts`, the kit's `Outcome`, both kits, `en.json`, the e2e and screenshots |
| repository                        | `clippy.toml` (the ban widened), `scripts/check-crate-deps.ts` (the deletion point's guard), `Cargo.toml` (`libc`, `objc2`, `objc2-foundation`, `blake3`), `deny.toml` unchanged unless `cargo deny` asks |

`.commitlintrc.cjs` and `docs/quality.md` already list the scopes `operations` and `macos` (added by plan 001): the
design's "Repository" line needs no change, and this plan checks it rather than edits it.

### The operation (`commander-core`, `operation.rs`, `destination.rs`, `name_pattern.rs`)

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    /// A new folder in `parent`; `name` is the name dialog's start value: one plain name, never empty (the core's
    /// "New folder" made free in the folder by the module, `start_name`).
    MakeFolder { parent: Location, name: String },
    /// A new empty file in `parent`, created exclusively; `name` as for a folder.
    MakeFile { parent: Location, name: String },
    Copy { items: Vec<Location>, to: Destination, options: CopyOptions },
    Move { items: Vec<Location>, to: Destination, options: CopyOptions },
    Delete { items: Vec<Location>, mode: DeleteMode },
}
impl Operation {
    /// Sources, then the parent or the destination's folder (unchanged meaning).
    pub fn locations(&self) -> Vec<&Location>;
    /// What it is, for the dry run's log, the title and the summary.
    pub fn kind(&self) -> OperationKind;   // moved from commander-operations' dry run into the core
}

/// Where a copy or a move writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// Into the folder, each item under its own name.
    Into(Location),
    /// One item under `name` in `folder`; a rename is a `Move` with `As` in the item's own folder.
    As { folder: Location, name: OsString },
}
impl Destination {
    pub fn folder(&self) -> &Location;
    /// The target path of `item` (its exact file name for `Into`).
    pub fn target_of(&self, item: &Path) -> Option<PathBuf>;
    /// `As` in the folder that holds `item`: asked with the name question, never the transfer question.
    pub fn is_rename_of(&self, item: &Location) -> bool;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CopyOptions {
    /// "Only files matching"; `None` is `*`.
    pub only: Option<NamePattern>,
    /// Hash each written file against its source before it takes the real name.
    pub verify: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum OperationKind { MakeFolder, MakeFile, Copy, Move, Rename, CopyAs, Trash, DeletePermanently }
```

- **`check_listed`**: `MakeFolder` and `MakeFile` take `parent` among the shown folders and a plain `name` (never
  empty: an empty name would make the would-be path `parent/`, which the reach refuses);
  `Copy` and `Move` take listed sources and `to.folder()` among the shown folders; `As` takes exactly one item and a
  plain name; `Delete` as today. A destination the user types later in the transfer dialog is the user's own word and
  is checked by the reach, not by `check_listed` (call 17).
- **`NamePattern`** (`name_pattern.rs`, no IO): `NamePattern::parse(&str) -> Result<NamePattern, PatternProblem>`;
  `matches(&self, name: &str, kind: EntryKind) -> bool`; `excludes(&self, name: &str, kind: EntryKind) -> bool` (a mask
  after `|` leaves the name out, whatever the includes say; step 03/04); `is_everything(&self) -> bool`. Syntax: masks
  with `*` and `?`, `;` between masks, masks after `|` exclude, a trailing `/` matches folders only, a mask without a
  wildcard matches a part of the name, case ignored by `to_lowercase`. `PatternProblem { Empty, TwoBars, EmptyMask }`
  with `text()` (`core.field.problem.pattern.<kebab>`). An exclusion alone (`|*.tmp`) means "everything but". Under a
  mask folders are walked, only matching files are taken, and a folder that ends up empty is not created; the plan
  counts only what matches. An excluded folder is dropped with its content, and the exclusions still apply under a
  folder kept whole (03/04). Plans 009, 012 and 017 reuse it; plan 017 may extend the syntax without breaking these
  forms.
- **`would_be_acts`** (dry run and guard) learns `MakeFile` and `As`: `to` is `Destination::target_of` (and
  `parent.join(name)` for a new item); the record's `operation` is `Operation::kind()`.
- **`kind()`**: `Copy` with `As` is `CopyAs`; `Move` with `As`, one item and `to.is_rename_of(item)` is `Rename`, any
  other `Move` is `Move`. `OperationKind` gains `TS` with its first type on the wire (`OperationStarted`).

### Exact names (`entry.rs`, `local_source.rs`, `panels.rs`, `fake_source.rs`)

```rust
pub struct Entry {
    /// The name as shown; lossy (U+FFFD) when the system's name is not valid UTF-8.
    pub name: String,
    /// The system's exact name, kept only when it differs from `name`.
    pub exact: Option<OsString>,
    pub kind: EntryKind, pub size: u64, pub modified: Option<Timestamp>, pub hidden: bool,
}
impl Entry {
    /// `name` and `exact` from the system's name: `exact` is set only when it is not valid UTF-8.
    pub fn from_os(name: &OsStr, kind: EntryKind, size: u64) -> Entry;
    /// The exact name to join to a path.
    pub fn os_name(&self) -> &OsStr;
}
```

- `LocalFolderSource::entry_of` builds with `from_os`; `Panel::listed` joins `entry.os_name()` and `Panel::ancestor`
  joins the exact components of the path (going up lands on a non-UTF-8 folder again: `Arrival::Up.left` and the panel's
  `land_on` are `OsString`), so every `EntryRef` and every `Location` an operation gets is the exact path; the executor
  reads names with `Path::file_name()` (`OsStr`), never from `EntryRef.name`. Two entries can no longer share a path.
- The display name stays lossy everywhere it is shown (`EntryView.name`, `ItemFacts.name`, the question's names, the
  report's `TextArg::Path`). "Keep both" and "rename the existing" of a non-UTF-8 name number its lossy name (call
  20); the exclusive rename refuses a clash.
- `EntryKind` is unchanged and carries no mark: the panel lists a FIFO, a socket or a device as a file, and the
  executor's walk reads every source with `symlink_metadata` itself (`commander-operations` does not depend on
  `commander-system`).
- Tests: APFS refuses names that are not UTF-8, so the exact name is proved through `FakeFolderSource` (a node with
  bytes `b"bad\xff.txt"`), the panel (`a_lossy_name_keeps_its_exact_path`, `two_lossy_names_never_share_a_path`) and
  the executor's planner on a fake listing; the known issue moves to `fixed/`.

### The executor's ports (`commander-core`, `disk.rs`, `volume.rs`)

The ports live in the core, like `FolderSource`, so their fakes live in `commander-testing` (which depends on the core
alone) and the gate stays in `commander-operations`: only the single deletion point calls `Trash`, and only with an
`Admitted` path (call 7).

```rust
/// Moves an item to the system's Trash; implemented by commander-macos, the sandbox's Trash and the fakes.
pub trait Trash: Send + Sync {
    /// Where the item went. Never deletes: a volume without a Trash answers `Unavailable`.
    fn trash(&self, item: &Path) -> Result<PathBuf, TrashError>;
}
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TrashError {
    /// The system has no Trash for this item's volume; `detail` is the system's own words, kept in the report.
    #[error("the Trash cannot take the item: {detail}")] Unavailable { detail: String },
    /// This build has no Trash (a development build outside a sandbox).
    #[error("this build has no Trash")]                   Refused,
    /// The move failed (`kind` is the IO error's kind name, never a path's content).
    #[error("the move to the Trash failed: {kind}")]      Failed { kind: String },
}

/// The copy primitives the executor needs beyond plain IO; implemented by `DiskCopier`, faked in tests.
pub trait Copier: Send + Sync {
    /// An instant copy (APFS clone) of the file or link `from` to the new path `to`; `to` must not exist.
    fn clone_file(&self, from: &Path, to: &Path) -> Result<(), CopyError>;
    /// The bytes of `from` from `offset` into `to` (created exclusively when `offset` is 0, else appended), in blocks
    /// of 1 MiB, `cancel` checked between blocks, `written` told after each block.
    fn copy_data(&self, from: &Path, to: &Path, offset: u64, cancel: &CancelToken,
                 written: &mut dyn FnMut(u64)) -> Result<(), CopyError>;
    /// Copies what `keep` names from `from` to `to` (permissions, owner, ACL, extended attributes, dates), the
    /// immutable flags excepted (they are set after the rename into place).
    fn copy_metadata(&self, from: &Path, to: &Path, keep: &[Metadata]) -> Result<(), CopyError>;
    /// Sets the flags of `from` (locked, hidden) on `to`.
    fn copy_flags(&self, from: &Path, to: &Path) -> Result<(), CopyError>;
    /// What can be compared after a copy, read without following a link.
    fn read_metadata(&self, path: &Path) -> Result<MetadataFacts, CopyError>;
    /// The file synced, then a reader past the system's cache (`F_NOCACHE`), for the verify.
    fn open_uncached(&self, path: &Path) -> Result<Box<dyn Read + Send>, CopyError>;
}
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CopyError {
    #[error("the copy was cancelled")]               Cancelled,
    #[error("the file system cannot clone")]         CloneUnsupported,
    #[error("the destination exists")]               Exists,
    #[error("the disk is full")]                     NoSpace,
    #[error("permission denied")]                    PermissionDenied,
    #[error("the copy failed: {kind}")]              Failed { kind: String },
}
impl CopyError { pub fn text(&self, name: &str) -> Text; }   // core.report.failed.<kebab>, argument `name`

/// What a copy keeps; a loss is reported per item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Metadata { Modified, Created, Permissions, Owner, Acl, ExtendedAttributes, Tags, Quarantine, Flags }
/// What was read back; `Kept::of(source, copy)` compares them (no IO).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataFacts {
    pub modified: Option<Timestamp>, pub created: Option<Timestamp>, pub mode: u32, pub owner: (u32, u32),
    pub acl: Option<Acl>, pub xattrs: BTreeMap<String, Vec<u8>>, pub flags: u32,
}
impl MetadataFacts {
    /// The user-settable flags a copy keeps: `0x0000_ffff` but `UF_COMPRESSED`, `UF_TRACKED` and `UF_DATAVAULT`
    /// (`0xe0`), which the kernel ignores when they are set (step 02/04).
    pub const USER_FLAGS: u32 = 0x0000_ff1f;
}
/// An extended ACL as read back; an unreadable one is always reported lost, never a failure of the item (02/04).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Acl { Text(String), Unreadable }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept { All, Partly { lost: Vec<Metadata> } }
impl Kept {
    /// Tags are `com.apple.metadata:_kMDItemUserTags`, the quarantine `com.apple.quarantine`, other attributes
    /// `ExtendedAttributes`; the access date is never compared (call 6 of the design).
    pub fn of(source: &MetadataFacts, copy: &MetadataFacts, owner_settable: bool) -> Kept;
    pub fn text(&self, name: &str) -> Option<Text>;   // core.report.kept-partly, `name`, `lost` (TextArg::List)
}
impl Metadata {
    pub const ALL: [Metadata; 9];
    pub fn text(self) -> Text;   // core.metadata.<kebab>
    /// `Tags`, `Quarantine`, else `ExtendedAttributes`; `None` for an attribute the system owns
    /// (`SYSTEM_ATTRIBUTES`: `com.apple.provenance`), never copied nor compared (02/04).
    pub fn of_attribute(name: &str) -> Option<Metadata>;
}
impl TrashError { pub fn text(&self, name: &str) -> Text; }
// core.report.trash-unavailable (`name`, `detail`) | core.report.failed.failed (`name`, `kind`) | core.operation.unavailable

// text.rs — a list argument, joined by the UI in its locale (`Intl.ListFormat`, conjunction)
pub enum TextArg { Count(u64), Size(ByteSize), Date(Timestamp), Path(String), Text(String), List(Vec<Text>) }
```

- `Metadata` is not on the wire (a loss travels as a `Text`): it derives neither `Serialize` nor `TS`.
- `CopyError::CloneUnsupported` is worded `core.report.failed.failed` (`kind` `clone-unsupported`); the executor falls
  back to the data copy and never reports it.
- `copy_metadata` copies each extended attribute on its own, filtered by kind (`Tags`, `Quarantine`,
  `ExtendedAttributes`), the ACL through `commander-macos`, then the owner, the permissions and the dates, so a `keep`
  without one kind keeps every other one. The modification date is set first, then the creation date: setting the
  modification date lowers a later creation date to it, so the reverse order would lose the birth time (02/04).
- `open_uncached` makes the file durable first (`fsync`) and then reads past the cache (`F_NOCACHE`): the verify reads
  the disk, not dirty pages. Only the verify calls it; without verify nothing is synced.

```rust
/// What the executor needs to know about a volume before it writes there.
pub trait Volumes: Send + Sync {
    /// The facts of the volume holding `path` (an existing folder).
    fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError>;
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VolumeFacts {
    /// `st_dev`: two paths with the same device are on one volume (a move is a rename).
    pub device: u64,
    /// `statfs`' type name (`apfs`, `hfs`, `msdos`, `exfat`, `ntfs`, `smbfs`, a driver's own name).
    pub file_system: String,
    pub read_only: bool,
    /// `clonefile` works (APFS).
    pub clones: bool,
    /// Whether the system gives this volume a Trash; advisory: only the sandbox's Trash reads it (call 19).
    pub trash: bool,
    pub free: Option<ByteSize>,
    pub limits: DestinationLimits,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VolumeError { #[error("the volume could not be read")] Unreadable }

/// The names and sizes a destination accepts; pure, built from the volume's answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestinationLimits {
    pub name_max: u32,               // `_PC_NAME_MAX`, in bytes of UTF-8 (APFS, HFS+) or UTF-16 units (FAT, exFAT, NTFS)
    pub name_units: NameUnits,       // Utf8Bytes | Utf16Units
    pub case: CaseRule,              // Sensitive | Insensitive (`_PC_CASE_SENSITIVE`)
    pub characters: CharacterRule,   // Unix (only `/` and NUL) | Windows (`\ / : * ? " < > |`, control characters,
                                     // a trailing dot or space)
    pub max_file_size: Option<ByteSize>,   // from `_PC_FILESIZEBITS`: 32 bits → 4 GiB − 1 (FAT32)
}
impl DestinationLimits {
    /// The rule of each file system name: `msdos`, `exfat` and any name containing `ntfs` (third-party drivers
    /// included) are Windows-named and count UTF-16 units; the others are Unix-named. A value the volume did not
    /// give takes the safe default (case insensitive, 255, no size limit).
    pub fn of(file_system: &str, name_max: Option<u32>, case_sensitive: Option<bool>, file_size_bits: Option<u32>)
        -> DestinationLimits;
    pub fn check_name(&self, name: &str) -> Result<(), LimitProblem>;
    pub fn check_size(&self, size: ByteSize) -> Result<(), LimitProblem>;
    /// Names of one folder that collide on this destination (case ignored when insensitive), each with the first.
    pub fn case_clashes<'a>(&self, names: &[&'a str]) -> Vec<(&'a str, &'a str)>;
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LimitProblem { InvalidCharacter { character: char }, NameTooLong { max: u32 }, CaseClash { with: String },
                        TooLarge { max: ByteSize } }
impl LimitProblem { pub fn text(&self, name: &str) -> Text; }   // core.report.refused.<kebab>
```

- Only what the volume reports is used, nothing invented: `max_file_size` is `2^bits − 1` for the bits `pathconf`
  gives (a FAT32 driver that reports 33 bits gets 8 GiB − 1). Reserved Windows device names (`CON`, `NUL`, …) are not
  refused: the macOS drivers map them.
- `VolumeFacts.clones` is `file_system == "apfs"`; `trash` is a local, writable volume (`MNT_LOCAL`, not
  `MNT_RDONLY`).
- APFS reports `_PC_FILESIZEBITS` 56 (a limit of `2^56 − 1` bytes, which never bites); `FakeVolumes::apfs_volume`
  reports 56 too, as the real disk does (02/03).

### `commander-macos` (new; the only `unsafe`)

- **Dependencies**: `commander-core`, `libc` (0.2.191, MIT OR Apache-2.0; with the crate, step 02/01), `objc2` (0.6.5,
  MIT) and `objc2-foundation` (0.3.2, MIT; features `std`, `NSFileManager`, `NSURL`, `NSError`, `NSString`; with the
  Trash, their first user, step 02/02), all three already in `Cargo.lock` through Tauri, now direct and pinned in
  `[workspace.dependencies]` (call 8). `unsafe` only in
  `mod ffi`, one operation per block, each with `// SAFETY:`; the crate root has no `#![forbid(unsafe_code)]` (the
  guard's one exception) and `#![deny(unsafe_code)]` with `#[expect(unsafe_code, reason = …)]` on `mod ffi` alone.
- **What rustix already gives safely stays in `commander-operations`**: exclusive renames (`renameat_with` with
  `NOREPLACE`, macOS' `RENAME_EXCL`, and `EXCHANGE`, `RENAME_SWAP`), `fclonefileat`, `fcntl_nocache`, the extended
  attributes, `fchmod`, `fchown`, `futimens`, `openat` with `O_EXCL`, `mkdirat`, `unlinkat`, `statfs`. The crate
  holds only what rustix lacks:

```rust
// ffi.rs — pub(crate); each function safe to call, one `unsafe` operation per block
pub(crate) fn fpathconf(fd: BorrowedFd<'_>, name: PathConf) -> io::Result<Option<i64>>;  // _PC_NAME_MAX, _PC_CASE_SENSITIVE, _PC_FILESIZEBITS
pub(crate) fn fcopyfile_acl(from: BorrowedFd<'_>, to: BorrowedFd<'_>) -> io::Result<()>;  // fcopyfile, COPYFILE_ACL only, null state
pub(crate) fn fsetattrlist_crtime(fd: BorrowedFd<'_>, secs: i64, nanos: i64) -> io::Result<()>;  // ATTR_CMN_CRTIME
pub(crate) fn fchflags(fd: BorrowedFd<'_>, flags: u32) -> io::Result<()>;
pub(crate) fn acl_text(fd: BorrowedFd<'_>) -> io::Result<Option<String>>;  // acl_get_fd_np, acl_to_text, acl_free (declared here: libc lacks them)
pub(crate) fn file_url(path: &Path) -> Option<Retained<NSURL>>;  // step 02/02: fileURLWithFileSystemRepresentation,
                                                            // exact bytes; `None` for a NUL in the path (MacTrash:
                                                            // `Failed { kind: "invalid-input" }`)
pub(crate) fn url_path(url: &NSURL) -> Option<PathBuf>;     // step 02/02: fileSystemRepresentation, its bytes copied

// volume.rs, metadata.rs — the crate's API
pub struct PathLimits { pub name_max: Option<u32>, pub case_sensitive: Option<bool>, pub file_size_bits: Option<u32> }
pub fn path_limits(path: &Path) -> io::Result<PathLimits>;          // the folder opened O_DIRECTORY | O_NOFOLLOW
pub fn copy_acl(from: BorrowedFd<'_>, to: BorrowedFd<'_>) -> io::Result<()>;
pub fn set_created(fd: BorrowedFd<'_>, at: Timestamp) -> io::Result<()>;
pub fn set_flags(fd: BorrowedFd<'_>, flags: u32) -> io::Result<()>;
pub fn acl_text(fd: BorrowedFd<'_>) -> io::Result<Option<String>>;
pub fn acl_text_of(path: &Path) -> io::Result<Option<String>>;     // opened O_SYMLINK | O_NONBLOCK: a link's own, a FIFO never blocks
pub const UF_IMMUTABLE: u32;                                        // the locked flag (`uchg`), libc's value
/// `UF_IMMUTABLE` or `SF_IMMUTABLE` set: the one test of "locked" (deletion, conflicts, the sandbox's checks).
pub fn is_locked(flags: u32) -> bool;
pub fn effective_uid() -> u32;                                      // geteuid: a foreign owner, `owner_settable`

// trash.rs
/// The system's Trash with Put Back: `NSFileManager.trashItemAtURL:resultingItemURL:error:`.
pub struct MacTrash;
impl commander_core::Trash for MacTrash { … }
/// Pure: `NSCocoaErrorDomain` 3328 (`NSFeatureUnsupportedError`) → `Unavailable { detail }`; any other error →
/// `Failed { kind: "<domain> <code>" }`.
pub(crate) fn trash_error(domain: &str, code: isize, detail: String) -> TrashError;
```

The metadata copy is granular: `commander-macos` copies only the ACL (`COPYFILE_ACL`); the permissions, the owner,
the dates and each extended attribute are set by `DiskCopier` through `rustix`, so one kind can be kept or lost
alone (`COPYFILE_XATTR | COPYFILE_STAT` would copy all attributes or none).

`MacTrash` is constructed only by the app in a release build (call 8); no test calls it (tests never touch the real
Trash), and its error mapping is a pure function tested on `NSError` codes as numbers. That 3328 is what a real volume
without a Trash answers is checked by hand: `EXPECTED.md` says so for the case with `trash = false`.

### The single deletion point (`commander-operations`, `deletion.rs`)

```rust
/// The only code that removes or replaces an entry. Every function takes an `Admitted` path.
pub(crate) enum Removal { File, Link, EmptyFolder }
/// `unlinkat`, with `AT_REMOVEDIR` for an empty folder.
pub(crate) fn remove(item: &Admitted, removal: Removal) -> Result<(), RemoveError>;
pub(crate) fn trash(item: &Admitted, trash: &dyn Trash) -> Result<PathBuf, TrashError>;
/// `from` takes the name `to` only if nothing is there (RENAME_EXCL); `Exists` otherwise.
pub(crate) fn rename_new(from: &Admitted, to: &Admitted) -> Result<(), RenameError>;
/// `from` and `to` swap atomically (RENAME_SWAP): Replace; the old item, now at `from`, is then `remove`d.
pub(crate) fn swap(from: &Admitted, to: &Admitted) -> Result<(), RenameError>;
/// A change of case only: `to` must resolve to the same device and inode as `from`, checked right before the
/// rename (no RENAME_EXCL); anything else at `to` is `Exists`.
pub(crate) fn rename_case(from: &Admitted, to: &Admitted) -> Result<(), RenameError>;
#[derive(Debug, thiserror::Error)] pub(crate) enum RemoveError { NotEmpty, Locked, Io(std::io::Error) }
#[derive(Debug, thiserror::Error)] pub(crate) enum RenameError { Exists, Io(std::io::Error) }
```

Each function lands with its first caller, so no commit holds dead code: `rename_new` with the ban (step 03/01, the
sandbox's Trash), `remove` and `trash` with the delete (03/03), `swap` with the copy's acts (03/05), `rename_case`
with the rename (03/06).

- **The ban widened** (`clippy.toml` `disallowed-methods`): besides the three removals, `std::fs::rename`,
  `std::fs::copy` (it overwrites), `rustix::fs::{unlink, unlinkat, rmdir, rename, renameat, renameat_with}`,
  `objc2_foundation::NSFileManager`'s `removeItemAtURL_error`, `removeItemAtPath_error`,
  `trashItemAtURL_resultingItemURL_error`, `moveItemAtURL_toURL_error` and
  `replaceItemAtURL_withItemAtURL_backupItemName_options_resultingItemURL_error`. Each use
  in `deletion.rs` and in `commander-macos/src/trash.rs` (the one Trash call) carries
  `#[expect(clippy::disallowed_methods, reason = "the single deletion point")]`. Tests that rename inside a fixture
  tree call `FixtureTree::rename` (`commander-testing`, one `#[expect]` with its reason). One production call outside
  the user's files stays: `crates/store/src/settings_file.rs`' `keep_aside` (a damaged settings file moved aside in
  the app's own data folder), with its own `#[expect]` and reason.
- **The guard**: `scripts/check-crate-deps.ts` fails on any `expect(clippy::disallowed_methods` outside the allowlist
  `crates/operations/src/deletion.rs`, `crates/macos/src/trash.rs`, `crates/testing/src/fixture_tree.rs`,
  `crates/store/src/settings_file.rs` and the app's one home lookup (`app/tauri/src/lib.rs`) (call 22); an
  `allow(clippy::disallowed_methods` fails everywhere; its tests feed it a stray `#[expect]` (negative first).
- **`SandboxTrash`** moves into `deletion.rs`' world: it implements the core's `Trash`, takes the kind from
  `symlink_metadata` (a FIFO, socket or device is refused `Failed { kind: "special" }`, never counted as a folder),
  numbers with the core's `free_name` (one rule for "name (2).ext", `split_extension` underneath), renames with
  `RENAME_EXCL` and takes the next free name on `Exists` (atomic), and answers `Unavailable` when
  `Volumes::facts(item's folder).trash` is false, so the sandbox can stand in for a volume without a Trash. Its
  exclusive rename is a private function of `trash.rs` until the ban lands (step 02/02); then it admits the item
  (`Role::Existing`) and its place in `home/.Trash` (`Role::New`) with its own `Reach::Sandbox` and calls
  `deletion::rename_new` (step 03/01). `SandboxTrash::new(root, volumes: Arc<dyn Volumes>)`.
- **`TrashError` moves to the core** (above); `commander-operations` re-exports nothing of it; `RefusingTrash` answers
  `Refused`.

### The executor (`commander-operations`, `executor.rs` and `executor/`)

```rust
/// The ports of the executor.
pub struct DiskPorts { pub trash: Arc<dyn Trash>, pub copier: Arc<dyn Copier>, pub volumes: Arc<dyn Volumes> }
/// Runs every operation on the disk the reach admits; each act's paths admitted again right before it.
pub struct Executor { reach: Reach, ports: DiskPorts, runs: AtomicU64 }   // `runs`: the temporary names' run number
impl Executor { pub fn new(reach: Reach, ports: DiskPorts) -> Executor; }
impl Operations for Executor { fn run(…) -> Result<OperationReport, OperationError>; }
/// The real copier: rustix for the file calls, commander-macos for what rustix lacks.
pub struct DiskCopier;
impl Copier for DiskCopier { … }
```

The app composes `GuardedOperations::new(reach.clone(), Arc::new(Executor::new(reach, ports)))`: the guard refuses a
run before it starts and answers the dry run; the executor admits each act (`Reach::admit`) right before it, so a path
that changed since the plan, a link put on the way or a damaged marker refuses that act. One run is four phases, each
told in the progress (`Phase`):

1. **Plan** (`plan.rs`, `walk.rs`; nothing written): each source is admitted (a refusal refuses the run before any
   question) and read with `symlink_metadata` (a link is an item, never followed; a FIFO, a socket or a device is a
   `Refused` line `core.report.failed.special` in every operation, the delete included, never opened); folders are
   walked depth first without following a link (a permanent delete and a copy or move across volumes walk; a Trash
   delete and a move within a volume do not, call 12); the mask keeps matching files and the folders that hold one;
   items and bytes are summed. For a copy or a move: the destination's `VolumeFacts` (a read-only volume refuses the
   run, `core.operation.refused.read-only`); a destination inside a source refuses the run (`.into-itself`); a copy
   `Into` the source's own folder refuses the run (`.same-folder`: Shift+F5 is the way); each target name is checked
   against `DestinationLimits` (characters, length, case clashes among the incoming names, file size) and listed as a
   `RefusedView { name, reason: LimitProblem::text(name) }`; existing targets are found (`ConflictPair`s, counted; an
   incoming name that matches an existing entry only by case on a case-insensitive volume is such a conflict, asked like
   any other, two folders merged, not a refusal: 03/04); the space is compared (`needed`: the bytes not cloned, 0 within
   one APFS volume) with `free`. The notes are `conflicts_note(count)` and `space_note(needed, free)`.
2. **Confirm** (one question before the first act): `delete_question`, `transfer_question` (with `transfer_fields`,
   the refused items and the notes) or `name_question`; a destination the user edited is planned again against the new
   folder and the question asked again with its new facts and the values kept; a destination that does not exist is
   refused under its field (`with_problems`). Nothing left to do after the refusals ends the run `Done` with the
   report's refused lines and asks nothing. A typed destination is the report's `written_to`, so the engine lists a
   panel showing it again.
3. **Act** item by item, in the plan's order, `cancel` checked between items and inside a file between blocks. Before
   each act the source is read again and compared with the plan (kind, device, inode): a change skips the item
   (`core.report.skipped.changed`). Every write lands on a temporary name in the target's folder
   (`.<name>.ccpart-<run>-<n>`, `temp_name.rs`, hidden, cut to the destination's name limit; `<run>` the executor's
   own run number, since `Operations::run` does not receive the engine's id) and takes the real name by
   `rename_new` (`RENAME_EXCL`); a name taken meanwhile becomes a conflict, asked. A cancelled or failed write removes
   its temporary file through the deletion point, so no half file ever has a real name.
4. **Report** (`report.rs`): the counts, the lines, the cursor's landing name.

**New folder, new file** (`make.rs`): the parent's `VolumeFacts` (a read-only volume refuses the run,
`core.operation.refused.read-only`); `name_question(NewFolder | NewFile, name, kind, taken)` with the module's start
name proposed, `taken` the folder's names read now; the answered name checked against the volume's `DestinationLimits`
(a refused one asked again under the field with `LimitProblem::text`), admitted again as `parent.join(<answered name>)`
with `Role::New` (the reach never admits `home` itself, so the new item's path, not its parent, is admitted: 03/02)
right before `mkdirat` (mode `0o777` under the umask) or `openat(O_CREAT | O_EXCL | O_WRONLY, 0o666)`, never replacing;
`EEXIST` asks the same question again `with_problems` (`core.field.problem.taken`); the report's `land_on` is the name,
so the panel puts the cursor on it.

**Delete** (`delete.rs`):

- **To the Trash**: `delete_question(Trash, count, size, names)` (`size` known only when every item is a file, call
  12); each item admitted and given to `deletion::trash`; `Unavailable { detail }` stops before that item and asks
  `no_trash_question(count, size, names, detail)` for it and every item left (a Delete body in Permanent mode, its
  `confirmation()` `PermanentDelete`, always asked, default Cancel, the danger in words): Delete continues with the
  permanent delete of exactly those items; Cancel leaves them in place and the run ends `Cancelled` with what went to
  the Trash. `Refused` fails the item (a development build outside a sandbox never gets here: the guard answers the dry
  run). Every Trash failure's report line is `TrashError::text(name)`.
- **Permanently** (`Shift+F8`, `Shift+Delete`): `delete_question(Permanent, …)`; the plan's walk lists every entry;
  the deletion is post-order: files and links `remove`d, a folder `remove`d only as `EmptyFolder`, so an entry that
  appeared since the confirmation keeps its folder (`core.report.kept.new-items`, only when every listed child was
  removed; a folder whose child failed or was skipped is kept without a second line). A locked item (`uchg`) is failed
  with `core.report.failed.locked` and never unlocked (call 14); a permission error asks `RunPolicies::error`.

**Copy** (`copy.rs`, `conflict.rs`, `verify.rs`):

- A file: within one APFS volume `copier.clone_file` (which keeps the metadata itself); else `copy_data` into the
  temporary name, then `copy_metadata` (`Metadata` all but `Flags`); with verify, BLAKE3 of the source and of the
  temporary file read through `open_uncached`: a mismatch removes the temporary file, leaves the real name untouched
  and fails the item (`core.report.failed.verify`); without it, the size is compared (nothing synced). Then
  `rename_new`, then
  `copy_flags` (a locked source makes a locked copy, after the rename, which a locked file would refuse), then
  `read_metadata` on both and `Kept::of`: a loss is a report line, never silent. The owner is compared only when the
  user may set it: the source's owner is the effective user (`effective_uid()`); the app never elevates, so a foreign
  owner is never reported lost.
- A link: `readlinkat` and `symlinkat` on the temporary name, `rename_new`, its dates set with `AT_SYMLINK_NOFOLLOW`.
- A folder: `mkdirat` with `0o700` while it is filled; its permissions, ACL, attributes and dates last, after its
  content (call 23). An existing folder of the same name is merged: no question, each item inside asked on its own.
- **A conflict** (`RunPolicies` kept for the run): the existing target's `ItemFacts`; for a shorter existing file
  `is_prefix_of` (in blocks, cancellable) before asking, so Resume is offered only on a checked prefix. The existing
  item's owner, mode and flags are read with `Copier::read_metadata` (so a fake can stand in for a foreign owner). A
  locked or read-only existing item is asked `RunPolicies::protected` first, before the conflict's own question and
  whatever its policy says; `NotOwner` is skipped (`core.report.skipped.not-owner`). The decisions: `Skip(reason)` a
  report line (`SkipReason::text` for a stored rule's skip, `core.report.skipped.answered` for a Skip the user chose:
  every skip is listed); `Replace`
  writes the temporary file in full, then `swap`s it with the existing item and `remove`s the old one now at the
  temporary name (call 11), so the existing item stays whole until the new one is complete; the locked flag is cleared
  only on that item, only after the Replace answer, just before the swap; `KeepBoth` writes under
  `free_name(name, kind, taken)`; `RenameExisting` gives the existing item `free_name` by `rename_new`, then writes as
  new; `Resume` reads the prefix again right before appending (a mismatch is asked again as a conflict, with Resume no
  longer offered) and appends with `copy_data(offset = existing length)`; `free_name` returning `None` fails the item
  (`core.report.failed.no-free-name`).
- **An error** of an act (permission, disk full, a read failure): `RunPolicies::error` (Retry, Skip, Skip all,
  Cancel); disk full ends the item, its temporary file removed.

**Move** (`transfer.rs`): within one volume (`device` equal) each top item takes its new name by `rename_new`; a
conflict is asked as for a copy, and two folders are merged by moving each item inside, the emptied source folder then
`remove`d as `EmptyFolder`. Across volumes each item is copied as above and its source removed by the deletion point
(permanently, not to the Trash: the item exists at the destination, call 24) only after that item's check has passed
(size and metadata read back, the hash when verify is on) and only if the source's stamp (device, inode, mode, size,
modification and change times, read right before its copy began) still matches right before the removal; a source
changed meanwhile is kept, with the line `core.report.kept.source-changed`. A folder's source is removed post-order,
only when everything inside was moved. A move never offers Resume (its conflict is asked without it, on one volume and
across volumes; 03/06). **Rename and copy under a new name** are `Move` and `Copy` with `Destination::As` in the item's
own folder: `name_question(Rename | CopyAs, name, kind, taken)` (the item's own name left out of `taken`, so a change of
case only is allowed; a case-only rename on a case-insensitive volume is `rename_case`, a rename onto the same inode
checked right before it). The answered name unchanged does nothing; a name taken meanwhile is asked again under the
field, a copy under a new name included (03/06).

### The questions this plan adds (`commander-core`)

```rust
/// The name dialog the executor asks: a form in the core's texts with one text field `name`
/// (`TextRule::NewName { taken }`), selected whole for a new item and up to the extension for a rename or a copy.
pub fn name_question(purpose: NamePurpose, value: &str, kind: EntryKind, taken: NameSet) -> Question;
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum NamePurpose { NewFolder, NewFile, Rename, CopyAs }
/// The fields of the transfer dialog, worded by the core: `destination` (text, `Required`, selected to the end),
/// `only` (text, `TextRule::Pattern`, value `*`) and `verify` (check box, off).
pub fn transfer_fields(destination: &str) -> Vec<Field>;
/// When the Trash cannot take items: the permanent delete as the only destructive answer, default Cancel.
pub fn no_trash_question(count: u64, size: Option<ByteSize>, names: Vec<String>, detail: &str) -> Question;
/// The answered destination: unchanged → the proposed `Destination`; an absolute path, or a path relative to the
/// source folder, parsed into what the executor checks on disk (`NotAFolder` and `Missing` are found there). Pure.
pub fn destination_answer(value: &str, shown: &str, source_folder: &Path)
    -> Result<DestinationAnswer, DestinationProblem>;
pub enum DestinationAnswer { Proposed, Path(PathBuf) }
pub enum DestinationProblem { Empty, NotAFolder, Missing }   // core.field.problem.destination.<kebab>
/// The transfer question's notes: `core.question.transfer.conflicts` (`count`), `core.question.transfer.space`.
pub fn conflicts_note(count: u64) -> Text;
pub fn space_note(needed: ByteSize, free: ByteSize) -> Text;
/// The start name of a new item, proposed by the module (step 04/01): `core.name.new-folder` or `core.name.new-file`
/// in `locale` (English when the locale has no core dictionary), made free against `taken` with `free_name`.
pub fn start_name(kind: EntryKind, locale: &Locale, taken: &NameSet) -> Result<String, DictionaryError>;
```

- **`TextRule::Pattern`** (new): refuses an answer `NamePattern::parse` refuses, under its field.
- **`QuestionBody::Transfer` grows** (a 006 contract, changed here): `refused: Vec<RefusedView>` (at most
  `FIRST_NAMES`, `RefusedView { name: String, reason: Text }`, the reason naming the item), `more_refused:
  Option<Text>` and `notes: Vec<Text>` (`core.question.transfer.conflicts` "{count} items already exist there; you
  will be asked about each", `core.question.transfer.space` "{needed} needed, {free} free"). `transfer_question` takes
  them as its last argument, `TransferFacts { refused: Vec<RefusedView>, notes: Vec<Text> }`; the UI draws them as
  given.
- **`name_question`'s confirm answers** are `Confirm` with the purpose's label (`core.answer.create`, `.rename`,
  `.copy`) and letter; `confirmation()` is `None` (a form is never skipped by a setting, so Shift+F6 always lets the
  user type, call 10).
- **`RunPolicies::protected`** stores a "for all" answer per `Why` (Replace given for a locked item does not decide a
  later read-only one; call 15, raised by plan 006's final review): two stored decisions, `locked` and `read_only`.
- **The destination's label** is `core.field.destination.label`; `app/ui/e2e/fixtures/questions.ts` drops
  `e2e.destination.label` and builds its copy and move questions with the core's three fields.

### Progress, outcome and the report (`commander-core`, `operation.rs`, `report.rs`, `event.rs`)

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct OperationProgress {                 // no longer `Copy`
    pub phase: Phase,                          // planning | confirming | acting | verifying
    #[ts(type = "number")] pub items_done: u64,
    #[ts(type = "number | null")] pub items_total: Option<u64>,
    pub bytes_done: ByteSize, pub bytes_total: Option<ByteSize>,
    /// The item being handled, its display name.
    pub current: Option<String>,
    /// Filled by the engine from its clock and the bytes per second so far; `None` until a second has passed.
    #[ts(type = "number | null")] pub seconds_left: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "kebab-case")]
pub enum Phase { Planning, Confirming, Acting, Verifying }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct OperationReport {
    #[ts(type = "number")] pub items_done: u64,
    pub bytes_done: ByteSize,
    /// One line per item that failed, was skipped, was refused by the destination, or kept its metadata in part.
    pub lines: Vec<ReportLine>,
    pub dry_run: bool,
    /// The name the panel puts its cursor on after the run (a new item, a renamed one, a copy under a new name);
    /// never sent.
    #[serde(skip)] #[ts(skip)] pub land_on: Option<OsString>,
    /// The folder actually written when the user typed another destination than the proposed one; never sent.
    #[serde(skip)] #[ts(skip)] pub written_to: Option<PathBuf>,
}   // derives Default: builders write `..OperationReport::default()`
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct ReportLine { pub kind: LineKind, pub text: Text }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "kebab-case")]
pub enum LineKind { Failed, Skipped, Refused, KeptPartly }
/// The outcome in one sentence, in the core's words (`core.outcome.<kind>.<end>`): `count` = `items_done`,
/// `failed` = the `Failed` lines; a `Refused` outcome has no argument.
pub fn summary(kind: OperationKind, outcome: &OperationOutcome) -> Text;
/// `core.operation.title.<kind>`, `count` the number of items (1 for a new folder or file).
pub fn operation_title(operation: &Operation) -> Text;
```

- `failures: Vec<Text>` becomes `lines` (its one user, the dry run's refusals, writes `Refused` lines).
- `OperationError::Failed { reason, report: Box<OperationReport> }`: the report is boxed, so a run's `Result` stays
  small (clippy's `result_large_err`); the wire's `OperationOutcome::Failed` is unchanged (step 01/03).
- **Events**: `OperationStarted { operation, kind, title: Text }` (new; `core.operation.title.<kind>` with the count)
  is sent when the run is launched; `OperationProgress` as today with the grown progress; `OperationFinished` gains
  `summary: Text`. `Snapshot` gains `operation: Option<OperationView { id, kind, title, progress:
  Option<OperationProgress> }>` (no progress yet right after the start), so a UI that connects mid-run draws it. The
  `Throttle` keeps the first acting progress's clock second and bytes and computes `seconds_left` (`FakeClock` in
  tests); the phase change is always sent at once.
- **After the run** the engine re-lists the panels showing a touched folder (the sources' parents, the destination's
  folder, `report.written_to`) with `land_on` for the panel showing the landing folder (the parent of a new item, the
  `As` folder; an `Into` copy lands nowhere).

### The module `file-operations` (`modules/file-operations`, `commander-module-file-operations`)

Data only: each action turns the `Target` into one `Operation` and requests it; it never asks and never writes. To
propose a free start name for a new item it reads the folder's names through `cx.folders` (the panel's own port) and
calls `start_name` with `cx.locale` (`ModuleContext` gains `locale: &Locale`). A copy or a move goes `Into` the other
panel's folder, which `Target.other_folder` (new, set by the engine) gives it.

| Action                          | Default keys            | Applies     | Operation                                                                   |
| ------------------------------- | ----------------------- | ----------- | --------------------------------------------------------------------------- |
| `file-operations.copy`          | `F5`                    | `Selection` | `Copy { items, to: Into(other panel's folder), options: default }`          |
| `file-operations.copy-as`       | `Shift+F5`              | `Entry`     | `Copy { [cursor], to: As { own folder, own name }, … }`                     |
| `file-operations.move`          | `F6`                    | `Selection` | `Move { items, to: Into(other panel's folder), … }`                         |
| `file-operations.rename`        | `Shift+F6`              | `Entry`     | `Move { [cursor], to: As { own folder, own name }, … }`                     |
| `file-operations.make-folder`   | `F7`                    | `Anywhere`  | `MakeFolder { parent: folder, name: start_name(Folder, …) }`                |
| `file-operations.make-file`     | `Shift+F4`              | `Anywhere`  | `MakeFile { parent: folder, name: start_name(File, …) }`                    |
| `file-operations.trash`         | `F8`, `Delete`          | `Selection` | `Delete { items, mode: Trash }`                                             |
| `file-operations.delete`        | `Shift+F8`, `Shift+Delete` | `Selection` | `Delete { items, mode: Permanent }`                                      |

- `items` are the selection when it is not empty, else the cursor's entry (plan 009 is not built; the engine's
  `toggle_select` already makes a selection). `Delete` is the forward-delete key; `Backspace` stays `OpenParent`.
- **`ActionDescriptor.default_keys: Vec<KeyChord>`** replaces `default_key` (call 18); the registry refuses any key
  bound twice; `ActionView.keys` lists them, the action bar shows the first.
- Texts (`modules/file-operations/locales/en.json`): `file-operations.action.<name>.name|description` for the eight;
  no other text (every question is the core's).
- Tests (harness, negatives first): `an_empty_folder_offers_no_copy`, `the_parent_row_is_never_an_item`,
  `copy_as_needs_the_cursor`; positive `copy_names_the_selection_into_the_other_folder`,
  `copy_without_a_selection_names_the_cursor`, `rename_is_a_move_as_in_its_own_folder`,
  `a_new_folder_proposes_a_free_start_name`, `the_trash_and_the_permanent_delete_have_their_keys`,
  `every_action_requests_what_check_listed_accepts`.
- The crate is built in step 04/01 and registered with its case file in step 04/04 (a registered module needs its
  case file and goldens).

### The app and the UI

- **`compose`**: `Host` gains `volumes: Arc<dyn Volumes>` (`Host::system()` gives `LocalVolumes`); the Trash by mode:
  `SandboxTrash` (sandbox), `RefusingTrash` (dry run), `MacTrash` (release); `DiskCopier` everywhere;
  `NoOperations`, `adapters.rs` and the hack are removed; `module_ids()` lists `file-operations` in every build (and
  `demo` in debug). No command is added (the eighteen stay); the bindings gain
  `OperationKind`, `Phase`, `OperationView`, `ReportLine`, `LineKind`, `RefusedView` (`Metadata` is not on the wire;
  `TextArg` gains its `list` kind).
- **The UI's state**: `operation: null | { id, kind, title, progress: null | OperationProgress }` and `lastOutcome:
  null | { id, outcome, summary }`; `operation-started` clears `lastOutcome`, so the progress and the outcome never
  show together.
- **`useOperation`** (`logic/`): `OperationModel { title, current, detail, done, total, cancel }`, texts
  `ui.operation.items` ("{done} of {total}"), `ui.operation.bytes` ("{done} of {total}"), `ui.operation.time-left`
  ("{amount}, about {time} left": the amount and the time in one text, no string joined in code; the time by
  `formatDuration` of `i18n/format.ts`), `ui.operation.planning` ("Counting…"); the kit's `ProgressProps` gain
  `detail: null | string` and `current: null | string`.
- **`useOutcome`** (`logic/use-outcome.ts`, the deferred item): the last outcome's `summary`, its lines resolved
  (`OutcomeModel { tone: 'done' | 'warning' | 'failed' | 'cancelled' | 'refused', summary, lines, dryRun, close }`;
  `warning` when a `Done` report has lines), shown until the next operation starts or `close` (UI state only); a
  `dryRun` report adds `core.operation.dry-run`. The kit contract gains `Outcome: ComponentType<OutcomeProps>` drawn in
  `FrameProps.operation` when no operation runs; `ui.outcome.close`, `ui.outcome.lines` ("Details"). Both kits draw
  it; `kit-swap.test.tsx` covers it.
  - **Changed — the user, 2026-12-09: when nothing was done and there is a reason, a dialog with OK instead of the
    strip.** The rule is the core's (`OperationOutcome::display`, carried as `display: OutcomeDisplay` on
    `OperationFinished`): a `Refused` outcome, a `Failed` one with `items_done == 0`, and a `Done` one with
    `items_done == 0` and at least one refused or failed line (copying a FIFO) are `dialog`; a success, a partial
    success, a cancel, only skipped lines and a dry run's report stay `strip`. The kit's `OutcomeDialog` draws it in
    the frame's `question` slot, titled by the summary, its lines the reason first, one OK (`ui.outcome.ok`) with the
    focus; OK, Enter and Escape close it as Close does, and the keymap is paused while it is open. Screenshot
    `outcome-refused-dialog`.
- **Keys**: the core's keymap only; nothing new in the UI.
- **Screenshots** (modern kit, WebKit and Chromium): `operation-planning`, `operation-copying` (current file, bytes,
  time left), `outcome-done`, `outcome-warning` (skipped and kept-partly lines), `outcome-failed`, `outcome-cancelled`,
  `outcome-dry-run`, `question-copy` and `question-move` redrawn with the three fields, `question-copy-refused` (refused
  names and the notes), `question-no-trash`, `question-name-new-folder`, `question-name-rename`; each looked at before
  its commit.
- **UI e2e** (`app/ui/e2e/operations.spec.ts`, negatives first): Escape on the transfer question sends Cancel and no
  outcome is shown; Enter on the no-Trash question sends Cancel; the progress's Cancel sends `cancel_operation`; a
  refused outcome shows its reason; positive: F5 with confirm, the progress, the outcome; F7 types a name; the outcome
  closes.

### Dictionary keys

- **Core** (`crates/core/locales/en.json`, the catalog): `core.field.destination.label`, `core.field.only.label`
  ("Only files matching"), `core.field.only.hint`, `core.field.verify.label` ("Verify each file after copying"),
  `core.field.name.label`; `core.name.new-folder` ("New folder"), `core.name.new-file` ("New file");
  `core.field.problem.pattern.empty|two-bars|empty-mask`,
  `core.field.problem.destination.empty|not-a-folder|missing`;
  `core.question.name.new-folder|new-file|rename|copy-as.title`,
  `core.answer.create|rename.label|key`; `core.question.no-trash.title` ("The Trash cannot take {count} items"),
  `core.question.no-trash.message` ("{detail}"), `core.question.no-trash.danger`; `core.question.transfer.conflicts`,
  `core.question.transfer.space`, `core.question.transfer.more-refused`;
  `core.operation.title.make-folder|make-file|copy|move|rename|copy-as|trash|delete-permanently`;
  `core.operation.refused.read-only|into-itself|same-folder`;
  `core.outcome.<kind>.done|cancelled|failed|refused` (with `count`, `failed`);
  `core.report.failed.cancelled|exists|no-space|permission-denied|failed|verify|locked|no-free-name|special|changed`,
  `core.report.failed.not-renamed`,
  `core.report.skipped.changed|not-owner|answered`,
  `core.report.refused.invalid-character|name-too-long|case-clash|too-large`,
  `core.report.kept-partly` ("“{name}” was copied without: {lost}"),
  `core.report.kept.new-items|source-changed|replaced` (`not-renamed`, `replaced` and `source-changed` added by the
  reviews of 03/05 and 03/06),
  `core.report.trash-unavailable`,
  `core.metadata.modified|created|permissions|owner|acl|extended-attributes|tags|quarantine|flags`.
- **UI** (`app/ui/src/locales/en.json`): `ui.operation.items`, `ui.operation.bytes`, `ui.operation.time-left`,
  `ui.operation.planning`, `ui.outcome.close`, `ui.outcome.lines`; `ui.operation.running` and
  `ui.operation.total-unknown` stay or go as the model needs, each removal checked by knip and the key-type test.

### The sandbox cases (`fixtures/sandboxes/file-operations.toml`)

- **`Case.volume`** (new, `VolumeSpec`): `{ file-system = "msdos", case-sensitive = false, name-max = 255,
  file-size-bits = 32, read-only = false, trash = false }`, every key optional; the runner composes with a
  `FakeVolumes` answering it for every path of the sandbox (the real `LocalVolumes` otherwise). A case with a volume is
  marked "proved by the runner; trying it by hand needs a disk of that kind" in `EXPECTED.md` (call 19). The runner's
  facts are the sandbox's own `LocalVolumes` facts with the case's keys laid over them.
- **`Expected`** gains `mode` (the permission bits) and `locked` (the `uchg` flag), so the after-tree proves
  permissions and the locked item untouched.
- **The layout** gains `locked` on a file (set after its content) and `[[case.fifo]] path` (a FIFO made by the
  generator), so `commander-sandbox` depends on `commander-macos` (the crate table of `check-crate-deps.ts` and of
  `docs/architecture/README.md` gain the edge).
- **Cases**, negatives first: a delete cancelled changes nothing; a permanent delete answered with Enter changes
  nothing; a Trash that cannot take the item deletes nothing on Cancel; a copy onto an existing file answered Skip
  keeps it; "replace if older" for all skips a newer item; Resume refused on a file that is not a prefix; a locked
  item never replaced without its own answer; a copy into its own child is refused; a copy of a link copies the link,
  never its target; a cancelled copy leaves no half file; a name the destination refuses (`a:b.txt` on `msdos`) is
  listed and not written; two names that differ in case on a case-insensitive volume; a 5 GB sparse file to
  `file-size-bits = 32`; a FIFO is refused; a new folder with a taken name asks again; a new file never replaces;
  positive: a new folder and a new file with the cursor on them; copy and move of a tree; copy by mask `*.txt` without
  empty folders; copy under a new name; rename; Replace, Keep both, Rename the existing, Resume on a checked prefix;
  a move within the volume keeps the inode; Trash to the sandbox's `.Trash`; the permanent delete after the no-Trash
  question; verify on. Two cases need a change between the confirmation and the act or a cancel at a byte count,
  which a case file cannot make: "the permanent delete keeps a folder that gained an item" and the cancel inside a
  file are proved by the executor's tests (`crates/operations/tests/`); the case file proves the cancel at a question.
- Each case's steps use `run`, `answer` and `select`; the golden `.txt` and `.json` record the questions, the
  progress phases (not their timing), the outcome lines and the after-tree; the actions, the keymap and `home` are
  written once per feature, not once per case, so a golden stays small (04/04). Event lines: `operation-started id kind
  title`, `operation-progress id phase items=a/b` (bytes and time left left out, so the golden does not depend on the
  disk's speed), `operation-finished id outcome summary lines=[kind:key(..) ..]`. A step that ends an operation waits
  for `operation-finished` and then for each touched panel's `Ready` listing (`End::Operation`), so the re-listing
  never races the barrier.

### Tests (names; negative cases first)

- **core** `operation.rs`: negative `an_as_destination_takes_one_item`, `a_report_never_sends_land_on`; positive
  `make_file_lists_its_parent`, `kind_names_rename_and_copy_as`. `name_pattern.rs`: negative
  `an_empty_pattern_is_refused`, `two_bars_are_refused`, `an_excluded_name_does_not_match`,
  `a_folder_mask_skips_files`; positive `star_matches_everything`, `masks_are_case_insensitive`,
  `a_plain_word_matches_a_part`, `semicolons_join_masks`, a proptest `star_matches_any_name`. `destination.rs`:
  negative `an_empty_destination_is_refused`, `a_relative_path_climbing_out_is_kept_as_typed_for_the_reach`;
  positive `an_unchanged_value_is_the_proposed_destination`, `a_relative_path_joins_the_source_folder`. `volume.rs`:
  negative `fat_refuses_a_colon`, `ntfs_refuses_a_trailing_dot`, `a_long_name_counts_utf16_units_on_exfat`,
  `a_case_clash_is_found_case_insensitive`, `fat32_refuses_4_gib`; positive `apfs_takes_any_name_but_a_slash`,
  `a_driver_named_ntfs_takes_windows_rules`, `unknown_values_take_the_safe_defaults`. `disk.rs`: negative
  `a_lost_tag_is_reported`, `a_lost_quarantine_is_reported`, `a_foreign_owner_is_not_lost_when_unsettable`; positive
  `equal_facts_keep_all`, `the_access_date_is_never_compared`. `entry.rs`: negative
  `a_lossy_name_keeps_its_exact_bytes`; positive `a_utf8_name_has_no_exact`. `listed.rs`: negative
  `make_file_with_a_slash_is_refused`, `an_as_with_two_items_is_refused`, `an_empty_new_item_name_is_refused`;
  positive `a_copy_into_the_other_folder_is_allowed`.
  Questions: negative `the_name_question_is_never_skipped`, `the_no_trash_question_defaults_to_cancel`,
  `a_bad_pattern_is_refused_under_only`, `a_protected_for_all_is_kept_per_why`; positive
  `transfer_fields_are_worded_by_the_core`, `refused_names_stop_at_ten`, `every_builder_makes_a_valid_question` (grown).
  `report.rs`: each kind's summary.
- **macos**: negative `a_missing_file_has_no_metadata`, `an_nserror_of_a_volume_without_a_trash_is_unavailable`
  (codes as numbers); positive `pathconf_reads_the_name_max_of_a_temporary_folder`,
  `copy_acl_keeps_an_access_rule` (temporary tree), `set_created_reads_back`. No test calls `MacTrash`.
- **operations** `deletion.rs`: negative `rename_new_never_replaces`, `remove_refuses_a_folder_that_is_not_empty`,
  `a_locked_file_is_not_removed`, `rename_case_refuses_another_item`; positive `swap_exchanges_two_files`,
  `remove_deletes_an_admitted_file`.
  `trash.rs`: negative `a_fifo_is_refused_not_counted_as_a_folder`, `a_volume_without_a_trash_is_unavailable`,
  `a_name_taken_meanwhile_takes_the_next_free_name`; positive `numbers_with_the_cores_free_name`.
  Executor (`tests/` on fixture sandboxes with `FakeVolumes`, `FakeCopier`, `FakeTrash`, `ScriptedQuestions`):
  negative `cancel_on_the_question_changes_nothing`, `a_cancelled_copy_leaves_no_half_file`,
  `a_verify_mismatch_never_takes_the_real_name`, `a_trash_unavailable_deletes_nothing_on_cancel`,
  `a_permanent_delete_keeps_a_folder_that_gained_an_item`, `a_changed_source_is_skipped`,
  `a_link_on_the_way_refuses_the_act`, `a_copy_into_its_own_child_is_refused`, `a_read_only_volume_is_refused`,
  `refused_names_are_listed_before_anything_is_written`, `a_fifo_is_never_opened`,
  `a_locked_existing_item_is_asked_before_replace`, `not_owner_is_skipped`, `resume_rechecks_the_prefix`,
  `a_new_file_never_replaces`, `make_folder_asks_again_on_a_taken_name`; positive `copies_a_tree_keeping_metadata`,
  `clones_within_apfs`, `copies_by_mask_without_empty_folders`, `replace_swaps_atomically`, `keep_both_numbers`,
  `rename_existing_then_writes`, `resume_appends`, `a_move_within_a_volume_renames`,
  `a_move_across_volumes_deletes_the_source_after_the_check`, `merges_two_folders`, `lost_metadata_is_reported`,
  `trash_then_permanent_after_the_no_trash_answer`, `lands_on_the_new_item`.
- **system** `local_volumes.rs`: negative `a_missing_path_is_unreadable`; positive
  `a_temporary_folder_is_apfs_and_clones`.
  `local_source.rs`: negative `a_fifo_is_listed_as_a_file`.
- **engine**: negative `a_progress_without_a_second_has_no_time_left`, `a_phase_change_is_sent_at_once`; positive
  `the_snapshot_holds_the_running_operation`, `operation_started_carries_its_title`,
  `the_summary_comes_with_the_outcome`, `the_panel_lands_on_the_new_folder`, `time_left_follows_the_fake_clock`,
  `two_lossy_names_never_share_a_path`, `a_typed_destination_is_listed_again`.
- **testing**: `FakeTrash` (records and moves nothing: `trashed()`, `unavailable_for(items, detail)`), `FakeCopier`
  (`new(inner: Arc<dyn Copier>)`, since `commander-testing` cannot name `DiskCopier`: tests pass
  `Arc::new(DiskCopier)`; `losing(Metadata)`, `corrupting_byte(n)`, `failing_at(n, CopyError)`, `no_clones()`,
  `owned_by(path, uid)`, `calls()`), `FakeVolumes` (`with(path_prefix, VolumeFacts)`, the longest prefix,
  `Unreadable` elsewhere) and `apfs_volume(device)`, each with its tests; `TreeSnapshot` records a FIFO, a socket or a
  device unopened.
- **sandbox**: negative `rejects_an_unknown_volume_key`, `rejects_a_mode_over_0o777_in_expect`; positive
  `reads_a_volume`, `reads_a_locked_file_and_a_fifo`. **e2e**: the file-operations cases; the line tests. **app**:
  `the_release_composition_uses_the_mac_trash` (a `cfg(not(debug_assertions))` unit test),
  `module_ids_list_file_operations`, `tests/config.rs` unchanged count.
- **ui**: `logic/use-operation.test.tsx`, `logic/use-outcome.test.tsx` (negatives first: none before any run, a
  refused outcome, a dry run), `state/reduce.test.ts` (started, snapshot, summary), `themes/modern/outcome.test.tsx`,
  `app/kit-swap.test.tsx`, `app/screen.test.tsx`.

### Docs changed by the plan

Each doc is written by the step whose change makes it true; the last step checks and completes.

- `docs/architecture/README.md`: the layers (the executor, the ports), "Crates" (`commander-macos` built,
  `commander-operations` built, `commander-module-file-operations`), "No file operations yet" replaced, "Modules and
  operations" (the phases, the deletion point), "Events and commands" (`OperationStarted`, `summary`,
  `Snapshot.operation`), "Development builds and sandboxes" (the Trash by mode), "UI" (`Outcome`, `useOutcome`).
- `docs/architecture/modules.md`: `default_keys`; a module that requests an operation; the case file's `volume`.
- `docs/restrictions/deletion-safety.md`: every "review, until the file-operations plan" replaced by what enforces it
  now (the deletion point, the widened ban and its guard, the Trash and the no-Trash question, links never followed,
  the exact names, the temporary names), the "Not covered yet" lines removed.
- `docs/restrictions/dependencies.md`: unchanged rules; `docs/dependencies.md`: `libc`, `objc2`, `objc2-foundation`,
  `blake3` (with their licences and users), the tree's package count.
- `docs/testing.md`: the three fakes, the case file's `volume` and `Expected.mode|locked`, the counts.
- `docs/quality.md`: the widened ban and the deletion point's guard; `commander-macos` exists (the `unsafe` paragraph).
- `docs/deferred/`: `non-utf8-names.md` and `operation-outcome-in-ui.md` and their rows removed.
- `docs/known-issues/`: `system-non-utf8-names.md` fixed, moved to `fixed/`, its row moved; the purgeable-space issue
  keeps its row and gains the note that `commander-macos` now exists.
- `docs/hacks/README.md`: "No file operations until plan 005" removed.
- `docs/plans/README.md`: 005's status; `docs/plans/009…/00-design.md` only if `NamePattern`'s final names differ.

### Plans (proposed)

| #   | Plan                   | Steps | After  | What                                                                                     |
| --- | ---------------------- | ----- | ------ | ---------------------------------------------------------------------------------------- |
| 01  | `01-contracts`         | 4     | —      | the operation grown, the exact names, the progress and the report, the questions added   |
| 02  | `02-macos-and-ports`   | 4     | 01     | `commander-macos`, the Trash, the volumes and the copier ports with their real and fake adapters |
| 03  | `03-executor`          | 7     | 01, 02 | the deletion point, make, delete, the copy's plan and acts, move and rename, the composition |
| 04  | `04-module-ui-cases`   | 5     | 03     | the module and its keys, progress and outcome in every kit, the case files, the e2e, the docs |

The steps, one commit each:

- **01**: 01 `Operation` (`MakeFile`, `Destination`, `CopyOptions`, `kind()`), `NamePattern`, `check_listed` (a
  plain, non-empty new item's name), `would_be_acts`, the guard and the engine's `touched_folders` through the whole
  stack (the module does not exist yet: the engine's tests request them); 02 `Entry::from_os` and `exact`,
  `LocalFolderSource`, `Panel::listed` and `Panel::ancestor`, `FakeFolderSource`'s exact names, the known issue fixed
  and moved, the deferred item and row removed; 03 the IPC changes in one commit: `OperationProgress` (phase, current,
  seconds left), `OperationReport.lines`, `land_on` and `written_to`, `OperationStarted`, `summary`,
  `operation_title`, `Snapshot.operation`, the throttle's time left, the landing after a run, the bindings, the UI's
  `ipc/` and `state/` (stored, drawn by 04), the fixtures; 04 `name_question`, `transfer_fields`, `no_trash_question`,
  `destination_answer`, `conflicts_note`, `space_note`, `TextRule::Pattern`, `QuestionBody::Transfer` grown (the UI's
  question body draws the refused and the notes), the protected policy per `Why`, `ActionDescriptor.default_keys` and
  `ActionView.keys` through the stack, `e2e.destination.label` replaced, the screenshots `question-copy|move` redrawn.
- **02**: 01 `commander-macos` with `ffi` (pathconf, the ACL copy, the creation date, the flags, the ACL's text),
  `UF_IMMUTABLE` and `is_locked`, its tests, `libc` in the workspace, `docs/dependencies.md`, the guard's unsafe
  exception checked; 02 the core's `Trash`, `TrashError` and its text, `MacTrash` and `file_url` (`objc2`,
  `objc2-foundation`), `SandboxTrash` fixed (kind, `free_name`, `RENAME_EXCL`), `RefusingTrash`, `FakeTrash`; 03 the
  core's `Volumes`, `VolumeFacts`, `DestinationLimits`, `LimitProblem`, `LocalVolumes`, `FakeVolumes`,
  `apfs_volume`, `SandboxTrash`'s `Unavailable`, `Host.volumes`; 04 the core's `Copier`, `Metadata`, `MetadataFacts`,
  `Kept`, `TextArg::List` through the stack, `DiskCopier` (rustix and `commander-macos`), `FakeCopier`.
- **03**: 01 the single deletion point (`rename_new`), the ban widened, the guard in `check-crate-deps.ts` with its
  allowlist (the settings file's one rename included), `SandboxTrash` renaming through `deletion.rs`, `MacTrash`'s
  `#[expect]`, `FixtureTree::rename`; 02 the executor's frame (`Executor`, `DiskPorts`, the run's context, the
  phases) with `MakeFolder` and `MakeFile`; 03 delete: `remove` and `trash` in the deletion point, the walk, the
  Trash, the no-Trash question, the permanent delete post-order, `TreeSnapshot`'s specials; 04 the copy's plan: the
  walk, the mask, specials, the limits, conflicts, space, the transfer question asked and asked again on an edited
  destination; 05 the copy's acts: the temporary names, `swap`, clone, data, metadata, flags, verify (`blake3`),
  `Kept`, the conflict decisions, the protected item, Resume, errors, cancel; 06 move within and across volumes,
  merge, rename (`rename_case`) and copy under a new name; 07 the composition: `Executor` behind the guard, the Trash
  by mode, `NoOperations` and the hack removed, the composition's tests on a sandbox.
- **04**: 01 `commander-module-file-operations` (unregistered), its texts, keys and harness tests, `start_name`,
  `ModuleContext.locale`, `Target.other_folder`, `modules.md`; 02 `useOperation`, `useOutcome`, `Outcome` in both kits,
  the progress's detail and `formatDuration`, every new screenshot, `operations.spec.ts`, the deferred item and row
  removed; 03 the case file's `Case.volume`, `[[case.fifo]]`, `FileSpec.locked`, `Expected.mode|locked`, the
  checklist's runner-only mark; 04 the module registered in every build, the runner's `FakeVolumes` per case and
  `End::Operation`, the operation lines, `file-operations.toml` and its goldens (the `.json` goldens' new actions),
  `sandbox-cases.ts` and `sandboxes.spec.ts` playing the new cases, `testing.md`; 05 the docs listed above checked and
  completed, the conclusions, `npm run pre-push` and `npm run test:e2e`, and the user's look in
  `npm run dev:sandbox -- file-operations` (the checkpoint).

20 steps, in the order of the table: 02 implements 01's ports, 03 runs on 02's adapters, 04 draws and proves 03's
runs. Two steps never edit the same files at once; `Cargo.lock` is never merged by hand.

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
6. **Copy or move by mask** is an option of the copy and move dialog, with the one `NamePattern` of the core; empty
   folders are not created.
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
13. **Every agent's call 7–24 below is accepted as recommended** (the user's instruction "work autonomously, take the
    recommended"): Replace swaps and then deletes the replaced item permanently, the conflict question always asked
    and naming the item (call 11); a move across volumes deletes each source permanently only after its copy is
    checked (call 24); call 9 overrides plan 006's call 15.

The rulings on the step files (2026-12-08, the user's "take the recommended"), each written into the contracts above:

- The deletion point and the executor's frame are two steps (03/01, 03/02); plan 03 has seven steps.
- A new item's name is never empty: the module proposes the core's "New folder" or "New file" made free in the folder,
  the executor asks with it proposed and admits the answered name again right before the exclusive create.
- With verify on, the written file is synced before it is read past the cache; with verify off, nothing is synced.
- Reserved Windows names are not refused; a file size limit is only what `pathconf` reports; `MacTrash`'s answer for
  a volume without a Trash is checked by hand (`EXPECTED.md`).
- Plan 04 is regrouped (the module registered with its case file in 04/04, every UI-only screenshot with the drawing in
  04/02); where two plans assumed different shapes for one thing, one shape is written in both.
- The mask's file is `name_pattern.rs`; plan 012's design follows.

## Agent's calls (to check)

1. Rename is a move within a folder (Shift+F6 in the classic layout), in this plan.
2. A permanent delete is offered only with an explicit modifier (Shift+Delete or Shift+F8) and its own confirmation.
3. The report after an operation lists what failed and why, with the core's texts; nothing is retried silently.
4. BLAKE3 for the verify: the fastest of the permissive hashes; plan 017's checksum files may add others.
5. The quarantine mark is kept on a copy (as Finder does), so a downloaded file stays checked by Gatekeeper.
6. The access date is not kept: reading the source already changes it.

Made with the section "Implementation" (2026-12-08):

7. **The executor's ports are the core's** (`Trash`, `Copier`, `Volumes`), so their fakes live in `commander-testing`;
   `Trash` moves from `commander-operations` to the core and takes a `&Path`, and the `Admitted` gate stays because
   only the single deletion point calls it. Alternative: keep the ports in `commander-operations` with test-only fakes
   there. Cost if wrong: the traits move back, the fakes become `#[cfg(test)]`.
8. **`commander-macos` holds only what rustix lacks**: the Trash (`objc2-foundation`'s safe `trashItemAtURL`), the
   metadata copy (`fcopyfile`), the creation date (`fsetattrlist`), the flags (`fchflags`), the ACL's text and
   `fpathconf`, through `libc`; `libc`, `objc2` and `objc2-foundation` are already in `Cargo.lock` through Tauri and
   become direct dependencies; `blake3` is the one new crate (CC0-1.0 OR Apache-2.0; its tree checked by
   `cargo deny`). The file calls themselves (exclusive renames, clones, `F_NOCACHE`, attributes) go through `rustix`
   in `commander-operations`, with no `unsafe`. Alternative: every call in `commander-macos`, or the `Security`-free
   `copyfile(COPYFILE_ALL)` for the whole copy. Cost if wrong: functions move between two crates.
9. **The executor asks every question**, the new folder's, the new file's and the rename's names included, with a new
   core builder `name_question`; the module only proposes (the start name, the destination). So a name taken between the
   answer and the create is asked again by the same asker, and every operation's wording is the core's. This overrides
   plan 006's call 15 (the new folder was to be `form_question`'s first real user; the demo stays its only user);
   recorded here, plan 006's files are not edited. Alternative: the module asks its own form and the executor fails a
   name taken meanwhile. Cost if wrong: the name moves to the module and `check_listed` needs a plain name again.
10. **Rename (Shift+F6) and copy under a new name (Shift+F5) ask the name question, not the transfer question**: a
    form is never skipped by a confirmation setting, so turning off `core.confirm.move` never makes a rename to the
    same name. Decision 5's "the copy dialog" is honoured by the same title and the name selected up to its extension.
    Cost if wrong: a fourth field and a skip rule in the engine.
11. **Replace swaps atomically, then removes the old item permanently**: the new file is written in full, swapped
    with the existing one (`RENAME_SWAP`), and the old one, now at the temporary name, goes through the deletion
    point; the existing item is whole until the swap. Alternative: the replaced item to the Trash (recoverable, slower,
    and a volume without a Trash would need a second question). Cost if wrong: one call in `conflict.rs`.
12. **A delete to the Trash does not walk the folders**: it renames the top items, so its question shows the size only
    when every item is a file; a permanent delete walks and removes only what it listed. Cost if wrong: a walk before
    the Trash question.
13. **Too little free space is a note in the confirmation, not a refusal**: `statfs` does not count the space macOS
    can purge (known issue), so a refusal could stop a copy that fits; a copy that runs out fails its item with no
    half file. Cost if wrong: a refusal in the plan step.
14. **A locked item in a delete fails with its reason and is never unlocked**; only a Replace answer clears a lock.
    Alternative: the protected question with a "Delete anyway" answer (a new `AnswerKey`). Cost if wrong: one answer
    and one branch.
15. **A protected answer "for all" holds per `Why`** (raised by plan 006's final review): Replace given for a locked
    item does not replace a later read-only one without its own question. Cost if wrong: back to one stored answer.
16. **A FIFO, a socket or a device is refused in the plan**, never opened (opening a FIFO blocks) and never copied as
    a file. Cost if wrong: a copy of special files as such (`mkfifo`).
17. **A destination typed in the transfer dialog is accepted wherever the reach admits it**; `check_listed` still
    holds the module's proposal to the two shown folders. An unchanged field keeps the proposed destination exactly
    (its exact bytes), so a non-UTF-8 folder name is never parsed from a lossy text. Alternative: the field read only.
    Cost if wrong: the field becomes read only.
18. **An action declares several default keys** (`default_keys`): the Trash on F8 and the forward Delete key, the
    permanent delete on Shift+F8 and Shift+Delete, as call 2 asks. Alternative: two actions per delete, or ⌘⌫ for the
    Trash as the system's own windows do. Cost if wrong: one field back to an `Option`.
19. **A volume's limits and a volume without a Trash are simulated in the runner only** (`[case.volume]`,
    `FakeVolumes`, the sandbox's Trash reading `VolumeFacts.trash`); `EXPECTED.md` marks such cases as needing a disk
    of that kind by hand. Alternative: disk images made by an external command. Cost if wrong: a test helper that
    starts `hdiutil`.
20. **"Keep both" and "rename the existing" of a non-UTF-8 name number its lossy name**, a valid UTF-8 name; the
    exclusive rename refuses a clash. Cost if wrong: `free_name` over bytes.
21. **The time left is the engine's**, from its clock and the bytes per second so far, and the title and the summary
    are the core's texts (`OperationStarted`, `OperationFinished.summary`), so the UI words and computes nothing.
    Cost if wrong: arithmetic in a `logic/` hook.
22. **The deletion point's guard is a check of `scripts/check-crate-deps.ts`**: an `#[expect(clippy::disallowed_methods`
    anywhere but the allowlisted files fails the push. Alternative: a Rust test reading the sources. Cost if wrong:
    the check moves.
23. **A copied folder is made `0700` while it is filled**, its own permissions and dates set after its content, so a
    read-only folder can be copied and its date is not changed by the copy. Cost if wrong: a failed copy of
    read-only folders.
24. **A move across volumes removes each source permanently after its copy is checked**, not to the Trash: the item
    exists at the destination. Cost if wrong: the source to the Trash, a second place to look for the item.
