# 004/04 — Every case, run

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** testing, e2e, ui, docs

The proof that the case files are the one description of a feature's cases: every case of every case file is
generated into a temporary sandbox, run through the app's own sandbox composition by the engine's commands, and
checked — a negative case leaves the sandbox byte for byte as it was, every expectation holds, nothing outside the
sandbox changes — and its report is compared with a golden file. The rule "every registered module ships a case
file" becomes a test. The same run writes the core's answers to each case as JSON, and the UI's end-to-end tests
play the same cases on the mocked core from it. The plan ends with the docs and the global plan's conclusions. The
design: [`../00-design.md`](../00-design.md), "Autotests and e2e", "Implementation" ("Every case, run", "The UI e2e
from the same cases", "Tests", "Docs changed by the plan"); decision 2 and agent's calls 16, 17 and 22 of the design;
review focus 1–8 and "Acceptance" of [`../readme.md`](../readme.md).

Depends on plan 01 (`CaseFile` with its types, `generate`, the case files `panels` and `demo`), plan 02
(`SandboxRoot`) and plan 03 (the public `compose`, `Paths`, `Host`, `Mode::Sandbox`, `module_ids`).

## Steps

| #   | Step                                                             | Status      | Consumes                 |
| --- | ---------------------------------------------------------------- | ----------- | ------------------------ |
| 01  | [The tree's snapshot and every case run](./01-every-case-run.md) | ✔️ done     | plans 01, 02/01, 03/01   |
| 02  | [Every module ships a case file](./02-the-rule.md)               | ✔️ done     | 04/01, 03/01             |
| 03  | [The UI plays the same cases](./03-the-ui-plays-the-cases.md)    | ✔️ done     | 04/01, 03/02             |
| 04  | [Docs and conclusions](./04-docs-and-conclusions.md)             | ✅ approved | 04/01–04/03, plans 01–03 |

Steps 02 and 03 both edit `crates/e2e/tests/sandboxes.rs`, so they run one after the other; step 04 is the
checkpoint and comes last.

## Agent's calls (to check)

1. **The engine is quiet after a step when a barrier comes back**: the runner waits for the step's own end (an
   opened folder `Ready` or `open-failed`, a module's `module-shows`, `action-failed` or `operation-finished`), then
   activates the active panel again and records every event before that barrier's `active-panel-changed`, which is
   not recorded. An `activate` step's own `active-panel-changed` is recorded; the runner waits for a second one (04/01).
2. **Every case file has its test, checked**: `every_case_file_has_its_test` compares `CaseFile::features` with the
   runner's list of tested features, so a new case file without its test fails (04/01). Beyond the design's list.
3. **The runner's own judgments have negative tests** (`check_expected`, `judge`), so a runner that passes everything
   is caught (04/01). Beyond the design's list.
4. **The event lines gain `active-panel-changed` and `action-failed`** in `tests/lines/mod.rs`; no existing golden
   holds either, so none changes (04/01).
5. **The demo's peek at a file is a module view, not a failure**: the design's sketch of the golden shows
   `action-failed … demo.peek.not-a-folder`, but the demo module answers with a text view
   (`fixtures/golden/demo-peek-file.txt`); the golden follows the code (04/01).
6. **The JSON carries what the mocked screen needs beyond the design's sketch**: each case's `actions` and `keymap`
   from the engine's snapshot (the action bar and the keys need them) and each step's `folder` after it (the
   `panel-changed` events are left out, so the mock needs to know which folder an `open` or a `parent` reached). A
   case whose JSON would hold the temporary folder's path fails, so no golden holds a path of the machine (04/03).
7. **The UI's answers are sequences per command**, and `move_cursor` is answered `null` every time: a click on a row
   sends `move_cursor` before a double-click opens it, so a sequence of cursor answers would drift (04/03).
8. **The JSON goldens are not formatted by Prettier**: `.prettierignore` gains `fixtures/sandboxes/golden/`, as the
   staged-files hook runs `prettier --write` on every `*.json` and would rewrite a file the runner compares byte for
   byte (04/03).
9. **One copy of the e2e helpers and the probe** (rulings R11, R12): 04/01 reuses `tests/browse/probe.rs`'s `Probe`
   and moves `settle`, `wait_for`, `assert_golden` and `GUARD` from `demo.rs` and `browse.rs` into
   `tests/support/mod.rs`, in its own commit, with no golden changed (04/01).
10. **The checkpoint may run without the user**, as plans 003 and 008 did when the user asked for it (04/04).

## Conclusions

Not built yet.

## Conclusions

Steps 01–03 built in 5 commits (step 01 in two, by agent's call 9; step 03 with its review's fix), on
`feat/004-sandbox`; step 04 is this record. The plan stays open until the user has looked at the app
([the global plan](../readme.md), "Conclusions").

- **Built**: `TreeSnapshot` in `commander-testing`; one copy of the e2e tests' wait and golden check in
  `crates/e2e/tests/support/`; `crates/e2e/tests/sandboxes.rs`, which generates every case of every case file into a
  temporary sandbox beside an outside canary, composes the app by `commander_app::compose` in sandbox mode, plays the
  steps through the engine's commands and checks the tree before and after (a negative case leaves it byte for byte,
  every expectation holds, nothing outside changes), with the golden reports `fixtures/sandboxes/golden/panels.txt`
  and `demo.txt`; the rule as tests (`every_case_file_has_its_test`, `every_registered_module_has_a_case_file`); the
  core's answers written as `fixtures/sandboxes/golden/<feature>.json` and played by `app/ui/e2e/sandboxes.spec.ts`
  on the mocked core (7 tests in each browser), with the sizes, the dates, the selection and the commands each step
  sent checked on the screen.
- **Decided**: the demo's peek at a file is a module view, not a failure, and the golden follows the code (agent's
  call 5); the JSON goldens are left alone by Prettier.
- **Parked**: three paths of the runner have no case that drives them yet (an `activate` step, a refused command,
  `parent` at a zone's root): the first case file that uses one is their first test; an unreadable file of at most
  64 KiB makes `TreeSnapshot::take` fail instead of being recorded; two of its tests read a private enum through its
  `Debug` text; `assert!(failure.is_empty())` would pass an error whose text is empty; only the `panels` test checks
  the skip when run as root; the runner's guard against a temporary path in a golden misses the `/private/var` form
  and covers the steps only; the UI's selection checks assume nothing was selected before; `CORE_FEATURES` and the
  list of tested features both name `panels`, two lists to keep in step; `module_ids` of a release build has no
  `demo`, while the e2e runs a debug build.
- **Left for later**: nothing deferred.
