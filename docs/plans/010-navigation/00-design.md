# 010 — Navigation: favourites, history, go to folder, quick filter: design

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, store, system, macos,
operations, modules, control, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-08 — favourites as tabs beside the zone tabs, a favourite removed with its folder. 2026-12-09 — a
zone tab opens the other panel's folder or home, and the path bar starts at home: both built on `main` (decisions 11
and 12).

**Updated:** 2026-12-18 — the design read again against the code at `41f21eda`, after plans 021 (commands, keymap,
menu bar), 026 (select by mask), 009 (selection), 022 (volumes), 023 (phones) and 029 (agent control): what is built
is said, the commands become core commands of the keymap, the keys follow plan 021's rules, Go to folder becomes a
dialog of the core, the pickers follow the breakdown's form, a volume is told by its UUID, and the agent sees the new
views. The "Implementation" section and the plans are written. The same day the user answered the two open
questions and confirmed the volume's UUID (decisions 13 to 15): approved. Then the plans were split into steps and
the contracts that split settled were written here (agent's calls 20 to 31).

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up the ideas "Favourite folders and history" and "Hidden files and folders": getting back to a folder is
slow, as there is no list of favourite folders, no back and forward, no list of recent folders (the user, 2026-12-06,
from the survey of the menus); whether hidden files and folders are shown must be a setting, and by default all of
them are shown, unlike Finder (the user, 2026-12-06).

## Goals

1. **History**: back and forward per panel (per tab once plan [011](../011-folder-tabs/readme.md) is built); the
   panel's history as a list; the recent folders of both panels as a list with a filter by typing; a folder that no
   longer exists shown as such in the lists and skipped by back and forward.
2. **Favourites**: the current folder added with one key; the list opened with another, a folder picked by its letter
   or by typing; folders grouped in submenus; renamed, reordered, removed; a favourite may set both panels at once.
   **As tabs** (the user, 2026-12-08): a `+` at the end of the zone tabs adds the active panel's folder as a favourite
   tab, kept between launches, named by the user (the folder's name by default); a click on it opens its folder in the
   active panel. A favourite whose folder is deleted is removed; one whose volume is not mounted stays, greyed.
3. **Places**: the zones (the disks, volumes and phones of the zone tabs, by key and letter) and the Mac's standard
   folders — Home, Desktop, Documents, Downloads, Applications — in one list.
4. **Go to folder…**: a path typed or pasted, completed as typed, `~` understood; the root of the zone; the parent
   (built by plan [003](../003-base-ui/readme.md)).
5. **Both panels**: switch the active panel (built), swap the panels' folders, the other panel to this folder, the
   folder under the cursor opened in the other panel, and linked navigation: both panels walk into and out of folders
   of the same name together.
6. **What the panel lists**: a quick filter of the current folder by typing, a filter by masks with exclusions, quick
   search (typing a name's start moves the cursor), and the setting "Show hidden files", on by default. The core
   filters; nothing hidden reaches a count, a selection or an operation.
7. **Kept on the Mac**: favourites, history and the panels' last folders by the store, so the panels open where they
   were left; history can be cleared and turned off ([`../../restrictions/privacy.md`](../../restrictions/privacy.md)).
8. **Seen by an agent** (plan [029](../029-agent-control/readme.md)): an agent connected to the window reads the
   pickers and the filters as the user sees them and plays the navigation commands; it never changes what the user
   keeps (favourites, the hidden setting, history).

## Non-goals

- Tabs, opening a path in a new tab, recently closed tabs and tab sets: plan [011](../011-folder-tabs/readme.md),
  which reuses this plan's lists and history.
- Finding files below the folder: plan [012](../012-search/readme.md). The folder tree and the view modes: plan
  [025](../025-appearance/readme.md). Selecting by mask: built by plan [026](../026-select-by-mask/readme.md).
- Copying a path to the clipboard: plan [019](../019-clipboard-and-macos-integration/readme.md). Back and forward
  buttons in a toolbar: there is no toolbar yet.
- Servers and `smb://` paths: plan [028](../028-servers/readme.md). Phones' zones (plan
  [023](../023-android-devices/readme.md)) are in the places list and may be favourites, but Go to folder takes a
  path of the Mac's file system only.
- Binding a key to one favourite: its letter in the list and its tab are the ways to it.

## Design

### What is built and what changes (2026-12-18)

- **Built, used as is**: macOS's hidden flag (`UF_HIDDEN` from `st_flags` in `crates/system/src/local_source.rs`,
  `Entry::hidden`, `EntryView.hidden`, drawn dimmer; decision 3); `NamePattern` (plan 026,
  `crates/core/src/name_pattern.rs`; agent's call 1 done); the zone under a path (`ZoneTable::zone_at`, the longest
  root first: the draft's `zone_of`); `Engine::open_zone` (decision 11), `PathView.start` (decision 12),
  `open_parent`, `open_ancestor`; the store's versioned, atomic files; the recent masks (`recent.json`); the mask
  dialog as a question of the engine's own; the breakdown's overlay form (one request, one view in the snapshot, one
  event).
- **Changed by plan 021**: a command is a `KeyCommand` with a row in `core_commands()` (its name, menu place,
  `Applies`) and keys in both presets of the hotkeys module, dispatched by the UI's `use-keymap.ts`; not a free IPC
  command. A chord with `⌥` and a letter is avoided (it types another character), `⌃` with a letter is a text-editing
  key, and only a chord with `⌘` or an F-key shows in the menu bar: the draft's `⌃D`, `⌥⌘=`, `⌥⌘L` and `⌥⌘F` go.
- **Changed by plan 022**: what is kept names a zone by its stable `ZoneKey` (a disk's mount point, a phone storage's
  key), never the session's `ZoneId`. A volume's key is its mount point, so two sticks of the same name are one key:
  the volume's UUID is read too, so decision 10 removes a favourite only on its own volume.
- **Changed by plan 029**: the agent reads `read_window` and runs `run_command`; the pickers and the filters are added
  to what it reads, with two tools (`pick`, `filter`).
- **Changed by the question form (plans 006, 026, 009)**: Go to folder, the mask filter and naming a favourite are
  questions of the engine's own, so a refused text stays in its dialog, the agent answers them with `answer`, and the
  sandbox plays them with `answer`.

### Behaviour

- **History** records a folder when the panel lands in it by the user's command (open, up, a place, a pick, Go to
  folder, a favourite), not a re-read; back and forward move along it. Going back to a folder that is gone drops it
  and goes on to the next one; with none left nothing moves and the notice says so. Recent folders: the last 100
  distinct folders of both panels, newest first.
- **Linked navigation**: while on, opening a folder, the parent or the root in the active panel does the same in the
  other when it has a folder of that name; when it has not, the link turns off and the notice says why.
- **Filters**: the quick filter keeps an entry whose name holds the text, case ignored (a text with `*` or `?` is a
  mask); it is cleared when the panel leaves the folder or by `Escape`. The mask filter stays on the panel until
  cleared and is kept by the session; folders are always shown under it, so navigation still works. `..` is always
  shown. An entry the filter hides is out of the listing for the cursor, the selection, the counts and every `Target`.
- **Quick search**: the typed text moves the cursor to the first name that starts with it, then that holds it; the UI
  keeps the typed text and clears it after a pause or `Escape` (presentation only, tested with fake timers). Once a
  text is typed every character goes on with it, the keys of the masks (`-`, `+`, `*`) too, so `my-notes` can be
  searched; Space alone keeps its command. A `Backspace` held empties the text and does not go up.
- **Hidden files**: a setting `core.panels.show-hidden`, a toggle, on by default, in the section Panels; the command
  "Show hidden files" (`⇧⌘.`) and the setting are one value. Off, the core leaves hidden entries out of the listing.
  A hidden folder the user enters by its path shows its contents; going up from it lands the cursor on the first row.
- **Favourites as tabs**: one list, two views — the tabs (the top level of `favourites.json`, drawn after the zones in
  each panel's tab row) and the favourites picker. A group is a tab that opens its items as a menu; a favourite of
  both panels sets both. `+` adds the panel's folder and asks its name (the folder's name proposed). The tab's
  right-click menu opens it in the other panel, renames or removes it; dragging a tab moves it.
- **A favourite follows its folder** within the app: a rename or a move done by the app's operations carries the
  favourites whose folder was it or inside it; a delete by the app removes them. The operation's report drives it,
  never a watcher. At launch and when a zone comes, each favourite of a disk zone is checked: its folder missing on
  its own mounted volume removes it (a notice names it once); its volume not mounted keeps it, greyed and inert. A
  folder restored from the Trash does not bring its favourite back.
- **Go to folder…** (`⇧⌘G`): a dialog with one text field, completed as typed from the folder's listing; `~`, `~/…`,
  a path relative to the panel's folder, `.` and `..` understood. Refused in the dialog: an empty text, `~user`, a
  URL (`smb://` and kin, until plan 028), a path outside every zone. A path that names a file opens its folder with
  the cursor on it; a path that names nothing brings the dialog back with the text and "No folder at this path", as
  Finder does.

### Safety and privacy

Navigation never writes a user's file. Editing favourites changes only `favourites.json`; removing a favourite asks
nothing and touches no folder. History stays on the Mac, is never sent anywhere, holds paths only, and a setting
`core.panels.keep-history` (on by default) turns its keeping between launches off; "Clear history" empties it, in
memory and in the file. An agent may read and walk but never edits favourites, toggles the hidden setting or clears
history (those are the user's own state, as the stored toggles of plan 029 are).

## Implementation

Written on 2026-12-18 from the code at `41f21eda`, and settled the same day when the plans were split into steps (the
calls 20 to 31 below). Every contract here is exact: a step that needs a change to it
changes it here first, in the same commit, and names it in its plan's conclusions. A step reads the files it changes
again.

### What exists and this plan changes

- **The panel's rows** (`crates/engine/src/panels.rs`): `Panel.entries: Vec<(EntryView, PathBuf)>` is every row of
  the listing, in the order shown; the cursor, the selection, `rows_from`, `target()`, `acted_on()` and
  `refresh_status()` read it. Sorting runs on workers over `RowKeys` of the whole listing (`arrange(order, places)`).
  Nothing filters: every hidden entry is listed.
- **Arrivals** (`crates/engine/src/listing.rs`): `start_listing(inner, panel, location, Arrival)`; `Arrival::{Opened,
  Up { left }, ZoneGone, Refreshed { keep }, AnswersAgain, AnswersAsked { land_on }, AskedAgain}`. A failed open leaves
  the panel and sends `OpenFailed { panel, reason }`. `Engine::start` starts both panels at the home folder.
- **Zones**: `Location { zone: ZoneId, path }` names a session id; `ZoneKey` is the port's stable name (`/`,
  `/Volumes/STICK`, `unmounted:disk4s1`, `phone:<16 hex>:<8 hex>`); `ZoneTable::zone_at(&Path)` finds the disk zone of
  a path. No volume UUID is read (`DiskInfo`, `crates/macos/src/ffi/disks.rs`).
- **Remembered lists**: `RecentLists { masks }` and the `RecentStore` port (`recent.json`), a broken file replaced by
  the next save. `settings.json` keeps a broken file aside as `settings.broken.json`.
- **Commands**: `KeyCommand`, `core_commands()`, the presets `classic` and `mac` (`modules/hotkeys/src/presets.rs`),
  `menu_bar_of`'s `checked`; the Go menu holds Up (Go 0, 0) and Switch to the other panel (Go 0, 1).
- **The agent** (`crates/control`): `read_window`, `run_command` (an id of `core_commands()` that `plays`), the
  `Call` enum and `core_call`; `tools/list` is the golden `fixtures/control/tools.json`.

### Where the code lives

| Crate | What |
| --- | --- |
| `commander-core` | `filter.rs` (`PanelFilter`, `FilterView`, `FilterRequest`), `history.rs` (`History`, `remember_folder`, `HISTORY_DEPTH`, `RECENT_FOLDERS`), `go_to.rs` (`expand_path`, `GoToProblem`, `go_to_question`, `GO_TO_FIELD`), `kept.rs` (`KeptFolder`, `KeptPanel`, `KeptSession`, `NavigationStore`), `favourites.rs` (`FavouriteId`, `Favourite`, `FavouritePlace`, `FavouriteItem`, `Favourites`, `FavouriteProblem`, `FavouriteEdit`, `FavouriteTabView`, `FavouriteKind`, `FavouritesView`, `FavouriteName`, `favourite_question`), `picker.rs` (`PickerKind`, `PickerRequest`, `PickerView`, `PickerItemView`, `PickerItemKind`, `PlaceState`, `PickTarget`, `PICKER_ITEMS`), `place.rs` (`Place`); `ids.rs` (`PickerItemId`), `keymap.rs`, `commands.rs`, `menu.rs` (`MenuItem::Favourite`, `FavouriteAct`), `form.rs` (`TextRule::Folder`), `panel.rs`, `event.rs`, `command.rs` (`Snapshot`), `error.rs`, `source.rs` (`FolderSource::is_folder`, `real_path`), `disks.rs` and `zone.rs` (the UUID), `settings/core_settings.rs`, texts |
| `commander-engine` | `navigation.rs` and `navigation/` (`history.rs`, `places.rs`, `both.rs`, `go_to.rs`, `pickers.rs`, `favourites.rs`, `filters.rs`, `kept.rs`, `saver.rs`), `panels.rs` (the shown rows), `listing.rs` (the new arrivals), `questions.rs` (the askers), `operations.rs` (the favourites follow), `menus.rs`, `engine.rs` (the methods) |
| `commander-store` | `session_file.rs` and `favourites_file.rs` (`FileNavigationStore`: `session.json`, `favourites.json`), `kept_json.rs` (a `KeptFolder` to and from JSON) |
| `commander-system` | `local_source.rs` (`is_folder`, `real_path`), `local_zones.rs` (the UUID into `VolumeInfo`) |
| `commander-macos` | `ffi/disks.rs` (`kDADiskDescriptionVolumeUUIDKey`), `disks.rs` |
| `commander-module-hotkeys` | `presets.rs` (the keys below, both presets) |
| `commander-control` | `player/calls.rs` (`core_call`, `Call::Pick`, `Call::Filter`), `tools/` (`pick`, `filter`), `words.rs` (`picker`, `filter`, `favourites`, `linked`) |
| `commander-testing` | `MemoryNavigation`; `FakeSource` answers `is_folder`; a fake volume's `uuid` |
| `commander-sandbox` | `case_file.rs` (`Step::Filter`, `Step::QuickSearch`, `Step::Pick`) |
| `commander-operations` | `SandboxRoot::applications()` |
| `commander-app` | `compose.rs` (`FileNavigationStore`, `EngineConfig.applications`), `commands.rs` (the IPC below) |
| `commander-e2e` | `sandboxes.rs` (`navigation` in `CORE_FEATURES`), the runner's three steps, `tests/it/agent/` |
| `app/ui` | `ipc`, `state` (picker, favourites, linked, completions), `logic/use-filter.ts`, `use-quick-search.ts`, `use-picker.ts`, `use-favourite-tabs.ts`, `use-completions.ts`, `use-keymap.ts`; the kit's `FilterBar`, `QuickSearch`, `Picker`, `ZoneTabs` (the favourites and `+`), the question's completion list; `en.json` |

**Dependencies.** No new crate in the tree: `icu_normalizer`, there already, becomes a direct dependency of
`commander-core` (`search_key`, the final review), and the workspace's `objc2-core-foundation` gains its feature
`CFUUID` (the volume's UUID, 07/01); both written in [`dependencies.md`](../../dependencies.md).

### The core

**What a panel shows** (`filter.rs`):

```rust
/// What a panel leaves out: entries whose name the quick text or the mask refuses, and hidden ones while
/// `core.panels.show-hidden` is off. `..` is always shown; folders are always shown under a mask. Its `Default` is
/// written by hand: open, `show_hidden: true` (a derived one would hide every hidden entry).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelFilter { pub quick: Option<String>, pub mask: Option<(String, NamePattern)>, pub show_hidden: bool }

impl PanelFilter {
    /// The rule for the entries of one listing, the quick text read once for all of them.
    pub fn rule(&self) -> FilterRule<'_>;
    /// No quick text, no mask, hidden shown.
    pub fn is_open(&self) -> bool;
}

impl FilterRule<'_> {
    /// Pure. The quick text: a name holding it, composed and case folded (`search_key`); a text with `*` or `?` is a
    /// mask (`NamePattern::parse`; a text that does not parse keeps nothing but `..`). The mask:
    /// `NamePattern::matches`, folders always kept. Hidden: `entry.hidden && !show_hidden` leaves it out.
    pub fn shows(&self, entry: &EntryView) -> bool;
}

/// The filter as the panel's view carries it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FilterView { pub quick: Option<String>, pub mask: Option<String>, pub left_out: u32 }

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FilterRequest { Quick { text: String }, ClearQuick, ClearMask, ClearAll }

/// The mask filter's dialog: a text field `mask` (rule `Pattern`, the recent masks), Filter and Cancel; no "Folders
/// too" box, as folders are always shown under a mask.
pub fn filter_question(proposal: &str, recent: &[String]) -> Question;
```

- **The filter is the panel's own**: `Panel.filter`, applied by the panel when it shows its rows again; no part of
  `NavigationState`. `ClearAll` clears the quick text and the mask; "Show hidden files" stays.

- **`PanelView`** gains `filter: FilterView` (`left_out`: the rows the filter or the hidden setting leaves out,
  never `..`) and `favourite: Option<FavouriteId>` (the favourite whose folder the panel shows, for its tab's mark).
  `total`, `rows`, `cursor`, `selected` and the status count the shown rows only.
- **The status**: each of `core.panel.summary`, `.sized` and `.at-least` gains a twin `….filtered` with
  `{left_out}`, used while `left_out > 0`.

**History** (`history.rs`):

```rust
pub const HISTORY_DEPTH: usize = 64;   // back and forward, each
pub const RECENT_FOLDERS: usize = 100;

/// One panel's back and forward, newest last. Pure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History<T> { back: Vec<T>, forward: Vec<T> }
/// Empty for any `T`: written by hand, as a derived default would ask `T: Default` (`Location` is not).
impl<T> Default for History<T>;

impl<T: Clone + PartialEq> History<T> {
    /// `from` was left for another folder by a user's command: pushed on back (an equal top is not pushed twice),
    /// forward emptied; the oldest past `HISTORY_DEPTH` dropped.
    pub fn left(&mut self, from: T);
    /// The folder back goes to, `current` pushed on forward; `None` when back is empty.
    pub fn back(&mut self, current: T) -> Option<T>;
    pub fn forward(&mut self, current: T) -> Option<T>;
    /// Drops back's newest folder alone (one equal to the folder shown); `drop_forward` the mirror.
    pub fn drop_back(&mut self);
    pub fn drop_forward(&mut self);
    /// Drops a folder found gone, wherever it is.
    pub fn forget(&mut self, gone: &T);
    pub fn back_list(&self) -> &[T];
    pub fn forward_list(&self) -> &[T];
    pub fn clear(&mut self);
    /// A history read back (06/01), each list cut to its newest `HISTORY_DEPTH`.
    pub fn from_lists(back: Vec<T>, forward: Vec<T>) -> Self;
}

/// Puts `folder` first, dropping an equal one and the oldest past `RECENT_FOLDERS`. Pure.
pub fn remember_folder<T: PartialEq>(recent: &mut Vec<T>, folder: T);
```

**Places** (`place.rs`):

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Place { Root, Home, Desktop, Documents, Downloads, Applications }
```

**Go to folder** (`go_to.rs`):

```rust
pub const GO_TO_FIELD: &str = "folder";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoToProblem { Empty, OtherUser, Url, OutsideZones }

/// Pure, never touches the disk: trims; `~` and `~/…` from `home`; a relative text from `folder`; `.` and `..`
/// folded (never above `/`); a trailing `/` dropped. `Url` for a text with `://`; `OtherUser` for `~name`.
pub fn expand_path(text: &str, folder: &Path, home: &Path) -> Result<PathBuf, GoToProblem>;

/// The dialog: title `core.question.go-to.title`, a text field `folder` (`proposal`, all selected, placeholder
/// `core.field.go-to.placeholder`, `rule`, suggestions: the recent folders as the field takes them, at most 10); Go
/// (Confirm) and Cancel, the default Go. No confirmation: no setting skips it.
pub fn go_to_question(proposal: &str, rule: TextRule, recent: &[String]) -> Question;

/// A folder as the field writes it: `~` for `home`, `~/…` below it on the startup disk, else the whole path.
pub fn field_folder(path: &Path, home: &Path, on_startup: bool) -> String;
```

- **`TextRule::Folder { folder: PathBuf, home: PathBuf, roots: Vec<PathBuf> }`** (`form.rs`): `expand_path`, then
  `OutsideZones` unless a root of `roots` (the disk zones' roots when asked) is above the path; each problem is a
  field problem `core.field.problem.go-to.<empty|other-user|url|outside-zones>`. `FieldViewKind::Text` gains
  `completes: bool`, true for this rule alone.
- A folder is written for the field as `~/…` below home on the startup disk, else as its full path.

**Kept between launches** (`kept.rs`):

```rust
/// A folder as it is kept: the zone's stable key, the volume's UUID when it has one, the path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFolder { pub zone: ZoneKey, pub volume: Option<String>, pub path: PathBuf }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptPanel { pub folder: Option<KeptFolder>, pub history: History<KeptFolder>, pub mask: Option<String> }

/// Its `Default` is written by hand (the left panel active): `PanelId` has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSession { pub left: KeptPanel, pub right: KeptPanel, pub active: PanelId, pub recent: Vec<KeptFolder> }

/// Where the navigation is kept; `commander-store` keeps it in two files, `commander-testing` in memory. A missing
/// file is the default; `NewerVersion` is never written over; a broken file is kept aside before the next save.
pub trait NavigationStore: Send + Sync {
    fn load_session(&self) -> Result<KeptSession, StoreError>;
    fn save_session(&self, session: &KeptSession) -> Result<(), StoreError>;
    fn load_favourites(&self) -> Result<Favourites, StoreError>;
    fn save_favourites(&self, favourites: &Favourites) -> Result<(), StoreError>;
}
```

- A kept folder is found again by its UUID first (the volume mounted elsewhere: the path is moved to its new root,
  `KeptFolder::inner_path`), then by its key when it has no UUID or the zone's UUID is not known (not in yet, or none);
  a key whose zone has another UUID is not it. That match restores a panel, and `KeptFolder::same_volume`,
  which takes an unknown UUID by the key, marks a tab; a favourite is removed or carried only on sure identity (both
  UUIDs equal, or neither has one and the key is the same) and removed only when nothing at all is at its path. A
  disk zone's key is its mount point read as a path (`key_of`): the convention is load-bearing.

**Favourites** (`favourites.rs`):

```rust
/// A favourite's or a group's id, kept in the file: one more than the highest ever given, never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct FavouriteId(u32);

pub struct Favourite { pub id: FavouriteId, pub name: String, pub letter: Option<char>, pub place: FavouritePlace }
pub enum FavouritePlace { One(KeptFolder), Both { left: KeptFolder, right: KeptFolder } }
/// A group holds folders only: one level.
pub enum FavouriteItem {
    Folder(Favourite),
    Group { id: FavouriteId, name: String, letter: Option<char>, items: Vec<Favourite> },
}

/// The user's list; every change is a pure method, refused with `FavouriteProblem` leaving the list as it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Favourites { items: Vec<FavouriteItem>, next: u32 }

pub enum FavouriteProblem { EmptyName, NameTooLong, LineBreak, LetterTaken { letter: char }, Unknown, GroupInGroup }

pub const FAVOURITE_NAME_LIMIT: usize = 255;
// also: `FavouriteId::{new, get}`, `Favourites::{from_kept, next, favourite, name_of, is_group}` (07/02); a letter is
// one character, not whitespace nor a control, lower-cased, unique at its level (the top level, each group).

impl Favourites {
    pub fn items(&self) -> &[FavouriteItem];
    /// Added at the end of the top level (`into`: of a group); its letter the first free letter of its name, else
    /// none. Names: not empty, at most 255 characters, one line; two may be equal.
    pub fn add(&mut self, name: &str, place: FavouritePlace, into: Option<FavouriteId>)
        -> Result<FavouriteId, FavouriteProblem>;
    pub fn rename(&mut self, id: FavouriteId, name: &str) -> Result<(), FavouriteProblem>;
    pub fn set_letter(&mut self, id: FavouriteId, letter: Option<char>) -> Result<(), FavouriteProblem>;
    /// To `index` of the top level or of `group`; a group never into a group.
    pub fn move_to(&mut self, id: FavouriteId, group: Option<FavouriteId>, index: u32) -> Result<(), FavouriteProblem>;
    pub fn group(&mut self, name: &str) -> Result<FavouriteId, FavouriteProblem>;
    /// A group with its items.
    pub fn remove(&mut self, id: FavouriteId) -> Result<(), FavouriteProblem>;
    /// A folder moved by the app: every favourite at `from` or below it now at the same place under `to`, but one at
    /// or below a folder of `except` (what a Keep both put beside another).
    pub fn moved(&mut self, from: &KeptFolder, to: &KeptFolder, except: &[KeptFolder]) -> bool;
    /// Every favourite at `gone` or below it removed (either half of a both-panels one); their names, in order.
    pub fn gone(&mut self, gone: &KeptFolder) -> Vec<String>;
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FavouriteEdit {
    /// Asks the name (`favourite_question`); `both`: both panels' folders.
    Add { panel: PanelId, both: bool },
    /// Asks the new name.
    Rename { favourite: FavouriteId },
    SetLetter { favourite: FavouriteId, letter: Option<char> },
    Move { favourite: FavouriteId, group: Option<FavouriteId>, index: u32 },
    /// Asks the group's name.
    NewGroup,
    Remove { favourite: FavouriteId },
}

/// A tab of the row: a folder, both panels' folders, or a group (its menu).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FavouriteTabView { pub id: FavouriteId, pub name: String, pub kind: FavouriteKind, pub available: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum FavouriteKind { Folder, Both, Group }

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FavouritesView { pub tabs: Vec<FavouriteTabView>, pub read_only: bool }

/// Which name the dialog asks.
pub enum FavouriteName { Add, Rename, Group }

/// The name dialog: title `core.question.favourite.<add|rename|group>.title`, a text field `name` (`proposal`, all
/// selected, rule `Required`); Add, Rename or Create (Confirm) and Cancel. The answer is trimmed, its line breaks made
/// spaces and cut to `FAVOURITE_NAME_LIMIT`, so nothing is refused once the dialog closed. An agent may only cancel it
/// (`AskedBy::Favourites`).
pub fn favourite_question(name: FavouriteName, proposal: &str) -> Question;
```

- `available`: a folder of a zone that is listed and mounted (both, for a both-panels one); a group is available.
- **`MenuItem::Favourite { act: FavouriteAct, panel: PanelId, favourite: FavouriteId, title: Text, enabled: bool }`**,
  as `MenuItem::ZoneAct` (a keymap's command cannot name a favourite; the native popup's choice comes back without a
  panel), with `FavouriteAct::{Open, OpenInOther, Rename, Remove}`; the UI runs `open_favourite` or `edit_favourites`
  for it. A group's tab menu lists its folders (Open each), then Rename…, Remove.

**Pickers** (`picker.rs`):

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PickerKind { Favourites, History, Recent, Places }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PickTarget { ThisPanel, OtherPanel }      // plan 011 adds NewTab

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum PickerRequest {
    /// Opens `list` for `panel` (another picker open is closed). The field is `list`: a field named `kind` cannot live
    /// in an enum tagged by `kind`.
    Open { panel: PanelId, list: PickerKind },
    /// The text typed. While nothing was typed before, one character that is an item's letter picks it for `target`;
    /// otherwise the items are filtered (a name or a path holding the text, case folded).
    Typed { text: String, target: PickTarget },
    /// A group's items; `None`: back to the top level.
    Enter { group: Option<PickerItemId> },
    Pick { item: PickerItemId, target: PickTarget },
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PickerView {
    pub kind: PickerKind,
    pub panel: PanelId,
    pub title: Text,
    /// The group shown, its name; `None` at the top level.
    pub group: Option<String>,
    /// The group shown, its favourite's id, for the edits made in it (a move in the group, out of it after it).
    pub group_favourite: Option<FavouriteId>,
    pub typed: String,
    /// After the filter, in order; at most `PICKER_ITEMS`.
    pub items: Vec<PickerItemView>,
    /// The favourites picker while its file may be written: the UI offers the edits.
    pub editable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PickerItemView {
    pub id: PickerItemId,
    pub kind: PickerItemKind,
    /// A favourite's or a zone's name as `core.picker.name` (`{name}`), a place's own text.
    pub label: Text,
    /// Where it leads, as the core writes it: `~/Documents/Work`, `STICK/Photos`; `None` for a group.
    pub detail: Option<String>,
    pub letter: Option<char>,
    pub state: PlaceState,
    /// The folder the panel shows.
    pub current: bool,
    /// The favourite (or group) the item is, for the edits; `None` in the other lists (07/04).
    pub favourite: Option<FavouriteId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PickerItemKind { Folder, Both, Group, Zone, Place }

/// Shown, never removed silently: `Missing` once a look found nothing at all there (`is_folder` answered
/// `NotFound`), `ZoneAbsent` while its zone is not listed or not mounted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PlaceState { Here, Missing, ZoneAbsent }

pub const PICKER_ITEMS: usize = 500;
```

- **The lists**: Favourites — the top level, a group entered by `Enter` (or by `Pick` of it), letters as kept. History —
  one line of time, the newest on top: forward farthest first, the current folder (`current`), then back newest first; a
  pick lands as `Arrival::Picked`, which writes history. Recent — `RECENT_FOLDERS`, newest first. Places — the zones in
  the tabs' order with letters `a`, `b`, … in turn, then Home `h`, Desktop `d`, Documents `o`, Downloads `w`,
  Applications `p` (the zones take `abcefgijklmnqrstuvxyz` in turn, none past 21 zones). A zone picked opens as its tab
  does (`open_zone`, decision 11); a `Missing` or `ZoneAbsent` item is refused with its reason.
- **`PickerItemId`**: a session id (`session_id!` in `ids.rs`), valid while its picker is open.

**Commands** (`keymap.rs`, `commands.rs`): `KeyCommand` gains, with their ids:

| `KeyCommand` | id | Applies | Menu place |
| --- | --- | --- | --- |
| `GoBack`, `GoForward` | `go-back`, `go-forward` | Anywhere | Go 1, 0 and 1 |
| `ShowPicker { list: History, panel: None }` | `show-history` | Anywhere | Go 1, 2 |
| `ShowPicker { list: Recent, panel: None }` | `show-recent` | Anywhere | Go 1, 3 |
| `ClearHistory` | `clear-history` | Anywhere | Go 1, 4 |
| `OpenPlace { place }` | `open-home`, `open-desktop`, `open-documents`, `open-downloads`, `open-applications`, `open-root` | Anywhere | Go 2, 0 to 5 in that order |
| `ShowPicker { list: Places, panel }` | `show-places` (`None`), `show-places-left`, `show-places-right` | Anywhere | Go 2, 6 (`show-places`) |
| `GoToFolder` | `go-to-folder` | Anywhere | Go 3, 0 |
| `ShowPicker { list: Favourites, panel: None }` | `show-favourites` | Anywhere | Go 4, 0 |
| `AddFavourite { both }` | `add-favourite`, `add-favourite-both` | Anywhere | Go 4, 1 and 2 |
| `OpenInOther` | `open-in-other` | Entry | Go 5, 0 |
| `ToggleLinked` | `toggle-linked` (checked) | Anywhere | Go 5, 1 |
| `SwapPanels`, `MirrorPanel` | `swap-panels`, `mirror-panel` | Anywhere | Commands 1, 0 and 1 |
| `ToggleHidden` | `toggle-hidden` (checked) | Anywhere | View 3, 0 |
| `QuickFilter` (the UI's: focuses the bar) | `quick-filter` | Anywhere | View 3, 1 |
| `FilterByMask` | `filter-by-mask` | Anywhere | View 3, 2 |
| `ClearFilters` | `clear-filters` | Anywhere | View 3, 3 |

`ShowPicker { list: PickerKind, panel: Option<PanelId> }`: `None` is the active panel (`list`, not `kind`: the enum is
tagged by `kind`). The menu's checks:
`toggle-hidden` from `core.panels.show-hidden`, `toggle-linked` from the engine's link. Every name and description is
`core.command.<id>.name` / `.description`.

- **`CommandError`** gains `UnknownFavourite { favourite }` (`unknown-favourite`), `FavouritesReadOnly`
  (`favourites-read-only`), `FavouritesUnwritable { detail: String }` (`favourites-unwritable`), `NoPicker`
  (`no-picker`), `UnknownPickerItem { item }` (`unknown-picker-item`), `PlaceMissing` (`place-missing`), each with its
  `core.error.*` text; and `FavouriteLetterTaken { letter }` (`favourite-letter-taken`), `GroupInGroup`
  (`group-in-group`), `FavouriteLetterInvalid` (`favourite-letter-invalid`: a letter that is whitespace or a control,
  07/04).
- **`FolderSource::is_folder(&self, path: &Path) -> Result<bool, SourceError>`**, by default
  `Err(SourceError::Failed)` ("cannot tell"); `LocalFolderSource` answers by `symlink_metadata`: `Ok(true)` a folder,
  `Ok(false)` a file or a link (never followed), `Err(NotFound)` nothing at all there; a phone's source, a network
  volume's and the joined zones keep the default, so nothing there is looked at by itself. Only `Err(NotFound)` turns a
  picker's item `Missing` or removes a favourite.
- **`FolderSource::real_path(&self, path: &Path) -> Result<PathBuf, SourceError>`**, by default the path itself; the
  local source answers the path as the disk has it, its links resolved. Go to folder and its completion ask it, on a
  worker, so that a folder typed in another case or through a link has one path and its own volume's zone.
- **`VolumeInfo.uuid: Option<String>`** and **`DiskInfo.uuid: Option<String>`**: the volume's UUID as macOS gives it
  (`kDADiskDescriptionVolumeUUIDKey`, upper-case with dashes); `None` for the startup disk's zone (its key `/` is
  enough), a phone, a volume without one.

**Settings** (`core_settings.rs`), in `Panels`, shown toggles:

| Key | Default | What |
| --- | --- | --- |
| `core.panels.show-hidden` | on | Show hidden files (a dot name or macOS's hidden flag) |
| `core.panels.keep-history` | on | Keep the history between launches (back and forward, recent folders) |

**Events and the snapshot** (`event.rs`, `command.rs`):

- `Snapshot` gains `picker: Option<PickerView>`, `favourites: FavouritesView`, `linked: bool`.
- `Event::PickerChanged { picker: Option<PickerView> }` → `{"type":"picker-changed","picker":{…}}` (`null` closed).
- `Event::FavouritesChanged { favourites: FavouritesView, removed: Option<Text> }`: `removed` is
  `core.favourites.removed` (`{names}`) when the app removed favourites by itself; the UI's notice says it.
- `Event::LinkedChanged { linked: bool, reason: Option<Text> }`: `reason` is `core.linked.off` (`{name}`) when the link
  turned itself off.
- `Event::FolderCompletions { question: QuestionId, text: String, items: Vec<String>, common: Option<String> }`: the
  answer to `complete_folder` for `text`; a later text overtakes it, and the UI drops one whose `text` is not the
  field's.

### The engine (`commander-engine`)

```rust
impl Engine {
    /// Back or forward in `panel`'s history: lists the folder; one found gone (`NotFound`, `NotAFolder`, its zone not
    /// listed) is forgotten and the next one tried; none left: nothing moves, `OpenFailed` with `core.history.gone`.
    /// At the end of the list: nothing.
    pub fn go_back(&self, panel: PanelId) -> Result<(), CommandError>;
    pub fn go_forward(&self, panel: PanelId) -> Result<(), CommandError>;
    /// The root of the panel's zone, or a folder of the Mac's; a missing one fails as any open (`OpenFailed`).
    pub fn open_place(&self, panel: PanelId, place: Place) -> Result<(), CommandError>;
    /// Asks Go to folder for `panel`, the folder it shows or is going to proposed as the field writes it.
    pub fn go_to_folder(&self, panel: PanelId) -> Result<(), CommandError>;
    /// Lists, on a worker, the folder of `text` (what is before its last `/`) and answers `FolderCompletions`: the
    /// folders whose name starts with the rest, case folded, in name order, at most 50, written whole with a `/`.
    /// `UnknownQuestion` when `question` is not a shown Go to folder.
    pub fn complete_folder(&self, question: QuestionId, text: String) -> Result<(), CommandError>;
    /// The picker: `PickerChanged` after each request; `NoPicker`, `UnknownPickerItem`, `PlaceMissing`.
    pub fn picker(&self, request: PickerRequest) -> Result<(), CommandError>;
    /// A favourite's tab clicked, or its menu's Open / Open in the other panel; a both-panels one sets both.
    pub fn open_favourite(&self, panel: PanelId, favourite: FavouriteId, target: PickTarget)
        -> Result<(), CommandError>;
    /// Changes the list: an edit that asks returns once asked; the others save, then `FavouritesChanged`.
    /// `FavouritesReadOnly` for a newer file; `FavouritesUnwritable` when the save failed (nothing changed).
    pub fn edit_favourites(&self, edit: FavouriteEdit) -> Result<(), CommandError>;
    /// The tab's menu in `panel`'s row: Open in the other panel, Rename…, Remove (a both-panels one: Rename…, Remove;
    /// a group: its folders, then Rename…, Remove).
    pub fn favourite_menu(&self, panel: PanelId, favourite: FavouriteId) -> Result<Vec<MenuItem>, CommandError>;
    pub fn swap_panels(&self) -> Result<(), CommandError>;
    /// The other panel lists `panel`'s folder.
    pub fn mirror_panel(&self, panel: PanelId) -> Result<(), CommandError>;
    /// The other panel lists the folder under `panel`'s cursor (`..`: the parent); `NotAFolder` for a file.
    pub fn open_in_other(&self, panel: PanelId) -> Result<(), CommandError>;
    pub fn toggle_linked(&self) -> Result<(), CommandError>;
    pub fn filter(&self, panel: PanelId, request: FilterRequest) -> Result<(), CommandError>;
    /// Asks the mask for the filter (`filter_question`, title `core.question.filter-by-mask.title`, the recent masks);
    /// the answer sets the panel's mask and remembers it in `recent.json`.
    pub fn filter_by_mask(&self, panel: PanelId) -> Result<(), CommandError>;
    /// Moves `panel`'s cursor to the first shown name starting with `text`, else holding it (case folded); `false`
    /// when none does (the cursor stays).
    pub fn quick_search(&self, panel: PanelId, text: String) -> Result<bool, CommandError>;
    /// "Show hidden files" turned over, saved as `toggle_folders_first` saves; both panels shown anew.
    pub fn toggle_hidden(&self) -> Result<(), CommandError>;
    /// Both panels' back and forward and the recent folders emptied, in memory and in `session.json`.
    pub fn clear_history(&self) -> Result<(), CommandError>;
}
```

- **The shown rows** (`panels.rs`): `Panel.all` holds every row in the shown order (what `entries` holds today);
  `Panel.entries` is `all` through the panel's `PanelFilter`, made again when the rows, their order or the filter
  change, under the lock, never reading the disk. A sort arranges `all`. Ids stay; an entry the filter leaves out
  leaves the selection, and the cursor goes to the next shown row (else the first).
- **The new arrivals** (`listing.rs`): `Arrival::Back { land_on }` and `Arrival::Forward { land_on }` (the cursor on the
  folder left when going back up; a failure forgets the folder and tries the next), `Arrival::GoneTo { text }`
  (`NotAFolder`: the parent listed, the cursor on the name; `NotFound`: Go to folder asked again with `text` and the
  problem `core.field.problem.go-to.missing`), `Arrival::Restored` (at the start: `NotFound`, `NotAFolder` or a zone not
  listed tries the parent, up to the zone's root, then home), `Arrival::Picked` and `Arrival::Linked` (as `Opened`).
  `Panel::arrive` returns `Option<Arrived { left, arrival }>` (01/02 makes it with `left`, 02/01 adds `arrival`):
  `end_listing` hands it to `navigation::filters::arrived` (the quick text cleared when the folder changed, for every
  arrival kind) and to `navigation::history::arrived`, which writes history for `Opened`, `Up`, `GoneTo`, `Picked` and
  `Linked`, never for `Back` or `Forward` (they move along it at the press), `Restored` nor a re-read, and the recent
  folders for every arrival of the user's.
- **A gone folder in the history** is found when its listing fails: `Panel::abandon` returns `Option<Pending>`,
  `navigation::history::missed` answers `Other`, `Kept` (failed otherwise: the history set back), `Next(Prepared)`
  (forgotten, the next one listed; no `Ready` and no `OpenFailed` meanwhile) or `NoneLeft` (`core.history.gone`).
- **State**: `State.navigation: NavigationState { history: [History<Location>; 2], recent: Vec<Location>, completion:
  Option<CancelToken>, picker: Option<OpenPicker>, picker_items: IdCounter, favourites: Favourites,
  favourites_read_only: bool, favourites_notice: Option<Text>, linked: bool }`, born empty in 01/01 and filled by each
  step that needs a field; no filter (the panel's own).
  Locations become `KeptFolder`s only to be kept (`navigation/kept.rs`: `kept_of(&ZoneTable, &Location) ->
  Option<KeptFolder>`, `location_of(&ZoneTable, &KeptFolder) -> Option<Location>`).
- **Askers** (`questions.rs`): `Asker::GoTo(GoToAsk { panel, folder })` (`folder`: where a relative path starts),
  `Asker::FilterMask(FilterMaskAsk { panel })`, both `AskedBy::Dialog`; `Asker::Favourite(FavouriteAsk)`
  (`Add { place }`, `Rename { favourite }`, `Group`), `AskedBy::Favourites`; all answered under the lock as
  `Asker::Mask` is, the favourites' save after it.
- **Linked** (`navigation/both.rs`): after `open_entry`, `open_parent` and `open_place(Root)` in the active panel
  while linked, the other panel opens the folder of the same name from its whole listing (`all`), its parent, or its
  root; with no folder of that name, `linked` turns off: `LinkedChanged` with `core.linked.off`, `MenuChanged`. While
  the other panel goes to another folder (an open pending that is not a Back or Forward), it follows into that folder's
  `n` blind, and a listing of it that finds nothing (`NotFound`, `NotAFolder`) turns the link off the same way, in place
  of `OpenFailed` (the controller's ruling of 2026-12-18, review of 03/02).
- **The favourites follow** (`operations.rs`): when an operation ends, under its lock and before `OperationFinished` is
  queued, what moved or went is computed from the report: a rename by its `land_on` (its source is not in
  `report.done`), any other `Move` for each item of `report.done` (the destination as its `Destination` names it), a
  `MoveToNewFolder` by its `land_on`, a `Delete` (Trash or permanent) as gone; a dry run, a refused run and a copy
  nothing; nor a favourite at or below an item the report's `kept_both` names (a Keep both put it under a free name).
  The folders of `report.moved_inside`, moved whole inside an item that did not finish, go where it puts them. A run
  the shutdown cancels is followed and saved too, with no event.
  After the lock, one serial update (`Inner.favourites_updates`, taken before the state's lock) applies
  `Favourites::moved` and `gone`, saves, and sends `FavouritesChanged` (a delete's with `removed`) right after
  `OperationFinished`.
- **The look** (`navigation/favourites.rs`): at the start and after a zone refresh whose `Refreshed.came` holds a
  zone new to the table or one whose volume's UUID came in, a worker `commander-favourites` asks `is_folder` of each
  favourite of a ready disk zone that is surely its volume (both UUIDs equal, or neither has one); `Err(NotFound)`
  removes it while the zone's root still answers `Ok(true)` (`FavouritesChanged` with `removed`); `Ok(false)` (a link
  or a file is there) and any error keep it. A
  phone's favourite goes when an open of its exact folder finds `NotFound`. A history or recent picker that opens asks
  the same of its items on a worker `commander-picker`; those found `NotFound` turn `Missing` in a second
  `PickerChanged`. Go to folder's completion lists on a worker `commander-completion`, one at a time.
- **Kept** (`navigation/saver.rs`): a worker `commander-session` writes `session.json` after every landing, the
  latest state only, never under the lock; at `shutdown` once more within `Limits.shutdown`. With `keep-history` off
  it keeps only the panels' folders, the active panel and their masks. A failed write is silent (the session stays in
  memory). Favourites are saved by the command that edits them, after the lock, before the event.
- **The start** (`Engine::start`): `ports.navigation.load_session()` (an error: the default) restores each panel's
  zone and folder (`Arrival::Restored`), its history (`keep-history` on) and mask, the active panel and the recent
  folders; `load_favourites()`: `NewerVersion` → an empty list, `favourites_read_only`; `Io` → an empty list,
  read-only for the launch; `Broken` → kept aside by the store at the next save, an empty list, the notice
  `core.favourites.broken` given by the first `hello`, once.
- **`Ports.navigation: Arc<dyn NavigationStore>`**; **`EngineConfig.applications: PathBuf`** (Desktop, Documents and
  Downloads are `home`'s).

### The store (`commander-store`)

- **`session.json`** (`FileNavigationStore::new(folder: DataFolder)`, written atomically):

  ```json
  { "format": "session", "version": 1, "active": "left",
    "panels": {
      "left": { "folder": { "zone": "/", "path": "/Users/me/Documents" }, "mask": "*.md",
                "back": [ { "zone": "/Volumes/STICK", "volume": "1F2E…", "path": "/Volumes/STICK/Photos" } ],
                "forward": [] },
      "right": { "folder": null, "mask": null, "back": [], "forward": [] } },
    "recent": [ { "zone": "/", "path": "/Users/me" } ] }
  ```

  A path is kept as a UTF-8 string: a folder whose path is not valid UTF-8 is left out. A broken file is kept aside
  before the next save, as `session.broken.json` (then `-2` … `-9`; none free: nothing written), never written over
  silently (`crates/store/src/aside.rs`, which the settings file's own `settings.broken.json` now goes through too).
- **`favourites.json`**, the user's own list, never mixed with what the app records:

  ```json
  { "format": "favourites", "version": 1, "next": 5,
    "items": [
      { "id": 1, "kind": "folder", "name": "Projects", "letter": "p", "folder": { "zone": "/", "path": "/p" } },
      { "id": 2, "kind": "both", "name": "Compare", "letter": null, "left": { … }, "right": { … } },
      { "id": 3, "kind": "group", "name": "Work", "letter": "w", "items": [ { "id": 4, "kind": "folder", … } ] } ] }
  ```

  A broken file is kept aside as `favourites.broken.json` (then `-2` … `-9`) before the next save; a newer one is
  never written. One file never costs the other.
- `kept_json.rs`: a `KeptFolder` to and from its object (`zone`, `volume` only when known, `path`).

### The agent (`commander-control`)

- **`read_window`** gains `picker` (`{ kind, panel, title, group, typed, items: [{ label, detail, letter, state,
  kind, current }] }` or `null`), `favourites` (`[{ name, kind, available }]`) and `linked`; each panel gains
  `filter` (`{ quick, mask, leftOut }`). Worded as the other reads.
- **`run_command`** plays the new commands that call the core: `go-back`, `go-forward`, `open-*`, `show-*` (the
  picker opens), `go-to-folder` (a question, answered by `answer` with `{ "folder": "~/x" }`), `open-in-other`,
  `swap-panels`, `mirror-panel`, `toggle-linked`, `filter-by-mask`, `clear-filters`. **Not exposed**
  (`not-exposed`, the user's own state): `toggle-hidden`, `add-favourite`, `add-favourite-both`, `clear-history`;
  `quick-filter` is the window's own (the `filter` tool does it).
- **Two tools**, after `select` in `tools/list`:

  | Tool | Arguments | Result |
  | --- | --- | --- |
  | `pick` | `item` (an item's label as `read_window` words it, or its detail), `other?` (false) | the acted result |
  | `filter` | `panel`, `text` (empty: the quick filter cleared) | the acted result |

  `pick` finds an item by its label, else by its detail, and refuses `no-picker`, `not-listed` (neither), and
  `ambiguous-name` (two of that label with other details, or in zones that may share a name; one folder of the startup
  disk listed twice is one); it plays `Call::Pick { item: PickerItemId, target }` and ends with `End::Arrived { panels
  }`; `filter`, whose `text` is `Kind::Typed` (an empty one is a text; at most 1 024 characters), plays `Call::Filter {
  panel, text }` and ends at once (`End::Nothing`: the rows are shown again under the lock).
- **The player's ends**: `End::Arrived { panels }` (the panels the call began to list: `Loading` right after the call or
  in the events it sent before it returned, each waited for until `Ready` or its `OpenFailed`, the left one first) for
  back, forward, the places, swap, mirror, open in the other, a pick and the opens that a link makes follow;
  `End::GoneTo { panel }` for an answer to Go to folder (the panel listed, its `OpenFailed`, or the dialog asked again).
- **The sandbox's step** `pick { label, other }` has no side: the open picker names its panel.

### The UI (`app/ui`)

- **IPC** (one line each in `commander-app`, `build.rs`, `capabilities/default.json` and `COMMANDS`): `go_back`,
  `go_forward`, `open_place`, `go_to_folder`, `complete_folder`, `picker`, `open_favourite`, `edit_favourites`,
  `favourite_menu`, `swap_panels`, `mirror_panel`, `open_in_other`, `toggle_linked`, `filter`, `filter_by_mask`,
  `quick_search`, `toggle_hidden`, `clear_history`.
- **`use-keymap.ts`** dispatches each new `KeyCommand` to its IPC; `quick-filter` focuses the bar.
- **Kit** (`contract.ts`): `FilterBar` (`{ model: FilterBarModel }`: the quick field, the mask's chip with its ×,
  "{count} not shown": the UI computes no "12 of 340"), `QuickSearch` (`{ text, found }`, over the panel's foot),
  `Picker` (`{ model: PickerModel }`: the title, the typed text, rows with letter, label, detail and state, greyed for
  `missing` and `zone-absent`); `ZoneTabsProps` gains `favourites: readonly FavouriteTabModel[]` and `onAdd`; the
  question's text field lists `completions` under it when `completes`. Each theme's kit draws them; no logic in a
  component.
- **Logic**: `use-filter.ts` (the field's text to `filter`; ↑, ↓, Enter, the pages, Home and End passed to the panel;
  Escape clears and gives the focus back; under an open list these keys are the list's; `⌘⌫` deletes to the start, and a
  file command's key does nothing in the field), `use-quick-search.ts` (a plain printable key the keymap does not bind
  types into it, and once a text is typed any but Space; cleared after 1 s or by Escape; fake timers in its test),
  `use-picker.ts` (typing to `Typed`, ⌘ with a letter or ⌘Enter for the other panel, ↑ and ↓ move the highlight, Enter
  picks, Escape leaves the group or closes), `use-favourite-tabs.ts` (a click, the right-click to `favourite_menu`, a
  drag to `Move`, `+` to `Add`, a group's popup from its items), `use-completions.ts` (`complete_folder` on each change,
  Tab takes `common`).

### The keys (`modules/hotkeys/src/presets.rs`)

| Command | Classic | Mac |
| --- | --- | --- |
| go-back, go-forward | ⌘[, ⌘] | ⌘[, ⌘] |
| show-history | ⌥↓ | ⌥↓ |
| show-recent | ⇧⌘R | ⇧⌘R |
| show-favourites | ⌘B | ⌘B |
| add-favourite | ⌃⌘T | ⌃⌘T |
| show-places-left, show-places-right | ⌥F1, ⌥F2 | — |
| go-to-folder | ⇧⌘G | ⇧⌘G |
| open-root | ⌘\ | ⌘\ |
| open-home, open-desktop, open-documents | ⇧⌘H, ⇧⌘D, ⇧⌘O | ⇧⌘H, ⇧⌘D, ⇧⌘O |
| swap-panels | ⌘U | ⌘U |
| mirror-panel | ⌥⌘↓ | ⌥⌘↓ |
| open-in-other | ⌥⌘→, ⌥⌘← | ⌥⌘→, ⌥⌘← |
| toggle-linked | ⌃⌘L | ⌃⌘L |
| quick-filter | ⌘F (decision 13) | ⌘F |
| toggle-hidden | ⇧⌘. | ⇧⌘. |
| open-downloads, open-applications, show-places, add-favourite-both, filter-by-mask, clear-filters, clear-history | — | — |

In a picker: a letter picks, ⌘ with the letter of a row (or ⌘Enter) picks for the other panel, ⌘ with any other letter is
the app's as ever, and a file command's key the list does not use does nothing; in the favourites picker the
edit keys (`⌘R`, `⌘⌫`, `⇧⌘N`, `⌃⌘`, `⌥⌘` arrows, 07/04) are edits always, so a favourite lettered `r` opens in the
other panel by ⌘Enter. Escape leaves a group, else closes. Finder's own keys are kept
where they are free (`⌘[`, `⌘]`, `⇧⌘G`, `⇧⌘H`, `⇧⌘D`, `⇧⌘O`, `⇧⌘.`, `⌃⌘T`); its `⇧⌘A` (Applications) is this app's
Unselect all and its `⌥⌘L` (Downloads) an `⌥`-letter chord, so those two have no key.

### Dictionary keys

| Key | English |
| --- | --- |
| `core.command.<id>.name` / `.description` | one pair for each of the 26 commands above |
| `core.panels.show-hidden.label` / `.description` | Show hidden files / Lists the files and folders whose name starts with a dot or that macOS marks hidden. |
| `core.panels.keep-history.label` / `.description` | Keep the history between launches / Remembers back, forward and the recent folders on this Mac when the app quits. |
| `core.panel.summary.filtered` (and `.sized.filtered`, `.at-least.filtered`) | as today, then “· {left_out} not shown” |
| `core.question.go-to.title` / `core.field.go-to.label` / `.placeholder` | Go to folder / Folder / ~/Documents or /Volumes/… |
| `core.field.problem.go-to.empty` / `.other-user` / `.url` / `.outside-zones` / `.missing` | Type a folder. / Only your own home folder (~) is understood. / Addresses of servers are not opened here yet. / No disk of this Mac holds this path. / No folder at this path. |
| `core.question.filter-by-mask.title` / `core.answer.filter.label` | Show only / Filter |
| `core.question.favourite.add.title` / `.rename.title` / `.group.title` | Add to favourites / Rename the favourite / New group |
| `core.picker.favourites` / `.history` / `.recent` / `.places` / `core.picker.name` | Favourites / History / Recent folders / Places / {name} |
| `core.place.home` / `.desktop` / `.documents` / `.downloads` / `.applications` / `.root` | Home / Desktop / Documents / Downloads / Applications / The disk's root |
| `core.history.gone` | The folders back there are gone. |
| `core.favourites.removed` | Removed from favourites, as the folder is gone: {names} |
| `core.favourites.broken` | The favourites file is damaged. When the favourites next change, it is kept as favourites.broken.json, or with a number if that name is taken. |
| `core.linked.off` | The panels are no longer linked: the other has no folder “{name}”. |
| `core.menu.favourite.open-in-other` / `.rename` / `.remove` | Open in the other panel / Rename… / Remove |
| `core.error.unknown-favourite` / `.favourites-read-only` / `.favourites-unwritable` / `.no-picker` / `.unknown-picker-item` / `.place-missing` | the errors' words |
| `core.agent.tool.pick` / `.filter`, `core.agent.refused.no-picker` | Picked / Filtered / No list is open. |
| `ui.filter.clear`, `ui.favourites.add` | Clear the filter / Add the folder to favourites |
| `ui.filter.field`, `ui.filter.left-out` (`.one` / `.other`) | Quick filter / {count} not shown |
| `ui.quick-search.label`, `ui.quick-search.not-found` | Quick search / No name holds “{text}” |
| `ui.panel.linked`, `ui.question.completions` | Linked / Folders |
| `ui.picker.filter`, `.empty`, `.state.missing`, `.state.zone-absent`, `.favourites-hint` | Type to filter / Nothing here / Not there now / Its disk is not connected / ⌘R rename · ⌘⌫ remove · ⌃⌘ letter · ⌥⌘↑↓ move · ⇧⌘N new group |
| `core.answer.go.label`, `core.answer.add.label` / `.key` | Go / Add / A |
| `core.error.favourite-letter-taken`, `.group-in-group` | Another favourite has the letter “{letter}”. / A group cannot hold another group. |
| `core.error.favourite-letter-invalid` | A space or a control key cannot be a favourite's letter. |

### Limits

| What | Limit |
| --- | --- |
| back, forward | 64 each (`HISTORY_DEPTH`) |
| recent folders | 100 (`RECENT_FOLDERS`) |
| a picker's items | 500 (`PICKER_ITEMS`) |
| completions | 50 |
| recent folders among Go to folder's suggestions | 10 |
| a favourite's name | 1 to 255 characters, one line |
| quick search's pause | 1 s (the UI's) |

### Test doubles and fixtures

- **`MemoryNavigation`** (`commander-testing`): starts from a session and a list, keeps each save, may fail every save
  or answer `Broken` or `NewerVersion`.
- **`FakeSource`** answers `is_folder` from its tree; a fake volume carries a `uuid`.
- **`fixtures/sandboxes/navigation.toml`** (`navigation` in `CORE_FEATURES`), negatives first, with the runner's new
  steps `filter { panel, text }`, `quick-search { panel, text }` and `pick { label, other }`; the commands through
  `key`, the dialogs through `answer`; its golden in `fixtures/sandboxes/golden/`.
- `fixtures/control/tools.json` gains `pick` and `filter`.
- No test reads the real data folder or the real `/Applications`: `EngineConfig.applications` is a fixture folder.

### Tests by plan, negatives first

1. `commander-core` `filter.rs`: `the_parent_row_is_always_shown`, `a_hidden_entry_is_left_out_while_hidden_is_off`,
   `a_quick_text_that_is_a_broken_mask_keeps_only_the_parent`, `a_mask_never_leaves_a_folder_out`; then
   `a_quick_text_keeps_names_holding_it_case_folded`, `a_quick_text_with_a_star_is_a_mask`. `commander-engine`:
   `a_filtered_entry_is_never_in_a_target`, `a_selected_entry_the_filter_hides_is_unselected`,
   `the_counts_are_of_the_shown_rows`, `toggle_hidden_refuses_a_read_only_settings_file`; then
   `turning_hidden_off_leaves_dot_and_flagged_entries_out`, `the_quick_filter_clears_when_the_panel_leaves`,
   `the_mask_filter_stays_across_folders`, `quick_search_prefers_a_start_then_a_part`, `a_sort_keeps_the_filter`.
   Vitest `use-filter.test.tsx`, `use-quick-search.test.tsx` (fake timers). `commander-e2e` agent:
   `toggle_hidden_is_not_exposed`; then `the_filter_is_read_and_set_by_the_agent`.
2. `history.rs`: `back_at_the_start_is_none`, `the_oldest_past_64_is_dropped`, `a_folder_left_twice_is_one_entry`;
   then `left_empties_forward`, `back_then_forward_returns`. Engine: `back_skips_a_folder_gone_and_forgets_it`,
   `back_with_every_folder_gone_says_so_and_stays`, `a_re_read_is_not_history`, `a_missing_place_fails_as_an_open`;
   then `back_returns_with_the_cursor_on_the_folder_left`, `recent_keeps_100_distinct_newest_first`,
   `each_place_opens_its_folder`, `the_root_is_the_zones_root`.
3. Engine: `open_in_other_refuses_a_file`, `linked_turns_off_when_the_other_has_no_such_folder`; then
   `swap_exchanges_the_folders`, `mirror_lists_this_folder_in_the_other`, `linked_walks_in_up_and_to_the_root`.
4. `go_to.rs` (a table): `an_empty_text_is_refused`, `another_users_home_is_refused`, `a_url_is_refused`,
   `dots_never_climb_above_the_root`; then `tilde_is_home`, `a_relative_text_is_from_the_folder`. Engine:
   `a_path_outside_every_zone_stays_in_the_dialog`, `a_missing_path_asks_again_with_its_problem`,
   `a_completion_overtaken_is_not_sent`; then `a_file_opens_its_folder_with_the_cursor_on_it`,
   `completions_are_folders_starting_with_the_rest`. Vitest `use-completions.test.tsx`.
5. `picker.rs` and the engine: `a_pick_without_a_picker_is_refused`, `a_missing_item_is_refused_with_its_reason`,
   `a_letter_after_typing_filters_instead_of_picking`; then `a_letter_with_command_picks_for_the_other_panel`,
   `places_list_the_zones_then_the_macs_folders`, `a_zone_picked_opens_as_its_tab`,
   `history_items_found_gone_turn_missing`. Vitest `use-picker.test.tsx`; the agent:
   `pick_refuses_an_unknown_label`; then `pick_opens_the_folder`.
6. `commander-store` `session_file.rs`: `a_newer_file_is_never_written_over`, `a_broken_file_is_refused_broken`,
   `a_broken_file_is_kept_aside_before_the_next_save`,
   `a_path_not_utf8_is_left_out`; then `the_session_round_trips`. Engine:
   `a_kept_folder_gone_opens_its_nearest_parent`, `a_kept_zone_gone_opens_home`,
   `nothing_of_history_is_kept_with_keep_history_off`, `clear_history_empties_memory_and_file`; then
   `the_panels_open_where_they_were_left`.
7. `favourites.rs`: `an_empty_name_is_refused`, `a_taken_letter_is_refused`, `a_group_never_enters_a_group`,
   `gone_removes_both_halves`; then `moved_carries_the_folders_below`, `ids_are_never_reused`. `favourites_file.rs`:
   `a_broken_file_is_kept_aside_before_the_next_save`, `a_newer_file_is_read_only`; then `the_list_round_trips`.
   `commander-macos`: `a_volume_without_a_uuid_is_none`. Engine:
   `a_favourite_of_another_volume_of_the_same_name_is_kept`, `a_favourite_on_a_volume_not_mounted_stays_greyed`,
   `a_favourite_whose_folder_is_gone_is_removed_with_a_notice`, `a_delete_by_the_app_removes_the_favourite`,
   `an_edit_that_cannot_be_saved_changes_nothing`; then `a_rename_by_the_app_carries_the_favourite`,
   `plus_asks_the_name_with_the_folders_name`, `a_both_panels_favourite_sets_both`. Vitest
   `use-favourite-tabs.test.tsx`; the agent: `add_favourite_is_not_exposed`.
8. The sandbox's `the_navigation_cases_hold`, also played by an agent; Playwright `filters.spec.ts`,
   `history.spec.ts`, `go-to-folder.spec.ts`, `pickers.spec.ts`, `favourites.spec.ts`, `both-panels.spec.ts`
   (negatives first, keyboard only, screenshots).

### Docs changed by the plan

[Architecture](../../architecture/README.md) (the shown rows, history, the pickers, the favourites, the two files of
the data folder, the new events and commands, the threads `commander-favourites`, `commander-session`,
`commander-completion` and `commander-picker`),
[privacy](../../restrictions/privacy.md) ("Local data only": `session.json` and `favourites.json`, the history setting
and Clear history), [testing](../../testing.md) (the three steps), [the test cases](../../test-cases/README.md)
(`navigation.md`: the checks by hand an agent runs), and the comment of `RecentLists` ("plans 010 and 012 add
theirs" becomes 012's alone, as 010 keeps its lists in `session.json`).

### Plans

| # | Plan | Steps | After | What |
| --- | --- | --- | --- | --- |
| 01 | `01-what-the-panel-lists` | 4 | — | the shown rows and hidden files, the filters, quick search, the agent and the first cases |
| 02 | `02-history-and-places` | 3 | 01 | back and forward, the root and the Mac's folders, recent folders |
| 03 | `03-both-panels` | 2 | 02 | swap, mirror, open in the other; linked navigation |
| 04 | `04-go-to-folder` | 2 | 02 | the path and the dialog, completion |
| 05 | `05-pickers` | 3 | 02, 04/01 | the picker in the core, on screen, picked by an agent |
| 06 | `06-kept-between-launches` | 2 | 05 | the port and the session file, the panels open where they were left |
| 07 | `07-favourites` | 5 | 06 | the volume's identity, the list and its file, the tabs, the picker, following the folder |
| 08 | `08-cases-and-docs` | 3 | all | the cases, the docs, the check with the user |

Twenty-four steps, one commit each; each commit builds and passes alone. A step that changes the IPC does all of it
(core, engine, app, bindings, the UI's `ipc`, the mock, the goldens, the agent's words when a view changes).

1. **`01-what-the-panel-lists`**
   1. *The shown rows*: `PanelFilter` (only `show_hidden` used yet), `Panel.all` and `entries`, `FilterView` in
      `PanelView`, the `.filtered` statuses, `core.panels.show-hidden`, `toggle-hidden` (command, check, keys, IPC).
   2. *The filters*: `FilterRequest`, `filter`, `filter_by_mask` (`Asker::FilterMask`), `clear-filters`,
      `quick-filter`; the quick text cleared on leaving; the kit's `FilterBar`, `use-filter.ts`.
   3. *Quick search*: `quick_search`, the kit's `QuickSearch`, `use-quick-search.ts`.
   4. *Seen by the agent*: `read_window`'s `filter`, the `filter` tool, `core_call` for the new commands,
      `toggle-hidden` not exposed; `Step::Filter`, `Step::QuickSearch`; `navigation.toml` with its first cases.
2. **`02-history-and-places`**
   1. *Back and forward*: `History`, written in `arrive`, `Arrival::Back` and `Forward`, the skip, `go-back`,
      `go-forward`, keys, the Go menu.
   2. *The root and the Mac's folders*: `Place`, `open_place`, `EngineConfig.applications`,
      `SandboxRoot::applications()`, the six commands, keys.
   3. *Recent folders*: `remember_folder`, `State.navigation.recent`, `clear-history` (memory).
3. **`03-both-panels`**
   1. *Swap, mirror, open in the other*: the three commands, keys, IPC, cases.
   2. *Linked navigation*: `toggle-linked`, `Arrival::Linked`, `LinkedChanged`, `Snapshot.linked`, the frame's mark,
      `read_window`'s `linked`.
4. **`04-go-to-folder`**
   1. *The path and the dialog*: `expand_path`, `TextRule::Folder`, `go_to_question`, `Asker::GoTo`,
      `Arrival::GoneTo`, `go-to-folder`, keys, cases through `answer`.
   2. *Completion*: `complete_folder`, its worker, `FolderCompletions`, `completes`, the field's list,
      `use-completions.ts`.
5. **`05-pickers`**
   1. *The picker in the core*: `picker.rs`, `Engine::picker`, the history, recent and places lists,
      `FolderSource::is_folder` and the look that marks `Missing`, `Snapshot.picker`, `PickerChanged`, the `show-*`
      commands, IPC.
   2. *The picker on screen*: the kit's `Picker`, `use-picker.ts`, Playwright.
   3. *Picked by an agent*: `read_window`'s `picker`, the `pick` tool, `Call::Pick`, `Step::Pick`, cases.
6. **`06-kept-between-launches`**
   1. *The port and the session file*: `kept.rs`, `NavigationStore`, `FileNavigationStore` (`session.json`),
      `MemoryNavigation`, `Ports.navigation`, `compose`.
   2. *Where they were left*: the start's restore (`Arrival::Restored`), `commander-session`,
      `core.panels.keep-history`, `clear-history` in the file, privacy's line.
7. **`07-favourites`**
   1. *A volume's identity*: the UUID in `DiskInfo` and `VolumeInfo`, `KeptFolder.volume`, the match by UUID.
   2. *The list and its file*: `favourites.rs` (the pure edits), `favourites.json`, kept aside, read-only.
   3. *The tabs*: `Snapshot.favourites`, `FavouritesChanged`, `PanelView.favourite`, `+` and `favourite_question`
      (`Asker::Favourite`), `open_favourite`, `favourite_menu` (`MenuItem::Favourite`), a group's menu, a drag to
      move, `add-favourite` and `add-favourite-both`, the kit's `ZoneTabs`, `use-favourite-tabs.ts`,
      `read_window`'s `favourites`.
   4. *The favourites picker*: letters, groups, the edits from the list (rename, letter, move, group, remove).
   5. *A favourite follows its folder*: the operations' reports, the look at the start and when a zone comes
      (`commander-favourites`), the notice.
8. **`08-cases-and-docs`**
   1. *The cases*: `navigation.toml` whole and its golden, played by an agent too; the Playwright specs and
      screenshots.
   2. *The docs* listed above, checked against the code; `docs/test-cases/navigation.md`; `npm run pre-push`.
   3. *The check with the user* (the controller with the user at the Mac, never an implementer): a release build,
      the checks of `navigation.md`, the user's look; the conclusions.

**In parallel.** One implementer at a time in the order above (01 to 08). 03 and 04 need only 02 and could run side by
side in worktrees of their own; 07/01 extends 06's `kept_of` and `location_of`, so it comes after 06.

### Risks

- **The panel's rows split in two** (01/01) touches every reader of `entries` (the cursor, the selection, sorting,
  sizing, the targets). The step keeps `entries` as the shown rows, so readers are unchanged, and adds `all` only for
  sorting and filtering; every engine test stays as it is with the filter open.
- **`Ports` gains a field**: 54 literals in the tree; 06/01 adds it with the engine's test helper, so the tests take
  `MemoryNavigation` from one place.
- **The volume's UUID** is read from DiskArbitration's description, as the other keys are; a volume that gives none
  (some network volumes, a FAT stick without a serial) falls back to its mount point, with the same-name risk
  decision 15 leaves for such a volume alone.
- **A rename by a conflict's answer** (keep both, rename the existing) is not in the report's `done` with its final
  name: such a favourite is not carried, and the next look removes it if its folder is gone. Seen, and written down: a
  [known issue](../../known-issues/engine-favourite-not-carried-by-a-conflicts-answer.md).
- **Writing `session.json` after every landing**: one small atomic write on its own thread, the latest state only;
  measured on 1 000 quick opens (rule 3) by 06/02 on the engine, without the app, and written in its conclusions; a
  measurement that needs the real app falls to the controller at 08/03.

## Open questions

None left: the two of 2026-12-18 were answered by the user the same day (decisions 13 and 14).

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Finder's sidebar favourites are not read**: their file is private to Finder and changes between releases; the
   places list offers the Mac's standard folders instead, and the user adds any folder as a favourite.
2. **Hidden files are folded into this plan**: the core's filter of what a panel lists serves the quick filter, the
   mask filter and hidden files alike.
3. **macOS's hidden flag counts as hidden**, as on `~/Library`, besides a name that starts with a dot.
4. **One "Show hidden files" setting for both panels**; a hidden folder entered by its path stays shown.
5. **History is per panel** (per tab with plan 011); recent folders are shared by both panels.
6. **History is kept between launches**, on the Mac only, with a setting to turn that off and a command to clear it.
7. **The panels open where they were left**, from `session.json`; a folder that is gone opens its nearest existing
   ancestor in the same zone, else the home.
8. **Favourites are edited in the favourites list itself** (rename, letter, move, group, remove), not on the settings
   screen.

The user's answers of 2026-12-08:

9. **Favourites are also tabs**, in the zone tabs' row after the volumes, added by `+` from the active panel's folder,
   named by the user, kept between launches; a click opens the folder in the active panel. The row stays one line: with
   favourites the names stay whole and the tabs scroll, the free space and `+` staying in sight beside them.
10. **A favourite whose folder is gone is removed**, at launch or as soon as the app deletes the folder; one whose
    volume is not mounted stays, greyed; a rename or a move by the app carries the favourite along; a restore from the
    Trash does not bring it back.

The user's answers of 2026-12-09, **built now on `main`**, before this plan; it builds on them:

11. **A zone tab opens the other panel's folder** when the other panel is in that zone (the folder it shows, or the
    one it is going to), even when the clicked panel is already there; otherwise the home folder for the startup disk
    and the root for another volume (`Engine::open_zone`). A zone picked in the places list opens the same way; the
    root of the zone stays its own command (`open_root`, `⌘\`).
12. **The path bar starts at the home folder** when the panel's folder is the home folder or below it on the startup
    disk: the user's name first, then the folders below it (`PathView.start`, `PathStart::Home { depth }`, built by
    the engine). Above home and on another volume it starts with the zone's name. `..`, `open_parent` and
    `open_ancestor` are unchanged: from home the user still goes up to `/Users` and the root.

The user's answers of 2026-12-18 (the recommended ones):

13. **`⌘F` is this plan's quick filter** of the current folder; the search of plan
    [012](../012-search/00-design.md) takes `⇧⌘F` and the classic `⌥F7`.
14. **A new favourite tab is named in a small dialog** ("Add to favourites") with the folder's name selected, as New
    folder; renaming a tab and making a group use the same dialog.
15. **Volumes are told apart by their UUID**, read through DiskArbitration (no new dependency): a favourite on a stick
    is never removed because another stick of the same name is plugged in. A volume that gives no UUID is matched by
    its mount point.

## Agent's calls (to check)

1. `NamePattern` lives in `commander-core` (built by plan 026); the filters use `matches`, not `selects`.
2. The mask filter always shows folders; the quick filter filters folders too.
3. The quick filter clears when the panel leaves the folder; the mask filter stays until cleared and is kept by the
   session.
4. `go_to` on a file opens its folder with the cursor on it; a path that names nothing brings the dialog back with its
   problem (Finder's way); an `smb://` text is refused until plan 028; Go to folder takes paths of the Mac's disks
   only, never a phone's.
5. Recent folders hold 100, back and forward 64 each.
6. Favourites and the session are two files, so a broken session never costs the user's favourites; a broken file of
   either is kept aside (`<name>.broken.json`, then `-2` … `-9`) before the next save, never written over silently.
7. A favourite's letter is the user's, or the first free letter of its name.
8. The keys are the table above, in both presets: Finder's keys where free, no `⌥`-letter chord, no `⌃`-letter chord
   without `⌘`; Downloads, Applications and the mask filter have no key (the Go and View menus, the palette).
9. The favourite tabs and the picker are one list; a group is a tab opening a menu, one level deep (a group holds
   folders only); removing a favourite notifies once and asks nothing, as it touches no folder.
10. The commands are core commands (`KeyCommand` and `core_commands()`), not a module's actions: they move the panels,
    which only the engine owns, as `select-by-mask` and `eject-zone` do.
11. The pickers are one overlay of the core (`Snapshot.picker`, `PickerChanged`), as the breakdown is; in Favourites
    and Places a letter typed first picks and any other text filters; History and Recent filter by typing.
12. A kept folder names its zone by `ZoneKey` (its volume by UUID: decision 15). Folders are looked at only on the Mac's
    disks (`is_folder`), never on a phone (seconds per look); a phone's favourite stays until an open of it fails with
    `NotFound`, which removes it as a delete would.
13. The favourite tabs are drawn in each panel's tab row; a click opens the favourite in that panel, which becomes the
    active one, as a zone tab does.
14. Back and forward are never greyed: at the end of the list they do nothing, as Up at the root (no toolbar shows
    them yet).
15. An entry the filter leaves out leaves the selection; the cursor goes to the next shown row.
16. Linked navigation is off at every start (not kept).
17. `session.json` is written by its own worker after each landing, the latest state only; with `keep-history` off it
    keeps the panels' folders, the active panel and the masks, so decision 7 holds without history.
18. An agent never edits favourites, turns "Show hidden files" over or clears history (`not-exposed`); it reads the
    pickers and the filters, picks, filters and plays every other navigation command.
19. A folder whose path is not valid UTF-8 is never kept in a file (it stays in this launch's memory).

Settled when the plans were split into steps (2026-12-18), each written into the step that builds it:

20. `NavigationState` and `State.navigation` are born empty in 01/01 and filled by the step that needs each field; a
    panel's filter is its own (`Panel.filter`), never a part of `NavigationState`, and the session reads the mask
    through it.
21. "The panel left its folder" is one hook: `Panel::arrive` returns `Option<Arrived>` (01/02), handed by `end_listing`
    to the filter (the quick text cleared on every kind of arrival) and to the history (02/01).
22. A folder of the history is known gone only when its listing fails (`NotFound`, `NotAFolder`, `Gone`, its zone not
    listed); `Back` and `Forward` carry `land_on`, so back up lands the cursor on the folder left.
23. The agent waits on a new end, `End::Arrived { panels }`, for every command that lists one or both panels
    without a typed name; Go to folder's answer ends with `End::GoneTo`; `filter` ends at once.
24. The mask filter has a dialog of its own (`filter_question`), with no "Folders too" box; the filter bar says how
    many rows are not shown, never "12 of 340".
25. A broken `session.json` is kept aside like `favourites.json` (`session.broken.json`, then `-2` … `-9`), never
    replaced: navigation never writes over what it cannot read.
26. `is_folder` tells "nothing there" (`NotFound`) from "not a folder" (`Ok(false)`); only "nothing there" marks a
    picker's item `Missing` or removes a favourite, so a link or a file at a favourite's path keeps it, inert.
27. A volume whose UUID is not known yet (DiskArbitration's descriptions come after the mount table) is matched by its
    key to restore a panel, never to remove a favourite; a UUID that comes in later starts the look again.
28. A rename by the app carries its favourites by the report's `land_on`; the follow-up is computed under the lock and
    saved by one serial update after it, so `FavouritesChanged` comes right after `OperationFinished`.
29. The favourites' name dialog is the user's alone: an agent may only cancel it (`AskedBy::Favourites`); in a sandbox
    case played by an agent its Confirm is left to the user.
30. The picker's item edits (rename, remove, letter, move, new group) are the picker's own keys while it is open, not
    commands of the keymap, as its ↑, ↓ and Enter are.
31. A favourites file that cannot be read at the start (`Io`) gives an empty list, read-only for the launch; a newer
    one shows no tab (nothing of a newer form is read).
