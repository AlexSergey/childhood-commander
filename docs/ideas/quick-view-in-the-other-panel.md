# Quick view in the other panel

**Since:** 2026-12-04

## Problem

The user wants to open a file's content next to the list: the cursor on a file in the right panel, F3, and the left
panel shows its content — text, HTML and the rest (the user, 2026-12-04).

## Direction

- **The other panel becomes a viewer** of the file under the active panel's cursor and follows it: moving the cursor
  shows the next file at once; the same key, or Esc, gives the panel back its folder as it was.
- **The viewer is the same** as the full one (idea [The viewer on F3](./viewer.md)): text with its encoding detected
  and long lines wrapped or not, code highlighted (the [editor](./editor.md)'s highlighting, read only), HTML shown as
  its source or rendered (rendered without scripts and without any network request:
  [`../restrictions/privacy.md`](../restrictions/privacy.md)), Markdown rendered, pictures, PDF, media with the player,
  folders with their size and counts.
- **The panel's state in the core** (plan [002](../plans/002-base-architecture/00-design.md)): a panel's mode is a
  folder or a quick view of the other panel's cursor; the keys are the [hotkeys](./hotkeys.md) module's (F3 opens the
  full viewer by default; which key opens the quick view, and whether F3 does in a setting, is decided there).
- Big files read in parts, never whole; a binary file shown as hex.
- Open: whether the quick view is also a tab of the panel next to its folder.
