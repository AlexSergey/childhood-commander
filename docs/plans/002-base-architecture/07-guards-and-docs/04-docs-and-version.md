# 002/07/04 — Architecture docs and version 0.1.0

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** docs, repo

The docs describe what plan 002 built, and the workspace becomes 0.1.0; `npm run pre-push` passes on the branch.
The global plan's conclusions are written after this step, when the user has looked at the result
([`../../README.md`](../../README.md), "Design"). The design: [`../00-design.md`](../00-design.md); the acceptance of
plan 002 ("the architecture docs describe what was built").

## Consumes

Everything of plans 01–06 and steps 07/01–07/03.

## Files

- `docs/architecture/README.md` — rewritten for what exists: the layers with the engine, the store, the system
  adapters and the modules; the crate table with each crate's status ("built", "planned": `commander-macos`,
  `commander-operations`) and its API in a line; the zones and the panels' model in the core; events and commands
  (the fourteen commands, the event list, `Refusal`); the dictionaries (one `locales/<locale>.json` per crate with
  texts, the merged dictionary, the UI's own); the UI's folders (`ipc/`, `i18n/`, `state/`, `logic/`, `kit/`,
  `themes/`, `app/`) and their boundaries; the app's data folder and `settings.json`.
- `docs/testing.md` — the measured counts and coverage of the branch's last commit; the fakes, the harness, the
  golden files and the screenshots as built.
- `docs/quality.md` — the guard and ESLint boundaries as built (steps 07/01, 07/02), if a step left anything out.
- `docs/dependencies.md` — checked against `Cargo.lock`, `package-lock.json` and `cargo metadata --locked`: every
  direct dependency's "used by", the count of the lock files' packages, the date.
- `docs/rules.md`, `docs/goal.md` — only if what was built changes a statement in them (none expected).
- `CLAUDE.md` — "Repository map": `modules/` and the crates that now exist (the sentence "`modules/` and the planned
  crates do not exist yet" updated).
- `Cargo.toml` (`[workspace.package] version`), `package.json`, `app/ui/package.json`, `app/tauri/tauri.conf.json` —
  `0.1.0`; `package-lock.json` and `Cargo.lock` regenerated (`npm install --package-lock-only`,
  `cargo metadata --format-version 1 > /dev/null`).
- `app/ui/e2e/` screenshots that show the version, updated and looked at.

## Produces

The branch ready for the user to try and for the conclusions.

## Tests

No new tests; every existing one passes at 0.1.0.

## Checks

- `npm run pre-push` (lint, crate guard, locks, knip, machete, deny, the scripts' tests, coverage ≥ 90 % in Rust and
  the UI)
- `npm run test:e2e` (core and UI)
- `npm run build` (the bundle at 0.1.0)
- The links of every changed doc resolve (`docs/` relative links checked by hand or with a one-off `rg`)

## Docs

The files above.

## Commit

`docs(docs): the architecture as built; version 0.1.0`

## Notes from the implementation

- knip had been failing on unused exports. The re-exports nobody imports were removed from the barrels
  `app/ui/src/i18n/index.ts` and `app/ui/src/logic/index.ts` (their modules still export them to their own users), and
  `ThemeProblem` in `app/ui/src/app/use-theme-kit.ts` is no longer exported. The generated bindings list every IPC
  type of the core, so `knip.json` ignores the unused types of that one file (`ignoreIssues`); the file is not edited.
- The screenshots show the version of the e2e fixtures (`1.0.0`), not the manifests', so version 0.1.0 changes none of
  them; the e2e suites pass as they were.
- Measured counts and coverage are in [`../../../testing.md`](../../../testing.md); Rust lines stood at 96.5 %, so no
  test was added.
