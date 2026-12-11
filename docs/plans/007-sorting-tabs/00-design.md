# 007 — Sorting by the column tabs: design

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-06 · **Modules:** core, engine, ui, store, docs

**Updated:** 2026-12-07 — additions from the feature catalogue. 2026-12-11 — the keys, the first direction and the
setting decided (decisions 6–8).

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
- Names compared as Finder does: case ignored, numbers in names by value (`file 2` before `file 10`), the locale's
  rules (`Intl` is not available in the core: the comparison is our own, tested on Unicode names).
- Size sorts folders by name (their size unknown until computed); Extension sorts by the extension, then the name.
  Once plan 009 has computed a folder's size, the size sort uses it: folders with a known size by size, the others
  after them by name (added 2026-12-07).
- Big folders: the sort runs in the core off the UI's thread; the listing's pages follow it.
- The modern theme draws the tabs as quiet headers with an accent mark under the active one; the classic themes draw
  them their own way.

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

6. **Keys in both layouts**: the classic layout ⌃F3 name, ⌃F4 extension, ⌃F5 date, ⌃F6 size; the Mac layout, as
   Finder, ⌃⌥⌘1 name, ⌃⌥⌘2 extension, ⌃⌥⌘5 date, ⌃⌥⌘6 size. The key of the active sort again reverses it.
7. **The first click on Size or Date puts the largest or the newest first**; Name and Extension start ascending; a
   second click reverses.
8. **"Folders before files" is one setting for both panels**, on the settings screen of plan 008 and in the View menu;
   each panel keeps its own sort.

## Agent's calls (to check)

1. The default sort is by name, ascending, folders first.
