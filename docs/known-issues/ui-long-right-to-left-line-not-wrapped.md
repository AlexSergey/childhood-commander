# A right-to-left line wider than the viewer begins out of sight when lines are not wrapped

**Status:** open · **Updated:** 2026-12-22

## Symptom

With "Wrap long lines" off, a line in a right-to-left script that is wider than the view shows its end at the left edge.
Its start is at the right, out of sight, until the text is scrolled there (`⌥→` or the bar below). A line that is no
wider than the view is seen whole, at the edge of the others. With the wrap on, the default, every line is right.

## Cause

The rows scroll to one side: they grow to the right from the column of the numbers. A right-to-left line grows to the
left from its start, so the start of a long one can only be at the far end of what is scrolled.

## What was tried

The line aligned to the end of the widest row, as `unicode-bidi: plaintext` does by itself: then short right-to-left
lines were out of sight too. Each line is now as wide as its text (`app/ui/src/themes/modern/text-rows.css`).

## Options left

- Wrap the right-to-left lines alone.
- Begin at the right for a text whose lines are mostly right-to-left, the numbers there too.
