# A folder tree beside the list

**Since:** 2026-12-07

## Problem

Plan [025](../plans/025-appearance/00-design.md) gives a panel a tree view mode instead of its list; a tree of
folders shown beside the list, always following it, is a different way to move through deep folders.

## Direction

- A narrow tree pane on the panel's side, the current folder expanded and marked, a click or Enter opening a folder in
  the list; shown or hidden by a key, per panel.
- The tree is the core's, like the listing: folders read lazily as they are expanded.
- Open: one tree for both panels or one per panel; how it fits the narrow window.
