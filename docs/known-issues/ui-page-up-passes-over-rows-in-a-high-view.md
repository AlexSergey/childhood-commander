# Page Up may pass over a few rows in a view higher than its window

**Status:** open · **Updated:** 2026-12-24

## Symptom

In a view that is higher than the rows it holds, with long and short lines mixed, a press of Page Up can pass over up to
8 rows that were never on the screen. Seen with lines of 16 KiB and of 200 bytes, the wrap off, 72 to 90 rows in view:
17 rows of 1 200 in one walk, 11 in another. It takes a view over about 1 150 px. Page Down missed none there; with rows
of several lines in such a view it may. The wheel and the arrow keys pass over nothing.

The same may happen with the wrap on in a text with many characters that have no width: such rows take little height, so
a view holds more of them than a window has.

## Cause

A window of rows is cut by its bytes, so it holds fewer rows where they are long. A page key goes by the height of the
rows held now, less a line (`app/ui/src/logic/rows-sheet.ts`, `scroll`). The next window, about the new top row, may
hold fewer rows than that, and ends above the row that was at the top before.

## What was tried

Nothing in code. How many rows the next window holds is known only when it has come, after the key. To go only as far as
the rows already held above would pass over nothing, but a page would then be about half a window everywhere.

## Options left

- Ask for the page above by its last row: the core answers a window that ends with the row now at the top.
- When the window has come and ends above the old top row, scroll down until that row is in sight.
