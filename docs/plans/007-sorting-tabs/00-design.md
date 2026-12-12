# 007 — Sorting by the column tabs: design

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-06 · **Modules:** core, engine, modules, testing,
sandbox, e2e, app, ui, docs

**Updated:** 2026-12-07 — additions from the feature catalogue. 2026-12-11 — the keys, the first direction and the
setting decided (decisions 6–8). 2026-12-12 — the "Implementation", the two plans and their eight steps; the keys
decided anew (decision 6). 2026-12-12, at the checkpoint — the contracts corrected to the code as built.

## Intent

The user's task (translated): "Draft plan 007: sorting through tabs in the panels."

## Goals

1. **The column headers are tabs**: Name, Extension, Size, Date. A click on a tab sorts the panel by it; a second click
   reverses the order; the active tab shows the direction.
2. **From the keyboard too**: a key per column and one to reverse (the keymap of plan 002, later the hotkeys module).
3. **Each panel its own sort**, kept between launches by the store.
4. **The order is the core's** (plan 002): the UI never sorts; a sort is a command, the new `PanelView` comes back. The
   cursor stays on the same entry after a sort.

## Non-goals

- Columns chosen by the user and sorting by them (kind, created, permissions, tags, and more): plan
  [018](../018-properties-and-columns/00-design.md); sorting by more columns at once: later.
- Computing the size of folders: plan [009](../009-selection-and-folder-sizes/00-design.md).

## Design

- `Sort { key: Name | Extension | Size | Modified, direction }` in the core; `commander-core`'s `sort_for_panel`
  (plan 001) grows into it. Folders stay before files in every sort (the classic behaviour), `..` always first,
  unless the setting "Folders before files" is off: then folders and files sort together by the chosen key.
- Names compared as Finder does: case ignored, numbers in names by value (`file 2` before `file 10`). `Intl` is not
  available in the core: the comparison is our own, tested on Unicode names, and has no locale rules ("Where it departs
  from Finder" below).
- Size sorts folders by name (their size unknown until computed); Extension sorts by the extension, then the name.
  Once plan 009 has computed a folder's size, the size sort uses it: folders with a known size by size, the others
  after them by name (added 2026-12-07).
- Big folders: the sort runs in the core off the UI's thread; the listing's pages follow it.
- The modern theme draws the tabs as quiet headers with an accent mark under the active one; the classic themes draw
  them their own way.

## Implementation

Written on 2026-12-12 from the code at `9674dd4`. Every contract below is exact: a step that needs a change to it
changes it here first, in the same commit, and names it in its plan's conclusions. Engine, operations and e2e tests are
named under `tests/it/` (one test binary per crate).

### What exists and this plan changes

- `Sort { key, direction }` is already in `PanelView`, with `SortKey::Name` only, and `Panel::view` always sends the
  default. `sort_for_panel` lowercases both names in every comparison, and `Panel::listed` calls it **under the engine's
  lock**.
- A panel's rows are `Vec<(EntryView, PathBuf)>` in the order shown; the cursor and the selection are `EntryId`s, so
  re-arranging the rows keeps both.
- `SizeView::sort_bytes` (plan 009) already says what the size sort reads.
- Nothing per panel is stored today; the settings file is the store's only file that fits.
- One theme exists, `modern`, and the test-only plain kit. "The classic themes" of the design above are plan 025's.

### The order (`commander-core`)

```rust
// crates/core/src/order.rs (new)
/// The whole order of a panel: its sort, and whether folders come before files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order { pub sort: Sort, pub folders_first: bool }      // Default: by name, ascending, folders first

/// What the rows of one listing are compared by, computed once; by the entries' places in the slice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowKeys(Vec<RowKey>);                                  // RowKey is private
impl RowKeys {
    pub fn of(entries: &[Entry]) -> Self;
    /// The places in `order`, each once. `counted`: the folders whose size is known, by place.
    pub fn order(&self, order: Order, counted: &[(u32, ByteSize)]) -> Vec<u32>;
    /// The keys re-arranged as the entries are.
    pub fn arranged(self, places: &[u32]) -> Self;
}
/// The items, each given with its place, in the order of `places`.
pub fn arranged<T>(items: impl IntoIterator<Item = (u32, T)>, places: &[u32]) -> Vec<T>;

/// A name as bytes whose plain comparison is the order of names.
pub(crate) fn name_key(name: &str, exact: &OsStr) -> Box<[u8]>;

// crates/core/src/panel.rs; the three types also derive PartialOrd, Ord, Hash
pub enum SortKey { Name, Extension, Size, Modified }              // "name" | "extension" | "size" | "modified"
impl SortKey {
    /// The columns, in the order they are shown.
    pub const ALL: [Self; 4];
    /// Descending for Size and Modified (the largest, the newest first), else Ascending.
    pub fn first_direction(self) -> SortDirection;
}
impl SortDirection { pub fn reversed(self) -> Self; }
impl Sort {
    /// The sort after `key` is pressed: reversed when it is the sort's own key, else `key` in its first direction.
    pub fn pressed(self, key: SortKey) -> Self;
    /// `<key>-<direction>`, the stored form: `size-descending`.
    pub fn stored(self) -> String;
    pub fn from_stored(stored: &str) -> Option<Self>;
}
```

`sort_for_panel(&mut [Entry])` keeps its signature and means `Order::default()`; it is
`sort_by_cached_key(|entry| (entry.kind != EntryKind::Folder, name_key(..)))`.

**Names.** `name_key` folds the case with `fold_name` (the one rule), then writes one token per character:

| Token       | Bytes                                                                     | Compares                                   |
| ----------- | ------------------------------------------------------------------------- | ------------------------------------------ |
| punctuation | `1`, the character in UTF-8 (anything not alphanumeric)                   | before digits and letters, by code point   |
| number      | `2`, the count of significant digits (`u32`, big-endian), then the digits | a run of `0`–`9` by its value              |
| letter      | `3`, the base letter in UTF-8                                             | after digits, by code point                |
| end         | `0`, then the bytes of the system's exact name                            | a name before the longer names starting with it; then the exact bytes |

- **Total, transitive, deterministic**: a key depends on its name alone and keys compare as byte strings, so the order
  is a total order by construction; two names of one folder differ in their exact bytes, so there is no tie left.
- **Numbers never overflow**: leading zeros are dropped, then the longer run is the larger number, then the digits
  compare; no run is ever parsed. `file 02` and `file 2` are equal in value: the exact bytes put `02` first. A run of
  zeros only is a number with no significant digit.
- **Accents and NFC/NFD**: an accented letter counts as its base letter, written either way: a `match` gives the base of
  each precomposed letter of Latin (Western, Central European, Vietnamese), Greek and Cyrillic, and the combining marks
  U+0300–U+036F are skipped. `й` is a letter of its own: `и` with U+0306 is read as `й`. Accents and case matter only
  between names otherwise equal, by the exact bytes.
- **Not UTF-8**: the lossy name gives the tokens (`U+FFFD` is punctuation), the exact bytes tell two such names apart.

**Where it departs from Finder** (said in the docs, not hidden): no locale rules. Letters without a canonical base
(`ß`, `ø`, `ł`, `æ`, `đ`) come after `z`; `å` and `ö` count as `a` and `o` in every language; `ї` counts as `і`; a
precomposed letter outside the table (Pinyin, Vedic or polytonic Greek ones, the rarer Cyrillic) is a letter of its
own, apart from its decomposed form; punctuation is by code point; digits of other scripts are letters; Korean and
Japanese names written decomposed (NFD) sort apart from composed ones. A normaliser and collation tables would be a
new dependency.

**The rows.** Two rows compare by, in turn: folder before file (only with `folders_first`); the sort's key in its
direction; the name, ascending. A folder is `EntryKind::Folder`; a link sorts among the files.

| Key       | Compared                                                        | Missing                              |
| --------- | --------------------------------------------------------------- | ------------------------------------ |
| Name      | the name key                                                    | never                                |
| Extension | the extension's tokens                                          | a folder, a link, a file without one |
| Size      | a file's or link's bytes, a folder's once sized (`partial` too) | a folder not sized yet               |
| Modified  | the date, folders too                                           | a date the source does not know      |

**Reversing turns the key only.** `..` stays first, folders stay before files, equal keys stay in name order, and a
missing value stays last in both directions. Why: a reversed sort answers "the other end of what is known"; unknown
rows at the top would hide that end, and `..` and the folders are where the keyboard goes. Sorting by name descending
mirrors each group. Plan 018 asks the same of its columns.

### The engine (`commander-engine`)

```rust
// crates/engine/src/panels.rs
/// A listing sorted before the lock is taken.
pub(crate) struct SortedListing { entries: Vec<Entry>, keys: RowKeys, order: Order }
impl SortedListing {
    pub(crate) fn new(entries: Vec<Entry>, order: Order) -> Self;
    /// The same listing in another order, its keys kept.
    pub(crate) fn reordered(self, order: Order) -> Self;
    pub(crate) fn order(&self) -> Order;
}
pub(crate) struct Panel { /* … as today, then: */
    /// The order of the rows shown.
    order: Order,
    /// The order last asked for; the rows follow it once a worker has sorted them.
    asked: Order,
    /// The keys of the listed entries, by their place when they were listed.
    keys: Arc<RowKeys>,
    /// The id of the entry at place 0; the listing's ids are consecutive.
    first_entry: Option<EntryId>,
    /// The number of the newest sort of these rows; `None` when none runs.
    sorting: Option<u64>,
}
impl Panel {
    /// The same panel with `order` as the order shown and asked.
    pub(crate) fn with_order(self, order: Order) -> Self;
    pub(crate) fn asked(&self) -> Order;
    pub(crate) fn ask_sort(&mut self, key: SortKey);               // asked.sort = asked.sort.pressed(key)
    pub(crate) fn ask_folders_first(&mut self, folders_first: bool);
    pub(crate) fn listed(&mut self, listing: SortedListing, ids: &mut IdCounter, land_on: Option<&OsStr>)
        -> Result<(), CommandError>;
    /// Registers `number` as the newest sort of the rows; gives the keys and, by size, the sized folders by place.
    pub(crate) fn start_sort(&mut self, number: u64) -> (Arc<RowKeys>, Vec<(u32, ByteSize)>);
    /// Whether the sort `number` is the newest of these rows and not ended.
    pub(crate) fn is_sorting(&self, number: u64) -> bool;
    /// Ends the sort `number`: whether it is the newest of these rows; an overtaken one changes nothing.
    pub(crate) fn end_sort(&mut self, number: u64) -> bool;
    /// Re-arranges the rows: `..` first, then `places`. The cursor, the selection and the status stay.
    pub(crate) fn arrange(&mut self, order: Order, places: &[u32]);
}

// crates/engine/src/sorting.rs (new)
/// A sort to run without the lock.
pub(crate) struct SortJob { panel: PanelId, number: u64, order: Order, keys: Arc<RowKeys>,
    counted: Vec<(u32, ByteSize)> }
impl SortJob {
    /// Whether no later sort of `shown`'s rows overtook this one, and it has not ended.
    pub(crate) fn is_newest_of(&self, shown: &Panel) -> bool;
    /// The places of the rows in the job's order: the long part, run with no lock held.
    pub(crate) fn places(&self) -> Vec<u32>;
}
/// Under the lock: the newest sort of `panel`'s rows, by the order asked; an earlier one is overtaken.
pub(crate) fn prepare_sort(state: &mut State, panel: PanelId) -> SortJob;
/// Under the lock: arranges and queues the panel; `false`, nothing changed, when the job was overtaken.
pub(crate) fn finish_sort(state: &mut State, job: &SortJob, places: &[u32]) -> bool;
/// Sorts the jobs one after another on this thread, the lock taken only to pass over an overtaken one and to finish
/// each; sends the events.
pub(crate) fn run_sorts(inner: &Arc<Inner>, jobs: &[SortJob]);
/// `run_sorts` on a worker `commander-sorting`; on this thread when no worker starts. No job: no worker.
pub(crate) fn spawn_sorts(inner: &Arc<Inner>, jobs: Vec<SortJob>);

// crates/engine/src/listing.rs; private
/// What `end_listing` did, or what it needs compared before it can end the listing.
enum Step { Ended, Cancelled, Reorder(SortedListing, Order), Sort(SourceError, SortJob) }
/// Under the lock: stores `listed` and queues its events once it is in the order asked. `sorted`: the places computed
/// for a failed open's rows, dropped when a later sort overtook them.
fn end_listing(state: &mut State, panel: PanelId, cancel: &CancelToken, listed: Result<SortedListing, SourceError>,
    sorted: Option<(SortJob, Vec<u32>)>) -> Step;

// crates/engine/src/engine.rs
impl Engine {
    /// Sorts `panel` by `key`, or reverses it when it is sorted by `key`; the panel is published once sorted, and the
    /// sort is remembered. After shutdown nothing starts.
    pub fn sort_by(&self, panel: PanelId, key: SortKey) -> Result<(), CommandError>;
    /// Turns "Folders before files" over for both panels: `SettingsReadOnly` when it cannot be saved.
    pub fn toggle_folders_first(&self) -> Result<(), CommandError>;
}
```

- **No sort runs under the lock or on the UI's thread.** Under the lock a sort only clones an `Arc` and the known
  folder sizes, then later moves the rows into place (linear). Keys are computed once, by the listing's worker.
- **Overtaken sorts are dropped by number**: `State.next_sort: u64` gives each job a number never used again; the panel
  keeps the newest, a new listing clears it, and `finish_sort` applies a job only when its number is the panel's. One
  rule covers a second key press, a folder opened meanwhile and a panel moved home. `run_sorts` asks the same under a
  short lock before it compares, so a key held on a big folder does not run sorts already overtaken.
- **`asked` and `order`**: a press reads `asked`, so two quick presses on Size reverse it although the first sort still
  runs. `PanelView.sort` is `order.sort`, so the header never says an order the rows do not have.
- **Listing**: the worker reads `asked`, sorts off the lock, then calls `end_listing` under the lock until it answers
  `Ended` or `Cancelled`. `Reorder` (`asked` changed meanwhile) and `Sort` (a failed open, below) change no row: the
  worker compares with the lock released and calls it again, and every call looks at the token first. The first sort
  runs inside the worker's `catch_unwind`, beside the read, so a panic ends the listing as failed. `prepare_listing`
  carries `asked` into the panel it replaces (`with_order`); a panel whose listing failed has no rows, so it takes
  `asked` as its order at once.
- **A failed open** that leaves rows asked by size goes the same way (`Step::Sort`): with the lock released the worker
  computes the places, the panel still `Loading`; the next `end_listing` takes them only while their job is the newest
  of the rows (`is_newest_of`) and the panel is still asked by size. A cancelled open says nothing; a key pressed
  meanwhile is computed anew; nothing comes between the panel's event and `OpenFailed`.
- **The window**: when the cursor's index changed, the window shifts only as far as the cursor needs, as for a cursor
  move, and the UI scrolls to it. When the index did not change the window stays, so a list scrolled away from the
  cursor never shows rows the UI did not ask for.
- **Both panels at once** (the setting): one worker, left then right, so the events have one order.

**Sizes still being computed.** While a sizing or a count runs, its sizes fill in where the rows stand; nothing moves.
When it ends (or `Escape` stops it) a panel sorted by size is sorted once. The sizing's own worker sorts before its last
publish, so the end is one `PanelChanged`; the `cancel_sizing` command spawns the sort. An open or a refresh cancels the
sizing without a sort, as its listing replaces the rows. When it fails the old rows stay, so a panel sorted by size is
sorted then: the places are computed while the open is still pending, then the open is given up, the rows arranged, and
the one `PanelChanged` and `OpenFailed` queued under one lock. The cursor stays on its entry and a click carries an
entry's id, so neither can land on another row. A double click opens nothing when its first click was seen on another
entry, so rows that move between them open nothing: `usePanel` keeps the entries of the last two clicks and `open` looks
at the older one, one rule for every kit. A first click the page never saw (it only brought the window to the front)
does not refuse it, and the clicks are forgotten when the window loses the focus.

**What relies on the order**, and follows the new one:

| Place                                                | How                                                                             |
| ---------------------------------------------------- | ------------------------------------------------------------------------------- |
| Refresh after an operation, up, rename, a new folder | the listing is sorted by `asked`; the cursor lands by name as today             |
| Opening another folder or zone, the panel moved home | the panel keeps its sort (`with_order`)                                         |
| Shift with arrows, Page Up and Down, `show_rows`     | read the rows as they stand                                                     |
| `Panel::target().selected` (copies, lists, programs) | built in id order today, which stops being the rows' order: built from the rows |
| `acted_on`, `selected_names`, `folders_to_size`      | already read the rows                                                           |
| Compare the panels                                   | by name, whatever each panel's order                                            |
| A re-read while sorted by size                       | folder sizes are dropped with the rows (plan 009), so folders are by name       |

### Settings and the stored form

| Key                                                   | Kind                                 | Default          | Shown     |
| ----------------------------------------------------- | ------------------------------------ | ---------------- | --------- |
| `core.panels.folders-first` (`FOLDERS_FIRST_SETTING`) | toggle                               | on               | in Panels |
| `core.panels.left-sort` (`LEFT_SORT_SETTING`)         | choice of the 8 `Sort::stored` forms | `name-ascending` | hidden    |
| `core.panels.right-sort` (`RIGHT_SORT_SETTING`)       | the same                             | `name-ascending` | hidden    |

`pub fn sort_setting(panel: PanelId) -> &'static str` names a panel's key. In `settings.json`:
`"core.panels.left-sort": "size-descending"`.

- **An older file** has no such key: the defaults. **A damaged or unknown value** (a later version's column): the
  default, with the schema's usual problem, the stored value kept in the file until the panel is sorted again. **An
  older app** keeps the unknown keys as they are.
- `sort_by` changes `asked`, saves (`settings::write_computed`, nothing written when equal), then starts the sort, so
  `SettingChanged` always comes before the panel this press sorts (a listing or a sizing that ends during the save may
  show the new order first). A file that cannot be written loses only the memory: the sort still happens and nothing is
  said, as for the remembered masks.
- A change of `core.panels.folders-first`, from the settings screen or the command, sorts both panels
  (`sorting::after_setting`, called by `save_many`) and sends the menu with its new check. The hidden keys are a memory
  read at the start; writing one does not sort.

### Commands, keys and the menu

`KeyCommand::SortBy { key: SortKey }` (`{"kind":"sort-by","key":"size"}`) and `KeyCommand::ToggleFoldersFirst`
(`{"kind":"toggle-folders-first"}`); the Tauri commands `sort_by { panel, key }` and `toggle_folders_first {}`. The core
commands, after `cancel-sizing`, all `Applies::Anywhere`, in no context menu:

| Id                     | Name                  | Classic | Mac  | Menu (View)   |
| ---------------------- | --------------------- | ------- | ---- | ------------- |
| `sort-by-name`         | Sort by name          | ⌃⌥⌘1    | ⌃⌥⌘1 | 2, 0          |
| `sort-by-extension`    | Sort by extension     | ⌃⌥⌘2    | ⌃⌥⌘2 | 2, 1          |
| `sort-by-size`         | Sort by size          | ⌃⌥⌘6    | ⌃⌥⌘6 | 2, 2          |
| `sort-by-modified`     | Sort by date modified | ⌃⌥⌘5    | ⌃⌥⌘5 | 2, 3          |
| `toggle-folders-first` | Folders before files  | —       | —    | 2, 4, checked |

- **Conflicts in the app**: none; the four chords are free in both layouts and no action's default key uses them.
- **Conflicts with macOS**: none with its default shortcuts. ⌃F3–⌃F6 are the system's and are bound in no layout
  (decision 6). ⌃⌥ is VoiceOver's modifier, the same risk Finder takes with these chords.
- **Option and a digit**: Option makes a digit key type another character, so with Option held the UI reads a digit
  from the key itself (`event.code`, `Digit1`), in `matches` and in `chordOf` alike (one function, `pressedKey`).
- **A key held down sorts once**: the keymap takes the repeats of `sort-by` and `toggle-folders-first`
  (`ONCE_PER_PRESS`, `use-keymap.ts`) and sends nothing, as each would turn the order over and save the settings file.
  A header with the focus drops the repeats of Enter; Space presses a button once, when released.
- **The check follows the setting only**: the menu library flips a check item on every choice, so the shell sets the
  chosen one back to the last bar's `checked` (`restore_check`, `app/tauri/src/menu.rs`). A choice that changes nothing
  (a refused save, a menu chosen while the keymap is paused) leaves the check as it was.

### Words

Core, `crates/core/locales/en.json`:

| Key                                             | English                                                                                                                                                    |
| ----------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `core.command.sort-by-name.name`                | Sort by name                                                                                                                                               |
| `core.command.sort-by-name.description`         | Sorts the panel by name; again, the other way round.                                                                                                       |
| `core.command.sort-by-extension.name`           | Sort by extension                                                                                                                                          |
| `core.command.sort-by-extension.description`    | Sorts the panel by extension, then by name; again, the other way round.                                                                                    |
| `core.command.sort-by-size.name`                | Sort by size                                                                                                                                               |
| `core.command.sort-by-size.description`         | Sorts the panel by size, the largest first; again, the other way round.                                                                                    |
| `core.command.sort-by-modified.name`            | Sort by date modified                                                                                                                                      |
| `core.command.sort-by-modified.description`     | Sorts the panel by date, the newest first; again, the other way round.                                                                                     |
| `core.command.toggle-folders-first.name`        | Folders before files                                                                                                                                       |
| `core.command.toggle-folders-first.description` | Lists folders before files in both panels, or sorts them together.                                                                                         |
| `core.panels.folders-first.label`               | Folders before files                                                                                                                                       |
| `core.panels.folders-first.description`         | Off, folders and files are sorted together. The row ".." is always first.                                                                                  |
| `core.panels.left-sort.label`                   | Left panel's order                                                                                                                                         |
| `core.panels.left-sort.description`             | How the left panel is sorted when the app starts.                                                                                                          |
| `core.panels.right-sort.label`, `.description`  | Right panel's order; How the right panel is sorted when the app starts.                                                                                    |
| `core.panels.{left,right}-sort.option.<stored>` | Name, A to Z · Name, Z to A · Extension, A to Z · Extension, Z to A · Size, smallest first · Size, largest first · Date, oldest first · Date, newest first |

The UI keeps `ui.kit.column.*` (Name, Ext, Size, Modified) and gains `ui.kit.columns` (Column headers).

### The headers (`app/ui`)

```ts
// src/logic/models.ts; PanelModel gains `readonly columns: readonly ColumnModel[]` (name, extension, size, modified)
export type ColumnModel = {
  readonly id: SortKey;
  readonly label: string;
  /** Sends `sort_by`: the core decides the direction. */
  readonly sort: () => void;
  /** The way the panel is sorted by this column; `null` when it is not. */
  readonly sorted: null | SortDirection;
};
```

- **Accessibility**: the rows are a `listbox`, and `aria-sort` is valid only on a `columnheader`, so the headers are a
  small table of their own: `role="table"` named `ui.kit.columns`, one `role="row"`, four `role="columnheader"`, each
  holding a `<button>` named by its column. A click never moves the keyboard's focus to the button (its `mousedown` is
  prevented), so Enter and Space stay the list's. Only the sorted column carries `aria-sort`; the arrow is
  `aria-hidden`.
- **The modern theme**: quiet headers; the active one in the primary text colour with a chevron (up for ascending) and
  an accent mark under it; a hover fill; the theme's focus ring. A column hidden in a narrow panel takes its header with
  it; its key still sorts.
- **The plain kit** draws the same four buttons, so the kit-swap proof covers the headers.
- A click on a header also makes its panel active, as a click anywhere in it does.

### Measured (rule 3)

Two `#[ignore]`d tests, run by hand in release and never by a hook, print times on 100 000 generated entries: the old
`sort_for_panel` against the new one, taken in step 01/01 before the code changes; and, in 01/03, the time the lock is
held by the old `listed` and by `arrange`. The numbers go into plan 01's conclusions. No number is promised here.

### The sandbox cases

`fixtures/sandboxes/sorting.toml` (feature `sorting`, a core feature), negatives first; the list is in step 02/03. The
runner waits for a sort as for a sizing and writes the rows' names in order (`order left .., docs, a.txt`), since a
`panel-changed` line holds only the first and the last row.

### Plans

| #   | Plan                                                       | Steps | What                                                      |
| --- | ---------------------------------------------------------- | ----- | --------------------------------------------------------- |
| 01  | [`01-the-order`](./01-the-order/readme.md)                 | 4     | names, the four sorts, sorting off the lock, the settings |
| 02  | [`02-the-tabs-and-keys`](./02-the-tabs-and-keys/readme.md) | 4     | the commands and keys, the headers, the cases, the docs   |

## Open questions

None left.

## Decisions

The user's answers of 2026-12-04 (the recommended ones, and one addition on plan 004):

1. **"Tabs" are the column headers** that sort the panel; tabs of folders in a panel would be a plan of their own.
2. **Numbers in names sort by value** (`file 2` before `file 10`), as Finder.
3. **A setting mixes folders with files** (added 2026-12-06): "Folders before files", on by default; off, folders and
   files sort together, `..` still first.

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

4. **Columns chosen by the user, and sorting by them, are plan 018**; this plan sorts by the four tabs only.
5. **A folder's computed size counts in the size sort** (plan 009); a folder not yet computed sorts after them by
   name.

The user's answers of 2026-12-11 (the recommended ones):

6. **The same keys in both layouts** (2026-12-12), as Finder: ⌃⌥⌘1 name, ⌃⌥⌘2 extension, ⌃⌥⌘5 date, ⌃⌥⌘6 size. The key
   of the active sort again reverses it.
7. **The first click on Size or Date puts the largest or the newest first**; Name and Extension start ascending; a
   second click reverses.
8. **"Folders before files" is one setting for both panels**, on the settings screen of plan 008 and in the View menu;
   each panel keeps its own sort.

The user's answer of 2026-12-12:

- **Decision 6 as it stands above** replaces the classic layout's ⌃F3–⌃F6 of 2026-12-11: "⌃F3–F6 are system keys, better
  not touch them". No layout binds them.

## Agent's calls (to check)

1. The default sort is by name, ascending, folders first.

Of the implementation (2026-12-12):

2. **With Option held a digit is read from the key itself**, not from the character it types, for every chord: ⌃⌥⌘1
   would not match otherwise.
3. **Reversing turns the key only**: `..`, folders before files, name order between equals and missing values last hold
   in both directions. A file without an extension counts as missing, so it comes last.
4. **Accents count as their base letter** by a hand-written table, no dependency; no locale rules.
5. **The size order is refreshed when a sizing ends**, not as each size arrives.
6. **The sort is remembered in two hidden settings**, not in a new file; a failed save is silent.
7. **The menu's "Sort by …" lines carry no check mark**: each panel has its own sort and its column headers show it.
   "Folders before files", one setting for both panels, has one. (The first reason, that the menu library flips a chosen
   check by itself, is gone: the shell sets it back.)
8. **No key only for reversing**: the active column's key does it (decision 6), so goal 2's extra key is dropped.
9. **No menu on a column header yet**: the place plan 021 left for it waits for plan 018's columns, which fill it.
10. **The selection handed to an operation, a saved list or a program is in the order shown**, which needs a fix to
    `Panel::target` once rows can move.
11. **A held key sorts once**: the repeats of a sort's key, of "Folders before files" and of Enter on a header send
    nothing.
12. **A double click whose first click was on another entry opens nothing**, as a sort may move the rows between them;
    one whose first click only brought the window to the front opens its entry.
