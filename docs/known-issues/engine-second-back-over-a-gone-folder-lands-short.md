# Two quick Backs over a folder that is gone go back one folder too few

**Status:** open · **Updated:** 2026-12-21

## Symptom

`⌘[` pressed twice at once, before the first folder is listed: when the second folder back is gone, the panel lands in
the first one, not in the one behind the gone. Nothing is lost: another `⌘[` goes there. Forward does the same.

## Cause

A folder is known gone only when its listing fails. `history::missed` (`crates/engine/src/navigation/history.rs`) then
puts the history back as it was at the first press, forgets the gone folder and takes the next one as one press from the
folder shown: the first press is no longer counted.

## What was tried

Before, the presses were undone one by one, which lost folders of the history when another open came between. The whole
history is kept at the first press since (step 02/01 of plan 010), and this case was left as it loses nothing.

## Options left

- Keep the target of the press before beside the copy, and count the next one from it.
