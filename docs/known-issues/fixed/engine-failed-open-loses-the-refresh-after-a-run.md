# An open that fails during the refresh after a run leaves the panel with its old rows

**Status:** fixed (right after [plan 022, step 03/04](../../plans/022-volumes/03-slow-volumes/04-the-last-listing.md)) ·
**Updated:** 2026-12-14

## Symptom

Found by reading the code, on every disk. An operation or a program ended, and the panel listed its folder again. Before
that listing was done the user opened another folder, and that open failed. The notice line said why, and the panel kept
the rows it had before the run: a file that was moved or deleted was still listed, a new one was not. No file was at
risk, as an operation looks at each item again before it acts. The next listing of the folder put the rows right.

On a disk the listing takes milliseconds. On a phone it can take seconds.

## Cause

`prepare_listing` (`crates/engine/src/listing.rs`) cancels the panel's running listing when another one begins, also the
refresh after a run. When the new open failed, `end_listing` went back to the old rows (`Panel::abandon`) and listed the
folder again only when a refresh was put off (`Panel::put_off`). Only `prepare_refresh` put one off, at the end of a run
that found the user's open already under way. Here the open came after the end of the run, so nothing was put off.

Plan [023](../../plans/023-android-devices/readme.md) had fixed the other order alone, an open that was under way when
the run ended.

## The fix

An open that takes the place of a refresh puts it off (`Panel::begin`, `crates/engine/src/panels.rs`), as the end of a
run does: a failed open lists the folder again, the cursor on the run's item, and an open that arrives drops it. The
cursor no longer lands in the folder opened on an entry that has the name of the run's item.
