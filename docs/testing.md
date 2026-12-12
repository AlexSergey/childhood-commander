# Testing

What every part is tested with, and the bars it must pass. Set up by plan
[001](./plans/001-repository-setup/readme.md), ported from the reference project's setup; this page grows with each
plan that adds tests.

Measured on 2026-12-08 at the last commit of plan [005](./plans/005-first-operations/readme.md): 1439 Rust tests (40
of them in `commander-e2e`), Rust line coverage 96.1 %; 662 UI unit tests in 55 files, 99.2 % lines, 94.9 % branches,
100 % functions, 99.2 % statements; 344 Playwright tests (172 tests in each of 2 browsers); 93 tests of the repository
scripts. At the end of plan [006](./plans/006-dialogs/readme.md): 1035 Rust tests, 609 UI unit tests, 238 Playwright
tests, 85 tests of the scripts; at the end of plan [004](./plans/004-sandbox/readme.md): 817 Rust tests, 504 UI unit
tests, 158 Playwright tests, 85 tests of the scripts; at the end of plan
[008](./plans/008-depth-and-settings/readme.md): 625 Rust tests, 494 UI unit tests, 140 Playwright tests, 75 tests of
the scripts; at the end of plan [003](./plans/003-base-ui/readme.md): 603 Rust tests, 375 UI unit tests, 84 Playwright
tests, 75 tests of the scripts; at the end of plan [002](./plans/002-base-architecture/readme.md): 475 Rust tests, 178
UI unit tests, 24 Playwright tests, 74 tests of the scripts.

## Bars

- **Coverage ≥ 90 %**: lines in the Rust crates (`cargo llvm-cov`, `app/tauri/src/main.rs` and
  `crates/sandbox/src/main.rs` excluded); lines, branches, functions and statements in the UI (Vitest;
  `src/main.tsx`, `src/ipc/mock.ts`, `src/test/`, the tests and the generated files excluded). The pre-push hook and
  CI fail under it.
- **Negative cases first, then positive ones**, in separate blocks: what a function must refuse or leave alone (a path
  that climbs out of the root, a file before a folder, a core that does not answer) comes before what it must do.
- **Deterministic**: no wall clock, no network, no real home folder. Every test that touches files runs on a fixture
  tree in its own temporary folder; dates in UI tests are formatted in UTC (`TZ=UTC`); a failing seed proptest records
  (`*.proptest-regressions`) is committed with its test. When a clock, the Trash or an external command is needed, it
  is a port with a fake; the one exception is the sandbox cases, which run the case file's own `#!/bin/sh` scripts
  through `SystemPrograms`, inside the sandbox's `home` and behind `GuardedPrograms`.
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
| Sandbox cases  | every case of every case file holds on the real composition   | `crates/e2e/tests/it/sandboxes.rs`         | `app/ui/e2e/sandboxes.spec.ts`             |

The full app (WebView + Rust) cannot be driven by WebDriver on macOS (`tauri-driver` supports Linux and Windows only),
so the UI e2e run against the web build with the Tauri IPC mocked, and the core e2e cover the Rust side end to end.

## Where things live

- **Rust unit tests** sit next to the code: `#[cfg(test)] mod tests { mod negative {…} mod positive {…} }`.
  Integration tests go in each crate's `tests/`; their helpers in a `#[cfg(test)]` module, so Clippy treats them as
  test code (`unwrap`, `expect` and printing are allowed there).
  A crate's integration tests are one binary, `tests/it/main.rs`, with one module per file and the helpers in its
  `support` module: every file of `tests/` is otherwise its own binary, and linking each of them dominated the rebuild
  after an edit (about 7 s of 9 s for the engine). A new test file is a new module declared in `main.rs`. A crate with
  a single test file (`app/tauri`'s `bindings.rs` and `config.rs` are two with no shared helpers) gains nothing.
- **`crates/engine/tests/it/browsing.rs`** drives the engine through its public API on the fakes of the ports, and the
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
- **`fixtures/sandboxes/`** holds the case files (`<feature>.toml`), their golden reports (`golden/<feature>.txt`)
  and the core's answers the UI plays (`golden/<feature>.json`), see "Sandboxes".
- **Property tests**: `crates/core/src/entry.rs` holds that `sort_for_panel` gives the same order whatever the input
  order (proptest); `crates/core/src/order/tests.rs` holds that different names have different keys and that numbers
  sort as numbers.
- **Measurements** are `#[ignore]`d tests, run by hand in release and never by a hook; they print times on 100 000
  generated entries and assert none: `measures_the_order_of_100_000_names` (`crates/core/src/order/tests.rs`, sorting by
  name) and `measures_the_lock_of_a_100_000_row_sort` (`crates/engine/src/panels/sort_tests.rs`, `Panel::listed` and
  `arrange`, which run under the engine's lock). `cargo nextest run --release -p commander-engine --run-ignored only
  --no-capture measures`; the numbers are in plan [007/01](./plans/007-sorting-tabs/01-the-order/readme.md)'s
  conclusions.
- **`crates/testing`** (`commander-testing`) — shared test helpers, a dev dependency only:
  - `FixtureTree::build(&[Node::Folder("a"), Node::File("a/b.bin", size)])` builds a tree in a new temporary folder,
    removed when dropped. A file is written sparse, so a large size costs no disk. A path must be relative and made of
    plain names; one that is absolute, empty or climbs out of the root is refused.
  - `TreeSnapshot::take(root)` — a tree as it is on disk (each entry's kind, size, mode, modification time, link
    target and, up to 64 KiB, its bytes), never following a link, an unreadable folder recorded as such; `diff` names
    each path that differs, `+`, `-` or `~` first.
  - `tree_report(root)` — a deterministic plain-text listing of a tree, one line per entry (`folder <path>/`,
    `file <path> <size>`, `link <path>`), each folder's entries in the panel's order; links are listed, never
    followed.
  - `FakeClock::at(secs)` — a `Clock` that moves only on `set` and `advance`; `Gate` — opens a held fake, which
    also wakes on a cancel; `wait_until_reached()` waits for the fake to come to it.
  - `FakeFolderSource::new(root, &nodes)` — an in-memory `FolderSource` built from the same `Node`s (pages, links,
    capabilities, `held()`, `disappear()`, a count of listings).
  - `FakeZones` and `startup_disk(root, name)` — an in-memory `Zones` that calls its watcher on `add` and `remove`.
  - `FakeTrash` — a `Trash` that touches no file: it records each item it takes (`trashed()`, in order) and answers
    `/fake-trash/<file name>`; `unavailable_for(items, detail)` makes those items answer `Unavailable` unrecorded.
  - `FakeVolumes` and `apfs_volume(device)` — a `Volumes` that answers the `VolumeFacts` a test names for a path
    prefix (`with(prefix, facts)`, the longest prefix wins, `Unreadable` outside every prefix); `apfs_volume` is an
    ordinary APFS folder (writable, clones, a Trash, 1 TiB free, 255 bytes, 56 file size bits as a real disk reports).
  - `FakeCopier::new(inner)` — a `Copier` that wraps another (tests pass `Arc::new(DiskCopier)`) and records every
    call (`calls()`, `CopierCall` by its first path); `losing(metadata)` drops a kind from `copy_metadata`'s `keep`
    (`Flags`: `copy_flags` does nothing), `corrupting_byte(offset)` inverts a byte of the copied data,
    `failing_at(bytes, error)` writes the first bytes itself and answers the error, `no_clones()` refuses to clone,
    `owned_by(path, uid)` answers a foreign owner for that path.
  - `FakePrograms` — a `Programs` that starts nothing: it records each invocation (`invocations()`) and answers
    code 0, or the end or error given to `answering(end)`; `held()` makes each run wait on a `Gate`, `panicking()`
    makes it panic after it is recorded (a broken adapter).
  - `FixedKeyboard::new(keys)` — a `KeyboardSettings` that answers the function keys the test set (`set(keys)`).
  - `MemorySelectionList` — a `SelectionList` in memory: it keeps the paths of each write (`writes()`, `current()`,
    empty after a `clear`) and answers `MEMORY_SELECTION_LIST`; `failing(error)` refuses every write.
  - `MemorySettingsStore` — a `SettingsStore` in memory: `new()`, `with(settings)`, `failing_load(error)`,
    `failing_save(error)`, and `saved()` for every successful save.
  - `RecordingOperations` — an `Operations` that records what it runs and answers by script (a result, progress
    steps, `held()`); `asking(questions)` asks them through the port after its progress steps and before its gate (the
    first one unanswered ends the run `Cancelled`), and `replies()` returns what they got.
  - `ScriptedQuestions` — a `Questions` that answers by script, each answer checked as the engine checks it, and
    records what was asked (`questions()`, `refused()`).
  - `ModuleHarness::new(&module, source, folder)` — runs a module's action on a fake folder (`cursor`, `select`,
    `setting`, `clock`, `answering(replies)`, then `run(name)`); `HarnessRun::report()` is a stable text of the
    outcomes for golden tests. The action's questions get the `ScriptedReply`s given to `answering`, in order (without
    them every question is `Cancelled`), and `HarnessRun.questions` holds every question it asked.
    `check_module(&module)` asserts the module contract (it calls the core's `ModuleDescriptor::check_texts`, the one
    the registry calls, and adds unused English keys and no actions); `run` itself refuses outcomes the engine would
    refuse (a text outside the module's namespace, a panel sent outside the source's root), by the core's
    `foreign_texts` and `is_inside`, the same functions the engine calls; `run_unchecked` skips that. A listing that
    fails (`.listing_fails(error)`) or a cancelled run (`.cancelled()`) comes back as an `Ok` run whose `result` is
    the module's error.
- **`crates/operations/tests/it/`** — the executor's integration tests on the crate's public API: `make.rs`,
  `delete.rs`, `copy_plan.rs`, `copy.rs`, `conflict.rs`, `transfer.rs` and `rename.rs`, each on a sandbox in a fixture
  tree (`support/mod.rs`: `sandbox`, the executor composed with `FakeTrash`, `FakeCopier` over `DiskCopier` and
  `FakeVolumes` by `fakes`, `run` with a recording sink, `run_cancelling` that cancels at the first progress a test
  names, and `Meanwhile`, a `Questions` that changes the tree when a given question is asked, then answers by
  script; `copying/mod.rs` for the copy's tests). They prove what a case file cannot make: a cancel inside a file or
  the verify, an item added between the confirmation and the act, a source changed meanwhile, a foreign owner; every
  copy and cross-volume move ends by checking that no `.ccpart-` name is left.
- **A test that runs only in a release build**: `the_release_composition_uses_the_mac_trash`
  (`app/tauri/src/compose/trash.rs`, `#[cfg(not(debug_assertions))]`) checks that the release mode composes
  `MacTrash`; it calls no Trash. `npm test` and `npm run pre-push` build in debug and skip it; it runs with
  `cargo nextest run -p commander-app --release`.
- **`crates/e2e`** (`commander-e2e`) — the core's end-to-end and golden tests, a crate with tests only.
  `tests/it/smoke.rs` proves the harness: a fixture tree is built and its report matches `fixtures/golden/smoke.txt`.
  `tests/it/selection.rs` sizes folders and opens the breakdown on real trees: a hard link counted twice, a link never
  followed, an unreadable folder making the size partial, the breakdown's lines largest first, in and back.
  `tests/it/demo.rs` runs the engine with the demo module on the real local folder source over a fixture tree: the events
  from the user's first command on (the cursor, `demo.peek`, `close_view`) are written one per line, entries by name,
  and compared with `fixtures/golden/demo-peek.txt` and `demo-peek-file.txt`. `tests/it/settings.rs` runs the real
  settings file in a temporary data folder: it survives a restart, a newer file stays byte for byte. `tests/it/browse.rs`
  browses real folders: the engine on the real local folder source and the real `LocalZones` over a temporary volumes
  folder with a fake probe; going down and up, the path's ancestors, paging a folder of 1 001 rows, a folder of mode
  `000` refused while the panel stays, the zones listed; compared with `fixtures/golden/browse-down-up.txt`,
  `browse-ancestor.txt`, `browse-window.txt` and `browse-open-failed.txt`. Run with `--no-capture`, it prints the size
  of one `PanelChanged` (8 605 bytes of JSON for 64 rows of 1 001).
- **Key checks** (localization): the core's check of its catalog and dictionaries lives in `commander-core`; the
  UI's is `app/ui/src/i18n/keys.test.ts` — every key of `locales/en.json` is used in the source and every `'ui.…'`
  literal is in it, and each other `locales/*.json` passes `checkTranslation` (`src/test/translations.ts`): known
  keys only, English's placeholders.
- **`fixtures/golden/`** — the expected reports.
- **`app/tauri/tests/bindings.rs`** — every type the IPC carries is rendered by ts-rs and compared byte for byte with
  `app/ui/src/ipc/bindings.generated.ts`.
- **The shell's menu tests** (`app/tauri/src/menu/tests.rs`): the native bar planned without Tauri: the accelerator
  of every preset chord holding ⌘ or ⌃ or on F1–F20, none for a plain, Shift-only or Option chord on a typing key or
  for a key Tauri cannot name, every `SystemItem` planned as a predefined item, a toggle as a check item, Window and
  Help marked, a popup planned as the bar without them, and a change of only `enabled` or `checked` keeping the
  bar's shape.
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
  `navigation` (keys, paging, going up), `mouse` (clicks, a double click whose rows moved between its
  clicks, the path, the tabs, the divider), `settings` (the settings
  screen: opened by the gear and `⌘,`, closed by Back and `Escape`, `Escape` clearing a query first, the focus given
  back, the panels as they were, the keys and `show_rows` held while it is open; the search, its marks and `Enter`; a
  read-only and a broken settings file; the 900 × 600 window) and `screens` (every screen in the new look: the main
  window, its selection, its notice line, every question in each state (`question-*.png`, `question-program` among them)
  and a running operation,
  empty, failed, loading, a folder of 100 000 entries the mock builds from the asked window, long names, the
  narrowest window; and, by computed styles, nothing glowing under increased contrast with the focus ring still
  visible and nothing moving under reduced motion);
  `operations` (on the mocked core, negative cases first: Escape on the transfer question and Enter on the no-Trash
  question send Cancel, a refused outcome shows its reason in a dialog, not the strip, with no key reaching the core;
  then F5's question, progress and outcome, F7's name, the outcome's Close and the dialog closed by OK, Enter and
  Escape);
  `questions` (the dialog by the keyboard alone, negative cases first: Enter on a permanent delete cancels, a letter in
  a field types, ⌘ with a letter answers nothing, a second Enter sends nothing, Tab stays inside, no panel key reaches
  the core; then Enter, Escape, each letter, "for all" and a refused field);
  `keys` (the key editor by the keyboard alone, negative cases first: a taken chord refused under its row, Escape
  stops recording, a modifier alone keeps recording; then a recorded chord bound, remove, reset, the search, the
  function-key notice and `show-keys`);
  `palette` (negative cases first: ⇧⌘P under a question, Enter on a greyed line, Escape, a query that matches
  nothing; then ⇧⌘P, typing that narrows and marks, ↓ and Enter, a core command, Commands › Find a command…);
  `button-bar` (negative cases first: hidden, a greyed button, a button under a question; then View › Show the button
  bar, a click, Enter, a user command's button, arranging with ⇧→);
  `quit` (F10's question: Escape cancels, Quit is the default, Enter answers Quit);
  `context-menu` (negative cases first: a right-click keeps the selection, a disabled item sent disabled, no choice
  runs nothing; then a row's menu at the pointer, a chosen item, ⇧F10 under the cursor's row, the background's menu);
  `user-commands` (the user menu and the commands' editor by the keyboard alone, negative cases first: Escape and
  Enter at the program question run nothing, a command that cannot run here is said in the core's words; then a command
  made on the commands' section, F2's popup, the first run's question and a second run that asks nothing);
  `menu` (F9's popup, an activation of a popup item, the bar set after `hello`, an activation under a question that runs
  nothing, the Mac preset that moves New folder's key in the bar and leaves F7 unbound) and `one-keymap` (F7, the menu
  item, the button and the palette's line send the same `run_action`; a greyed button and a greyed line send nothing);
  `selection.spec.ts` (the selection's keys, ⌘A in the mask field and outside it, the status line's size, the compare
  form), `breakdown.spec.ts` (the breakdown's keys wherever the focus is, its clicks, a menu's command that closes it
  first, and the focus it gives back) and `sorting.spec.ts` (negative cases first: a refused sort leaves the header, no
  sort under a question; then a click and a second click on a header, Enter after a click, Enter and Space on a header
  reached by the keyboard, a held Enter that sorts once, the other panel's header, a column's key, the cursor's row kept
  in view); they share `e2e/open-browse.ts`, the settings fixtures of
  `e2e/fixtures/browse.ts` and the questions of `e2e/fixtures/questions.ts` (`holding()` in `e2e/core-mock.ts` is an
  answer that never comes, so a test sees a question in flight). The WebKit screenshots of
  `screens`, `settings` and `demo` are the release's mockups ([`mockups/`](./mockups/README.md)). Screenshots live in
  `e2e/screenshots/<spec>/<theme>/<name>-<project>.png` (`demo.spec.ts/modern/`); the smoke spec, which draws no theme
  of its own, omits the theme's folder. At most 50 pixels may differ, which absorbs anti-aliasing, not a changed word.

## Sandboxes

A sandbox is a folder of real files made for trying a feature by hand, with a checklist of what to try and what to see.
Development only; the app never depends on it.

- **Case files**: `fixtures/sandboxes/<feature>.toml`, one per feature. Negative cases come first, then positive ones.
  Every path is under `home/`. A case file is read and checked before anything is written: no unknown key, no path that
  climbs out, no link that points out of the sandbox, no feature name that is not kebab-case. The test
  `every_case_file_of_the_repository_is_valid` reads each of them. A file's content is `text`, `size` (written
  sparse) or `hex` (byte pairs such as `ff fe 61 0a`, for bytes that need not be text), one of them at most; with none,
  the file is empty.
- **The sandbox folder**: `sandbox/<feature>/` at the repository's root (git-ignored) holds the marker
  `.commander-sandbox`, `home/` (the folder the app is pointed at), `home/.Trash/`, `EXPECTED.md` (the checklist made
  from the case file) and `.commander-data/`.
- **The generator**: `npm run sandbox -- <feature|all>`, run at the repository's root. It tops up and never removes or
  overwrites: what is already there is kept and listed as `kept`. A fresh start is `rm -rf sandbox/<feature>`, after
  `chmod -R u+rwx sandbox/<feature>` when a case made a `0o000` folder and `chflags -R nouchg sandbox/<feature>` when
  a case locked a file (`EXPECTED.md` ends with the line to run). Its tests run on temporary folders only.
- **Trying a feature by hand**: `npm run dev:sandbox -- <feature>` tops the sandbox up and starts the app inside it;
  follow the sandbox's `EXPECTED.md`. A folder path works too when it holds the marker.
- **Every case, run**: `crates/e2e/tests/it/sandboxes.rs` runs every case of every case file, each in its own temporary
  folder holding the sandbox and an outside canary (`outside/canary.txt`). The case file is generated into it, the app
  is composed by `commander_app::compose` in sandbox mode on the fixed `Probe` of the e2e tests and a `FakeClock`, and
  the steps are played through the engine's commands, each entry found by its name in the panel's rows. After each
  step the runner waits for the step's end, then for a barrier (the active panel activated again): every event before
  it is a line of the report. `TreeSnapshot` (`commander-testing`) records the tree before and after, never following
  a link: a negative case leaves the sandbox byte for byte unchanged, every `after` must hold and nothing outside the
  sandbox may change. A folder of mode `0o000` is given `0o700` back by a guard before the temporary folder goes (a
  mode change, never a removal); run as root, which reads such a folder, the `panels` test is skipped. The report is
  compared with `fixtures/sandboxes/golden/<feature>.txt`, rewritten by `UPDATE_GOLDEN=1 npm run test:e2e:core`, and
  `every_case_file_has_its_test` fails for a case file the runner does not run.
- **The UI plays the same cases**: the same run writes `fixtures/sandboxes/golden/<feature>.json` (compared like the
  report, left alone by Prettier through `.prettierignore`): once for the feature its actions, its keymap and the rows
  of each folder every case listed the same (`home`), then per case the rows of every other folder a panel showed (no
  entry id, no selection) and per step the panel's folder after it, its events but `panel-changed`, and its refusal;
  `sandbox-cases.ts` gives each case the feature's part back. A golden holding a path of the machine outside the
  sandbox fails the case (a path inside it is written `/sandbox`, below). `app/ui/e2e/sandbox-cases.ts`
  reads these files and turns each case into the answers of the mocked core (`inSequence` in `core-mock.ts` answers a
  command by each answer in turn); `app/ui/e2e/sandboxes.spec.ts` plays every case as a person would (a click, a
  double click, `Backspace`, `Space`, the action bar's button) and checks that what the core answered is on the screen.
  One set of cases for the core and the screen, with no TOML reader in Node.
- **A volume, locked files and FIFOs**: `[case.volume]` simulates a volume for every path of the case; each key is
  optional and a key left out takes the sandbox's own volume: `file-system` (`msdos`, `exfat`, `ntfs`, `apfs`, a
  driver's name), `case-sensitive`, `name-max` (1 to 1024), `file-size-bits` (32 to 64), `read-only` and `trash`. The
  runner composes such a case with a `FakeVolumes` answering, for every path under the sandbox, the sandbox's own
  `LocalVolumes` facts with the case's keys laid over them (`volumes_of`; the others run on `LocalVolumes`), and the
  sandbox's own Trash reads the same volumes; a case with a volume is marked in `EXPECTED.md` as proved by the runner
  only, because trying it by hand needs a disk of that kind, and with `trash = false` it asks for the by-hand check
  that the system's Trash refuses the item and the no-Trash question is asked (no test reaches a real volume without a
  Trash). A link is marked there too: check by hand that the Trash takes the link itself, never its target.
  `locked = true` on a `[[case.file]]` sets `uchg` after the file is written, and `EXPECTED.md` says to run
  `chflags nouchg <path>` before removing it; `[[case.fifo]]` makes a FIFO (with `/usr/bin/mkfifo`, never opened). An
  expectation may also say `mode` (the permission bits, up to `0o777`, a link not followed) or `locked` (whether `uchg`
  is set); the runner's guard clears the locked flag of every file the case file locks before the folder modes are
  given back and the temporary folder goes.
- **The `hotkeys` and `commands` cases**: `hotkeys.toml` proves the keys (a key that does nothing, a refused binding, an
  unbound key, a reserved chord, the presets, `reset-keys`); `commands.toml` proves the user commands. A fixture script
  of `commands.toml` is a `[[case.file]]` with `mode = 493` inside the case's `home`, given to `save-command` as
  `{sandbox}/home/<id>/bin/<script>`; it writes only the last component of each path (`write-names.sh`,
  `read-list.sh`), so no temporary path reaches a golden. The UI's replay plays only the `hotkeys` cases made of
  `open`, `cursor`, `key` and `answer` steps; every other `hotkeys` case and every `commands` case is skipped as "a
  step only the core's runner plays" (`save-command`, `run-command`, `bind`, `unbind`, `reset-keys` are core-only; the
  flow on screen is `user-commands.spec.ts`).
- **The `answer` step**: a step may answer the question the previous steps brought up: `do = "answer"`, `answer` (an
  `AnswerKey`'s kebab name, `confirm`, `cancel`, `replace`, ...; any other name is refused when the file is read),
  `for-all` (the "for all" check box) and `values` by field id. The runner types each value by the kind of the field
  the shown question has (a string for a text, a choice or a secret, a bool for a check box; any other shape or an
  unknown field fails the case) and sends it through `Engine::answer_question`. The step ends at the question's
  `question-closed` for Cancel; otherwise at what follows it: the next question, a module's view, an action's failure
  or an operation's end. A refused answer ends at once. The report holds the lines `question-asked` (id, kind, title,
  the fields as `<id>:<kind>`, the answers with the default marked `*`), `question-closed` and a refusal with a line
  per refused field (`refused invalid-fields name=core.field.problem.taken(name=Photos)`). A secret is written
  `<secret>` in the report line (built from the shown question's field kinds, never from the raw map) and in the JSON
  (every secret value of the step is replaced); a golden or report holding a value the case gave a secret field fails
  the case. In the UI the answer is played by the keyboard: each field found by its label, a text typed after its text
  was selected, a choice's option and a switch chosen with `Space`, then `Escape` for Cancel or `Enter` on the default
  answer's button; a refusal leaves the dialog with `aria-invalid` and the problem under each refused field.
- **The key and setting steps**: `do = "key"` (`panel`, `key` as `KeyboardEvent.key` names it, `modifiers`) presses a
  chord on a panel, made active first: the runner looks the chord up in the snapshot's keymap and calls what the UI
  would (`move_cursor`, `open_entry`, `open_parent`, `activate_panel`, `select`, `select_by_mask`, `size_folders`,
  `cancel_sizing`, `count_entries`, `compare_panels`, `save_selection`, `load_selection`, `run_action`); a command
  that is the UI's own calls nothing. A sizing's or a count's step (Space included) ends at `End::Settled`: a `Ready`
  `panel-changed` with no `counting` row and a status that is not `core.panel.counting`; its throttled
  `panel-changed` lines, but the first, are left out of the report. The report line is `key left ⇧F6`, with
  ` unbound` when no binding has the chord and ` ui-only` for a command the UI handles itself. `do = "setting"`
  (`key`, `value`) sets a setting as the settings screen does (`update_setting`). The runner's before and after
  snapshots of the tree leave the app's data folder out, so a setting a case writes is not a change of the tree. The UI
  does not replay a case holding a step only the core's runner plays (`setting`, `bind`, `unbind`, `reset-keys`,
  `save-command` and `run-command`, whose keymap or settings change under the replay's fixed snapshot, and `command`,
  which has no key to press), and `sandboxes.spec.ts` reports it skipped. `hotkeys.toml` proves the presets by their
  keys.
- **The key editor's steps**: `do = "bind"` (`chord` as `{ key = "F5", modifiers = [] }`, `command` a core command's id
  such as `open` or an action's id such as `file-operations.make-folder`), `do = "unbind"` (`chord`) and
  `do = "reset-keys"` (no field) call `edit_keymap` as the key editor does (context `panels`). A refusal is a line as
  any step's (`refused key-taken`); after a bind that succeeded, a chord the module lists as reserved adds the line
  `warning <the English of the warning>`. The changes land in the data folder, which the tree snapshots leave out, and
  the UI does not replay these steps (core only). `hotkeys.toml` binds, frees and resets keys with them.
- **The command step**: `do = "command"` (`panel`, `command`: a core command's id such as `compare-panels`) plays what
  the menu would on that panel, made active first: the runner maps the id through `command_named` and `core_call` and
  calls the core as a key does (an id with a dot is an action: use `run`; an id that is no core command is refused
  when the file is read). The report line is `command left compare-panels`, the checklist says
  `In the left panel, choose “Compare the panels…” from the menu.`, and the UI's replay skips a case that holds one,
  as for `bind` or `setting`: the menu is native.
- **The user command steps**: `do = "save-command"` (`name`, `program`, `args`, `folder`, `output`, `group`) saves a
  user command through `Engine::edit_user_commands` (a second save of a name changes that command; a refusal is a line,
  `refused invalid-fields program=...`) and `do = "run-command"` (`panel`, `name`) runs it through
  `Engine::run_user_command`; it ends in the program question (the next `answer` step answers it) or, with none, in both
  panels listed again, the `program-failed` and `module-shows` events written before them. `{sandbox}/` at the start of
  `program` or a path `folder` stands for the sandbox's root; an argument written `{cursor-path}`, `{cursor-name}`,
  `{selected-paths}`, `{selected-list-file}`, `{active-folder}`, `{other-folder}`, `{other-cursor-path}` or
  `{asked:<prompt>}` is that placeholder, any other text a literal. The report writes the program question's body
  (`program="..." args=<a> | <b> folder="..."`, the sandbox's root as `/sandbox`, a line break as `\n`). The UI does not
  replay these steps (core only). `commands.toml` proves it with the fixture script `write-args.sh`, which writes each
  argument and a `--` line to `args.txt` beside it and prints no path.
- **The mask steps**: `do = "select-by-mask"` and `do = "unselect-by-mask"` (`panel`) ask for a mask. The runner calls
  `Engine::select_by_mask` (add or remove) and the UI presses `+` or `-`. The dialog's answer is an `answer` step that
  ends when its command returns (the selection is published before it does), a Cancel too; a refused answer keeps the
  dialog, so the next `answer` is still the mask dialog's. `select-by-mask.toml`, 5 negative and 6 positive cases,
  each in its own folder and leaving the tree unchanged, proves the selection by the `panel-changed` after the answer
  (`selected=<n>`, `core.panel.mask.matched` or `core.panel.mask.none`); `file-operations.toml`'s case p5 selects by
  mask, then copies: the copy takes only the selected.
- **The selection**: `selection.toml`, 7 negative and 7 positive cases, each in its own folder and proving the keys
  (Space, ⌘A, ⇧⌘A, ⇧⌘I, `*`, ⌃⌘=, ⌃⌘R), the count, the sizing, the compare form and the saved list by the
  `panel-changed` lines (`selected=<n>`, the `core.panel.summary.*`, `core.panel.counted*`, `core.panel.compared*` and
  `core.panel.list.*` statuses). A `command` step on `save-selection` ends, once its form is answered with Save, in the
  operation's question or end, or, when the answer starts no operation (the panel left the folder, nothing is left to
  save, no operation id is left), as soon as the events the answer sent are written; a Cancel ends in the question's
  close (n7 cancels once, then saves). n3 lays out a folder of mode `0o000` and is skipped, as the panels' cases are,
  where root reads it. The UI replays n1, p1, p2, p3 and p4; the others hold a `command` step and are skipped.
- **The sorting**: `sorting.toml`, 6 negative and 8 positive cases, each in its own folder and proving the four sorts,
  their reversing (`..` first, folders before files, equal keys by name, a missing value last), the folders' setting and
  the keys ⌃⌥⌘1, 2, 5 and 6 of both layouts. A `sort-by-*` command or key ends at `End::Sorted`, the next
  `panel-changed` of its panel; the folders' setting (the command `toggle-folders-first`, or an accepted `setting` step
  of `core.panels.folders-first`) ends at the right panel's, the last of the two sorted. After the step's events the
  report holds the order line `    order left .., docs, a.txt`, the names of the panel's rows from the snapshot: for the
  panel of a sort, for both panels (left first) of the folders' setting, and for the panel of a sizing or a count when
  its sort is not the default, so no other feature's golden holds one. A `panel-changed` line ends ` selected=<n>` with
  ` sort=<key>-<direction>` (`Sort::stored`) only when the sort is not the default. Every case holds a `command` or
  a `setting` step, so the UI replays none of them and reports them skipped; `sorting.spec.ts` is the flow on screen.
  The sort is written to the data folder, which the runner leaves out of the tree it compares.
  `crates/e2e/tests/it/sorting.rs` runs the real settings file: a damaged stored sort starts by name and is kept, each
  panel's sort and the mixed folders survive a restart.
- **The operations**: `file-operations.toml` proves every operation of the module `file-operations` on real files, 17
  negative and 20 positive cases, each in its own folder (`home/n<k>/`, `home/p<k>/`), the right panel being the
  destination. A `run` step whose events bring an `operation-started`, and an `answer` step while an operation runs,
  wait for the operation's `operation-finished` (a Cancel on its question ends it too) and then, unless the operation
  changed nothing (refused, or cancelled before its acting phase, as the engine lists nothing again then), for a `Ready`
  `panel-changed` of each panel whose folder the operation touched (both for a copy or a move into the other panel; else
  the acting panel and the other one when it shows the same folder), so the re-listing never races the barrier; the two
  listings race each other, so their lines are written the left panel's first. The operation lines are
  `operation-started id kind title`, `operation-progress id phase items=<done>/<total or ?>` and `operation-finished id
  outcome display summary lines=[<kind>:<text> ..]` with ` reason=<text>` for a failed or refused one: the bytes and the time
  left are left out, so a golden does not depend on the disk's speed, and the throttle runs on the runner's `FakeClock`,
  which never moves, so a run's progress lines are its first, each change of phase and its last. In the JSON a step that
  ended an operation holds `listed`: the folder and rows of each panel listed again, which the UI's mocked core sends
  after the step's events; a destination field holds an absolute path, so the sandbox's path is written `/sandbox`; a
  date an operation wrote by the machine's clock (later than the sandbox's "now") is written as that "now".
  `sandboxes.spec.ts` then checks the outcome's summary in the frame's status, its reason and its lines behind Details
  (or, for an outcome the core shows in a dialog, the dialog titled by the summary with its lines, closed by Enter),
  each question's dialog with the core's fields, and each re-listed panel's rows; an answer the shown question does not
  offer (Resume on a file that is not a prefix) has no button and is not played, the core's refusal being the golden's.
  The spec's viewport is tall enough for every row of `home`.
- **The rule**: every module the app registers (`commander_app::module_ids()`) and every feature of the core with
  behaviour a person can try (`CORE_FEATURES` in `sandboxes.rs`, now `panels`, `select-by-mask`, `selection` and
  `sorting`) has its case file. `missing_case_files` lists the registered modules without one, `unknown_case_files` the
  case files of a feature that is neither a module nor in `CORE_FEATURES`; the test
  `every_registered_module_has_a_case_file` fails for either.

## Golden files and generated bindings

A golden file or a generated file is never edited by hand. Its test compares it byte for byte; the environment
variable rewrites it, and the diff is reviewed before it is committed, like code.

| What                         | Rewritten by                                                           |
| ---------------------------- | ---------------------------------------------------------------------- |
| `fixtures/golden/`           | `UPDATE_GOLDEN=1 npm run test:e2e:core`                                |
| `fixtures/sandboxes/golden/` | `UPDATE_GOLDEN=1 npm run test:e2e:core`                                |
| IPC bindings                 | `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` |
| Screenshots                  | `npm run test:e2e:update --workspace app/ui`; look at every new image  |

`fixtures/golden/menu-bar-classic.json` and `menu-bar-mac.json` are the menu bar of the release build's modules
with each keymap preset (`crates/e2e/tests/it/menu.rs`), which also holds the one-keymap check: the keymap's chord, File's
item, the button's command and the palette's line of one command agree, with a freed chord and a greyed entry action.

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

| Command                                  | Runs                                                                         |
| ---------------------------------------- | ---------------------------------------------------------------------------- |
| `npm test`                               | Rust tests, UI unit tests, the repository scripts' tests                     |
| `npm run test:rust`                      | `cargo nextest run --workspace --locked`                                     |
| `npm run test:ui`                        | `vitest run` in `app/ui`                                                     |
| `npm run test:scripts`                   | `node --test scripts/*.test.ts`                                              |
| `npm run test:cov`                       | Rust and UI tests with coverage and the 90 % floors (reports in `coverage/`) |
| `npm run test:e2e`                       | `crates/e2e` and the Playwright suite                                        |
| `npm run test:e2e:core`                  | `cargo nextest run -p commander-e2e --locked`                                |
| `npm run test:e2e:ui`                    | Playwright (needs `npx playwright install webkit chromium` once)             |
| `npm run sandbox -- <feature\|all>`      | writes `sandbox/<feature>` from its case file                                |
| `npm run dev:sandbox -- <feature\|path>` | the app inside a sandbox                                                     |
| `cargo nextest run -p <crate>`           | one crate                                                                    |

Not set up yet: benches, performance specs, accessibility specs and the UI gallery
([`deferred/`](./deferred/)).
