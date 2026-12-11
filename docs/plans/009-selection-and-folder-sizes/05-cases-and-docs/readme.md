# 009/05 — Cases and docs

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** sandbox, e2e, ui, docs

The global plan proved and closed: the case file `selection.toml` lays out every feature of the plan a person can try
in the sandbox, negatives first, and the UI replays the cases it can; the end-to-end tests run the sizing and the
breakdown on real trees and the selection's keys through the UI; every doc the design names is checked against what
was built, and the full checks pass on the branch's last commit. The design: [`../00-design.md`](../00-design.md),
"Implementation" ("The sandbox cases", "End to end", "Docs changed by the plan"); "Safety and testing"; "Acceptance"
of [the global plan](../readme.md); the controller's ruling C2 (⌘A in a field and outside it).

**Depends on:** every earlier plan of 009: 01 (the selection's requests and keys, the mask dialog's box), 02
(`End::Settled`, sizing, counting, the status line's size), 03 (`Step::Command`, compare, load, save), 04 (the
breakdown, move to a new folder).

## Steps

| #   | Step                                                            | Status      | Consumes                     |
| --- | --------------------------------------------------------------- | ----------- | ---------------------------- |
| 01  | [The cases](./01-the-cases.md)                                  | ✔️ done     | 01/04, 01/05, 02/04, 03/02–03/05 |
| 02  | [End to end](./02-end-to-end.md)                                | ✔️ done     | 01/04, 02/02, 02/04, 04/01   |
| 03  | [The docs and the checkpoint](./03-the-docs-and-the-checkpoint.md) | ✔️ done     | every step of 009          |

The steps run in the order of the table, after 04/04: 01 adds the feature `selection` and its goldens (the runner's
steps all exist by then), 02 the end-to-end flows the earlier steps did not cover and the last two screenshots, 03
the docs and the full checks.

## Agent's calls (to check)

1. **A case file can lay out bytes that are not UTF-8**: `FileSpec` gains `hex` (the content as hexadecimal byte
   pairs), since TOML text is always UTF-8 and the negative case "a list that is not UTF-8 is refused" needs such a
   file. One of `text`, `size`, `hex` at most; the error `TextAndSize` becomes `TwoContents`.
2. **The compare case answers with the form's defaults** (the newer file, files only, case ignored): the sandbox sets
   every file's date to its own "now", so ten files of the same text and date differ in nothing and only the eleventh
   is selected.
3. **The copy case that keeps a selection** skips one item on its conflict (01/03's rule: a run with a skipped item
   keeps it selected), so no failure has to be staged on a real disk.
4. **The UI's `selection.spec.ts`** gains only the flows the earlier steps left: ⌘A outside and inside a field (C2),
   keypad `*`, ⇧↓, Restore, the status line's size; Space through a folder is 02/04's, the compare form 03/02's, the
   breakdown has its own spec (04/02). The screenshots left: a counting size cell and the Panels settings section.

## Conclusions

Built in three steps, commits `794f50d..f41e04b` and this step's docs commit. `selection.toml` holds 7 negative and 7
positive cases (a case file's `hex` content for the list that is not UTF-8); the end-to-end tests size and break down
real trees and play the selection's keys through the UI; the docs were checked against the code and completed (the
questions of the engine's own, the size cell, the suggestions, the saved list's conflict, links never followed by the
breakdown, a known issue). A link sized as itself counts the size its folder source lists, 0 B on the local disk (C13).
`npm run pre-push` and `npm run test:e2e` results are in the global plan's conclusions. Hand check pending: `npm run
dev:sandbox -- selection`.
