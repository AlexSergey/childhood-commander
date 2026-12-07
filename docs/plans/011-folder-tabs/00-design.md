# 011 — Folder tabs in the panels: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, store, app, ui, testing,
sandbox, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up the idea "Folder tabs in the panels": each panel shows one folder, so switching between a few places means
walking there every time; tabs of folders in each panel are missing (the user, 2026-12-06, from the survey of the
menus; plan [007](../007-sorting-tabs/00-design.md) left them for a plan of their own, its decision 1).

## Goals

1. **Tabs over each panel**: a new tab opens the current folder, or the folder under the cursor, or a pick of plan
   [010](../010-navigation/readme.md)'s lists (`PickTarget::NewTab`); a tab closes; the next and previous by keys, a
   tab by its number; a tab moved or copied to the other panel; tabs reordered by dragging.
2. **Each tab its own state**: folder, cursor, selection, sort (plan [007](../007-sorting-tabs/readme.md)), filters,
   back and forward (plan 010) and view mode (plan [025](../025-appearance/readme.md)).
3. **A locked tab**: its folder fixed; going into a subfolder or up opens a new tab next to it. A tab may be renamed;
   a custom name stays until cleared.
4. **Recently closed tabs**: the last 20 per window, reopened by a key or picked from a list, each in its own panel
   and place.
5. **Tab sets**: the tabs of both panels saved under a name, opened again, renamed and removed.
6. **Kept between launches** by the store; quick switching by keys and by a list of the open tabs filtered by typing.

## Non-goals

- Tabs of search results: plan [012](../012-search/readme.md) decides how its results are listed; this plan leaves a
  tab's content an enum it can extend. The quick view is a panel's mode (plan [013](../013-viewer/readme.md)), not a
  tab.
- How the text-mode and classic themes draw the tabs: plan [025](../025-appearance/readme.md), each kit through the
  same contract.
- The final key table and the Window menu: plan [021](../021-commands/readme.md).

## Design

### Where the code lives

- **`commander-core`**: `TabId`, `TabView`, `TabLock`, `TabSetView`, the session's types and the `SessionStore` port
  (it grows plan 010's `NavigationStore`: the same port, the session part).
- **`commander-engine`**: a panel becomes a side holding tabs: `Side { tabs: Vec<Tab>, active: usize }`. What
  `Panel` holds today moves into `Tab`; every existing command acts on the side's active tab, so the panels' model,
  its checks and its events keep their shape.
- **`commander-store`**: `session.json` (plan 010) carries the tabs of both sides and the recently closed ones in its
  next format version, migrated in memory from the version without tabs; `tab-sets.json` holds the user's named sets,
  apart from what the app records, so a broken session never costs a set.
- **UI**: a `TabRow` component in the kit contract, drawn over the path; drag to reorder or to the other panel. No
  logic: titles, order and states come from the core.

### The model (data)

```rust
pub struct Tab { id: TabId, content: TabContent, title: Option<String>, lock: TabLock,
                 state: TabState }                     // folder, cursor name, selected names, sort, filters,
                                                       // history, view mode
pub enum TabContent { Folder { location: Location } } // plan 012 may add its results
pub enum TabLock { None, Locked }
pub struct TabView { pub id: TabId, pub title: Text, pub custom: bool, pub lock: TabLock,
                     pub zone: ZoneKind, pub state: PlaceState, pub detail: PathView }
// PanelView gains `tabs: Vec<TabView>` and `active_tab: TabId`
pub struct TabSetView { pub id: TabSetId, pub name: String, pub left: u32, pub right: u32 }   // counts of tabs
```

- **Commands**: `new_tab { panel, from: Current | Cursor }`, `close_tab { panel, tab }`, `activate_tab { panel, tab }`,
  `cycle_tab { panel, step: Next | Previous }`, `move_tab { tab, to: PanelId, index, copy: bool }`, `rename_tab { tab,
  title: Option<String> }`, `lock_tab { tab, lock }`, `reopen_closed { item: Option<ClosedId> }` (none: the last),
  `save_tab_set { name }`, `open_tab_set { set }`, `edit_tab_set { set, edit: Rename | Remove }`; the open tabs, the
  recently closed and the sets are pickers of plan 010 (`PickerKind::Tabs`, `ClosedTabs`, `TabSets`).
- **A locked tab**: `open_entry`, `open_parent`, `open_ancestor`, `open_root` and `go_to` on it open a new tab right
  after it with the new folder, which becomes active; the locked tab stays where it was.
- **Close**: the last tab of a side is never closed (the command does nothing); closing a tab puts it, with its state
  but no listing, at the head of the recently closed list.
- **Opening a set** replaces both sides' tabs with the set's; the replaced tabs go to the recently closed list, so
  nothing is lost.

### Behaviour

- **The tab row** is drawn only from a panel's second tab (a setting `core.panels.tab-row-always`, off by default,
  shows it always). A tab shows its folder's name or its custom name, a lock mark, the zone's icon when it is not the
  startup disk; its tooltip is the full path.
- **An inactive tab holds no listing**: it keeps its folder, the cursor's name and the selected names; activating it
  reads the folder again and restores the cursor and the selection by name, the names gone dropped. Memory and the
  file watchers grow with the active tabs only.
- **A tab whose folder is gone** opens its nearest existing ancestor with the core's text; one whose volume is not
  mounted stays with its path, marked absent (`PlaceState::ZoneAbsent`), and opens it when the volume comes back
  (`ZonesChanged`); an eject no longer moves such a tab home, only the active one's listing.
- **History is per tab**: plan 010's back and forward move with the tab; recent folders stay shared.
- **At most 100 tabs per side**; a new tab past it is refused with the core's text.
- **Default keys** (the core's keymap until plan 021): new tab `⌘T`, open the folder under the cursor in a new tab
  `⌘↵` and `⌘`-click, close `⌘W` (and a middle click), reopen `⇧⌘T`, next `⌃⇥`, previous `⌃⇧⇥`, a tab by number
  `⌘1`–`⌘9`, the list of tabs `⌥⌘T`, move to the other panel `⌥⌘M`, rename by a double click on the tab, lock from
  the tab's menu.

### Safety and privacy

Tabs never touch a user's file: closing a tab or a set removes nothing on disk. The session and the sets hold paths
only, stay in the data folder and follow plan 010's setting `core.panels.keep-history`: with it off, the tabs are still
kept (they are what the user set up), the closed list and each tab's history are not.

### Testing

- **Negatives first**: closing the last tab; a tab past 100; moving a tab onto its own place; a locked tab asked to go
  up or into a folder (it opens a new tab, never moves); a restored tab whose folder is gone, whose volume is not
  mounted, whose path names a file; a broken `session.json` and `tab-sets.json`; a set naming a missing zone; an
  operation's `Target` never taken from an inactive tab.
- **Positive**: every command on fixture trees; the state of each tab after switching; restore by name; the session
  migrated from the version of plan 010.
- **Sandbox** (plan [004](../004-sandbox/readme.md)): `fixtures/sandboxes/folder-tabs.toml` (in `CORE_FEATURES`) with
  the runner's steps `new-tab`, `close-tab`, `switch-tab`, `lock-tab`; negatives first.
- **e2e**: the tab row in one and many tabs, a long title, dragging to the other panel, keyboard only; screenshots.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Search results are not tabs in this plan**: a tab's content is an enum plan 012 may extend; the quick view is a
   panel's mode, not a tab.
2. **Each theme draws the tabs its own way through one `TabRow` contract**; the text-mode theme's look is plan 025's.
3. **The tab row appears from the second tab**, as the user crossed out a single tab's row on the screenshot of plan
   [003](../003-base-ui/00-design.md); a setting shows it always.
4. **One kind of lock**: a locked tab keeps its folder and opens a new tab for any other.
5. **The tabs are always kept between launches**; the history setting of plan 010 governs only the closed list and
   the tabs' histories.
6. **Opening a set replaces the open tabs**, which go to the recently closed list.

## Agent's calls (to check)

1. An inactive tab holds no listing; its cursor and selection come back by name.
2. 20 recently closed tabs per window; 100 tabs per side.
3. A tab on an ejected volume stays, marked absent, and reopens when the volume returns.
4. A new tab opens right after the active one, not at the end.
5. Tab sets live in their own file, `tab-sets.json`.
6. The default keys above are this plan's; plan 021 owns the final table.
