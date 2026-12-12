# 007/02/04 — The docs and the checkpoint

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** docs

The checkpoint of the global plan: the docs are read against what was built, the statuses are set, the full checks pass
on the branch's last commit and the user gets a list of what to try. The conclusions are written by the controller after
the reviews and the user's look; this step leaves the measured numbers in plan 01's. No code changes here unless a check
finds a defect, which is fixed in its own commit before this one. The design: [`../00-design.md`](../00-design.md);
"Acceptance" of [the global plan](../readme.md).

## Consumes

Every step of 007.

## Files

- `docs/architecture/README.md` — checked and completed: "The panels" (the order of names and its departures from
  Finder, the four sorts, the order asked and shown, the worker, sizes while sorted by size), "Events and commands"
  (thirty-eight commands, twenty-six kinds), "The keymap", "Menus", "The app's data folder and settings", "UI".
- `docs/testing.md` — checked: the property tests, the specs, the case file, the runner's end and lines, the two
  measurements run by hand.
- `docs/plans/018-properties-and-columns/00-design.md` — "Columns and sorting": the sort is kept in
  `core.panels.{left,right}-sort`, whose options grow with the columns; a missing value is already last both ways; the
  header's context menu starts there.
- `docs/known-issues/core-case-clash-without-normalisation.md` — "Options left": the order of names reads both forms
  alike by a table of its own (`base_letter`), which is not a normaliser and does not fix this.
- `docs/plans/007-sorting-tabs/` — each step ✔️ done; both plans and the global plan 🔨 in progress until the
  conclusions; `docs/plans/README.md` — 007's row 🔨 in progress.
- `docs/mockups/` — the images of the panels, if its readme asks for them again when the screens change.

## Produces

The docs as the code is, and this checklist in the step's report, for the user (`npm run dev:sandbox -- sorting`):

1. Click Name, Ext, Size and Modified: the first click on Size and Modified puts the largest and the newest first; a
   second click turns the order round; the cursor stays on its entry.
2. Press ⌃⌥⌘1, 2, 5, 6 in each layout: does each sort once, not twice?
3. View: "Folders before files" off and on; the same switch on the settings screen; the check follows.
4. Sort by size, then size every folder (⌥⇧Enter): the folders take their places when the count ends.
5. Sort each panel its own way, quit, start again: each is as it was.
6. A large real folder: the window answers while it sorts.
7. With VoiceOver: a header reads as a column header with its order.
8. In a folder of Russian or accented names, compare the order with Finder's: is any difference in the way?

## Tests

None new. The full runs below are the step's proof.

## Checks

- `npm run pre-push`
- `npm run test:e2e` (every golden and screenshot unchanged)
- `git grep -nE "thirty-six|twenty-four kinds|Only the name exists until plan 007" -- docs app crates modules
':!docs/plans'` is empty
- `npm run sandbox -- sorting`

## Docs

Every file above.

## Commit

`docs(docs): plan 007 — the docs checked against the sorting`
