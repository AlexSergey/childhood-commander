# 007 — Sorting by the column tabs

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-06 · **Modules:** core, engine, modules, testing,
sandbox, e2e, app, ui, docs

**Updated:** 2026-12-07 — additions from the feature catalogue. 2026-12-12 — the two plans and their steps; ⌃⌥⌘1, 2, 5
and 6 sort in both layouts, ⌃F3–⌃F6 stay the system's.

## Goal

The column headers of a panel are tabs that sort it by name, extension, size or date, reversed on a second click; the
order is the core's and each panel keeps its own. The design: [`00-design.md`](./00-design.md).

## Plans

Argued in the design's "Implementation" ([`00-design.md`](./00-design.md)); each folder holds its readme and one file
per step.

| #   | Plan                                                       | Status         | Steps | Depends on | What                                                      |
| --- | ---------------------------------------------------------- | -------------- | ----- | ---------- | --------------------------------------------------------- |
| 01  | [`01-the-order`](./01-the-order/readme.md)                 | 🔨 in progress | 4     | —          | names, the four sorts, sorting off the lock, the settings |
| 02  | [`02-the-tabs-and-keys`](./02-the-tabs-and-keys/readme.md) | 🔨 in progress | 4     | 01         | the commands and keys, the headers, the cases, the docs   |

The steps, one commit each, in order:

1. [01/01 Names in order](./01-the-order/01-names-in-order.md) — `name_key`, `sort_for_panel` on it, the measurement.
2. [01/02 The four sorts](./01-the-order/02-the-four-sorts.md) — `SortKey` grown, `Order`, `RowKeys`, the bindings.
3. [01/03 The engine sorts off its lock](./01-the-order/03-the-engine-sorts-off-its-lock.md) — `Engine::sort_by`, the
   sort jobs, listings sorted by their worker.
4. [01/04 The sort remembered, folders mixed](./01-the-order/04-the-sort-remembered-folders-mixed.md) — the three
   settings, the size order after a sizing.
5. [02/01 The commands and the keys](./02-the-tabs-and-keys/01-the-commands-and-the-keys.md) — the one change of the
   IPC's commands, both layouts, the View menu.
6. [02/02 The headers are tabs](./02-the-tabs-and-keys/02-the-headers-are-tabs.md) — both kits, the screenshots.
7. [02/03 The cases](./02-the-tabs-and-keys/03-the-cases.md) — `sorting.toml`, its goldens, the restart.
8. [02/04 The docs and the checkpoint](./02-the-tabs-and-keys/04-the-docs-and-the-checkpoint.md) — the docs checked, the
   full runs, the user's checklist.

## Acceptance

- A click or a key sorts the panel; the cursor stays on its entry.
- Each panel's sort survives a restart.
- Names sort with case ignored and numbers by value; where that departs from Finder is said in the docs.
- With "Folders before files" off, folders and files sort together.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built in eight steps and the reviews' fix commits, on the branch `feat/007-sorting-tabs`. The conclusions are written
after the user's look; the measured numbers are in [plan 01](./01-the-order/readme.md)'s, what changed in the design in
both plans'. Known issue recorded on the way, older than this plan: a double click in the space breakdown may open
another folder while it counts
([`ui-breakdown-double-click-on-moving-lines`](../../known-issues/ui-breakdown-double-click-on-moving-lines.md)).

The user's look: pending. What to try, with `npm run dev:sandbox -- sorting` unless said otherwise:

1. Click Name, Ext, Size and Modified: the first click on Size and Modified puts the largest and the newest first; a
   second click turns the order round; the cursor stays on its entry.
2. Press ⌃⌥⌘1, 2, 5 and 6 in each layout: does each sort once, not twice?
3. View: "Folders before files" off and on; the same switch on the settings screen; the check follows.
4. "Folders before files" chosen in the View menu while the settings file is read-only (quit, set a higher `version` in
   `settings.json` of the app's data folder, start again): a notice says why, nothing changes and the check stays as the
   setting is.
5. The same menu line while a view is open. Over the space breakdown: the breakdown closes, the setting turns over and
   the check follows it. Over the settings screen or a question: nothing happens and the check stays as the setting is.
6. Sort by size, then size every folder (⌥⇧Enter): the folders take their places when the count ends.
7. Sort a long folder by size, size its folders and scroll the list away from the cursor before the count ends: when the
   cursor's row moves, the list jumps back to the cursor. Is that acceptable?
8. Sort each panel its own way, quit, start again: each is as it was.
9. A large real folder: the window answers while it sorts.
10. With VoiceOver: a header reads as a column header with its order.
11. In a folder of Russian or accented names, compare the order with Finder's: is any difference in the way?
12. The accent mark under the sorted header spans its column and is as bright in the inactive panel: as it is, under the
    label only, or muted in the inactive panel?
13. With the app's window in the background, double-click a folder: it opens.
