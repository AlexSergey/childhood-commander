# Selection: by key, by pattern, by comparing the panels, saved to a file

**Since:** 2026-12-06

## Problem

The user badly misses operations with the selection: selecting entries from the keyboard and by a pattern, comparing
two panels to see what differs, and keeping a selection in a file (the user, 2026-12-06).

## Direction

- **Space** selects (or unselects) the entry under the cursor and moves the cursor to the next entry; on a folder it
  also computes the folder's size and shows it in the size column. Whether the cursor moves on and whether the size is
  computed are settings ([the settings screen](../plans/README.md), plan 008); the key is the
  [hotkeys](./hotkeys.md) module's.
- **By pattern**: select, or unselect, the entries matching a pattern (`*.txt`, `*test.*`, several patterns, patterns
  that exclude), the same pattern language as the [search](./search.md); files only or folders too.
- **The usual set**: select all, unselect all, invert, select all with the same extension as the entry under the
  cursor, restore the selection lost by the last operation.
- **Compare the panels**: select in each panel the entries that the other one does not have (by name and extension);
  options: also those that differ (by size, by date, newer ones), files only or folders too, case ignored or not. Of
  ten common files and an eleventh only in the right panel, the eleventh is the one selected.
- **Save and load**: the selection written to a file (a list of names, one per line) and loaded back; the selected
  names, or their full paths, copied to the clipboard.
- **Shown everywhere**: the status line says how many entries are selected and their total size (folders counted when
  their size is known).
- **The selection lives in the core** (plan [002](../plans/002-base-architecture/00-design.md), decision 1); its
  commands are actions of a module, so the [menu](./app-menu.md) and the keymap reach them alike.
- A compare that also copies the differences is the idea [Synchronise folders](./synchronise-folders.md).
- Open: whether selection by pattern remembers the last patterns.
