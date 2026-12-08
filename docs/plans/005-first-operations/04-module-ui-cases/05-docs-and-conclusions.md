# 005/04/05 — Docs and conclusions

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** docs

The checkpoint of the global plan. Every doc the design lists is read against what was built and completed where a
step left it short; the plans' and the global plan's conclusions are written; the full checks run; and the user looks
at the operations in a sandbox (`npm run dev:sandbox -- file-operations`). No code changes here unless a check or the
look finds a defect, which is fixed in its own commit before this one. The design: [`../00-design.md`](../00-design.md),
"Implementation" ("Docs changed by the plan"); "Acceptance" of [the global plan](../readme.md); agent's call 9 of
[the plan](./readme.md).

## Consumes

Plans 01–03 and steps 04/01–04/04: everything built, their conclusions and their notes from the implementation.

## Files

- `docs/architecture/README.md` — the layers (the executor and its three ports), "Crates" (`commander-macos` built,
  `commander-operations` built, `commander-module-file-operations`), "No file operations yet" gone, "Modules and
  operations" (the four phases, the deletion point, the move and the rename), "Events and commands"
  (`OperationStarted`, `summary`, `Snapshot.operation`), "Development builds and sandboxes" (the Trash by mode), "UI"
  (`Outcome`, `useOutcome`): each checked, completed where short; the opening paragraph names plan 005.
- `docs/architecture/modules.md` — `default_keys`, a module that requests an operation, `Target.other_folder`, the
  case file's `volume`, FIFO, `locked`, `mode`: checked.
- `docs/restrictions/deletion-safety.md` — no "review, until the file-operations plan" left; every rule names what
  enforces it now; no "Not covered yet" line that plan 005 covers.
- `docs/restrictions/dependencies.md` — unchanged rules, checked.
- `docs/dependencies.md` — `libc`, `objc2`, `objc2-foundation`, `blake3` with versions, licences and users; the
  tree's package count (`cargo tree --workspace --prefix none | sort -u | wc -l` as the doc counts it).
- `docs/testing.md` — the three fakes, the case file's new fields, the executor's integration tests
  (`crates/operations/tests/`), the counts of tests and cases.
- `docs/quality.md` — the widened ban, the deletion point's guard, `commander-macos` and its `unsafe` paragraph.
- `docs/deferred/README.md` — `non-utf8-names.md` and `operation-outcome-in-ui.md` gone with their rows (checked).
- `docs/known-issues/README.md` — `system-non-utf8-names.md` in `fixed/`, its row moved; the purgeable-space issue
  notes that `commander-macos` exists (checked).
- `docs/hacks/README.md` — "No file operations until plan 005" gone (checked).
- `docs/plans/README.md` — 005's row: status 🔨 until the user's look, then ✔️.
- `docs/plans/009-selection-and-folder-sizes/00-design.md` — only if `NamePattern`'s final names differ from what it
  cites.
- `docs/plans/005-first-operations/readme.md` — the plans' statuses, "Conclusions" (built, decided, parked, left for
  later); `01-contracts/readme.md`, `02-macos-and-ports/readme.md`, `03-executor/readme.md`,
  `04-module-ui-cases/readme.md` — each plan's "Conclusions" and status; this step's status.

## Produces

The global plan's conclusions, in the form of plan 004's:

- **Built**: the operation grown (new file, `Destination`, `CopyOptions`, `NamePattern`), the exact names, the
  progress, the outcome and the report; `commander-macos` and the three ports with their real and fake adapters; the
  single deletion point, its ban and its guard; the executor's four phases for every operation; the module and its
  keys; the progress and the outcome in every kit; `file-operations.toml` with its goldens, played by the engine and by
  the UI.
- **Decided**: the agent's calls of the design and of each plan as built, the controller's rulings, and every change
  a step made to the design's "Implementation" (named with its step).
- **Parked**: what a review or a note found and left, each with its reason.
- **Left for later**: the deferred items this plan created, if any, each with its file in `docs/deferred/`.

## Tests

None new. The full runs below are the step's proof.

## Checks

- `npm run pre-push` (lint, crate deps, locks, knip, machete, deny, the scripts' tests, coverage at 90 % or more)
- `npm run test:e2e` (`test:e2e:core` and `test:e2e:ui`, every golden and screenshot unchanged)
- `cargo check -p commander-app --release` and `npm run build` once (the release composition with `MacTrash`
  compiles; nothing is run against the real disk)
- `npm run dev:sandbox -- file-operations`: the user (or, at the user's word, the agent) follows `EXPECTED.md` —
  F7 makes a folder and the cursor lands on it; F5 copies with its question, progress and outcome; Shift+F6 renames;
  F8 moves to the sandbox's Trash; Shift+F8 asks with Cancel as the default; a conflict offers its answers; a
  runner-only case is skipped by hand as its mark says; the system's Trash on a volume without one is left to a disk
  of that kind, as `EXPECTED.md` says (the conclusions park it until someone has such a disk)
- `git grep -n "until the file-operations plan\|plan 005 wires\|NoOperations\|e2e.destination.label"` is empty
  outside `docs/plans/` and `docs/postmortem/`

## Docs

Every file above. A doc found wrong by the look is fixed here; a behaviour found wrong is fixed in its own commit
first, with its plan's conclusions naming it.

## Commit

`docs(docs): plan 005 — the docs checked and the conclusions`
