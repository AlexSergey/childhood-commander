# Synchronise folders

**Since:** 2026-12-06

## Problem

[Comparing the panels](./selection.md) shows what differs; the user also needs to make two folders the same: copy what
is missing or newer from one to the other, through all their subfolders (the user, 2026-12-06).

## Direction

- **A compare view**: two folders walked to the end, side by side, each pair of entries marked as equal, only left,
  only right, newer left or newer right; compared by name, size and date, optionally by content.
- **Filters**: show only the differences, only one side, a name pattern (the [search](./search.md)'s pattern
  language), files only.
- **The plan before the act**: for each entry the action is shown (copy left to right, right to left, skip) and can be
  changed; nothing is written until the user confirms the list, and a deletion of what one side lacks is a separate,
  explicit choice that goes to the Trash ([`../restrictions/deletion-safety.md`](../restrictions/deletion-safety.md)).
- Runs in the core off the UI's thread; the copy goes through the operations of plan
  [005](../plans/005-first-operations/readme.md) with their conflict dialogs (plan
  [006](../plans/006-dialogs/readme.md)).
- Open: whether it is a module of its own; one-way mirror as a preset.
