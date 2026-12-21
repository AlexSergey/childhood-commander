# Go to folder: a corrected text may count from another folder, a link to a file may get no cursor

**Status:** open · **Updated:** 2026-12-21

## Symptom

Two rare cases; neither changes a file.

- While a panel is opening a folder, a relative path is typed in Go to folder and nothing is there. The dialog asked
  again counts from the folder the panel shows, not from the one it was opening, so the corrected text leads elsewhere or
  is not found again.
- A link to a file is typed in another case than its name. Its folder opens, but no row gets the cursor.

## Cause

- The answer replaces the open under way, so when it fails the panel is going nowhere, and `ask_go_to`
  (`crates/engine/src/navigation/go_to.rs`) takes the folder shown.
- `LocalFolderSource::real_path` keeps the typed name of a link to a file, as resolving it would give the target's.

## What was tried

Read in the code by the re-review of plan 010's final fixes, not seen in use.

## Options left

- The way round today: type the whole path, or `~/…`; type the link's name as it is written.
- Pass the first dialog's folder on when it is asked again; read the link's own name from its folder's listing.
