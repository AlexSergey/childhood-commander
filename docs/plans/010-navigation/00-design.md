# 010 — Navigation: favourites, history, go to folder, quick filter: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, store, system, app, ui,
testing, sandbox, docs

**Updated:** 2026-12-08 — favourites as tabs beside the zone tabs, a favourite removed with its folder. 2026-12-09 — a
zone tab opens the other panel's folder or home, and the path bar starts at home: both built on `main` (decisions 11
and 12).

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
3. **Places**: the zones (the disks and volumes of the zone tabs, by key and letter) and the Mac's standard folders —
   Home, Desktop, Documents, Downloads, Applications — in one list.
4. **Go to folder…**: a path typed or pasted, completed as typed, `~` understood; the root of the zone; the parent
   (built by plan [003](../003-base-ui/readme.md)).
5. **Both panels**: switch the active panel (built), swap the panels' folders, the other panel to this folder, the
   folder under the cursor (or a list's item) opened in the other panel, and linked navigation: both panels walk into
   and out of folders of the same name together.
6. **What the panel lists**: a quick filter of the current folder by typing, a filter by masks with exclusions, quick
   search (typing a name's start moves the cursor), and the setting "Show hidden files", on by default. The core
   filters; nothing hidden reaches a count, a selection or an operation.
7. **Kept on the Mac**: favourites, history and the panels' last folders by the store, so the panels open where they
   were left; history can be cleared and turned off ([`../../restrictions/privacy.md`](../../restrictions/privacy.md)).

## Non-goals

- Tabs, opening a path in a new tab, recently closed tabs and tab sets: plan [011](../011-folder-tabs/readme.md),
  which reuses this plan's lists and history.
- Finding files below the folder: plan [012](../012-search/readme.md). The folder tree and the view modes: plan
  [025](../025-appearance/readme.md). Selecting by mask: plan [009](../009-selection-and-folder-sizes/readme.md).
- The final key table and the menu bar: plan [021](../021-commands/readme.md); this plan binds its defaults in the
  core's keymap. Copying a path to the clipboard: plan [019](../019-clipboard-and-macos-integration/readme.md).
- Servers and `smb://` paths: plan [022](../022-connections/readme.md); phones: plan
  [023](../023-android-devices/readme.md). Their zones join the places list when they come.

## Design

### Where the code lives

- **`commander-core`**: the types below, the `NavigationStore` port, `NamePattern` (the masks `*.txt;*.jpg|*.bak`, case
  ignored, `*` and `?`; shared with plans 009 and 012 — the first of them to be built adds it) and the pure functions
  `expand_path` (`~`, `~/…`, relative to the panel's folder, `.` and `..` folded without touching the disk) and
  `zone_of` (the zone whose root holds a path, the longest root first).
- **`commander-engine`**: each panel's `History` (back and forward stacks, at most 64 each), the recent folders, the
  filters, the linked navigation and the pickers; every navigation still goes through the panel's model and lands
  inside a zone ([`../../architecture/README.md`](../../architecture/README.md), "The panels").
- **`commander-store`**: `FileNavigationStore` writes two files of the data folder, atomically, as settings are
  written: `favourites.json` (the user's own list, never mixed with what the app records) and `session.json` (the
  panels' last zone and folder, their back and forward, the recent folders). A broken file is kept aside as
  `<name>.broken.json` and the app starts with an empty one; one never costs the other.
- **`commander-system`**: the hidden flag. `LocalFolderSource` marks `Entry::hidden` also for macOS's hidden flag
  (`UF_HIDDEN`, read from `st_flags` through `std::os::macos::fs::MetadataExt`, no `unsafe`), as on `~/Library`.
- **`commander-app`**: the standard folders are injected as `Places { home, desktop, documents, downloads,
  applications }` from the setup's paths, never looked up again; tests pass fixture folders.
- **UI**: one `Picker` component in the kit contract (a filterable list with letters, groups and the target of the
  pick), the Go to folder field, the filter bar under the list, the quick search field; no logic of its own.

### The model (data)

```rust
pub struct Favourite { pub name: String, pub letter: Option<char>, pub place: FavouritePlace }
pub enum FavouritePlace { One(Location), Both { left: Location, right: Location } }
pub enum FavouriteItem { Folder(Favourite), Group { name: String, items: Vec<FavouriteItem> }, Separator }
pub struct Location { pub zone: ZoneKey, pub path: PathBuf }     // ZoneKey: the zone's stable key (disk, volume uuid)
pub enum PickerKind { Favourites, History, Recent, Places }
pub struct PickerItemView { pub id: PickerItemId, pub label: Text, pub detail: Option<PathView>,
                            pub letter: Option<char>, pub state: PlaceState, pub group: Option<u32> }
pub enum PlaceState { Here, Missing, ZoneAbsent }                // shown, never removed silently
pub enum PickTarget { ThisPanel, OtherPanel }                    // plan 011 adds NewTab
pub struct PanelFilter { pub quick: Option<String>, pub mask: Option<NamePattern> }
```

- **Commands** (one line each in `commander-app`): `go_back`, `go_forward`, `open_root`, `go_to { panel, text }`,
  `complete_path { panel, text }` (answers `Vec<String>` of at most 50 names from the folder's listing),
  `open_picker { panel, kind }`, `filter_picker { text }`, `pick { item, target }`, `close_picker`,
  `edit_favourites { edit: FavouriteEdit }` (add the current folder or both panels', rename, set the letter, move,
  group, remove), `swap_panels`, `mirror_panel { panel }` (the other panel to this folder), `open_in_other { panel }`
  (the folder under the cursor), `set_linked { on }`, `set_filter { panel, filter }`, `quick_search { panel, text }`,
  `clear_history`.
- **`go_to` is the one command that takes a path from the UI**: the core expands it, finds its zone, refuses a path
  outside every zone or naming no folder (`not-a-folder`, `outside-zones`, `url-not-supported` for `smb://` and kin
  until plan 022), and lands in the nearest folder when the path names a file, the cursor on it.
- **Events**: `PickerShows { picker }`, `PickerClosed`; `PanelView` gains `filter: PanelFilter`, `shown` and
  `hidden_count` (the status says "12 of 340 shown"), `can_go_back`, `can_go_forward`; `linked` goes with
  `ActivePanelChanged`.

### Favourites as tabs (2026-12-08)

- **One list, two views**: the favourite tabs are the top level of `favourites.json` drawn in the zone tabs' row,
  after the volumes; the picker (`⌃D`) shows the same list. A group is a tab that opens its items as a menu; a
  favourite of both panels sets both. `PanelView`'s zone row gains `favourites: Vec<FavouriteTab>` (`name`,
  `available: bool`), from the core.
- **`+`** runs `edit_favourites { edit: Add }` for the active panel's folder and opens the name's field on the new tab
  (the folder's name proposed, Enter keeps it, an empty name refused); renaming is the tab's right-click menu of plan
  [021](../021-commands/00-design.md) or a double-click on its name, removing it the same menu; dragging moves it.
- **A favourite follows its folder** within the app: a rename or a move done by plan
  [005](../005-first-operations/00-design.md)'s operations updates the favourites whose folder was it or inside it;
  a delete by the app removes them. The report of the operation drives it, never a watcher.
- **At launch and when the zones change** the engine checks each favourite: its folder missing on a mounted volume
  removes it (quietly, a notice names it once); its volume not mounted keeps it, greyed and inert until the volume
  comes back. A folder restored from the Trash does not bring its favourite back.

### Behaviour

- **History** records a folder when the panel lands in it, not every step of a back; going back to a folder that is
  gone skips it with the core's text. Recent folders: the last 100 distinct folders of both panels, newest first.
- **Linked navigation**: while on, opening a folder, the parent or the root in the active panel does the same in the
  other when it has a folder of that name; when it has not, the link turns off and the notice says why.
- **Filters**: the quick filter keeps an entry whose name holds the text, case ignored (a text with `*` or `?` is a
  mask); it is cleared when the panel leaves the folder or by `Escape`. The mask filter stays on the panel until
  cleared and is kept by the session; folders are always shown under it, so navigation still works. `..` is always
  shown. An entry the filter hides is out of the listing for the cursor, the selection, the counts and every `Target`.
- **Quick search**: the typed text moves the cursor to the first name that starts with it, then that holds it; the UI
  keeps the typed text and clears it after a pause or `Escape` (presentation only, tested with fake timers).
- **Hidden files**: a setting `core.panels.show-hidden`, a toggle, on by default, in the section Panels (now listed);
  the key `⇧⌘.` and the setting are one value. Off, the core leaves hidden entries out of the listing. A hidden
  folder the user enters by its path shows its contents; going up from it lands the cursor on the first row. Shown,
  every kit draws them dimmer (`EntryView.hidden`, built by plan 003).
- **Default keys** (the core's keymap until plan 021): back `⌘[`, forward `⌘]`, the panel's history `⌥↓`, recent
  folders `⇧⌘R`, favourites `⌃D`, add the folder `⇧⌃D`, places `⌥F1` / `⌥F2` for the left or right panel, Go to folder
  `⇧⌘G`, the root `⌘\`, Home `⇧⌘H`, swap `⌘U`, mirror `⌥⌘=`, open in the other panel `⌥⌘→` / `⌥⌘←`, link `⌥⌘L`,
  quick filter `⌘F`, mask filter `⌥⌘F`, hidden `⇧⌘.`. In a picker: the letter picks, `⌘↵` picks for the other panel.

### Safety and privacy

Navigation never writes a user's file. Editing favourites changes only `favourites.json`; removing a favourite asks
nothing and touches no folder. History stays on the Mac, is never sent anywhere, holds paths only, and a setting
`core.panels.keep-history` (on by default) turns its keeping between launches off; `clear_history` empties it.

### Testing

- **Negatives first**: `go_to` outside every zone, of a file, of a missing path, of a URL, of an empty text; `~user`;
  a favourite whose folder is gone (removed) or whose volume is not mounted (kept, greyed); a favourite named empty; a
  favourite's folder renamed, moved and deleted by an operation; back into a removed folder; linked navigation when
  the other panel has no such folder; a broken `favourites.json` and `session.json`; a mask that matches nothing; a
  `Target` never holding a filtered or hidden entry; the hidden flag on a file whose name has no dot.
- **Positive**: every command on fixture trees with the fakes of `commander-testing` (a `FakeNavigationStore`);
  `expand_path` and `NamePattern` as pure tables; the store's files round-trip and migrate.
- **Sandbox** (plan [004](../004-sandbox/readme.md)): a case file `fixtures/sandboxes/navigation.toml` (a core
  feature in `CORE_FEATURES`) with the runner's new steps `go-to`, `back`, `forward`, `filter`, `pick`; negatives
  first.
- **e2e**: every picker, Go to folder with completion, the filter bar, linked panels, keyboard only; screenshots.

## Open questions

None left.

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
   named by the user, kept between launches; a click opens the folder in the active panel.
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

## Agent's calls (to check)

1. `NamePattern` lives in `commander-core` and is shared with plans 009 and 012; the first built adds it.
2. The mask filter always shows folders; the quick filter filters folders too.
3. The quick filter clears when the panel leaves the folder; the mask filter stays until cleared.
4. `go_to` on a file opens its folder with the cursor on it; an `smb://` text is refused until plan 022.
5. Recent folders hold 100, back and forward 64 each.
6. Favourites and the session are two files, so a broken session never costs the user's favourites.
7. A favourite's letter is the user's, or the first free letter of its name.
8. The default keys above are this plan's; plan 021 owns the final table.
9. The favourite tabs and the picker are one list; a group is a tab opening a menu; removing a favourite notifies
   once and asks nothing, as it touches no folder.
