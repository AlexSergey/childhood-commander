# 026/02/02 — Docs and the checkpoint

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** docs

The checkpoint of the global plan. Every doc the design lists is read against what was built and completed where a step
left it short; the steps' statuses are set; the full pre-push checks and both e2e runs pass on the branch's last commit.
The plans' and the global plan's "Conclusions" are left for the controller (written after the reviews and the user's
look). No code changes here unless a check finds a defect, which is fixed in its own commit before this one. The
design: [`../00-design.md`](../00-design.md), "Implementation" ("Docs changed by the plan"); "Acceptance" of
[the global plan](../readme.md).

## Consumes

Steps 01/01–01/04 and 02/01: everything built and the docs each step changed.

## Files

- `docs/architecture/README.md` — checked and completed: "The operation's shapes" (`CopyOptions` is the verify flag),
  the executor's plan and move paragraphs (no mask), "Questions" (the engine's own mask dialog, answered under the
  lock, applied only to the folder asked about), "The keymap" (`+`, `⇧+`, `-`, `⇧-`), "Events and commands"
  (nineteen commands with `select_by_mask`; the selection's status line `core.panel.mask.*`).
- `docs/testing.md` — checked: the two steps, the mask answer's end, `CORE_FEATURES` (`panels`, `select-by-mask`),
  `select-by-mask.toml` (5 negative, 5 positive cases) among the tested features, the `file-operations` case p5.
- `docs/plans/009-selection-and-folder-sizes/00-design.md` — "Masks": one sentence: the `+`/`-` dialog is the
  engine's own question (plan 026: `select_by_mask { panel, mode }` asks, the mask comes back through
  `answer_question`); `ByMask` takes over the applying, and the folders check box and the remembered masks join that
  dialog. "Default keys": `+` and `-` (with and without Shift) are already bound by plan 026.
- `docs/plans/README.md` — 026's row stays 🔨 in progress until the user's look.
- `docs/plans/026-select-by-mask/01-select-by-mask/readme.md`, `02-copy-without-mask/readme.md` — each step's status
  ✔️ done; each plan's status 🔨 until its conclusions are written.
- This step's status.

## Produces

The docs as the code is. A step's change to the design's "Implementation" made while it was built is already in the
design (each step changes it first); this step checks that none is missing and lists them for the controller's
conclusions.

## Tests

None new. The full runs below are the step's proof.

## Checks

- `npm run pre-push` (lint, crate deps, locks, knip, machete, deny, the scripts' tests, coverage at 90 % or more)
- `npm run test:e2e` (`test:e2e:core` and `test:e2e:ui`, every golden and screenshot unchanged)
- `git grep -n "only files matching\|Only files matching\|CopyOptions holds the mask\|under a mask" -- docs ':!docs/plans'
  ':!docs/postmortem'` is empty
- `npm run sandbox -- select-by-mask` and `npm run sandbox -- file-operations` once: `EXPECTED.md` of each holds the
  `+`/`-` lines and the new p5

## Docs

Every file above.

## Commit

`docs(docs): plan 026 — the docs checked against the selection by mask`
