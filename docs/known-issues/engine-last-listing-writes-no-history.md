# A network volume shown from its last listing is not in the history

**Status:** open · **Updated:** 2026-12-21

## Symptom

The user opens a network volume that does not answer, and the panel shows its last listing in place of the folder ("not
current"). `⌘[` then does not go back to the folder the panel left. A Back or Forward to such a volume may show another
folder than the one the history moved to: the one of the last listing.

## Cause

History is written when the panel lands in a folder by a listing (`Panel::arrive`). A last listing is shown by another
way (`show_last`, `crates/engine/src/listing.rs`), which moves the panel without an arrival.

## What was tried

Found by the review of step 02/01 of plan 010 in the code; not seen in use, and left.

## Options left

- Let `show_last` hand the folder left to `history::arrived` when the open was the user's, and set the history by the
  folder it shows.
