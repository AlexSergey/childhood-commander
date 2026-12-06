# Multi-rename

**Since:** 2026-12-06

## Problem

Renaming many files at once by one rule — numbering photos, changing a part of every name, fixing the case — is
missing (the user, 2026-12-06, from the survey of the menus: [the menu bar](./app-menu.md)).

## Direction

- **A rename dialog for the selected entries**: a name mask and an extension mask built from pieces (the old name, a
  part of it, a counter with its start, step and width, the date, the parent folder's name), find and replace (plain
  or a regular expression), the case changed (all lower, all upper, first letter).
- **A preview before the act**: a table of old and new names, conflicts and invalid names marked; nothing is renamed
  until the user confirms, and a name that would replace another file is refused, never overwritten
  ([`../restrictions/deletion-safety.md`](../restrictions/deletion-safety.md)).
- **Renamed in an order that never collides** (`a → b`, `b → a` through a temporary name), in the core; the result
  undone as one step ([undo](./undo.md)).
- Saved presets of rules; the last rule remembered.
- Open: whether it is a module of its own; renaming folders' contents recursively.
