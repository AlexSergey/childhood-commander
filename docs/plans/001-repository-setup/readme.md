# 001 — Repository setup

**Status:** ✔️ done · **Version:** 0.0.1 · **Date:** 2026-12-04 · **Modules:** repo, ci, core, testing, e2e, app,
ui, docs

## Goal

The repository setup of the reference project carried over: a complete quality system for Rust and TypeScript, a
Cargo workspace, a Tauri 2 + React skeleton, the testing architecture and the `docs/` structure — before any product
code is written. The design: [`00-design.md`](./00-design.md).

## Plans

Built in one session on `feat/001-repository-setup`; the parts are small enough that they have no step files.

| #   | Plan                    | Status  | What                                                                              |
| --- | ----------------------- | ------- | --------------------------------------------------------------------------------- |
| 01  | Toolchain and workspace | ✔️ done | root npm tooling, pinned Rust toolchain, Cargo workspace, Tauri + React skeleton  |
| 02  | Linting                 | ✔️ done | Rust lints, the ESLint config, the repository guards                              |
| 03  | Git hooks               | ✔️ done | husky, commitlint, lint-staged, pre-push                                          |
| 04  | Testing architecture    | ✔️ done | fixture trees, golden files, core e2e, UI unit and e2e, generated IPC types       |
| 05  | CI                      | ✔️ done | GitHub Actions on macOS, CodeQL, the weekly advisories                            |
| 06  | Docs                    | ✔️ done | the `docs/` structure, the general documents adapted, the rest deferred           |

## Acceptance

- `npm install` on a clean clone installs the hooks; `npm run lint`, `npm test`, `npm run test:cov`,
  `npm run test:e2e`, `npm run build` and `npm run dev` work.
- `npm run pre-push` passes.
- [`../../quality.md`](../../quality.md) and [`../../testing.md`](../../testing.md) match what was built.
- The user has looked at the result.

## Conclusions

Built 2026-12-04; the user looked at the result and approved the merge the same day.

- **Checked on this machine:** `npm run lint`, `npm run check:crate-deps`, `npm run check:locks`, `npm run knip`,
  `npm run check:machete`, `npm run check:deny`, `npm run check:typos`, `npm run test:scripts`, `npm run test:cov`,
  `npm run test:e2e` and `npm run build` pass; `actionlint` passes on the workflows.
- **Measured:**
  - Tests: 21 Rust (unit, property, integration, golden, the bindings), 2 UI unit, 6 Playwright (WebKit and
    Chromium), 57 for the repository scripts.
  - Coverage: Rust lines 93.7 % (the Tauri `run` entry needs a window and is the only uncovered code), UI 100 % on
    every metric; the floors are 90 %.
  - `npm run build`: an unsigned, ad hoc signed `Childhood Commander.app` of 5.33 MiB.
- **Not checked:** CI on GitHub (nothing is pushed yet); the window opened by `npm run dev` (needs the user's eyes).
