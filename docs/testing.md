# Testing

What every part is tested with, and the bars it must pass. Set up by plan
[001](./plans/001-repository-setup/readme.md), ported from the reference project's setup; this page grows with each
plan that adds tests.

Measured on 2026-12-06 at the last commit of plan [008](./plans/008-depth-and-settings/readme.md): 625 Rust tests (17 of
them in `commander-e2e`), Rust line coverage 96.9 % (regions 96.9 %, functions 94.6 %); 494 UI unit tests in 47 files,
99.4 % lines, 95.1 % branches, 100 % functions, 99.5 % statements; 140 Playwright tests (70 tests in each of 2
browsers); 75 tests of the repository scripts. At the end of plan [003](./plans/003-base-ui/readme.md): 603 Rust tests,
375 UI unit tests, 84 Playwright tests, 75 tests of the scripts; at the end of plan
[002](./plans/002-base-architecture/readme.md): 475 Rust tests, 178 UI unit tests, 24 Playwright tests, 74 tests of the
scripts.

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
- **`crates/engine/tests/browsing.rs`** drives the engine through its public API on the fakes of the ports, and the
  shell's tests compose the app from a `Paths` of fixture folders: no test reaches the real home or data folder.
- **`app/ui/src/themes/modern/tokens/`** holds the modern kit's token-use test (`usage.test.ts`: no colour outside
  `primitive.css`, no component reading a primitive, no raw length but the 1 px hairline; every space a step of 4 px,
  `--space-N-5` read as the half step; the type scale and the durations pinned) and its contrast test
  (`contrast.test.ts`: every text pair at 4.5:1, every mark at 3:1, normal and under `prefers-contrast: more`); the
  colour arithmetic is `app/ui/src/test/contrast.ts`, which reads plain colours, angled, positioned and radial
  gradients and layered fills.
- **The CSS guard**, `app/ui/src/test/css-guard.test.ts`, reads every CSS file of `src/` and fails on what the Safari
  16 baseline lacks (`color-mix()`, nesting, `@property`, `@starting-style`, `linear()` easing, an unprefixed
  `backdrop-filter`) and on motion that lays the page out again or transitions `all`; its rules are
  `src/test/css-rules.ts`, the parsing `src/test/css.ts`. Container queries are allowed.
- **Property tests**: `crates/core/src/entry.rs` holds that `sort_for_panel` gives the same order whatever the input
  order (proptest).
- **`crates/testing`** (`commander-testing`) — shared test helpers, a dev dependency only:
  - `FixtureTree::build(&[Node::Folder("a"), Node::File("a/b.bin", size)])` builds a tree in a new temporary folder,
    removed when dropped. A file is written sparse, so a large size costs no disk. A path must be relative and made of
    plain names; one that is absolute, empty or climbs out of the root is refused.
  - `tree_report(root)` — a deterministic plain-text listing of a tree, one line per entry (`folder <path>/`,
    `file <path> <size>`, `link <path>`), each folder's entries in the panel's order; links are listed, never
    followed.
  - `FakeClock::at(secs)` — a `Clock` that moves only on `set` and `advance`; `Gate` — opens a held fake, which
    also wakes on a cancel.
  - `FakeFolderSource::new(root, &nodes)` — an in-memory `FolderSource` built from the same `Node`s (pages, links,
    capabilities, `held()`, `disappear()`, a count of listings).
  - `FakeZones` and `startup_disk(root, name)` — an in-memory `Zones` that calls its watcher on `add` and `remove`.
  - `MemorySettingsStore` — a `SettingsStore` in memory: `new()`, `with(settings)`, `failing_load(error)`,
    `failing_save(error)`, and `saved()` for every successful save.
  - `RecordingOperations` — an `Operations` that records what it runs and answers by script (a result, progress
    steps, `held()`).
  - `ModuleHarness::new(&module, source, folder)` — runs a module's action on a fake folder (`cursor`, `select`,
    `setting`, `clock`, then `run(name)`); `HarnessRun::report()` is a stable text of the outcomes for golden tests.
    `check_module(&module)` asserts the module contract (it calls the core's `ModuleDescriptor::check_texts`, the one
    the registry calls, and adds unused English keys and no actions); `run` itself refuses outcomes the engine would
    refuse (a text outside the module's namespace, a panel sent outside the source's root), by the core's
    `foreign_texts` and `is_inside`, the same functions the engine calls; `run_unchecked` skips that. A listing that
    fails (`.listing_fails(error)`) or a cancelled run (`.cancelled()`) comes back as an `Ok` run whose `result` is
    the module's error.
- **`crates/e2e`** (`commander-e2e`) — the core's end-to-end and golden tests, a crate with tests only.
  `tests/smoke.rs` proves the harness: a fixture tree is built and its report matches `fixtures/golden/smoke.txt`.
  `tests/demo.rs` runs the engine with the demo module on the real local folder source over a fixture tree: the events
  from the user's first command on (the cursor, `demo.peek`, `close_view`) are written one per line, entries by name,
  and compared with `fixtures/golden/demo-peek.txt` and `demo-peek-file.txt`. `tests/settings.rs` runs the real
  settings file in a temporary data folder: it survives a restart, a newer file stays byte for byte. `tests/browse.rs`
  browses real folders: the engine on the real local folder source and the real `LocalZones` over a temporary volumes
  folder with a fake probe; going down and up, the path's ancestors, paging a folder of 1 001 rows, a folder of mode
  `000` refused while the panel stays, the zones listed; compared with `fixtures/golden/browse-down-up.txt`,
  `browse-ancestor.txt`, `browse-window.txt` and `browse-open-failed.txt`. Run with `--no-capture`, it prints the size
  of one `PanelChanged` (8 605 bytes of JSON for 64 rows of 1 001).
- **Key checks** (localization): the core's check of its catalog and dictionaries lives in `commander-core`; the UI's
  is `app/ui/src/i18n/keys.test.ts` — every key of `locales/en.json` is used in the source and every `'ui.…'` literal
  is in it, and each other `locales/*.json` passes `checkTranslation` (`src/test/translations.ts`): known keys only,
  English's placeholders.
- **`fixtures/golden/`** — the expected reports.
- **`app/tauri/tests/bindings.rs`** — every type the IPC carries is rendered by ts-rs and compared byte for byte with
  `app/ui/src/ipc/bindings.generated.ts`.
- **UI unit tests**: `*.test.ts(x)` next to the component (`src/app.test.tsx`), set up by `src/test/setup.ts`, which
  clears the DOM and the Tauri mocks after each test. The core is mocked with `mockCore` from `src/ipc/mock.ts`, by
  the command keys of `src/ipc/index.ts` (the only place the Rust command names are spelled, and the only module that
  calls `invoke`); a command without an answer fails, as an unknown command would.
- **The plain kit and the swap proof**: `app/ui/src/test/plain-kit/index.tsx` is a test-only kit of unstyled elements
  and another layout (never registered as a theme); `app/ui/src/app/kit-swap.test.tsx` mounts the same state with
  each kit of its list and compares the commands they send for the same keys and clicks. A new kit is added to that
  list.
- **UI e2e and visual tests**: `app/ui/e2e/`, configured by `app/ui/playwright.config.ts`. The suite builds the app and
  serves it with `vite preview` under the app's production content security policy, so a breach fails a test. The core
  is mocked by `e2e/core-mock.ts`, which injects `window.__TAURI_INTERNALS__` before the page loads, streams the events
  a scripted answer carries (`answering(answer, events)`) through the subscribed channel, and records the commands in
  `window.__coreCalls`. Two projects:
  `webkit` (the reference engine: the app runs in WebKit on macOS) and `chromium`, both at 1200 × 760, in the time
  zone `UTC` and the locale `en-US`, so the date column is the same on every Mac. The specs: `smoke`, `demo`,
  `navigation` (keys, paging, going up), `mouse` (clicks, the path, the tabs, the divider), `settings` (the settings
  screen: opened by the gear and `⌘,`, closed by Back and `Escape`, `Escape` clearing a query first, the focus given
  back, the panels as they were, the keys and `show_rows` held while it is open; the search, its marks and `Enter`; a
  read-only and a broken settings file; the 900 × 600 window) and `screens` (every screen in the new look: the main
  window, its selection, its notice line, the dialogs and a running operation, empty, failed, loading, a folder of
  100 000 entries the mock builds from the asked window, long names, the narrowest window; and, by computed styles,
  nothing glowing under increased contrast with the focus ring still visible and nothing moving under reduced motion);
  they share `e2e/open-browse.ts` and the settings fixtures of `e2e/fixtures/browse.ts`. The WebKit screenshots of
  `screens`, `settings` and `demo` are the release's mockups ([`mockups/`](./mockups/README.md)). Screenshots live in
  `e2e/screenshots/<spec>/<theme>/<name>-<project>.png` (`demo.spec.ts/modern/`); the smoke spec, which draws no theme
  of its own, omits the theme's folder. At most 50 pixels may differ, which absorbs anti-aliasing, not a changed word.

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
