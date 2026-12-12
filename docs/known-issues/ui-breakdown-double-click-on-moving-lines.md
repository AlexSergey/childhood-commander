# A double click in the space breakdown may open another folder while it counts

**Status:** open · **Updated:** 2026-12-12

## Symptom

While a folder's breakdown still counts, its lines move. When a line moves between the two clicks of a double click, the
folder that came under the pointer opens, not the one first clicked. Nothing on the disk changes; Back returns.

## Cause

The core orders the lines by size, the largest first, with those still counted after every counted one
(`crates/core/src/breakdown.rs`), and sends the view again as lines are counted. A line opens on the browser's
`dblclick` (`onDoubleClick={open}`, `app/ui/src/themes/modern/breakdown.tsx`; the test-only plain kit does the same),
which goes to the line under the second click, whatever line the first one was on. The keys are not touched: Enter opens
the highlighted line, and the highlight stays on its line when the lines move.

## What was tried

Nothing here: the breakdown is plan [009](../plans/009-selection-and-folder-sizes/readme.md)'s, and the defect was found
by the final review of plan [007](../plans/007-sorting-tabs/readme.md), which fixed the same one in the panels' rows
(`open` in `app/ui/src/logic/use-panel.ts` opens nothing when the first click was seen on another entry).

## Options left

- The panels' rule in `app/ui/src/logic/use-breakdown.ts`: `press` keeps the lines of the last two clicks and the double
  click opens nothing when the first was on another line, in one function shared with `usePanel`, with the e2e test the
  rows have.
