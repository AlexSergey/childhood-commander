# 004 — Sandbox mode

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** testing, sandbox, operations,
core, app, ui, scripts, e2e, docs

## Goal

A development build that lives inside a git-ignored sandbox folder built from the features' case files, so nothing
during development can touch the real disk; the same cases drive the autotests and the checks by hand. The design:
[`00-design.md`](./00-design.md).

## Plans

| #   | Plan                                                                     | Status      | Steps | Depends on | What                                                           |
| --- | ------------------------------------------------------------------------ | ----------- | ----- | ---------- | -------------------------------------------------------------- |
| 01  | [Case files and the generator](./01-case-files/readme.md)                | ✔️ done     | 3     | —          | the marker, the case file, the generator, two case files       |
| 02  | [The reach, the dry run and the guard](./02-reach-and-dry-run/readme.md) | ✔️ done     | 4     | 01         | the sandbox root, the reach, the dry run, the Trash, the guard |
| 03  | [Sandbox mode of the app](./03-sandbox-mode/readme.md)                   | ✅ approved | 4     | 01, 02     | modes, identity check, `AppInfo.build`, banner, `dev:sandbox`  |
| 04  | [Every case, run](./04-every-case-run/readme.md)                         | ✅ approved | 4     | 01–03      | the runner, its goldens, the rule, the UI's answers, docs      |

15 steps, one commit each, in the order of the table; each step names what it consumes. Every doc is written by the
step whose change makes it true (its owner, named in the step's "Docs"); 04/04 checks and completes.

## Global constraints

Every step's requirements include these:

- Nothing is removed and nothing is replaced: no `remove_*` (the `clippy.toml` ban stays whole), no `rename` onto an
  existing name, no `create_dir_all` or write on a path that was not checked for links. The generator writes with
  `create_new` and never removes; the sandbox's Trash renames into a free name only. The single deletion point is plan
  005's.
- No operation is executed: `NoOperations` stays behind `GuardedOperations` in every composition; the dry run and the
  sandbox only check, log and refuse.
- A sandbox's reach admits a path only strictly inside `<sandbox>/home`: never `home` itself, `home/.Trash` itself,
  the marker, `EXPECTED.md`, `.commander-data/` or anything else at the sandbox's top level; never through a link,
  and only while the marker is still valid.
- `Reach::RealDisk` exists only under `#[cfg(not(debug_assertions))]`; no debug code, test or helper reaches the real
  disk for a write, and the `COMMANDER_SANDBOX` variable is read only in `#[cfg(debug_assertions)]` code.
- Tests never reach the real home, `/Volumes`, the real data folder or the repository's `sandbox/` and `NO_COMMIT/`:
  every sandbox, log folder and outside canary is a temporary folder; the clock is `FakeClock`, the run id made from
  constants, and the probe a fixed one wherever a report or a golden is written (the app's unit tests keep the
  `SystemProbe` they use today: they assert no zone); no `thread::sleep` and no wall clock in tests (a wait is a
  channel with a timeout).
- A step that changes a contract of the IPC (`OperationReport.dryRun` in 02/04, `AppInfo.build` in 03/02) does the
  whole change in its commit: the core, the engine, the regenerated bindings
  (`UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`), the UI's `ipc/`, `state/`, `logic/`, both
  kits and the e2e fixtures, so every commit builds and its tests pass.
- A golden file is rewritten only by its variable (`UPDATE_GOLDEN=1 npm run test:e2e:core`) and its diff is read
  before the commit; a screenshot only by `npx playwright test --update-snapshots=all` in `app/ui`, every new image
  looked at.
- No `unsafe` code; `commander-macos` is not created. Every new crate root has `#![forbid(unsafe_code)]`,
  `[lints] workspace = true` and the workspace's package fields; typed errors with `thiserror`; no `unwrap`, `expect`,
  `panic!` or printing outside tests but two `#[expect]`-ed output functions: the generator's `print` (`main.rs` of
  `commander-sandbox`) and the app's `tell` (`compose.rs`, the existing print point renamed), which also tells a dry
  run's log that could not be made or stopped. `commander-operations` never prints: a failing log is handed back to the
  composition as a typed `RunLogError`.
- Every text on screen comes from a dictionary: the core's `Text` or a `ui.*` key; components never call `invoke`;
  the banner's text is chosen in `logic/`, never in a kit.
- Logs and reports carry real paths, never a file's contents.
- The reference project is studied for its ideas only and never named in the repository.
- One new dependency only, `toml` 1.2.3 (already in `Cargo.lock`), with its row in `docs/dependencies.md`; a step that
  finds it needs another stops and asks.
- Coverage stays at 90 % or more (Rust lines; UI lines, branches, functions, statements); every commit passes the
  hooks; `npm run pre-push` passes at the end of each plan. Commit messages are Conventional Commits (scopes
  `sandbox`, `operations` and the existing ones) with no AI attribution.

## Review focus

The cases no step's own feature asks for and a person meets first. Each gets its test in the step that builds it.

1. **The marker goes away under a running app**: the developer deletes or edits `.commander-sandbox` while
   `dev:sandbox` runs; the next act is refused with the marker's text, and so is every one after.
2. **Links on the way**: a sandbox folder that is a link, a link inside the sandbox on a path the generator writes, a
   link between the root and an operation's item, a link as the item itself (acted on as itself), a case file's link
   whose target climbs out.
3. **Look-alike paths**: `sandbox/demo-old` next to `sandbox/demo` (a prefix is not "inside"), `/var/…` for
   `/private/var/…`, a path with `..` that lands back inside, the sandbox's root itself, its `home` itself, its
   marker, its `EXPECTED.md`, its data folder, its Trash.
4. **Topping up a sandbox the developer changed**: a file edited, one added, one removed, `EXPECTED.md` out of date —
   nothing edited or added is touched, what is missing comes back, and the output says what was kept.
5. **The wrong folder for the generator**: run outside the repository's root, a non-empty folder without a marker, a
   folder made from another feature, an unknown feature, `all` with one broken case file (nothing is written for it,
   and the binary exits 1).
6. **The release build**: `COMMANDER_SANDBOX` set when a release build starts changes nothing; a debug build started
   without the development config (`cargo run`, `tauri dev` alone) refuses to start and says how to start it.
7. **A dry run on the real disk with odd items**: an item that is gone, one behind a link, one the user may not read,
   a destination folder that is missing — each is a line of the log with its reason, nothing changes, and the report
   says "a dry run".
8. **A `0o000` folder in a sandbox**: the generator sets its mode last, the panel keeps its folder when it is opened,
   the autotest gives the mode back before its temporary folder goes, and `EXPECTED.md` says how to remove it.

## Acceptance

- `npm run dev:sandbox -- <feature>` opens the app inside the sandbox; outside one, a development build writes nothing.
- Every case file is run by an autotest; a registered module without one fails.
- Nothing outside the sandbox changes in any test.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built on 2026-12-07 in 15 steps (21 commits, with the review fixes, and this record) on `feat/004-sandbox`, each
step implemented and reviewed by subagents. The plan stays ✅ approved, not done: the user has not looked at the app
yet (below).

### Built

- **Case files and the generator** (plan [01](./01-case-files/readme.md)): the marker in the core, the crate
  `commander-sandbox` with the case file and its checks, the generator that tops a sandbox up and never removes or
  overwrites, `EXPECTED.md`, `npm run sandbox -- <feature|all>`, the case files `panels` and `demo`.
- **The reach, the dry run and the guard** (plan [02](./02-reach-and-dry-run/readme.md)): the crate
  `commander-operations` with `SandboxRoot`, `Reach`, the dry run and its log, the `Trash` port and
  `GuardedOperations`; `OperationError::Refused` and `OperationReport.dryRun` in the core and the IPC.
- **Sandbox mode of the app** (plan [03](./03-sandbox-mode/readme.md)): the three modes, the public composition, the
  identity check, `AppInfo.build`, the banner in every kit, `npm run dev:sandbox -- <feature|path>`.
- **Every case, run** (plan [04](./04-every-case-run/readme.md)): `TreeSnapshot`, the sandboxes' runner on the app's
  own composition with its golden reports, the rule that every registered module ships a case file, and the UI's
  e2e playing the same cases from the core's answers.
- **At the end**: 817 Rust tests (26 in `commander-e2e`), line coverage 96.9 %; 504 UI unit tests, 99.4 % lines,
  95.2 % branches; 158 Playwright tests (79 in each of WebKit and Chromium); 85 tests of the scripts.
  `npm run pre-push` and `npm run test:e2e` pass.

### Acceptance

- **`npm run dev:sandbox -- <feature>` opens the app inside the sandbox; outside one, a development build writes
  nothing**: `scripts/dev-sandbox.test.ts` (a feature opens `sandbox/<feature>`, a folder needs the marker); the
  composition's tests in `app/tauri/src/compose/tests.rs` (`the_sandbox_composition_starts_both_panels_in_its_home`,
  `a_folder_without_a_marker_is_not_composed_as_a_sandbox`, `a_release_choice_is_refused_by_a_debug_build`,
  `the_dry_run_composition_refuses_to_act_and_logs`) and `app/tauri/src/mode.rs`
  (`a_release_build_ignores_the_sandbox_variable`, `a_debug_build_under_the_release_identifier_is_refused`); the
  guard's tests in `crates/operations/src/guarded/tests.rs` (`a_dry_run_never_calls_the_executor`); `Reach::RealDisk`
  exists only in a release build. The look at the window is pending (below).
- **Every case file is run by an autotest; a registered module without one fails**: `the_panels_cases_hold`,
  `the_demo_cases_hold`, `every_case_file_has_its_test` and `every_registered_module_has_a_case_file` in
  `crates/e2e/tests/sandboxes.rs`; `app/ui/e2e/sandboxes.spec.ts` on the screen.
- **Nothing outside the sandbox changes in any test**: the runner snapshots an outside canary beside every sandbox and
  fails a case that changes it; the generator's, the reach's, the dry run's and the composition's tests run on
  temporary folders only, and no test names the repository's `sandbox/` or `NO_COMMIT/`.
- **`npm run pre-push` passes; the docs describe what was built**: `npm run pre-push` and `npm run test:e2e` passed
  on 2026-12-07 at the last commit before this record; the docs were written by each step that made them true and
  checked by step [04/04](./04-every-case-run/04-docs-and-conclusions.md).

### The user's look

No step ran the app's window; the user looked on 2026-12-07: `npm run sandbox -- demo` and
`npm run dev:sandbox -- demo` showed the sandbox's banner with both panels in its `home`, the dry run's banner showed
outside a sandbox, and the design was found good. Nothing was asked to change; the plan is ✔️ done.

### Decided

- The design's decisions stand ([`00-design.md`](./00-design.md), "Decisions"); the pre-flight rulings R1–R12 were
  folded into the step files before the first step; the agent's calls of the design and of each plan were taken as
  written, with the changes each plan's conclusions name, and wait for the user's confirm.
- Outside the plan: the `serde_json` advisories RUSTSEC-2026-0649 and RUSTSEC-2026-0650 failed `cargo deny` on
  `main` too and were fixed there first (`fix(deps): serde_json 1.0.157 …`); the design's example of a case file,
  which named one path twice, was fixed in the design by step 01/01.
- The rulings of the reviews are in each plan's conclusions: a case-insensitive clash kept on a top-up (01); the
  sandbox's own names compared ignoring case, the marker read by device and inode, a link walk that fails closed, a
  dry run's log that refuses a link anywhere above it (02); no unused data-folder opener (03).
- `docs/architecture/README.md` keeps that the panels of a sandbox may browse the rest of the disk read only: the
  composition keeps the Mac's zones (`/Volumes`, `/`) and the reach refuses every operation outside the sandbox's
  `home`; no test opens a folder outside in sandbox mode.

### Left for later

- Deferred: "Sandbox mode" is done, its file and row removed; the
  [development run record](../../deferred/dev-run-record.md) is trimmed to what is left (the commands, answers and
  events of a run, and the script that reads a run back); "Showing an operation's outcome in the UI" gained the dry
  run's line. The next due rows are plan 005's: exact names for non-UTF-8 entries and the operation's outcome.
- For plan 005: the real Trash needs an exclusive rename, which the sandbox's Trash does not have (plan 02's
  conclusions); the first actions that write make review focus 1 visible by hand.
- Parked minors of the reviews, none a breach, are listed in each plan's conclusions. No hack, known issue or
  deferred item was added: the hack "No file operations until plan 005" was rewritten for the guard.
