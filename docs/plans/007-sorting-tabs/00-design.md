# 007 — Sorting by the column tabs: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, ui, store, docs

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

- Columns chosen by the user, sorting by kind or by more columns at once: later.

## Design

- `Sort { key: Name | Extension | Size | Modified, direction }` in the core; `commander-core`'s `sort_for_panel`
  (plan 001) grows into it. Folders stay before files in every sort (the classic behaviour), `..` always first.
- Names compared as Finder does: case ignored, numbers in names by value (`file 2` before `file 10`), the locale's
  rules (`Intl` is not available in the core: the comparison is our own, tested on Unicode names).
- Size sorts folders by name (their size unknown until computed); Extension sorts by the extension, then the name.
- Big folders: the sort runs in the core off the UI's thread; the listing's pages follow it.
- The modern theme draws the tabs as quiet headers with an accent mark under the active one; the classic themes draw
  them their own way.

## Open questions

1. **"Tabs" — the column headers, or tabs of folders in a panel?** This draft reads it as the column headers sorting
   the panel. If the user means several folders open as tabs in one panel, that is a plan of its own (and a likely
   idea). Recommended: confirm.
2. **Natural order of numbers in names** (`file 2` before `file 10`): recommended yes, as Finder.

## Decisions

None yet: the draft waits for the user's answers.

## Agent's calls (to check)

1. The default sort is by name, ascending, folders first.
2. A sort by size puts the largest first on the first click.
