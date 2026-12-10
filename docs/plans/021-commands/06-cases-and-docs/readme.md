# 021/06 — Sandboxes, end to end and the docs

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** sandbox, e2e, app, ui, docs

The plan's closing: the case files `hotkeys.toml` and `commands.toml` completed to the design's list, negatives first,
with their goldens and their checklists; the flows end to end that no earlier step played (one keymap across the key,
the menu, the button and the palette; F9, F10 and the Mac preset in the UI) and the screens not yet taken; the docs
the design lists, the plan's conclusions and `npm run pre-push`. The design: [`../00-design.md`](../00-design.md),
"Testing", "Implementation" ("The sandbox cases", "End to end", "Docs changed by the plan"); the acceptance of
[`../readme.md`](../readme.md).

**Depends on:** every step of plans 01–05.

## Steps

| #   | Step                                    | Status      | Consumes                                  |
| --- | --------------------------------------- | ----------- | ----------------------------------------- |
| 01  | [The cases](./01-the-cases.md)          | ✅ approved | 01/04, 01/06, 04/02–04/04                 |
| 02  | [End to end](./02-end-to-end.md)        | ✅ approved | 01/06, 02/02–02/05, 03/01, 04/05, 05/01–05/04 |
| 03  | [The docs](./03-the-docs.md)            | ✅ approved | every step                                |

The steps run in the order of the table: 01 checks `hotkeys.toml` (complete since 01/06) and completes
`commands.toml`; 02 adds tests only; 03 writes no code.

## Agent's calls (to check)

None beyond the design's.

## Conclusions

Built in three steps. The case files `hotkeys.toml` and `commands.toml` pass in the sandbox, negatives first, and the
commands cases run their own `#!/bin/sh` scripts inside the sandbox's `home` through `SystemPrograms`; the e2e tests
prove one keymap across the menu, the buttons and the palette; module-backed tests live in `crates/e2e`. The docs
describe what was built. Hand check pending: 06, `npm run dev:sandbox -- commands`.
