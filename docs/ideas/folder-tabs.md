# Folder tabs in the panels

**Since:** 2026-12-06

## Problem

Each panel shows one folder; switching between a few places means walking there every time. Tabs of folders in each
panel are missing (the user, 2026-12-06, from the survey of the menus: [the menu bar](./app-menu.md); plan
[007](../plans/007-sorting-tabs/00-design.md) left them for a plan of their own).

## Direction

- **Tabs over each panel**: a new tab opens the current folder, a tab closes, the next and previous by keys, a tab
  moved or copied to the other panel; each tab keeps its folder, cursor, selection, sort and view mode.
- **A locked tab**: its folder fixed, going into a subfolder opens a new tab.
- **Kept between launches** by the store; the core owns the tabs as it owns the panels (plan
  [002](../plans/002-base-architecture/00-design.md), decision 1).
- Open: whether a [quick view](./quick-view-in-the-other-panel.md) or a [search](./search.md)'s results are tabs too;
  how the text-mode theme draws them.
