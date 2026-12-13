# An open that fails during the refresh after a run leaves the panel with its old rows

**Status:** open · **Updated:** 2026-12-13

## Symptom

Read in the code, not reproduced. An operation or a program ends, and the panel lists its folder again. Before that
listing is done the user opens another folder, and that open fails. The notice line says why, and the panel keeps the
rows it had before the run: a file that was moved or deleted is still listed, a new one is not. No file is at risk, as
an operation looks at each item again before it acts. The next listing of the folder puts the rows right.

On a disk the listing takes milliseconds. On a phone it can take seconds.

## Cause

`prepare_listing` (`crates/engine/src/listing.rs`) cancels the panel's running listing when another one begins, also the
refresh after a run. When the new open fails, `end_listing` goes back to the old rows (`Panel::abandon`) and lists the
folder again only when a refresh was put off (`Panel::put_off`). Only `prepare_refresh` puts one off, at the end of a
run that finds the user's open already under way. Here the open came after the end of the run, so nothing was put off.

## What was tried

Nothing here: it is older than plan [023](../plans/023-android-devices/readme.md), which fixed the other order alone, an
open that was under way when the run ended.

## Options left

- When the user's open cancels a listing of the kind `Arrival::Refreshed`, put that refresh off as `prepare_refresh`
  does: a failed open then lists the folder again, and an open that arrives drops it.
