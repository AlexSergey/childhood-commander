# An open in a panel without rows is not an arrival

**Status:** open · **Updated:** 2026-12-21

## Symptom

A panel without a listing (its folder could not be read, or its first listing is not in yet) takes an open otherwise
than a panel with rows:

- Go to folder with a path that is not there shows the panel failed at that path, in place of the dialog asked again
  with its problem; a file's path fails too, in place of its folder with the cursor on it.
- A Back to a folder that is gone is neither skipped nor forgotten: the panel fails there.
- The first folder that opens is in neither the history nor the recent folders.

It is reached after a start in a folder that may not be read, or by an open quicker than the first listing. Nothing is
lost: the next open works.

## Cause

Over rows the open is kept as pending (`Panel::begin`), and its end is told as an arrival or as a failure of that open.
A panel without rows is made anew at the folder (`prepare_listing`, `crates/engine/src/listing.rs`), and the arrival's
kind is lost with the old panel.

## What was tried

Read in the code by the final review of plan 010, not seen in use. The Back half was known from step 02/01.

## Options left

- The way round today: open the folder again, or go home first.
- Keep the arrival beside the panel made anew, and read it at the end of its listing as over rows.
