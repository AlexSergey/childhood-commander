# 005/04 — The module, the UI and the cases

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** modules, core, engine, testing,
sandbox, macos, e2e, app, ui, docs

What makes the executor reachable, visible and proved. The module `file-operations` turns the target into one of
eight operations on their default keys (F5, Shift+F5, F6, Shift+F6, F7, Shift+F4, F8 and Delete, Shift+F8 and
Shift+Delete), as data only. The UI draws the running operation (its title, the current item, the items and the
bytes, the time left) and its outcome (the summary, the report's lines, the dry run's note) in every kit. The case
file grows a simulated volume, the permission bits and the locked flag; `file-operations.toml` proves every act on
real files in the sandbox, its goldens recorded by the engine's own commands, and the UI plays the same cases. The
plan ends with the docs, the conclusions and the user's look in a sandbox. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The module `file-operations`", "The app and the UI",
"Dictionary keys": the UI's, "The sandbox cases", "Tests": modules, sandbox, e2e, app, ui, "Docs changed by the
plan"); decisions 1, 4 and 5; agent's calls 1, 2, 18, 19 and 21 of the design; review focus 1–8 and "Acceptance" of
[the global plan](../readme.md).

**Depends on:** plan [03](../03-executor/readme.md) (the composed executor), and through it plans
[01](../01-contracts/readme.md) (`Operation`, `Destination`, `CopyOptions`, `ActionDescriptor.default_keys`,
`ActionView.keys`, `OperationStarted`, `OperationFinished.summary`, `Snapshot.operation`, `OperationView`, the grown
`OperationProgress` and `OperationReport`, the UI's `ipc/` and `state/`, the questions' new bodies) and
[02](../02-macos-and-ports/readme.md) (`FakeVolumes`, `VolumeFacts`, `DestinationLimits::of`, `LocalVolumes`,
`Host.volumes`, `commander_macos::{set_flags, UF_IMMUTABLE, is_locked}`).

## Steps

| #   | Step                                                                   | Status      | Consumes                 |
| --- | ---------------------------------------------------------------------- | ----------- | ------------------------ |
| 01  | [The module `file-operations`](./01-the-module.md)                     | ✔️ done     | plan 01, 03/07           |
| 02  | [Progress and outcome in every kit](./02-progress-and-outcome.md)      | ✔️ done     | 01/03, 01/04             |
| 03  | [The case file grows](./03-the-case-file-grows.md)                     | ✔️ done     | 02/01, 02/03             |
| 04  | [The cases run](./04-the-cases-run.md)                                 | ✔️ done     | 04/01–04/03, plan 03     |
| 05  | [Docs and conclusions](./05-docs-and-conclusions.md)                   | 🔨 in progress | 04/01–04/04, plans 01–03 |

01, 02 and 03 touch no file in common (Rust module and core's `Target`; the UI; the sandbox crate) and may run in
any order after plan 03; 04 needs all three; 05 is the checkpoint and comes last.

## Agent's calls (to check)

1. **The module learns the other panel's folder from `Target.other_folder`**: `Target` holds only the active panel,
   and the module must propose `Into(<other panel's folder>)` (the design's table) without IO. `Target` gains
   `pub other_folder: Location`, set by the engine (`Panel::target` takes it) and by `ModuleHarness` (a new
   `other_folder(path)` builder, the harness's folder by default, as `check_outcomes` already assumes). Not an IPC
   type. If plan 01 adds an equivalent, 04/01 uses it instead (04/01).
2. **The module is registered with its case file, in 04/04, not in 04/01**: the rule test
   `every_registered_module_has_a_case_file` and `every_case_file_has_its_test` fail a registered module without its
   case file and golden, and a golden with operation events needs the operation lines and the UI's playing of them.
   So 04/01 builds and tests the crate unregistered (the app's `Cargo.toml` does not name it yet), and 04/04 registers
   it in every build with `file-operations.toml`, its goldens, the operation lines and the UI's sandbox spec. The
   design's step list ("04: 01 … registered in every build, the `.json` goldens' new actions … 03 … the operation
   lines … 04 `sandbox-cases.ts` and `sandboxes.spec.ts`") is regrouped so; the steps stay five.
3. **The UI-only screenshots and `operations.spec.ts` come with the drawing, in 04/02**: every new screenshot
   (`operation-planning`, `operation-copying`, the five `outcome-*`, `question-copy-refused`, `question-no-trash`,
   `question-name-new-folder`, `question-name-rename`) and `app/ui/e2e/operations.spec.ts` run on the mocked core and
   need nothing of 04/01, 04/03 or 04/04, so the step that draws them proves them; `question-copy` and
   `question-move` were redrawn by plan 01.
4. **The time left reads as one detail line**: `ProgressProps.detail` is the bytes (`ui.operation.bytes`) when the
   progress has a byte total, else the items (`ui.operation.items`); with a time left it becomes
   `ui.operation.time-left` "{amount}, about {time} left" (the first draft's "About {time} left" now takes the amount,
   so the kit draws one line and no string is joined in code). The duration is formatted by a new
   `formatDuration(seconds, locale)` of `i18n/format.ts` (`Intl.NumberFormat` with `style: 'unit'`, `unitDisplay:
   'long'`: seconds under a minute, whole minutes rounded up under an hour, hours and minutes above; Safari 16 has it)
   (04/02).
5. **The outcome stays until the next operation starts or Close**: `useOutcome` keeps the id of the closed outcome in
   React state (UI state only, never sent); a new `lastOutcome` of another operation shows again. `lastOutcome` is
   cleared by the reducer on `operation-started` (plan 01/03's `state/`), so the progress and the outcome never show
   together (04/02).
6. **A locked file and a FIFO in a case are made by the generator**: `FileSpec` gains `locked` (set with
   `commander_macos::set_flags` after the file is written) and the case gains `[[case.fifo]] path` (made with
   `rustix::fs::mknodat`); so the table of `scripts/check-crate-deps.ts` lets `commander-sandbox` depend on
   `commander-macos`, and the sandbox crate gains `rustix`. The runner's `Restore` guard clears the locked flag before
   the temporary folder is removed (04/03, 04/04).
7. **Two cases of the design are proved by the executor's tests, not by a case file**: "the permanent delete keeps a
   folder that gained an item" needs a file made between the confirmation and the act, and "a cancelled copy" inside
   a file needs a cancel at a byte count; a case file has no step for either and the runner plays the engine's
   commands only. The case file proves the cancel at a question (a cancelled delete, Cancel on a conflict question
   after a first item copied: no half file), and `crates/operations/tests/` keeps the two others (03/03, 03/05).
8. **An operation's step ends when its panels are listed again**: a `run` or an `answer` step that ends an operation
   waits for `operation-finished`, then for a `Ready` `panel-changed` of each panel showing a touched folder, before
   the barrier — else the re-listing races the barrier and the golden flickers (04/04).
9. **The checkpoint may run without the user**, as plans 003, 004 and 008 did when the user asked for it (04/05).
10. **A new item's start name is the module's** (the controller's ruling): `start_name(kind, locale, taken)` of the
    core resolves `core.name.new-folder` or `core.name.new-file` in the user's locale and makes it free with
    `free_name` against the folder's names, which the module reads through `cx.folders` (the panel's own port; a
    listing that fails is `ModuleError::Source`); `ModuleContext` gains `locale: &Locale` from the engine. So no
    request ever carries an empty name, and the executor asks with it proposed (04/01).
11. **What only a person can check is said in `EXPECTED.md`**: a volume without a Trash answering `MacTrash` with
    `NSFeatureUnsupportedError` (no test reaches a real one) is marked as checked by hand on such a disk (04/03).

## Conclusions

Steps 01–04 built in 6 commits (steps 02 and 04 with their review's fixes), on `feat/005-first-operations`
(`87d6dc5`, `f9557d3`, `eb63893`, `8e43052`, `857490d`, `f892da2`); step 05 is this record. The plan stays 🔨 in
progress until the user has looked at the operations ([the global plan](../readme.md), "The user's look").

- **Built**: `commander-module-file-operations` with its eight actions on their default keys, data only, the start
  name proposed by `start_name` and `Target.other_folder` (01); the progress and the outcome in every kit
  (`useOperation` with its one detail line and `formatDuration`, `useOutcome`, the kit's `Outcome`, the plain kit's
  too, `operations.spec.ts` and the new screenshots) (02); the case file's `[case.volume]`, `locked`, `[[case.fifo]]`
  and `Expected.mode` and `.locked`, `commander-sandbox` depending on `commander-macos` (03);
  `fixtures/sandboxes/file-operations.toml` (16 negative and 18 positive cases; the final review added a 19th
  positive one), its goldens, the runner's operation
  lines and `End::Operation`, the module registered in every build, `sandboxes.spec.ts` playing every case (04); the
  docs checked, the design and the step texts brought to what was built, `CLAUDE.md`'s repository map, the known issue
  of case clashes without normalisation, the conclusions (05).
- **Decided** (the rulings of the reviews): a dialog is never taller than the window, its content scrolling; a failed
  or refused outcome shows its reason without a click; each report line names its kind in words (four
  `ui.outcome.kind.*` keys), so colour is never the only sign (02); the goldens hold the actions, the keymap and
  `home` once per feature, so a golden stays far under 1 MiB; `EXPECTED.md` clears the locked flag (`chflags nouchg`)
  before its fresh start; case 12 claims only what it proves (a case-only match with an existing entry is a conflict,
  kept on Skip); a step that ended an operation holds its re-listed rows in `listed`; the panels re-listed after an
  operation are those showing a touched folder (04). Agent's call 9: the checkpoint ran without the window; the look
  is the user's.
- **Parked** (review minors, none a breach): action names written as literals in three places of the module; a stray
  import in its tests; `start_name` returns the key text if the dictionary lacks the key; an empty planning bar; a
  test-only summary helper restating the core's rule; kept-in-part lines collapsed in a warning outcome; the FIFO maker
  lacks `--` and lets `mkfifo`'s stderr through; a lock fails inside a mode-000 folder; a duplicate
  `rejects_a_name_max_of_zero`; a kept locked file is not locked again; the runner replaces every sandbox path by
  `/sandbox` before its machine-path check (the doc says so); a copy that lost its modification date cannot be told
  in the UI golden from one that kept it (the copier's tests prove it); the UI's re-listed panel puts its cursor on
  `..`, so the cursor's landing is proved by the core's golden only; the sandbox spec's tall viewport grows with
  `home`.
- **Left for later**: the user's look (the global plan); nothing deferred.
