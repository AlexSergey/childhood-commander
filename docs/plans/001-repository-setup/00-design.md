# 001 — Repository setup: design

**Status:** ✅ approved · **Version:** 0.0.1 · **Date:** 2026-12-04 · **Modules:** repo, ci, core, testing, e2e, app,
ui, docs

## Intent

The user's task (translated): "The idea of this project: I loved a classic two-panel file manager on Windows; it was
one of my favourite applications and I miss it badly on the Mac. This app will be my implementation of the ideas and
the best solutions of the file managers built on its idea. A Mac app, macOS only. Stack: the interface in React +
Tauri 2, the core in Rust. The architecture is the same as in my other project, the reference project. The first task:
carry over everything about the project setup, linting, tests and the structure of the `docs` folder from the
reference project, which is the standard for the setup — it is my project and I develop it actively. Write the idea
into the goal."

## Goals

1. Every quality tool of the reference project that does not depend on its product, carried over and working here:
   formatting, static analysis, the repository guards, the git hooks, commit messages, pre-push, CI, locking.
2. A Cargo workspace and a Tauri 2 + React + TypeScript skeleton that builds, runs and is tested, so every check has
   code to check — with no product logic beyond a domain example.
3. The testing architecture: Rust unit, property, integration and golden tests on fixture trees in temporary folders,
   the core's e2e, UI unit tests with a mocked core, UI e2e and visual tests in WebKit and Chromium, coverage floors of
   90 %.
4. The `docs/` structure of the reference project, with the general documents adapted and the product-specific ones
   deferred.

## Non-goals

- Any file manager behaviour: panels, file operations, settings — the base architecture and the product plans.
- The parts of the reference setup that serve its product or its releases (decision 3): they wait in
  [`../../deferred/`](../../deferred/README.md).

## Design

### What is carried over as it is

`.editorconfig`, `.gitattributes`, `.npmrc`, `.nvmrc`, `.prettierrc`, `.taplo.toml`, `.lintstagedrc.cjs`,
`.husky/*`, `rustfmt.toml`, `rust-toolchain.toml`, the workspace lints of `Cargo.toml`, `deny.toml`, the ESLint plugins
and rules, the TypeScript options, the Vite, Vitest and Playwright configurations, the CI's `codeql.yml` and
`advisories.yml`, the setup action, the staged-files guard and the lock check with their tests, the licence files.

### What is adapted

- **Names**: crates `commander-<name>`, the UI package `@childhood-commander/ui`, the app id
  `io.github.alexsergey.childhood-commander` (`.dev` for the development build), the product name "Childhood
  Commander".
- **The crate dependency guard** keeps its checks; its table holds the crates of this architecture
  ([`../../architecture/README.md`](../../architecture/README.md)).
- **`clippy.toml`**: `std::fs`'s deleting functions and the home folder lookups are disallowed; the single deletion
  point comes with the file operations.
- **ESLint**: the UI's import boundary is one rule today (only `src/ipc/` talks to the Tauri API); the reference's
  folder boundaries come with the UI's folders.
- **`ci.yml`**: `lint`, `test`, `e2e` (one job per browser) and `build`, without the checks that were not carried over.
- **Commit scopes**: `app`, `ci`, `core`, `deps`, `docs`, `e2e`, `engine`, `macos`, `modules`, `repo`, `store`,
  `system`, `testing`, `ui`.

### The skeleton

- `commander-core`: `AppInfo` (the IPC example) and `Entry`, `EntryKind`, `sort_for_panel` (a domain example: folders
  first, names case ignored, the exact name breaking a tie) with negative, positive and property tests.
- `commander-testing`: `FixtureTree` (folders and sparse files in a temporary folder; a path outside the root is
  refused) and `tree_report`.
- `commander-e2e`: the smoke test of the harness against `fixtures/golden/smoke.txt`.
- `commander-app`: one command, `app_info`; the IPC types generated with `ts-rs` and checked by a test.
- `app/ui`: one screen with the name and the version from the core; unit tests with a mocked core; e2e and a
  screenshot in WebKit and Chromium.
- A placeholder icon (two panels), generated with `tauri icon`.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-04:

1. **Clean room, with no exception**: the rule is carried over as it is; the product that inspired the idea is not
   named anywhere in the repository, the goal included. Its name stays in chat.
2. **Configs and a minimal skeleton**: a workspace with a core crate, the Tauri shell and a React screen with tests, so
   the lints, the hooks, coverage and CI work from the first commit.
3. **The general parts adapted, the product-specific parts later**: the reference's checks and documents that serve its
   own product or its releases are deferred, one file each in [`../../deferred/`](../../deferred/README.md).
4. **Built right away and written down as plan 001**, on `feat/001-repository-setup`, squash-merged into `main` after
   the user's look.
5. Everything that goes into the repository is in English, the user's words translated; the chat is in the user's
   language.

## Agent's calls (to check)

1. The crate prefix `commander-` (short, and the name's distinctive word) rather than `childhood-commander-`.
2. The app id `io.github.alexsergey.childhood-commander`, on the repository's own address, until the project has a
   domain.
3. The licence of the reference project, MIT OR Apache-2.0, with its MPL-2.0 exception for the five crates Tauri needs.
4. The reference's product rules fitted to a file manager in [`../../rules.md`](../../rules.md) and
   [`../../restrictions/`](../../restrictions/README.md): nothing destructive without the user's action, Trash by
   default, no network, permissive licences, nothing in the background — each to be confirmed.
5. The planned crates (`engine`, `macos`, `system`, `store`, `modules/*`) are named in the architecture and the
   dependency guard before the base architecture plan designs them.
6. The window opens at 1200 × 760 (minimum 900 × 600), with the system's title bar.
