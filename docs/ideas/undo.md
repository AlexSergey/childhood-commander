# Undo of file operations

**Since:** 2026-12-06

## Problem

A wrong move, rename or delete cannot be taken back from the app (the user, 2026-12-06, from the survey of the menus:
[the menu bar](../plans/021-commands/00-design.md)).

## Direction

- **What can be undone**: a rename, a move within one volume, a new folder or file (if still empty), a move to the
  Trash (put back from it), a copy (its copies moved to the Trash, never deleted for good); a permanent delete and an
  overwrite cannot, and the confirmation says so.
- **Undo is itself an operation**: shown before it runs ("put back 12 files from the Trash"), checked against the
  disk as it is now — a file changed or gone since is reported and skipped, never overwritten — and goes through the
  single deletion point ([`../restrictions/deletion-safety.md`](../restrictions/deletion-safety.md)).
- **A journal in the core** of the last operations (what, where from, where to), kept for the session or a bounded
  time; Redo after Undo.
- Plan [020](../plans/020-background-operations/00-design.md)'s journal of operations is its base: it already records
  what an undo needs (old and new paths, the place in the Trash, the created copies, what was replaced).
- Open: how long the journal lives and whether it survives a restart; undo across volumes (a move that was a copy and
  a delete); multi-rename as one step ([multi-rename](../plans/015-multi-rename/00-design.md)).
