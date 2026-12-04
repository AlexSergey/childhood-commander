# Testing

What every part is tested with, and the bars it must pass. Set up by plan
[001](./plans/001-repository-setup/readme.md), ported from the reference project's setup; this page grows with each
plan that adds tests.

Measured on 2026-12-04: 21 Rust tests, Rust line coverage 93.7 %; 2 UI unit tests, 100 % on every metric; 6 Playwright
tests (3 tests in each of 2 browsers); 57 tests of the repository scripts.

## Bars

- **Coverage ≥ 90 %**: lines in the Rust crates (`cargo llvm-cov`, `app/tauri/src/main.rs` excluded); lines, branches,
  functions and statements in the UI (Vitest; `src/main.tsx`, `src/ipc/mock.ts`, `src/test/`, the tests and the
  generated files excluded). The pre-push hook and CI fail under it.
- **Negative cases first, then positive ones**, in separate blocks: what a function must refuse or leave alone (a path
  that climbs out of the root, a file before a folder, a core that does not answer) comes before what it must do.
- **Deterministic**: no wall clock, no network, no real home folder. Every test that touches files runs on a fixture
  tree in its own temporary folder; dates in UI tests are formatted in UTC (`TZ=UTC`); a failing seed proptest records
  (`*.proptest-regressions`) is committed with its test. When a clock, the Trash or an external command is needed, it
  is a port with a fake.
- **Nothing is ever written or deleted outside a temporary folder** in a test. `clippy.toml` disallows the file
  system's delete functions and the home folder lookups everywhere, tests included.

## Kinds of tests

| Kind           | What it proves                                                | Rust core                               | UI                                         |
| -------------- | ------------------------------------------------------------- | --------------------------------------- | ------------------------------------------ |
| Unit           | one function or module                                        | `#[cfg(test)] mod tests`, cargo-nextest | Vitest + Testing Library + happy-dom       |
| Property-based | a rule holds for ANY valid input (the panel's order, for one) | proptest, inside the module's tests     | —                                          |
| Integration    | one crate through its public API, on fixture trees            | the crate's `tests/`                    | —                                          |
| Golden reports | a fixture tree gives exactly the expected report              | `crates/e2e` against `fixtures/golden/` | —                                          |
| IPC bindings   | the TypeScript types of the IPC match the Rust types          | `app/tauri/tests/bindings.rs` (ts-rs)   | —                                          |
| UI e2e         | the user flows of the interface, on a mocked core             | —                                       | Playwright on the Vite build, mocked IPC   |
| Visual         | the screens did not change unnoticed                          | —                                       | Playwright screenshots, ≤ 50 pixels differ |

The full app (WebView + Rust) cannot be driven by WebDriver on macOS (`tauri-driver` supports Linux and Windows only),
so the UI e2e run against the web build with the Tauri IPC mocked, and the core e2e cover the Rust side end to end.

## Where things live

- **Rust unit tests** sit next to the code: `#[cfg(test)] mod tests { mod negative {…} mod positive {…} }`.
  Integration tests go in each crate's `tests/`; their helpers in a `#[cfg(test)]` module, so Clippy treats them as
  test code (`unwrap`, `expect` and printing are allowed there).
- **Property tests**: `crates/core/src/entry.rs` holds that `sort_for_panel` gives the same order whatever the input
  order (proptest).
- **`crates/testing`** (`commander-testing`) — shared test helpers, a dev dependency only:
  - `FixtureTree::build(&[Node::Folder("a"), Node::File("a/b.bin", size)])` builds a tree in a new temporary folder,
    removed when dropped. A file is written sparse, so a large size costs no disk. A path must be relative and made of
    plain names; one that is absolute, empty or climbs out of the root is refused.
  - `tree_report(root)` — a deterministic plain-text listing of a tree, one line per entry (`folder <path>/`,
    `file <path> <size>`, `link <path>`), each folder's entries in the panel's order; links are listed, never
    followed.
- **`crates/e2e`** (`commander-e2e`) — the core's end-to-end and golden tests, a crate with tests only.
  `tests/smoke.rs` proves the harness: a fixture tree is built and its report matches `fixtures/golden/smoke.txt`.
- **`fixtures/golden/`** — the expected reports.
- **`app/tauri/tests/bindings.rs`** — every type the IPC carries is rendered by ts-rs and compared byte for byte with
  `app/ui/src/ipc/bindings.generated.ts`.
- **UI unit tests**: `*.test.ts(x)` next to the component (`src/app.test.tsx`), set up by `src/test/setup.ts`, which
  clears the DOM and the Tauri mocks after each test. The core is mocked with `mockCore` from `src/ipc/mock.ts`, by
  the command keys of `src/ipc/index.ts` (the only place the Rust command names are spelled, and the only module that
  calls `invoke`); a command without an answer fails, as an unknown command would.
- **UI e2e and visual tests**: `app/ui/e2e/`, configured by `app/ui/playwright.config.ts`. The suite builds the app and
  serves it with `vite preview` under the app's production content security policy, so a breach fails a test. The core
  is mocked by `e2e/core-mock.ts`, which injects `window.__TAURI_INTERNALS__` before the page loads. Two projects:
  `webkit` (the reference engine: the app runs in WebKit on macOS) and `chromium`, both at 1200 × 760. Screenshots
  live in `e2e/screenshots/<spec>/<name>-<project>.png`; at most 50 pixels may differ, which absorbs anti-aliasing,
  not a changed word.

## Golden files and generated bindings

A golden file or a generated file is never edited by hand. Its test compares it byte for byte; the environment
variable rewrites it, and the diff is reviewed before it is committed, like code.

| What               | Rewritten by                                                           |
| ------------------ | ---------------------------------------------------------------------- |
| `fixtures/golden/` | `UPDATE_GOLDEN=1 npm run test:e2e:core`                                |
| IPC bindings       | `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` |
| Screenshots        | `npm run test:e2e:update --workspace app/ui`; look at every new image  |

Prettier and ESLint skip `*.generated.ts`, so the file stays exactly what ts-rs writes. CI runs the UI e2e with
`--ignore-snapshots`: the runner's macOS draws text a few pixels differently from the Mac the baselines were taken on,
so screenshots are compared only on the developer's Mac.

## Runners and reports

- Rust tests run with cargo-nextest (`.config/nextest.toml`): a test slower than 10 s is reported; the `ci` profile
  runs every test, never retries, and writes a JUnit report.
- Coverage reports go to `coverage/rust/lcov.info` and `coverage/ui/`; CI keeps them, with the JUnit report, as an
  artifact.
- The Playwright report goes to `playwright-report/`, its traces to `test-results/ui/`; CI keeps them when a run fails.

## Commands

| Command                        | Runs                                                                         |
| ------------------------------ | ---------------------------------------------------------------------------- |
| `npm test`                     | Rust tests, UI unit tests, the repository scripts' tests                     |
| `npm run test:rust`            | `cargo nextest run --workspace --locked`                                     |
| `npm run test:ui`              | `vitest run` in `app/ui`                                                     |
| `npm run test:scripts`         | `node --test scripts/*.test.ts`                                              |
| `npm run test:cov`             | Rust and UI tests with coverage and the 90 % floors (reports in `coverage/`) |
| `npm run test:e2e`             | `crates/e2e` and the Playwright suite                                        |
| `npm run test:e2e:core`        | `cargo nextest run -p commander-e2e --locked`                                |
| `npm run test:e2e:ui`          | Playwright (needs `npx playwright install webkit chromium` once)             |
| `cargo nextest run -p <crate>` | one crate                                                                    |

Not set up yet: benches, performance specs, accessibility specs, sandboxes and the UI gallery
([`deferred/`](./deferred/)).
