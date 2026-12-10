# 009 — Selection and folder sizes

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, store, operations,
system, testing, sandbox, e2e, app, ui, docs

## Goal

Select from the keyboard, by mask, by comparing the two panels and from a saved list; compute the size of folders and
count what a selection holds, with the selected count and size always in the status line; see where a folder's
space goes; move the selection into a new folder by one command. The design:
[`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

## Acceptance

- Space toggles the entry, moves on and sizes a folder; both behaviours follow their settings.
- Select all, none, invert, same extension, restore and by mask work from the keyboard; `..` is never selected.
- Comparing ten common files and an eleventh only in the right panel selects the eleventh alone.
- A saved selection loads back to the same entries; saving onto an existing file asks first.
- A folder's size never follows a link, says when it is partial and can be cancelled; a folder with a computed size
  sorts by it (plan 007).
- The status line shows the selected count and size.
- A folder's breakdown lists its folders and files by size, largest first, with their shares.
- Move to a new folder makes the folder and moves exactly the selection into it, after a confirmation.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
