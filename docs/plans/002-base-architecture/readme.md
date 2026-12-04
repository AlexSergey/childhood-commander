# 002 — Base architecture

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, store, operations,
modules, testing, e2e, app, ui, docs

## Goal

The architecture every feature is built on: a strict separation of the UI and the core, the UI ready for themes that
replace components and not only colours, localization from the start, and every feature in its own module talking to
the core through its contracts — proven end to end on a made-up module. The design:
[`00-design.md`](./00-design.md).

Branch: `feat/002-base-architecture`, squash-merged into `main` once when done
([`../../workflow.md`](../../workflow.md)).

## Plans

| #   | Plan                                                              | Status      | Steps | Depends on | What                                           |
| --- | ----------------------------------------------------------------- | ----------- | ----- | ---------- | ---------------------------------------------- |
| 01  | [Core contracts](./01-core-contracts/readme.md)                   | ✔️ done | 9     | —          | every type, port and contract; the bindings    |
| 02  | [Engine](./02-engine/readme.md)                                   | ✔️ done | 6     | 01         | registry, bus, panels, actions, one operation  |
| 03  | [Store and settings](./03-store-and-settings/readme.md)           | ✔️ done | 4     | 01, 02     | files, `settings.json`, schema, theme, locale  |
| 04  | [Localization](./04-localization/readme.md)                       | ✔️ done | 4     | 01–03      | dictionaries, key checks, `t()`                |
| 05  | [The UI: state, logic and kit](./05-ui-state-logic-kit/readme.md) | ✔️ done | 7     | 01, 04     | state, hooks, `ThemeKit`, modern and test kits |
| 06  | [Demo module, end to end](./06-demo-end-to-end/readme.md)         | ✔️ done | 7     | 01–05      | harness, demo module, system, shell, e2e       |
| 07  | [Guards and docs](./07-guards-and-docs/readme.md)                 | ✔️ done | 4     | 01–06      | crate table, boundaries, template, docs        |

### Order

The plans run one after another, each plan's steps in order: 41 steps, one commit each. Every step names what it
consumes from earlier steps; nothing runs before what it consumes. Two steps never edit the same files at once: if
steps are run in parallel worktrees, only steps of different plans whose "Consumes" are all done may, and
`Cargo.lock` is never merged by hand (on a conflict take either side and regenerate it with
`cargo metadata --format-version 1 > /dev/null`).

The core's contracts are fixed after plan 01: a contract missing in a later step is added to `crates/core` in that
step, named in its "Files" and in its plan's conclusions.

### A step file

Every step has the same sections: **Consumes** (what earlier steps produced), **Files** (exactly what it creates or
changes), **Produces** (the contracts later steps use, written out), **Tests** (names, negative cases first), **Checks**
(the commands that prove it done), **Docs** (what it updates in the same commit) and **Commit** (the Conventional
Commit message). After it is built, a step gains **Notes from the implementation**: every deviation, with its reason.

## Acceptance

- The demo module's action runs from a key press to a view drawn by the modern kit, through the engine, in the app and
  in the e2e tests.
- A test-only second kit draws the same state and sends the same commands.
- Every text on screen comes from a dictionary; a missing English key fails a test.
- A module added from the template builds, registers with one line and passes the module harness.
- `npm run pre-push` passes; the architecture docs describe what was built.

## Conclusions

Built on 2026-12-04, in 41 steps and three cleanups (3a, 9a, 30a), on the branch `feat/002-base-architecture`. Every
acceptance point holds: the demo action runs from F2 to a view drawn by the modern kit in the app and in both e2e
suites; the plain test kit draws the same state and sends the same commands; every text comes from a dictionary and a
missing English key fails a test; a module built from the template registered with one line and passed the harness; `npm
run pre-push` passes.

**Measured**

- At the last step: 475 Rust tests, 96.47 % lines; 178 UI unit tests, 99.73 % lines and 98 % branches; 74 script tests;
  e2e: 7 core tests and 24 Playwright tests (12 in each of two engines). The final review's fixes added a few tests to
  each suite.

**Decided beyond the design**

- `ModuleError::Source(SourceError)`: a module passes a port failure through; the engine words it with the core's texts.
- A typed catalog of the core's keys (`CoreKey`, `catalog!`): only catalog keys can be emitted.
- Shared module checks in the core: `module_texts.rs` (texts, navigation) and `listed.rs` (`check_listed`, what an
  operation may touch), each called by the engine and the module harness.
- An operation acts on the selection when it is not empty, else exactly on the cursor's entry, checked again against the
  panel's current listing.
- Settings keep-aside: a bad value is skipped, and a file that is not fully understood is kept as `settings.broken.json`
  before the first save over it.
- Injected `Paths`: the home, the data folder, `/Volumes` and the startup root are looked up once by the app and given
  to everything else.
- The operations stand-in (`NoOperations`) answers every operation `Unavailable` until plan 005; real operations are not
  wired before plan 006's confirmations ([deletion safety](../../restrictions/deletion-safety.md)).

**Deferred**

- [Showing an operation's outcome in the UI](../../deferred/operation-outcome-in-ui.md) — plan 005.
- [A test that ties the UI's command arguments to the Rust parameters](../../deferred/ipc-argument-names-test.md) —
  before the first two-word parameter.
- [Exact names for entries whose name is not valid UTF-8](../../deferred/non-utf8-names.md) — plan 005 ([known
  issue](../../known-issues/system-non-utf8-names.md)).
- About fifty minors of the step reviews stay with the plans that touch their code (none breaks a rule, safety or
  determinism).
