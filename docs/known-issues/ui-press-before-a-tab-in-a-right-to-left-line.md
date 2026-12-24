# A press at the start of a right-to-left line may fall after its first spaces

**Status:** open · **Updated:** 2026-12-24

## Symptom

In the viewer's text, in a right-to-left line that begins with one to three spaces and a tab, a press at its very start
puts the selection after the spaces, not before them. What is copied lacks those spaces. Seen in WebKit.

## Cause

WebKit answers a place in the text for the point pressed, and for such a line its answer is the column after the spaces.

## What was tried

The other lines with tabs were made right by the rows' own measure; for this one the answer of WebKit stands.

## Options left

- Select the line by the keys (Home, then Shift and the arrows), or from the end to the start.
- Measure the first columns of such a line by ranges, as is done where WebKit gives no place.
