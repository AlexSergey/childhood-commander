# 003/03 — The window and the panels

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, app, docs

The two-panel window in the modern kit: the overlay title bar with its drag strip, the virtual list with its column
headers over any number of entries, the path as clickable folders, the zone tabs with their icons and free space, the
status line, the quiet action bar and the divider between the panels, kept by the store. The core decides what is
listed, its order and the window of rows; the kit only draws. The design: [`../00-design.md`](../00-design.md), "The
window", "Implementation" ("The app", "The UI": the virtual list, `visibleRange`, `useDivider`); decisions 2, 4 and 5;
agent's calls 2, 3, 7, 8, 11, 13 and 14; review focus 3, 4 and 5.

Depends on plan 01 (the entry data, the row window, going up, the divider setting) and plan 02 (the tokens, the
icons, the CSS guard).

## Steps

| #   | Step                                                       | Status      | Consumes                      |
| --- | ---------------------------------------------------------- | ----------- | ----------------------------- |
| 01  | [The window's chrome](./01-window-chrome.md)               | ✔️ done     | 02/01                         |
| 02  | [The visible range](./02-virtual-range.md)                 | ✔️ done     | plan 002                      |
| 03  | [The list](./03-the-list.md)                               | ✔️ done     | 01/01–04, 02/01–04, 03/02     |
| 04  | [The path, the tabs, the status](./04-path-tabs-status.md) | ✔️ done     | 01/03, 02/04, 03/03           |
| 05  | [The divider](./05-divider.md)                             | ✔️ done     | 01/07, 03/01                  |

## Agent's calls (to check)

1. **`visibleRange` lives in `kit/`, not `logic/`**: a theme may import `logic/` only as types (the import
   boundaries of `eslint.config.ts`), and the virtual list is the kit's. `kit/virtual-range.ts` is pure arithmetic
   every kit may share, as the design's "Implementation" writes it.
2. **One sizer, one shifted block**: the list is a scroller holding a block `total × ROW_HEIGHT` tall and, inside it,
   the drawn rows in normal flow shifted by `first × ROW_HEIGHT` through the `style` prop. No row is positioned on its
   own, so `EntryRow` needs no style. A block over 33 million pixels (1.4 million rows) is past WebKit's limit; such a
   folder is a known issue to write if it is ever met.
3. **The kit asks for rows on every change of the range**, with an overscan of 8 rows each side; the core clamps.
4. **The columns hide by the panel's width** (`@container`): Extension under 520 px, Date under 360 px, Size under
   240 px; Name always (agent's call 14 of the design).
5. **The name keeps its extension in view**: the kit splits a name into a stem that takes the ellipsis and the tail
   `.<extension>` the core gave, which never shrinks.
6. **The path's middle collapses by measure**: the kit measures each folder's width and keeps the zone, a `…` and as
   many last folders as fit; the `…` names the full path in its `title`.
7. **The divider is read from `CoreState.settings`** (loaded once after `hello`, step 01/07) and written with
   `update_setting` on release only; its bounds come from the setting's kind, so 20 % and 80 % are written once, in
   the core.
8. **An empty folder says so in the list** (`ui.kit.empty`), the status line keeps the core's count; whether a folder
   is empty is the logic's (`PanelModel.empty`), not the kit's.

## Conclusions

Built as designed in 5 steps, with three review fixes (every frame area has its grid place; Enter and Space on a
tab or path button act on it; an unused export dropped).

- **Built**: the overlay title bar (`titleBarStyle: Overlay`, traffic lights at 16, 18, 900 × 600 at least) and the
  40 px drag strip; `kit/virtual-range.ts` and the modern panel as a virtual list with its column headers, the columns
  hiding by the panel's width (`@container`), the name keeping its extension in view; the path collapsing its middle
  by measure, the zone tabs with their icons and space, the status line and the quiet action bar; the divider, dragged
  between 20 % and 80 %, written once on release.
- **Decided**: the agent's calls above were built as written; the grid tracks are whole per mille
  ([`../../../hacks/README.md`](../../../hacks/README.md)).
- **Left for the user's look** ([the global plan](../readme.md), "Conclusions"): the page size (about 16 rows longer
  than the screen, agent's call 3), the window's chrome by hand (the drag strip, the traffic lights' height, zoom, the
  minimum size), the `…` of a collapsed path that is not a button, the scrolling of 100 000 entries measured by hand.
