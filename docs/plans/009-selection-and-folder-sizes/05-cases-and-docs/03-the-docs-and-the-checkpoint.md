# 009/05/03 — The docs and the checkpoint

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** docs

The checkpoint of the global plan. Every doc the design lists is read against what was built and completed where a step
left it short; the steps' and the plans' statuses are set; the full pre-push checks and both e2e runs pass on the
branch's last commit. The plans' and the global plan's "Conclusions" are left for the controller (written after the
reviews and the user's look). No code changes here unless a check finds a defect, which is fixed in its own commit
before this one. The design: [`../00-design.md`](../00-design.md), "Implementation" ("Docs changed by the plan");
"Acceptance" of [the global plan](../readme.md).

## Consumes

Every step of 009, 01/01 to 05/02: everything built and the docs each step changed.

## Files

- `docs/architecture/README.md` — checked and completed:
  - "Layers": `Ports { zones, clock, operations, settings, programs, selection_list, keyboard, content, recent }`;
    `Clock::millis` (whole seconds' clock with milliseconds for the throttles; the fake gives them exactly);
    `ContentSource` (`read_head`, one adapter of the local disk, `LocalContent`, `O_NOFOLLOW`); `RecentStore`.
  - "Crates": `commander-store` names `FileRecentStore` (`recent.json`), `commander-system` names `LocalContent`.
  - "The panels": the selection (`select` and its requests, Space and its two settings, Restore's kept names, the
    parent row never selected); the sizes (`SizeView`: bytes, unknown, counting, counted with `partial`; the walk
    through the zone's `FolderSource`, an explicit stack, a link counted as itself and never followed, an unreadable
    folder counted and partial; one worker per request, published at most every 100 ms; cancelled by a re-read,
    another folder, `cancel_sizing` and shutdown; a folder's known size reaches `EntryRef.size`); the counts in the
    status line (`core.panel.counting`, `core.panel.counted`); the status line with a selection
    (`core.panel.summary.sized`, `.at-least`); compare (`compare_listings`, the session's options); load (1 MiB,
    UTF-8, `match_list`); the breakdown (one at a time, `Snapshot.breakdown`, `BreakdownChanged`, 500 lines and the
    rest summed, Back without a walk).
  - "Modules and operations": `WriteText` and `MoveToNewFolder` (their checks, the executor's conflict question for a
    list, the name question that confirms a move into a new folder); the engine's own request (`Requester::Engine`);
    what an operation leaves selected (01/03).
  - "Events and commands": thirty-six commands (`select`, `size_folders`, `cancel_sizing`, `count_entries`,
    `compare_panels`, `save_selection`, `load_selection`, `breakdown`; no `toggle_select`); `BreakdownChanged`; the
    refusal `unknown-line`.
  - "The keymap": twenty-four kinds of `KeyCommand`; the selection's keys of both presets, ⌥⇧Enter, Escape (cancel
    sizing); ⌘A outside and inside a field (C2).
  - "Questions": the engine's own questions besides the mask dialog (the compare form, the save form), each applied
    under the lock only to the folders it was asked about; a text field's `suggestions`.
  - "The app's data folder and settings": `recent.json`.
  - "UI": the size cell's words (`size-text.ts`), the breakdown view (`use-breakdown.ts`, the kits' `Breakdown`, the
    keymap paused while it is open), the suggestions under a text field.
- `docs/architecture/modules.md` — `file-operations`: nine actions (`move-to-new-folder`, `Applies::Selection`, File 3,
  4, the contexts Entry and Selection, its proposal).
- `docs/restrictions/deletion-safety.md` — "Overwrite is asked, never assumed": a saved list replaces a file only after
  the conflict question, through the single deletion point as the copy's replace does; "Never follow a link out": a
  sizing, a count and the breakdown never descend through a link (each counted as itself); a list is read with
  `O_NOFOLLOW`.
- `docs/restrictions/privacy.md` — checked: `recent.json` (the masks) in the app's own data folder, on the Mac only; a
  list file is read only on the user's command and never sent.
- `docs/testing.md` — checked: the steps `command` (`panel`, `command`) and the `key` steps of the new chords;
  `End::Settled`; `CORE_FEATURES` (`panels`, `select-by-mask`, `selection`); `select-by-mask.toml` (5 negative, 6
  positive), `selection.toml` (7, 7), `file-operations.toml`'s new move-to-new-folder cases; the file's `hex`;
  `crates/e2e/tests/selection.rs`, `selection.spec.ts`, `breakdown.spec.ts`.
- `docs/plans/009-selection-and-folder-sizes/00-design.md` — every change a step made to "Implementation" is there
  (each step changes it first); this step adds none, it lists them for the controller's conclusions.
- `docs/plans/009-selection-and-folder-sizes/{01-selection,02-folder-sizes,03-compare-and-lists,
  04-breakdown-and-new-folder,05-cases-and-docs}/readme.md` — each step's status ✔️ done; each plan's status 🔨 until
  its conclusions are written. `docs/plans/009-selection-and-folder-sizes/readme.md` — the "Plans" list links the five
  plans; its status stays 🔨 in progress.
- `docs/plans/README.md` — 009's row stays 🔨 in progress until the user's look.
- This step's status.

## Produces

The docs as the code is, and the list of the steps' changes to the design's "Implementation" for the controller.

## Tests

None new. The full runs below are the step's proof.

## Checks

- `npm run pre-push` (lint, crate deps, locks, knip, machete, deny, the scripts' tests, coverage at 90 % or more)
- `npm run test:e2e` (`test:e2e:core` and `test:e2e:ui`, every golden and screenshot unchanged)
- `git grep -n "toggle_select\|toggleSelect\|twenty-nine commands\|sixteen kinds" -- docs app crates modules
  ':!docs/plans' ':!docs/postmortem'` is empty
- `git grep -n "a completed run clears the selection and any" -- docs ':!docs/plans'` is empty (01/03's rule replaced
  it)
- `npm run sandbox -- selection`, `npm run sandbox -- select-by-mask` and `npm run sandbox -- file-operations` once:
  each `EXPECTED.md` holds the new cases

## Docs

Every file above.

## Commit

`docs(docs): plan 009 — the docs checked against the selection and the folder sizes`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- Each earlier step updated the docs its change affects (ruling C7); this step checks and completes, never rewrites.
  The counts to find: thirty-six commands (the layer line and "Commands"), twenty-four `KeyCommand` kinds,
  `select-by-mask.toml` 5 and 6, `selection.toml` 7 and 7, `file-operations.toml` 17 and 20.
- The design's "Implementation" was brought in line with rulings C1–C11 by the cross-check (agent's calls 21–30): the
  list for the controller's conclusions starts from those.
