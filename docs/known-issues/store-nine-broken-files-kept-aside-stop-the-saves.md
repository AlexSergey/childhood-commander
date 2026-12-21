# After nine broken files kept aside, the next broken one stops the saves

**Status:** open · **Updated:** 2026-12-21

## Symptom

When `session.json` is broken and all nine names for a broken one are taken (`session.broken.json`,
`session.broken-2.json` … `-9`), no later session is written, and nothing says so: the panels open at the home folder at
every start, without history. With `favourites.json` and its nine names the list is empty at the start, and every change
of it is refused with "The favourites could not be saved".

Clear history is silent too when its save fails, here or over a file of a newer version: the panels' history is empty
until the app quits, and the file keeps the old one.

## Cause

A broken file is never written over: it is kept aside first, under the first free of nine names (`free_aside`,
`crates/store/src/aside.rs`). With none free the save fails (`FileNavigationStore::save_kept`), and a failed save of the
session is silent by design.

## What was tried

Nothing: it takes nine broken files, each from another start, and none was seen in use. Chosen in plan 010 (agent's
calls 6 and 25) over a loss of the user's own list.

## Options left

- The way round today: remove the old `*.broken*.json` files from the app's data folder.
- Say it in the notice line when the session cannot be saved.
