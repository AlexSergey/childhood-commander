# 009 — Selection and folder sizes: design

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, store, operations,
system, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-09 — select by mask starts in plan 026; the copy loses its mask there. 2026-12-11 — approved by the
user ("take the recommended decisions"): the agent's calls of the draft became decisions; the "Implementation"
written from the code at `a455373` (plans 026 and 021 built), the plans and their steps.

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

Carried from the idea "Selection" (since 2026-12-06, now deleted): the user badly misses operations with the
selection — selecting entries from the keyboard and by a pattern, comparing two panels to see what differs, and
keeping a selection in a file (the user, 2026-12-06).

## Goals

1. **Space selects and sizes**: it toggles the entry under the cursor and moves the cursor to the next entry; on a
   folder it also computes the folder's size and shows it in the size column. Both "moves on" and "computes" are
   settings.
2. **The usual set**: select all, unselect all, invert, select every entry with the extension of the one under the
   cursor, restore the selection the last operation cleared, and Shift with the arrows selecting as the cursor moves.
3. **By pattern**: select, or unselect, the entries matching a mask (`*.txt`, `*test.*`, several patterns, patterns
   that exclude), files only or folders too; the last masks are remembered. The `+` / `-` dialog and its command come
   first, with plan [026](../026-select-by-mask/00-design.md) (the user, 2026-12-09); this plan folds that command into
   `select` and adds the remembered masks.
4. **Compare the panels**: select in each panel the entries the other one lacks (by name and extension); options:
   also those that differ (by size, by date, only the newer one), files only or folders too, case ignored or not.
   Of ten common files and an eleventh only in the right panel, the eleventh is the one selected.
5. **Save and load**: the selection written to a text file (one name per line, or full paths) and loaded back.
6. **Folder sizes and counts**: compute the size of the folder under the cursor, of the selected folders or of every
   folder in the panel; show for the cursor or the selection the count of files and folders and their total size.
7. **Shown everywhere**: the status line says how many entries are selected and their total size, folders counted
   when their size is known.
8. **Where the space goes**: for the folder under the cursor, its folders and files listed by size, largest first,
   each with its share of the whole; Enter on a line goes into that folder and shows its own breakdown.
9. **Move to a new folder**: one command asks a folder's name, makes the folder in the panel's folder and moves the
   selection (or the cursor's entry) into it, as one operation confirmed and run by `commander-operations`; the
   cursor lands on the new folder.

## Non-goals

- Copying the selected names or paths to the clipboard: plan
  [019](../019-clipboard-and-macos-integration/00-design.md), which reads this plan's selection.
- Rebinding the keys, the menu bar: plan [021](../021-commands/00-design.md); this plan gives the defaults in the
  core's keymap.
- Copying the differences the compare found (synchronising): plan
  [017](../017-compare-sync-and-file-tools/00-design.md), which builds on this compare.
- Searching with the same masks across folders: plan [012](../012-search/00-design.md).
- The quick filter that hides what does not match: plan [010](../010-navigation/00-design.md).

## Design

### What exists

Space is `KeyCommand::ToggleSelect` (`crates/core/src/keymap.rs`), sent as `toggle_select`; `Panel::toggle_select`
(`crates/engine/src/panels.rs`) flips one `EntryId` in the panel's set, never the parent row, and refreshes the status
`core.panel.summary` (`{count} items, {selected} selected`). It neither moves the cursor nor sizes a folder. Opening
another folder clears the selection; `EntryView.size` is `None` for a folder.

### The selection in the core

The selection stays the engine's state (plan [002](../002-base-architecture/00-design.md), decision 1). The idea
proposed its commands as actions of a module; a module cannot change the panel's state, so they are core commands
instead, bound as `KeyCommand`s, which the menu of plan 021 reaches alike. One new IPC command,
`select { panel, request: SelectRequest }`, replaces `toggle_select`:

```
SelectRequest = Toggle { entry, advance: bool } | Range { from, to } | All | None | Invert
              | SameExtension | Restore | ByMask { pattern: NamePattern, mode: Add | Remove, folders: bool }
              | Names { names: Vec<String> }
```

- `..` is never selected; `All` and `Invert` act on files and folders alike (`ByMask` on files only unless
  `folders`).
- A re-read of the same folder (a watcher, a refresh) keeps the selection by name; opening another folder clears it.
- **Restore**: before an operation of plan 005 starts, the engine keeps the selection's names per panel; after it,
  the items done are unselected and the failed ones stay selected; `Restore` selects again the kept names still
  listed.
- **Masks**: the core's `NamePattern` (plan 005; syntax of plan
  [017](../017-compare-sync-and-file-tools/00-design.md): `*`, `?`, `;` between masks, `|` before exclusions, a
  trailing `/` for folders only, a mask without wildcards matching part of a name, case ignored). Without a `/` mask,
  `ByMask` matches files only unless `folders` is on. The mask dialog is a `Form` of plan 006 (a text field, the folders check box) and the last ten masks;
  `commander-store` keeps them in `recent.json` (`{ format, version, lists: { masks: [...] } }`), the place plans 010
  and 012 add their own lists to. An invalid mask is refused with the core's text. The `+`/`-` dialog is the engine's
  own question since plan 026 (`select_by_mask { panel, mode }` asks, the mask comes back through `answer_question`);
  this plan's `ByMask` takes over the applying, and the folders check box and the remembered masks join that dialog.

### Compare the panels

`compare_panels { options: CompareOptions { differ: Option<Differ>, folders: bool, case: CaseRule } }`, with
`Differ = Size | Date | Newer`. The core compares the two listings (no IO), replaces both panels' selections and
says in each status how many it selected. Folders are compared by name only (their contents are plan 017's).

### Save and load

- **Save**: `save_selection { panel }` asks the engine's own form: a file name in the panel's folder (default
  `selection.txt`) and names or full paths; the answer requests `Operation::WriteText { parent, name, lines }`, written
  by `commander-operations` like every
  write: to a temporary name, renamed into place, an existing file asked about by plan 006's conflict question.
- **Load**: `load_selection { panel, entry }` reads the file under the cursor through a new port
  `ContentSource::read_head(path, limit)` (`commander-core`, implemented in `commander-system`; plan 013's viewer
  reuses it), at most 1 MiB, UTF-8 only. A line that is a bare name, or a full path whose folder is the panel's,
  selects that entry; the status says how many lines matched nothing.

### Folder sizes

- `size_folders { panel, which: Cursor | Selection | All }` starts a sizing on a worker thread: a recursive walk
  through the zone's `FolderSource` (so it works on any zone), links counted as themselves and never followed,
  cancellable (`Escape`, and opening another folder cancels it). Space that selects a folder starts it for that
  folder (Space that unselects one never does).
- `EntryView.size` becomes `SizeView = Bytes(ByteSize) | Unknown | Counting | Counted { bytes, partial }`;
  `partial` when a subfolder could not be read. Sizes stream by `PanelChanged` every 100 ms at most; they live with
  the listing and are dropped when the folder is re-read.
- **Counts**: `count_entries { panel }` walks the cursor's entry or the selection the same way and shows a core view:
  files, folders, links, total bytes, unreadable folders.
- The status line becomes `{count} items, {selected} selected, {bytes}`, the bytes of the selected files and of the
  selected folders whose size is known; "at least" when one is not.

### Default keys (the core's keymap)

Space (toggle, advance, size); Shift+↑/↓ (select as the cursor moves); ⌘A (all); ⇧⌘A (none); ⌘= (select by mask);
⌘- (unselect by mask); keypad `*` and ⌥⌘I (invert); ⌥⌘= (same extension); keypad `/` and ⌥⌘R (restore); ⌥⇧Enter
(size every folder). `+` and `-`, with and without Shift (the keypad's included), are already bound by plan 026.

### Settings

In `CoreSection::Panels`: `core.panels.space-advances` and `core.panels.space-sizes-folder` (booleans, on by
default).

### Safety and testing

Nothing here writes but `WriteText`, which goes through the reach and `commander-operations` and never replaces
without the conflict question. Tests, negatives first: `..` never selected; a mask matching nothing selects nothing;
an invalid mask refused; a too-large or non-UTF-8 list refused; list lines naming nothing counted; a link to a folder
not followed while sizing; an unreadable subfolder gives `partial`; a cancelled sizing leaves `Unknown`. Then each
request, the compare's eleven-file case, save then load round trip. Sandbox case file
`fixtures/sandboxes/selection.toml` (save into an existing name asks; load selects). e2e: Space through a folder,
a mask, invert, compare, the status line's bytes.

## Implementation

Written on 2026-12-11 from the code at `a455373` (plans 002–008, 026 and 021 built). The code is the truth: where it
differs from the draft above (keys in the presets of plan 021, the mask dialog of plan 026), this section rules. Every
contract below is exact: a step that needs a change to it changes it here first, in the same commit, and names it in its
plan's conclusions. The agent's calls this section takes are listed at the end ("Agent's calls (to check)").

### What exists and this plan changes

- **The selection**: `Panel` (`crates/engine/src/panels.rs`) keeps `selected: BTreeSet<EntryId>`; `toggle_select`
  (the parent row ignored) and `select_by_mask` (plan 026) change it; `refresh_status` writes `core.panel.summary`
  (`{count} items, {selected} selected`). `toggle_select` is an IPC command; the UI sends it from the keymap's
  `toggle-select` and from the panel model's `toggleSelect` (no kit calls it yet).
- **After an operation** (`crates/engine/src/operations.rs`, `end`): a `Done` run clears the selection; any other run
  lists the folders again with `Arrival::Refreshed { keep_selection: true }`, which keeps every selected name still
  listed. The report says nothing per item.
- **Keys and commands** (plan 021): the core's commands are `core_commands()` (`crates/core/src/commands.rs`), each
  with an id, texts, `Applies`, a menu place and context places; the presets are the table of
  `modules/hotkeys/src/presets.rs`, `⌥`+letter avoided; the UI maps a `KeyCommand` in `commandFor`
  (`app/ui/src/logic/use-keymap.ts`); the sandbox's `key` step maps a chord through the snapshot's keymap
  (`crates/e2e/tests/sandboxes/run.rs`).
- **The mask dialog** (plan 026): `mask_question(mode, proposal)` with one text field, asked by the engine
  (`Asker::Mask`, `crates/engine/src/masks.rs`) and applied under the lock in `answer_question`.
- **Sizes**: `EntryView.size` is `Option<ByteSize>`, `None` for a folder; `Clock` gives whole seconds only; no port
  reads a file's content; nothing walks a tree but the executor.
- **Operations**: an action requests `Operation`s (`MakeFolder`, `MakeFile`, `Copy`, `Move`, `Delete`) through
  `operations::request(state, action, panel, operation)`; the executor asks a new item's name itself
  (`executor/make.rs`), a copy replaces through `copy/file.rs` (`swap_into_place`, the old item put away through the
  single deletion point).

### Where the code lives

| Crate / folder          | Files added or changed                                                                                          |
| ----------------------- | --------------------------------------------------------------------------------------------------------------- |
| `commander-core`        | `selection.rs` (new: `SelectRequest`, `SelectHow`, `SizeScope`, `Tally`), `size_view.rs` (new: `SizeView`), `compare.rs` (new: `CompareOptions`, `Differ`, `CompareCase`, `compare_listings`, `compare_question`), `breakdown.rs` (new: the breakdown's views and request), `content.rs` (new: `ContentSource`, `Head`, `ContentError`), `recent.rs` (new: `RecentStore`, `RecentLists`), `list_question.rs` (new: `save_question`, `ListForm`), `clock.rs` (`millis`), `panel.rs` (`EntryView.size`), `name_pattern.rs` (`selects_with`), `mask_question.rs` (the folders box, the suggestions), `form.rs` (`suggestions`), `name_question.rs` (`NamePurpose::MoveToNewFolder`, `into_new_folder_question`), `operation.rs`, `listed.rs`, `report.rs` (`WriteText`, `MoveToNewFolder`, `OperationReport.done`), `keymap.rs`, `commands.rs`, `command.rs` (`Snapshot.breakdown`), `event.rs` (`BreakdownChanged`), `error.rs` (`UnknownLine`), `settings/core_settings.rs`, `texts.rs`, `locales/en.json`, `lib.rs` |
| `commander-engine`      | `selection.rs` (new: the requests, Restore's kept names), `walk.rs` (new: the walk), `sizes.rs` (new: sizing and counting workers, the throttle), `compare.rs` (new: `Asker::Compare`), `lists.rs` (new: save and load), `breakdown.rs` (new), `panels.rs`, `masks.rs`, `operations.rs` (`Requester`, the kept names, `done`), `listing.rs` (sizings cancelled), `questions.rs`, `state.rs`, `engine.rs` (`Ports.content`, `Ports.recent`), `testing.rs`, `tests/` |
| `commander-operations`  | `executor/write.rs` (new: `WriteText`), `executor/make.rs` (`MoveToNewFolder`), `executor/copy.rs`, `transfer.rs`, `delete.rs` (`done`), `dry_run.rs`, `guarded.rs` |
| `commander-system`      | `content.rs` (new: `LocalContent`), `clock.rs` (`millis`)                                                       |
| `commander-store`       | `recent_file.rs` (new: `FileRecentStore`, `recent.json`)                                                         |
| `commander-testing`     | `fake_content.rs`, `memory_recent.rs` (new); `fake_clock.rs` (milliseconds), `fake_source.rs` (a link to a folder) |
| `modules/file-operations` | `actions.rs`, `lib.rs`, `locales/en.json` (the action `move-to-new-folder`)                                    |
| `modules/hotkeys`       | `presets.rs` (the new rows of both presets)                                                                      |
| `commander-sandbox`     | `case_file.rs` (`Step::Command`), `checklist.rs`                                                                 |
| `commander-e2e`         | `tests/sandboxes.rs` (`TESTED`, `CORE_FEATURES`), `tests/sandboxes/run.rs` (the new calls and `End::Settled`), `tests/selection.rs` (new), `tests/support/` (the ports) |
| `commander-app`         | `commands.rs`, `lib.rs`, `build.rs`, `compose.rs` (the two ports), `capabilities/default.json`, `tests/bindings.rs` |
| `app/ui`                | `ipc/`, `state/`, `logic/` (`use-keymap.ts`, `use-panel.ts`, `size-text.ts` new, `use-breakdown.ts` new, `question-model.ts`), `kit/contract.ts`, `themes/modern/` (`breakdown.tsx` new, the size cell, the field's suggestions), `test/plain-kit/`, `locales/en.json`; e2e `selection.spec.ts` (new), `select-by-mask.spec.ts`, `core-mock.ts`, `sandbox-cases.ts`, `sandboxes.spec.ts`, `screens.spec.ts`, screenshots |
| `fixtures/`             | `sandboxes/selection.toml` (new) and its goldens; `file-operations.toml` (move to a new folder) and `select-by-mask.toml` (the folders box); every `.json` golden (the keymap, the menu, `breakdown`); the `.txt` goldens whose cases select (the status line's size) |

No new crate, no new dependency. Two new ports (`ContentSource`, `RecentStore`), one method more on `Clock`.

### The core (`commander-core`)

```rust
// crates/core/src/selection.rs (new)
/// What `select` does to a panel's selection; the parent row is never selected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SelectRequest {
    /// Selects the entry, or unselects it (a click, later).
    Toggle { entry: EntryId },
    /// Space: `Toggle`, then, as the settings say, sizes the entry when the toggle selected a folder of unknown size
    /// (`core.panels.space-sizes-folder`) and moves the cursor to the next row (`core.panels.space-advances`).
    ToggleByKey { entry: EntryId },
    /// Shift with an arrow: the cursor moves as `to` says; the rows it leaves, from where it was up to the row it lands
    /// on (that one excluded), take the state the first of them did not have.
    Sweep { to: CursorMove },
    All,
    None,
    Invert,
    /// Adds every file with the extension of the cursor's file (case ignored); nothing for a folder or no extension.
    SameExtension,
    /// Selects again the names kept before the panel's last operation, those still listed, when the panel shows the
    /// folder they were kept in.
    Restore,
}

/// The selection commands a key can run: `SelectRequest` without an entry, the same tags on the wire, so the UI
/// sends `how` as the request.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SelectHow { Sweep { to: CursorMove }, All, None, Invert, SameExtension, Restore }
impl From<SelectHow> for SelectRequest { /* tag for tag */ }

/// Which folders `size_folders` sizes: the selected ones (the cursor's when nothing is selected), or every folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SizeScope { Selection, All }

/// What a walk found: files, folders and links below the top items (the top items counted too), their logical
/// bytes (a link counts as itself), and the folders that could not be read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally { pub files: u64, pub folders: u64, pub links: u64, pub bytes: ByteSize, pub unreadable: u64 }
impl Tally {
    /// Adds one listed entry (saturating).
    pub fn add(&mut self, kind: EntryKind, size: u64);
    /// The tally as the status line says it: `core.panel.counted` or, with an unreadable folder,
    /// `core.panel.counted.partial` (`files`, `folders`, `links`, `size`, `unreadable`).
    pub fn text(&self) -> Text;
}

// crates/core/src/size_view.rs (new)
/// The size column of one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SizeView {
    /// A file's or a link's size, from the listing.
    Bytes { bytes: ByteSize },
    /// A folder not sized, or whose sizing was cancelled; the parent row.
    Unknown,
    /// A folder being sized.
    Counting,
    /// A folder sized; `partial` when a folder below it could not be read.
    Counted { bytes: ByteSize, partial: bool },
}
impl SizeView {
    /// The size when it is whole: `Bytes`, or `Counted` not partial; for `EntryRef.size` and the status line.
    pub fn known(self) -> Option<ByteSize>;
    /// What plan 007 sorts by: `Bytes` and `Counted` (partial too); `None` sorts after every size.
    pub fn sort_bytes(self) -> Option<ByteSize>;
}
// crates/core/src/panel.rs: `EntryView.size: SizeView` (was `Option<ByteSize>`).

// crates/core/src/clock.rs
pub trait Clock: Send + Sync {
    fn now(&self) -> Timestamp;
    /// Milliseconds on the same clock, for throttling; the default is `now()` in milliseconds.
    fn millis(&self) -> u64 { self.now().secs().saturating_mul(1000) }
}
// SystemClock reads it from SystemTime; FakeClock keeps milliseconds (`at`, `set`, `advance` in seconds as today,
// `advance_millis` new).

// crates/core/src/name_pattern.rs
impl NamePattern {
    /// `selects`, and with `folders` a folder is taken by any include mask (not only a `…/` one) that no exclusion
    /// refuses; the parent row never.
    pub fn selects_with(&self, name: &str, kind: EntryKind, folders: bool) -> bool;
}

// crates/core/src/form.rs: FieldKind::Text and FieldViewKind::Text gain `suggestions: Vec<String>` (empty for every
// field but the mask), drawn as a list the user may pick from; the answer is still the typed text.

// crates/core/src/mask_question.rs
/// The id of the mask dialog's check box.
pub const MASK_FOLDERS_FIELD: &str = "folders";
/// The mask dialog: as plan 026's, its text field holding `recent` as suggestions (newest first), then a check box
/// `folders` (`core.field.mask-folders.label`, off).
pub fn mask_question(mode: MaskMode, proposal: &str, recent: &[String]) -> Question;

// crates/core/src/compare.rs (new)
// Never sent (`compare_panels` has no argument): no serde, no TS. `CompareCase`, not `CaseRule`: `volume.rs` has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Differ { Size, Date, Newer }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareCase { Ignore, Match }
/// The default: `differ: Some(Newer)`, `folders: false`, `case: Ignore`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompareOptions { pub differ: Option<Differ>, pub folders: bool, pub case: CompareCase }
/// The form: a choice `differ` (`none`, `size`, `date`, `newer`), check boxes `folders` and `ignore-case`, each set
/// from `options`; Compare (`core.answer.compare.label`) and Cancel, the default Compare.
pub fn compare_question(options: CompareOptions) -> Question;
/// The options of an answered compare form.
pub fn compare_options(values: &Values) -> Option<CompareOptions>;
/// Pure, no IO: the ids to select in each listing. A file (or a link) the other side lacks by name (with `case`) is
/// selected; with `differ`, a file both have is selected when the sizes differ (`Size`, both known), the dates differ
/// (`Date`, both known), or in the panel whose copy is newer (`Newer`, both known). A folder only with `folders`, by
/// name only. The parent row never.
pub fn compare_listings(left: &[EntryView], right: &[EntryView], options: CompareOptions) -> (Vec<EntryId>, Vec<EntryId>);

// crates/core/src/list_question.rs (new)
/// What a saved list holds per line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListForm { Names, Paths }
/// The save form: a text field `file` (`selection.txt`, the stem selected, `TextRule::NewName` with no name taken: a
/// plain name), a choice `form` (`names`, `paths`); Save (`core.answer.save.label`) and Cancel, the default Save.
pub fn save_question() -> Question;
/// Pure: the lines of a loaded list matched against a listing: a bare name, or an absolute path whose parent is
/// `folder`, selects that entry (exact name); a blank line is skipped; `\r` before `\n` dropped. Returns the ids and
/// how many non-blank lines matched nothing.
pub fn match_list(text: &str, folder: &Path, rows: &[(EntryView, PathBuf)]) -> (Vec<EntryId>, u64);

// crates/core/src/content.rs (new)
/// Reads the start of a file; `commander-system` reads the local disk, `commander-testing` fakes it. Plan 013's
/// viewer reuses it.
pub trait ContentSource: Send + Sync {
    /// At most `limit` bytes from the start of the file `path`, never through a link; `whole` when the file ended
    /// within them.
    fn read_head(&self, path: &Path, limit: u64) -> Result<Head, ContentError>;
}
pub struct Head { pub bytes: Vec<u8>, pub whole: bool }
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum ContentError { NotFound, NotAFile, PermissionDenied, Failed }

// crates/core/src/recent.rs (new)
/// The lists the app remembers between sessions; plans 010 and 012 add theirs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentLists { pub masks: Vec<String> }
/// How many masks are kept.
pub const RECENT_MASKS: usize = 10;
impl RecentLists {
    /// Puts `mask` first, dropping an equal one and the oldest past `RECENT_MASKS`.
    pub fn remember_mask(&mut self, mask: &str);
}
pub trait RecentStore: Send + Sync {
    /// A missing file is empty lists.
    fn load(&self) -> Result<RecentLists, StoreError>;
    fn save(&self, lists: &RecentLists) -> Result<(), StoreError>;
}

// crates/core/src/breakdown.rs (new)
/// What `breakdown` does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BreakdownRequest {
    /// Opens the breakdown of the cursor's folder in `panel` (`NotAFolder` for anything else).
    Show { panel: PanelId },
    /// Goes into the folder of line `line`: `NotAFolder` for a file's line, `UnknownLine` for a line not shown.
    Into { line: u32 },
    /// Back to the folder it came from; at the first folder nothing.
    Back,
    /// Closes it; its walk is cancelled.
    Close,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownView {
    pub panel: PanelId,
    /// `core.breakdown.title` with `name`, the last segment (ruling C6: the core's words).
    pub title: Text,
    /// The folder's names from the one it was opened on (`segments[0]`) down to the one shown.
    pub segments: Vec<String>,
    /// The whole: `Counting` until every line is counted, then `Counted`.
    pub total: SizeView,
    /// The largest first; a line still counting after every counted one; ties by name. At most 500.
    pub lines: Vec<BreakdownLine>,
    /// The lines past the 500th, summed.
    pub others: Option<BreakdownOthers>,
    /// Why there is no line: `core.breakdown.unreadable`, or `core.breakdown.empty` for an empty folder.
    pub note: Option<Text>,
}
pub struct BreakdownLine {
    /// The line's id within this folder's breakdown.
    pub line: u32, pub name: String, pub kind: EntryKind, pub size: SizeView,
    /// Its share of the counted whole so far, in per mille.
    pub share: u16,
}
/// `text`: `core.breakdown.others` with `count` (plural).
pub struct BreakdownOthers { pub count: u32, pub bytes: ByteSize, pub share: u16, pub text: Text }
/// The order, the shares and the cut at `BREAKDOWN_LINES` (500) are the core's: the pure builder
/// `breakdown_view(panel, segments, items: &[BreakdownItem { name, kind, size }], state: LevelState { Listing, Listed,
/// Unreadable })` makes the view (plan 04/01); the UI formats the share it is given and computes none.

// crates/core/src/operation.rs
pub enum Operation { /* … as today, then: */
    /// Write `lines` (each followed by `\n`) as the file `name` in `parent`; an existing file is asked about.
    WriteText { parent: Location, name: String, lines: Vec<String> },
    /// Ask the folder's name (`name` proposed), make it in `parent` and move `items` (all in `parent`) into it.
    MoveToNewFolder { items: Vec<Location>, parent: Location, name: String },
}
pub enum OperationKind { /* … */ WriteText, MoveToNewFolder }
pub struct OperationReport { /* … as today, then: */
    /// The operation's own items finished whole (moved, copied, deleted); never sent.
    #[serde(skip)] #[ts(skip)] pub done: Vec<PathBuf>,
}
// listed.rs: WriteText needs a shown `parent` and a plain name; MoveToNewFolder needs items, all listed, all in
// `parent`, a shown `parent` and a plain name. report.rs: titles and outcomes of both kinds (`write-text`,
// `move-to-new-folder`).

// crates/core/src/name_question.rs
pub enum NamePurpose { /* … */ MoveToNewFolder }   // "Move to a new folder", Move (M), the name selected whole
/// The name question of a move into a new folder, its message naming the items: the one name, or the count and the
/// first name (`core.question.name.move-to-new-folder.message`).
pub fn into_new_folder_question(value: &str, taken: NameSet, items: &[String]) -> Question;

// crates/core/src/keymap.rs
pub enum KeyCommand { /* … as today, then: */
    /// A selection command on the active panel.
    Select { how: SelectHow },
    /// Sizes the selected folders, or every folder, of the active panel.
    SizeFolders { which: SizeScope },
    /// Stops every sizing and counting of the active panel.
    CancelSizing,
    /// Counts what the cursor's entry or the selection holds.
    CountEntries,
    /// Opens the breakdown of the cursor's folder.
    ShowBreakdown,
    /// Asks the compare options, then selects what differs in both panels.
    ComparePanels,
    /// Asks a file name and saves the selection's names or paths.
    SaveSelection,
    /// Selects the entries listed in the file under the cursor.
    LoadSelection,
}

// crates/core/src/command.rs and event.rs
pub struct Snapshot { /* … as today, then: */ pub breakdown: Option<BreakdownView> }
pub enum Event { /* … */
    /// The breakdown opened, changed or closed (`None`).
    BreakdownChanged { breakdown: Option<BreakdownView> },
}

// crates/core/src/error.rs
// CommandError gains UnknownLine { line: u32 } → "unknown-line" (core.error.unknown-line).
```

**The core's commands** (`core_commands()`, after `unselect-by-mask`, in this order; `Applies` and places):

| Id                       | Command                                   | Applies   | Menu (group, order) | Context               |
| ------------------------ | ----------------------------------------- | --------- | ------------------- | --------------------- |
| `select-moving-previous` | `Select { Sweep { Previous } }`           | Anywhere  | —                   | —                     |
| `select-moving-next`     | `Select { Sweep { Next } }`               | Anywhere  | —                   | —                     |
| `select-all`             | `Select { All }`                          | Anywhere  | Selection 2, 0      | Background            |
| `unselect-all`           | `Select { None }`                         | Anywhere  | Selection 2, 1      | Background            |
| `invert-selection`       | `Select { Invert }`                       | Anywhere  | Selection 2, 2      | Background            |
| `select-same-extension`  | `Select { SameExtension }`                | Entry     | Selection 2, 3      | —                     |
| `restore-selection`      | `Select { Restore }`                      | Anywhere  | Selection 2, 4      | —                     |
| `compare-panels`         | `ComparePanels`                           | Anywhere  | Selection 3, 0      | —                     |
| `save-selection`         | `SaveSelection`                           | Selection | Selection 4, 0      | —                     |
| `load-selection`         | `LoadSelection`                           | Entry     | Selection 4, 1      | —                     |
| `size-selected-folders`  | `SizeFolders { Selection }`               | Selection | View 1, 0           | —                     |
| `size-all-folders`       | `SizeFolders { All }`                     | Anywhere  | View 1, 1           | —                     |
| `count-entries`          | `CountEntries`                            | Selection | View 1, 2           | Entry, Selection      |
| `show-breakdown`         | `ShowBreakdown`                           | Entry     | View 1, 3           | Entry                 |
| `cancel-sizing`          | `CancelSizing`                            | Anywhere  | —                   | —                     |

**Settings** (`core_settings()`, `CoreSection::Panels`, shown, so the Panels section is listed from now on):
`core.panels.space-advances` and `core.panels.space-sizes-folder`, toggles, on by default.

### The engine (`commander-engine`)

```rust
// crates/engine/src/engine.rs
pub struct Ports { /* … as today, then: */
    /// Reads a list file's content.
    pub content: Arc<dyn ContentSource>,
    /// The remembered masks.
    pub recent: Arc<dyn RecentStore>,
}
impl Engine {
    /// Changes `panel`'s selection and publishes the panel (`ToggleByKey` may also start a sizing and move the
    /// cursor). `UnknownEntry` for a stale entry. Replaces `toggle_select`.
    pub fn select(&self, panel: PanelId, request: SelectRequest) -> Result<(), CommandError>;
    /// Marks the folders `which` names `Counting` (those not counted yet), publishes, and sizes them on a worker.
    pub fn size_folders(&self, panel: PanelId, which: SizeScope) -> Result<(), CommandError>;
    /// Cancels every sizing and counting of `panel`; their folders not counted go back to `Unknown`.
    pub fn cancel_sizing(&self, panel: PanelId) -> Result<(), CommandError>;
    /// Counts the cursor's entry or the selection on a worker; the status line says the tally.
    pub fn count_entries(&self, panel: PanelId) -> Result<(), CommandError>;
    /// Asks the compare form; the answer selects in both panels.
    pub fn compare_panels(&self) -> Result<(), CommandError>;
    /// Asks the save form; the answer requests `WriteText`.
    pub fn save_selection(&self, panel: PanelId) -> Result<(), CommandError>;
    /// Reads the file `entry` on a worker and selects what it lists.
    pub fn load_selection(&self, panel: PanelId, entry: EntryId) -> Result<(), CommandError>;
    /// Opens, enters, leaves or closes the breakdown.
    pub fn breakdown(&self, request: BreakdownRequest) -> Result<(), CommandError>;
}
```

- **Selection** (`selection.rs`, `Panel`): `Panel::select(request)` for every request but `ToggleByKey`'s sizing,
  which `Engine::select` starts after it (the settings are read under the lock, `SettingsState::value`). `All`,
  `Invert` take files and folders alike. Every request refreshes the status. A re-read of the same folder keeps the
  selection by name (as today for an operation's re-read); opening another folder clears it.
- **Restore's kept names**: `State.kept: BTreeMap<PanelId, Kept { folder: Location, names: Vec<OsString> }>`.
  `operations::request` stores the requesting panel's selected names with its folder when the selection is not empty
  (an empty one keeps the earlier names) and the operation acts on the selected items: the kinds `Copy`, `Move`,
  `Trash`, `DeletePermanently` and `MoveToNewFolder` (ruling C5; a rename, a copy under a new name, a new folder or
  file and a saved list keep nothing). `Restore` selects the kept names the panel lists when it shows `folder`;
  elsewhere it does nothing.
- **What an operation leaves selected**: `OperationReport.done` holds the operation's own items finished whole (set by
  the executor where it counts `items_done` for a top item: `copy::act`'s `count_top`, `move_within`, the delete).
  A `Done` run with no skipped, failed or refused line clears the selection of the panel that asked for it
  (`RunningOperation.panel`); the other panel, and any panel after any other run, keeps the selected names still
  listed minus the names in `done` whose parent is the folder the panel shows (ruling C9, decision 8:
  `Arrival::Refreshed { keep: Keep }`, `Keep = None | AllBut(Vec<OsString>)`). A `WriteText` run keeps the selection
  whatever its end (`Keep::AllBut(vec![])`, ruling C5): the saved list is not the selection's items.
- **Requests of the engine's own** (from 03/05, with their first caller, ruling C11): `operations::request(state, by:
  &Requester, panel, operation)`, `Requester = Action(ActionId) | Engine`; an engine request that cannot get an id
  says `CommandError::Internal`'s text in the requesting panel's status (no `ActionFailed`, no operation id to end);
  a refused one ends `OperationFinished` refused, as an action's does.
- **The walk** (`walk.rs`): `walk(source: &dyn FolderSource, top: &Path, cancel: &CancelToken, tally: &mut Tally,
  seen: &mut dyn FnMut(&Tally)) -> Result<(), Cancelled>`: an explicit stack of folders (no recursion), each listed
  through the zone's `FolderSource`; a `Folder` entry is walked, a `Link` counted as itself and never followed; a
  folder that fails to list counts `unreadable` and the walk goes on; `seen` is called after each folder.
- **Sizing** (`sizes.rs`): `State.sizings: BTreeMap<PanelId, Vec<CancelToken>>`; one worker thread
  `commander-sizing` per request (`catch_unwind`, as the listing's), walking its folders one after another. A folder
  already `Counting` or `Counted` is not sized again. A result is stored (`Panel::set_size(entry, SizeView)`) only
  while its token is not cancelled and the panel still lists the entry. The panel is published at most every 100 ms
  (`Clock::millis`, a `Throttle` per worker) and always at the end. `prepare_listing` cancels the panel's sizings (a
  re-read or another folder drops the sizes with the rows); `cancel_sizing` cancels them and sets their unfinished
  folders `Unknown`; shutdown cancels all. The parent row is never sized.
- **Counting**: `count_entries` walks the selection (or the cursor's entry) the same way on a worker with a token in
  `State.sizings`: files and links counted from the listing, folders walked; the status says
  `core.panel.counting` (`size` so far) at most every 100 ms, then `tally.text()`. A folder it walked whole gets its
  size in the column too.
- **The status line**: `refresh_status` writes `core.panel.summary` when nothing is selected (unchanged), else
  `core.panel.summary.sized` (`count`, `selected`, `size`: the selected files' and links' bytes and the selected
  folders' `known()` sizes) or `core.panel.summary.at-least` when a selected folder's size is not whole. A sizing's
  publish refreshes it.
- **Compare** (`compare.rs`): `compare_panels` pushes `compare_question(state.compare)` as `Asker::Compare(CompareAsk {
  left: Location, right: Location })`; the answer, under the lock, stores the options in `State.compare` (the
  session's), and when both panels still show those folders and are `Ready`, replaces both selections with
  `compare_listings` and sets each status (`core.panel.compared` with `count`, or `core.panel.compared.none`).
- **Save** (`lists.rs`): `save_selection` pushes `save_question()` as `Asker::SaveList(SaveAsk { panel, folder })`;
  the answer, when the panel still shows `folder`, takes the selection (or the cursor's entry): a name holding a line
  break or not valid UTF-8 refuses the save in the status (`core.panel.save.unlistable`); else it requests
  `Operation::WriteText { parent: folder, name, lines }` (names, or `folder.join(name)` as paths) through
  `Requester::Engine`, launched after the lock is released.
- **Load**: `load_selection` refuses nothing it can say in the status: a folder, a link or the parent row says
  `core.panel.list.not-a-file`; else a worker `commander-list` reads `read_head(path, 1 MiB + 1)`: more than 1 MiB says
  `.too-large`, not UTF-8 `.not-text`, a read error `.unreadable`; else, when the panel still shows the folder and is
  `Ready`, the selection is replaced by `match_list` and the status says `core.panel.list.loaded` (`selected`,
  `count` unmatched) or `.loaded-all`.
- **Masks**: `ask_mask` passes `state.recent_lists.masks` (`State.recent` is plan 021's palette list); `apply_mask` reads the `folders` box, applies through
  `NamePattern::selects_with`, then `remember_mask` and saves through `Ports.recent` (a failed save keeps the list in
  memory, no word). `State.recent_lists` is loaded in `Engine::new` (a broken or newer file: empty lists, never
  written over until a mask is remembered: then the newer file is not written either).
- **Breakdown** (`breakdown.rs`): `State.breakdown: Option<Breakdown { panel, zone, levels: Vec<Level>, cancel }>`,
  `Level { folder: PathBuf, segment: String, lines: Vec<LineState { item: BreakdownItem, exact: OsString }>, state:
  LevelState }`, "done" derived (listed or unreadable, no line counting): a `Back` to a level whose listing was
  cancelled lists it again. `Show` lists the cursor's folder,
  then walks each child folder on a worker `commander-breakdown`, publishing `BreakdownChanged` at most every 100 ms
  and at the end; `Into` cancels the walk, pushes a level for the line's folder and walks it; `Back` cancels, pops
  and republishes the kept level (no walk; an unfinished one is walked again, and with its disk gone its lines still
  counting end as nothing, partial); `Close` cancels and publishes `None`. A new `Show` replaces it. The snapshot
  carries the view.
- **Move to a new folder** is the module's action and the executor's operation: nothing in the engine but
  `touched_folders` and `landing_folder` (`parent` for both new kinds).

### The operations (`commander-operations`)

- **`WriteText`** (`executor/write.rs`): Planning; the parent admitted and read as itself (a folder, never a link), a
  read-only volume refused, the name checked by the volume's limits; the target read without following a link: a
  folder or a link there refuses the run; a file there asks the conflict question of plan 006 (`conflict_question`,
  the pair: the existing file's facts and the incoming `ItemFacts { name, File, size: the text's bytes, modified:
  None }`, no "for all"): Replace writes over it as the copy does (a temporary name `temp_name`, written, then
  `swap_into_place` and the old file put away through the single deletion point), Keep both writes under the free
  name, Rename existing renames the old one first, Skip ends `Done` with a skipped line, Cancel ends cancelled.
  With no file there: the temporary file, then `rename_new` into place. `land_on` the written name; `items_done` 1.
- **`MoveToNewFolder`** (`executor/make.rs`): asks `into_new_folder_question(name, taken, items' names)` as `make::run`
  asks a new folder's name (the same retries on a refused or taken name), makes the folder exclusively, then plans the
  items into it (`plan::plan`, no transfer question: the name question was the confirmation) and moves them
  (`move_within` on one volume, else `copy::act` with `Acts::Move`). `land_on` the folder's name; `done` the items moved
  whole. A failure after the folder was made leaves it, with what was moved, and the report says which failed; a plan or
  a move refused after the folder was made (an item gone meanwhile, the reach refusing a path) ends `Failed { reason,
  report }`, never `Refused`, its report keeping `land_on` and `done`, so the engine lists the parent again and lands on
  the folder (a refused run changed nothing; this one made the folder). With no act left in the plan the run ends there.
- **`done`**: set where `items_done` counts a top item (copy, move, delete).
- **Dry run** (`dry_run.rs`): one line per kind (`write-text <path> <lines>`, `move-to-new-folder <parent>/<name>
  <items>`); `guarded.rs` admits both like their parts. A move into a new folder's item act names a `to` inside the
  folder the run is still to make, which the reach's link walk cannot walk: `each_path` admits that new folder
  (`to`'s parent) as `New` instead, which walks the existing parent for links; once something is at the folder's name,
  `to` itself is admitted too, so a link there is refused as through a link.

### The module `file-operations`

A ninth action `move-to-new-folder`: `Applies::Selection`, no default key, File group 3 order 4, context `Entry` and
`Selection`. `run` lists the folder (as `make-folder` does) and proposes: with exactly one item, its name without its
extension (`Selection::Stem`'s rule, `extension_of`), else `start_name(Folder)` ("New folder"); a taken proposal becomes
`free_name` (`name (2)`). It requests `Operation::MoveToNewFolder { items, parent: target.folder, name }`.

### The presets (`modules/hotkeys/src/presets.rs`)

New rows (classic | Mac); `⌥`+letter stays avoided, as plan 021 decided:

| Command                    | Classic                  | Mac              |
| -------------------------- | ------------------------ | ---------------- |
| select-moving-previous     | ⇧↑                       | ⇧↑               |
| select-moving-next         | ⇧↓                       | ⇧↓               |
| select-all                 | ⌘A                       | ⌘A               |
| unselect-all               | ⇧⌘A                      | ⇧⌘A              |
| select-by-mask add         | ⌘=, +, ⇧+ (⌘= added)     | ⌘=, +, ⇧+        |
| select-by-mask remove      | ⌘-, -, ⇧- (⌘- added)     | ⌘-, -, ⇧-        |
| invert-selection           | ⇧⌘I, `*` (keypad)        | ⇧⌘I              |
| select-same-extension      | ⌃⌘=                      | ⌃⌘=              |
| restore-selection          | ⌃⌘R                      | ⌃⌘R              |
| size-all-folders           | ⌥⇧Enter                  | ⌥⇧Enter          |
| cancel-sizing              | Escape                   | Escape           |
| the other new commands     | —                        | —                |

A menu item shows the first chord of its command, so the chord a menu can show comes first (ruling C10); no plain `/`
is bound (ruling C1: it stays free for typing and for plans 010 and 024). ⌘A: the Selection menu's "Select all"
carries it; in a text field the keymap leaves it and the Edit menu's system item selects the field's text; one press
never runs twice (ruling C2).

### The shell (`commander-app`)

36 commands: `toggle_select` goes; `select(panel, request)`, `size_folders(panel, which)`, `cancel_sizing(panel)`,
`count_entries(panel)`, `compare_panels()`, `save_selection(panel)`, `load_selection(panel, entry)`,
`breakdown(request)` come, each one line into the engine, listed in `build.rs`, the capability and the UI's
`COMMANDS`. `compose.rs` gives `LocalContent` and `FileRecentStore` on the data folder; `tests/bindings.rs` lists
`SelectRequest`, `SelectHow`, `SizeScope`, `SizeView`, `BreakdownRequest`, `BreakdownView`, `BreakdownLine`,
`BreakdownOthers`.

### The adapters

- **`LocalContent`** (`commander-system`, `content.rs`): opens with `O_NOFOLLOW` (`rustix`), refuses anything but a
  regular file (`NotAFile`), reads at most `limit` bytes; `whole` when the read ended before `limit`.
- **`FileRecentStore`** (`commander-store`, `recent_file.rs`): `recent.json` in the data folder, `{ "format":
  "recent", "version": 1, "lists": { "masks": [ … ] } }`, written atomically (`write_versioned`, `write_atomic`); a
  missing file is empty lists; a broken one `Broken`, a newer one `NewerVersion` (never written over).
- **Fakes** (`commander-testing`): `FakeContent` (files by path, scripted errors), `MemoryRecent` (the last lists, a
  scripted failure); `FakeClock` in milliseconds; `FakeFolderSource` gains a link to a folder.

### The UI (`app/ui`)

- **`ipc/`**: `select`, `sizeFolders`, `cancelSizing`, `countEntries`, `comparePanels`, `saveSelection`,
  `loadSelection`, `breakdown`; `toggleSelect` goes; `mock.ts` answers each.
- **`state/`**: the store keeps `breakdown` from the snapshot and `breakdown-changed`.
- **`logic/use-keymap.ts`**: `toggle-select` sends `select(active, { kind: 'toggle-by-key', entry: cursor })`;
  `select` sends `select(active, command.how)`; `size-folders`, `cancel-sizing`, `count-entries`, `compare-panels`,
  `save-selection` their calls; `load-selection` with the cursor (none: nothing); `show-breakdown`
  `breakdown({ kind: 'show', panel: active })`. While the breakdown is open the keys are its own and a command (the
  menu bar, the context menu, the palette, the button bar) closes it first, then runs: one rule, in `runCommand`.
- **`logic/size-text.ts`** (new): `SizeView` → the cell's text: `bytes` and `counted` by `formatSize`, `counted`
  partial as `ui.size.at-least`, `counting` as `ui.size.counting`, `unknown` empty. `use-panel.ts` uses it; the model's
  `toggleSelect` sends `select(panel, { kind: 'toggle', entry })`.
- **`logic/use-breakdown.ts`** (new): the model of the open breakdown: the title (its segments), the total, the lines
  (name, size text, share as a percentage by the locale, none while counted, folder or not), the core's note for a
  folder with no line, the highlighted line (the UI's own, kept per folder so Back finds it), ↑ ↓ move it, Enter sends
  `into` for a folder's line, Backspace `back`, Escape `close`, taken on the window wherever the focus is but a text
  field, a dialog or a focused button; a click highlights a line, a double click goes into it; the list takes the focus
  with each view and on a click inside; the focus returns to the panel on close.
- **The kit**: `PanelModel.breakdown: BreakdownModel | null`; a kit's `Panel` draws its `Breakdown` (new in
  `ThemeKit`, `BreakdownProps { model }`) in place of the rows while it is set; the modern kit and the plain test kit
  draw it. The question view draws a text field's `suggestions` (the modern kit as a list under the field, picked with
  ↓ and Enter or a click). The compare and save forms are plain forms: no new component.

### Dictionary keys

The core's (`texts.rs`, `crates/core/locales/en.json`; plural keys on `count`):

| Key                                                         | English                                                                                     |
| ----------------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| `core.command.<id>.name` for the fifteen ids above          | Select and move up, Select and move down, Select all, Unselect all, Invert the selection, Select the same extension, Restore the selection, Compare the panels…, Save the selection…, Load the selection, Compute the selected folders' sizes, Compute every folder's size, Count the selection, Where the space goes, Stop computing sizes; each `.description` one sentence written in its step |
| `core.panels.space-advances.label` / `.description`         | Space moves to the next entry / After Space selects or unselects an entry, the cursor moves on. |
| `core.panels.space-sizes-folder.label` / `.description`     | Space computes a folder's size / Space on a folder also counts how much it holds.          |
| `core.panel.summary.sized.one` / `.other`                   | {count} item, {selected} selected, {size} / {count} items, {selected} selected, {size}      |
| `core.panel.summary.at-least.one` / `.other`                | {count} item, {selected} selected, at least {size} / {count} items, {selected} selected, at least {size} |
| `core.panel.counting`                                       | Counting… {size} so far                                                                     |
| `core.panel.counted`                                        | Files: {files}, folders: {folders}, links: {links}; {size} in all                           |
| `core.panel.counted.partial`                                | Files: {files}, folders: {folders}, links: {links}; at least {size}; {unreadable} could not be read |
| `core.panel.compared.one` / `.other`                        | {count} entry differs from the other panel / {count} entries differ from the other panel    |
| `core.panel.compared.none`                                  | Nothing differs from the other panel                                                        |
| `core.panel.list.loaded.one` / `.other`                     | {selected} selected from the list; {count} line matched nothing / … {count} lines matched nothing |
| `core.panel.list.loaded-all`                                | {selected} selected from the list                                                           |
| `core.panel.list.not-a-file`                                | Only a file holds a list; nothing was selected.                                             |
| `core.panel.list.too-large`                                 | The list is larger than 1 MiB; nothing was selected.                                        |
| `core.panel.list.not-text`                                  | The list is not plain text (UTF-8); nothing was selected.                                   |
| `core.panel.list.unreadable`                                | The list could not be read; nothing was selected.                                           |
| `core.panel.save.unlistable`                                | A selected name holds a line break or is not plain text, so the list cannot be written. Nothing was saved. |
| `core.field.mask-folders.label`                             | Folders too                                                                                 |
| `core.question.compare.title`, `core.answer.compare.label`  | Compare the panels, Compare                                                                 |
| `core.field.differ.label`, `.option.none`, `.size`, `.date`, `.newer` | Also select, Nothing more, Files of another size, Files of another date, The newer file |
| `core.field.folders-too.label`, `core.field.ignore-case.label` | Folders too, Ignore case                                                                 |
| `core.question.save-selection.title`, `core.answer.save.label` | Save the selection, Save                                                                 |
| `core.field.file.label`, `core.field.list-form.label`, `.option.names`, `.option.paths` | File, Write, Names, Full paths                                   |
| `core.question.name.move-to-new-folder.title`               | Move to a new folder                                                                        |
| `core.question.name.move-to-new-folder.message.one` / `.other` | “{name}” moves into it. / {count} items move into it, “{name}” first.                    |
| `core.operation.title.write-text`, `core.operation.title.move-to-new-folder.one` / `.other` | Saving a list, Moving {count} item into a new folder / … {count} items … |
| `core.outcome.write-text.*`, `core.outcome.move-to-new-folder.*` | as each kind's outcomes are, written in their step                                     |
| `core.operation.refused.not-a-file`                         | “{name}” is there and is not a file; nothing was written.                                   |
| `core.breakdown.title`                                      | Where the space goes in “{name}”                                                            |
| `core.breakdown.others.one` / `.other`                      | {count} smaller item / {count} smaller items                                                |
| `core.breakdown.empty`                                      | This folder is empty.                                                                       |
| `core.breakdown.unreadable`                                 | This folder could not be read.                                                              |
| `core.error.unknown-line`                                   | This line is gone.                                                                          |

The module's: `file-operations.action.move-to-new-folder.name` Move to a new folder, `.description` Make a folder here
and move the selection, or the item under the cursor, into it.

The UI's (`app/ui/src/locales/en.json`): `ui.size.counting` Counting…, `ui.size.at-least` ≥ {size},
`ui.breakdown.share` {share}, `ui.breakdown.total` {size} in all, `ui.breakdown.counting` Counting…,
`ui.breakdown.back` Back, `ui.breakdown.close` Close, `ui.kit.breakdown` Where the space goes,
`ui.question.suggestions` Recent (the mask's remembered masks, 01/05).

### The sandbox cases

One new step, `do = "command"` with `panel` and `command` (a core command's id, as `bind` names it): the runner calls
what the palette would (`Step::Command`, checklist "In the left panel, choose “…” from the menu."); the existing `key`
step plays every keyed command. The runner maps the new kinds to core calls and ends a sizing, a counting or a load at
`End::Settled { panel }`: a `Ready` `panel-changed` of the panel with no `counting` row and a status that is not
`core.panel.counting`. The UI's replay presses the key, or skips a `command` step's case with its reason (the menu is
native).

`fixtures/sandboxes/selection.toml` (feature `selection`, a core feature, joins `CORE_FEATURES` and `TESTED`), every
case in its own folder; a case file's file may give its content as `hex` (bytes that need not be UTF-8, for negative
6). A saved list keeps the selection, so positive 6 loads with the saved entries still selected. Negative: 1 `..` is never selected by ⌘A, `*` or Space on it; 2 a folder holding a link to a
folder outside it is counted without following the link (the status after `count-entries` says one link); 3 a folder
with an unreadable subfolder (mode 0) counts partial; 4 a load of a folder says not a file; 5 a list over 1 MiB is
refused; 6 a list that is not UTF-8 is refused; 7 a save onto an existing `selection.txt` asks and Skip leaves it
unchanged. A sizing cancelled by Escape is the engine's test (a gated source): on real files it ends first. Positive: 1 Space selects, moves on and sizes a folder; 2 ⌘A, ⇧⌘A,
invert; 3 same extension; 4 a copy that fails on one item keeps it selected and Restore brings back the rest; 5
compare: ten common files and an eleventh only in the right panel selects the eleventh alone; 6 save then load selects
the same entries; 7 the status line's size. `select-by-mask.toml` gains a positive case for the folders box and
`file-operations.toml` one for move to a new folder (and its negative: Cancel at the name makes nothing).

### End to end

- **Rust** (`crates/e2e/tests/selection.rs`): sizing a real tree with a hard link (counted twice), a link to a folder
  (not followed), an unreadable folder (partial); the breakdown of a fixture tree, largest first, `Into` and `Back`.
- **The UI** (mocked core, keyboard only), each spec made by the earliest step that needs it and extended later
  (ruling C8): `selection.spec.ts` (02/04: Space through a folder, Escape, ⌥⇧Enter; 03/02: the compare form; 05/02:
  ⌘A outside and inside a field, keypad `*`, ⇧↓, Restore, the status line's bytes); `breakdown.spec.ts` (04/02:
  Enter, Backspace, Escape); `select-by-mask.spec.ts` (01/05: the folders box and a remembered mask picked);
  `screens.spec.ts`, each screenshot once, in its step: the mask dialog (01/05), the compare form (03/02), the save
  form (03/05), the breakdown (04/02), a counting size cell and the Panels settings section (05/02).

### Docs changed by the plan

Each step updates the docs its change affects, in its commit (ruling C7); 05/03 checks and completes them, never
rewrites:

`docs/architecture/README.md` ("The panels": the selection, the sizes, `SizeView`, the walk; "Modules and operations":
the two kinds; "Events and commands": 36 commands, `BreakdownChanged`; "The app's data folder": `recent.json`; the
ports `ContentSource`, `RecentStore`, `Clock::millis`), `docs/architecture/modules.md` (file-operations' nine actions),
`docs/restrictions/deletion-safety.md` (a list replaces only after the conflict question; sizing never follows a link),
`docs/restrictions/privacy.md` (`recent.json`: the masks stay on the Mac), `docs/testing.md` (the `command` step,
`End::Settled`, `selection` in `CORE_FEATURES`, the counts), `docs/plans/README.md` (009's row), this plan's readmes and
conclusions.

### Plans

| #   | Plan                         | Steps | After | What                                                                                |
| --- | ---------------------------- | ----- | ----- | ----------------------------------------------------------------------------------- |
| 01  | `01-selection`               | 5     | —     | the requests, Restore and what an operation leaves selected, the keys, the mask dialog's box and memory |
| 02  | `02-folder-sizes`            | 4     | 01    | `SizeView`, the walk, sizing, counting, the status line's size                      |
| 03  | `03-compare-and-lists`       | 5     | 01    | compare, `ContentSource` and load, `WriteText` and save                             |
| 04  | `04-breakdown-and-new-folder`| 4     | 02    | the breakdown, move to a new folder                                                 |
| 05  | `05-cases-and-docs`          | 3     | all   | `selection.toml`, the e2e flows, the docs and `npm run pre-push`                    |

Twenty-one steps, one commit each, run strictly in this order, 01/01 → 05/03 (one implementer at a time); each builds
and passes; a step that changes an IPC contract does the whole change (core, engine, app, regenerated bindings, the
UI's `ipc/` and logic, the mock, the e2e fixtures, every `.json` golden).

1. **`01-selection`**
   1. *The selection's core*: `SelectRequest`, `SelectHow`, `KeyCommand::Select`, the fifteen core commands with their
      texts and places (their `KeyCommand`s all declared here), the two settings, `NamePattern::selects_with` (core
      `selection.rs`, `keymap.rs`, `commands.rs`, `settings/core_settings.rs`, `name_pattern.rs`, `texts.rs`, `en.json`).
   2. *The selection in the engine*: `Panel::select`, `Engine::select` (`ToggleByKey` moves on as its setting says;
      the sizing comes in 02/02), `State.kept`,
      the kept names in `operations::request` (engine `selection.rs`, `panels.rs`, `operations.rs`, `state.rs`,
      `engine.rs`, `tests/selection.rs`).
   3. *What an operation leaves selected*: `OperationReport.done` in the executor, `Keep` in `Arrival::Refreshed`
      (core `operation.rs`, operations `executor/{copy,transfer,delete}.rs`, engine `listing.rs`, `panels.rs`,
      `operations.rs`).
   4. *The selection's IPC and keys*: `select` replaces `toggle_select`; the presets' rows; `commandFor`;
      `use-panel`'s `toggleSelect`; the runner's `key` mapping; the `.json` goldens (app, bindings, UI, hotkeys, e2e).
   5. *The mask dialog's box and memory*: `FieldKind::Text.suggestions`, `mask_question(mode, proposal, recent)`,
      the `folders` box, `RecentStore`, `RecentLists`, `FileRecentStore`, `MemoryRecent`, `Ports.recent`, the
      suggestions drawn by both kits, `select-by-mask.toml`'s new case and goldens.
2. **`02-folder-sizes`**
   1. *`SizeView` through the stack*: `EntryView.size: SizeView`, `SizeView::{known, sort_bytes}`, `EntryRef.size`
      from `known()`, `size-text.ts`, the size cell, `Clock::millis` and the fakes, the bindings and `.json` goldens.
   2. *The walk and sizing*: `walk.rs`, `sizes.rs`, `Tally`, `Panel::set_size`, `State.sizings`, the throttle, the
      cancel by `prepare_listing` and shutdown, `ToggleByKey`'s sizing and move, the status line's
      `summary.sized`/`.at-least` (engine; the `.txt` goldens whose cases select).
   3. *Counting*: `count_entries`, `Tally::text`, the counting status (engine `sizes.rs`, core texts).
   4. *Sizes' IPC and keys*: `size_folders`, `cancel_sizing`, `count_entries` commands; `SizeFolders`,
      `CancelSizing`, `CountEntries` in `commandFor` and the presets; the runner's calls and `End::Settled`; UI e2e of
      Space through a folder.
3. **`03-compare-and-lists`**
   1. *Compare's core and engine*: `compare.rs` (core), `compare_question`, `compare_listings`, `Asker::Compare`,
      `State.compare`, the statuses.
   2. *Compare's IPC*: `compare_panels`, `ComparePanels` in `commandFor`, the `command` sandbox step, the UI e2e of
      the form.
   3. *Load*: `ContentSource`, `Head`, `ContentError`, `LocalContent`, `FakeContent`, `Ports.content`, `match_list`,
      `load_selection` (engine worker, IPC, `LoadSelection`).
   4. *`WriteText`*: the operation's core (kind, listed, titles, outcomes), `executor/write.rs` with the conflict
      question, the dry run and the guard; the executor's tests on fixture trees.
   5. *Save*: `save_question`, `ListForm`, `Asker::SaveList`, `Requester` and the engine's own request,
      `save_selection` (IPC,
      `SaveSelection`), the save-then-load round trip in the engine's tests.
4. **`04-breakdown-and-new-folder`**
   1. *The breakdown's core and engine*: `breakdown.rs` (core and engine), `UnknownLine`, `Snapshot.breakdown`,
      `BreakdownChanged`, the levels and the throttle.
   2. *The breakdown on screen*: `breakdown` IPC, `ShowBreakdown`, `use-breakdown.ts`, the kits' `Breakdown`, the
      pause of the keymap, e2e and its screenshot.
   3. *`MoveToNewFolder`*: the operation's core, `NamePurpose::MoveToNewFolder`, `into_new_folder_question`, the
      executor in `make.rs`, the dry run, the engine's landing.
   4. *The action*: `file-operations.move-to-new-folder` (the proposal, the place, the context), its harness tests,
      `file-operations.toml`'s cases and goldens, the menu goldens.
5. **`05-cases-and-docs`**
   1. *The cases*: `selection.toml` (negatives first) and its goldens and checklist, `selection` in `CORE_FEATURES`
      and `TESTED`.
   2. *End to end*: `crates/e2e/tests/selection.rs`, `selection.spec.ts`, the screenshots.
   3. *The docs* listed above, the conclusions and `npm run pre-push`.

**What each plan produces for the later ones.** 01: `SelectRequest`, `SelectHow`, `SizeScope`, every new
`KeyCommand`, the fifteen core command ids, the two settings, `Engine::select`, `State.kept`,
`OperationReport.done`, `Keep`, `FieldKind::Text.suggestions`, `RecentStore`, `Ports.recent`. 02: `SizeView`,
`Clock::millis`, `walk`, `Tally`, `State.sizings`, the throttle, `Panel::set_size`, `Panel::acted_on`, `Panel::say`,
`End::Settled`, the status line's size. 03: `Step::Command`, `CompareOptions`, `ContentSource`, `Ports.content`,
`Operation::WriteText`, `Requester` and the engine's own request. 04 (from 02's walk and throttle): `BreakdownView`, `Operation::MoveToNewFolder`, the ninth action.

**Who can write the step files in parallel.** After this section, plans 02, 03 and 04 can be written by three writers
at once (they share only the contracts above); plans 01 and 05 by a fourth, then all cross-checked into one order. The
implementation runs strictly in order; no step is built in parallel with another.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Space toggles, moves on and sizes a folder**, both behaviours settings, on by default.
2. **Selection commands are core commands**, not a module's actions; the menu of plan 021 reaches them as keymap
   commands.
3. **One mask language** for the selection, the search (plan 012) and the compare; the copy's own mask goes with plan
   026 (the user, 2026-12-09).
4. **The last ten masks are remembered**, in the app's data folder only.
5. **Compare the panels** selects what the other lacks, with the options to add what differs by size, date or only
   the newer one; folders by name only.
6. **Save writes through `commander-operations`** like any write; load reads at most 1 MiB of UTF-8.
7. **Folder sizes only on the user's command** (Space, the size commands), never on opening a folder (rules, 8).
8. **After an operation the done items are unselected, the failed stay selected**, and Restore brings back the rest.

The user's choices of 2026-12-10, from a look at the ideas of other file managers:

9. **Where the space goes** comes with the folder sizes, computed only on the user's command, as decision 7 says.
10. **Move to a new folder** is a command of this plan, since it acts on the selection.

The user's decisions of 2026-12-11 (the draft's agent's calls, on the user's instruction "take the recommended
decisions"):

11. Hard links are counted each time they are listed: `FolderSource` has no file identity; a local probe may come
    later.
12. A size is the logical size; the allocated size on disk is not shown in this plan.
13. The default keys above, as rows of plan 021's presets (the user may change them in the key editor); where the
    draft's chord is an `⌥`+letter one, the "Implementation" gives the replacement.
14. Selecting by mask takes files only by default, as the classic layout does.
15. Sizes stream at most every 100 ms.
16. The new folder's name proposed: the name of the cursor's entry without its extension when one entry is moved,
    else "New folder"; a taken name gets the free name of plan 005 (`name (2)`).
17. The breakdown is a view of its own over the panel, closed by Escape, not a virtual folder.

## Agent's calls (to check)

Taken while writing "Implementation" (2026-12-11):

1. **`select`'s requests on the wire**: `Toggle` and `ToggleByKey` instead of `Toggle { advance }` (the settings,
   read by the engine, decide what Space does after it toggles); `Sweep { to: CursorMove }` instead of `Range { from,
   to }` (the UI never computes where a move lands); `ByMask` and `Names` are not requests of the UI: the mask comes
   through the dialog (plan 026's call 1), the names from the file.
2. **Shift with an arrow** marks the rows the cursor leaves, from where it was up to the row it lands on (excluded),
   with the state the first of them did not have; only ⇧↑ and ⇧↓ are bound.
3. **The keys that replace the draft's `⌥` chords** (plan 021 avoids `⌥`+letter): invert ⇧⌘I, same extension
   ⌃⌘=, restore ⌃⌘R; keypad `*` (invert) in the classic preset only; no plain `/` (ruling C1); ⌥⇧Enter sizes every
   folder; Escape cancels sizing; ⌘= and ⌘- join the mask keys. Select all is ⌘A in the Selection menu while the Edit
   menu keeps the system's Select all for text fields. Compare, save, load, count, the breakdown, the selected folders'
   sizes and move to a new folder get no default key: the menu, the palette and the context menu reach them.
4. **Restore's names are kept with their folder**, per panel, when an operation is accepted with a selection in its
   panel; Restore in another folder does nothing; an empty selection keeps the earlier names.
5. **"The done items unselected, the failed stay selected"** (decision 8) through `OperationReport.done`: the
   operation's own items finished whole, never sent; a run that did not complete keeps the selected names still listed
   but those.
6. **The 100 ms of decision 15 come from `Clock::millis`**, a default method of the clock port (whole seconds times
   1000) that the system clock and the fake give exactly, so the throttle is tested without the wall clock.
7. **A sizing is one worker per request**; a folder `Counting` or `Counted` is not sized again until the folder is
   read again; a re-read, another folder, Escape and shutdown cancel; a cancelled folder is `Unknown` again. A count
   also fills the sizes of the folders it walked whole; a folder's known size reaches `EntryRef.size`, so the delete
   question can say a total.
8. **The counts are said in the status line** (`core.panel.counted`), not in a view of their own.
9. **The status line is unchanged when nothing is selected**; with a selection it adds the size (or "at least" the
   size), so the goldens of the cases that select nothing stay as they are.
10. **Compare is the engine's own form** (as the mask dialog is): "Also select" nothing more, another size, another
    date or the newer file (default the newer file), "Folders too" (off), "Ignore case" (on); the options are kept
    for the session, in memory; it applies only when both panels still show the folders it was asked for.
11. **Save is the engine's own form** (the file name, default `selection.txt`, and names or full paths) and the
    engine's own request of `WriteText` (`Requester::Engine`); a name holding a line break or not valid UTF-8 refuses
    the save in the status; an existing file gets plan 006's conflict question as a one-file copy would.
12. **Load replaces the selection**, reads on a worker, and says every problem in the status (not a file, over 1
    MiB, not UTF-8, unreadable) rather than refusing the command.
13. **`ContentSource` is one adapter of the local disk** in the engine's ports, not one per zone: every zone is a
    local volume today; plans 022 and 023 give theirs through their zones.
14. **The remembered masks** are a `RecentStore` port and `recent.json`, saved after each applied mask; a failed save
    keeps them in memory without a word; they are the mask field's `suggestions`, a field property every text field
    has (empty elsewhere). The folders box is not remembered.
15. **The folders box** takes a folder by any include mask (`NamePattern::selects_with`), not only by a `…/` one.
16. **The breakdown**: one at a time, carried by the snapshot and `BreakdownChanged`; at most 500 lines, the rest
    summed in one line; Backspace goes back a level without walking again; the highlighted line is the UI's own; one
    IPC command `breakdown { request }`.
17. **Move to a new folder is the ninth action of `file-operations`** and one operation, `MoveToNewFolder`: the
    executor's name question names the items and is the confirmation (no transfer question); a failure after the
    folder was made leaves it with what was moved.
18. **One sandbox step more**, `command`, plays a core command by its id, for the commands without a key.
19. **Not in this plan**: selecting with the mouse (Shift or ⌘ with a click), the allocated size, the sizing at a
    lower priority of the idea "performance budgets" (it needs a call of the system's; the idea keeps it).
20. **The steps run strictly in order**, 01/01 → 05/03, a type born in the earliest step that needs it (every new
    `KeyCommand` in 01/01).

Taken while the steps were written and cross-checked (2026-12-11; the controller's rulings C1–C11 and the
cross-check's own calls; the step files carry each where it is built):

21. **Restore has no plain `/`** and the chord a menu can show comes first (⌘= before `+`, ⌘- before `-`, ⇧⌘I before
    `*`), so the Selection menu shows ⌘=, ⌘-, ⇧⌘I and ⌘A (rulings C1, C10).
22. **What an operation leaves selected** (ruling C9): a `Done` run with no skipped, failed or refused line clears the
    selection of the panel that asked for it; the other panel's selection is not the operation's items, so it keeps its
    selected names still listed but the `done` ones, as any other run does in every panel: the names still listed but
    those its report's `done` names in the folder the panel shows. A `WriteText` run keeps the selection whatever its
    end (ruling C5).
23. **Restore keeps names only for the operations on the selected items** — the kinds `Copy`, `Move`, `Trash`,
    `DeletePermanently` and `MoveToNewFolder` (ruling C5; decided by the kind, so no `Requester` is needed for it).
24. **`Requester` comes with its first caller**, the save of 03/05 (ruling C11); an engine request that gets no
    operation id says the internal error in its panel's status.
25. **`Tally` is born in 02/02** with the walk; `Panel::acted_on` and `Panel::say` in 02/03 (the count), reused by
    load and save (03/03, 03/05), never made twice.
26. **`CompareCase`** (not `CaseRule`, which `volume.rs` has), and `Differ`, `CompareCase` and `CompareOptions` carry no
    serde or TS derive: nothing sends them.
27. **The breakdown's words come from the core** (`BreakdownView.title`, `BreakdownOthers.text`); the order, the
    shares and the cut are the core's pure `breakdown_view` (ruling C6); the UI's `formatShare` formats the per mille
    it is given.
28. **A case file's `hex` content**, for a list that is not UTF-8 (05/01).
29. **The IPC grows step by step**: 29 commands after 01/04 (`select` for `toggle_select`), 32 after 02/04, 33 after
    03/02, 34 after 03/03, 35 after 03/05, 36 after 04/02 (ruling C3); each of those steps sets
    `app/tauri/tests/config.rs`'s count and the architecture's two counts.
30. **The e2e specs and the screenshots are made once**, in the earliest step that needs them, and extended later
    (ruling C8); each step updates the docs its change affects, 05/03 checks them (ruling C7).
31. **Space sizes only a folder it selects** (the controller's ruling, review of 02/02): Space that unselects a folder
    of unknown size never starts a sizing; a partial folder's bytes stay out of the status line's sum.
32. **⌥⇧Enter has no native accelerator** (ruling C12): only ⌘ and F-key chords get one, so the native menu's item
    "Compute every folder's size" shows no key; the key works from the webview through the keymap.
33. **A link is sized as itself** with the size the folder source lists for it (ruling C13): 0 B on the local disk,
    since the walk never follows it.
