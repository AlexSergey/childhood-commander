# 005/04/04 — The cases run

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** app, e2e, sandbox, ui, docs

The module is registered in every build, and its case file proves every operation on real files: the runner composes
each case with the sandbox's own Trash and, for a case with `[case.volume]`, a `FakeVolumes` answering that volume,
plays the steps through the engine's commands, waits for each operation to end and its panels to be listed again,
and writes the operation's events as lines; `file-operations.toml` holds the negative and positive cases of the
design; the goldens are written and read; the UI plays the same cases on the mocked core, with the progress and the
outcome on screen. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The sandbox cases", "The app
and the UI": `module_ids()`; "Tests": e2e, app); agent's call 19 of the design; agent's calls 2, 6, 7 and 8 of
[the plan](./readme.md); review focus 1–8 and "Acceptance" of [the global plan](../readme.md).

## Consumes

Step 04/01: `FileOperationsModule::new`. Step 04/02: the UI's `Outcome` and grown `Progress` (what the sandbox spec
checks on screen). Step 04/03: `Case.volume` (`VolumeSpec`), `Case.fifos`, `FileSpec.locked`, `Expected.mode`,
`Expected.locked`. Plan 03: the composed executor. Plan 02: `FakeVolumes::with`, `LocalVolumes`, `VolumeFacts`,
`DestinationLimits::of`, `Host.volumes`, `commander_macos::{set_flags, is_locked}`. Plan 01: the events
`OperationStarted`,
`OperationProgress` (with `phase`), `OperationFinished { summary }`, `ReportLine`. Plan 004: the runner
(`crates/e2e/tests/sandboxes/run.rs`: `run_case`, `Player`, `End`, `check_expected`, `judge`, `Restore`),
`tests/lines/mod.rs` (`event_line`, `text_line`), `tests/sandboxes.rs` (`TESTED`, `assert_feature`), the UI's
`e2e/sandbox-cases.ts` and `e2e/sandboxes.spec.ts`.

## Files

- `app/tauri/Cargo.toml` — `commander-module-file-operations = { path = "../../modules/file-operations" }`.
- `app/tauri/src/compose.rs` — `registry()` registers `FileOperationsModule` in every build, then `DemoModule` in a
  debug build; the `#[cfg_attr(not(debug_assertions), expect(unused_mut, …))]` goes (a release build registers one);
  `module_ids`' doc comment follows.
- `app/tauri/src/compose/tests.rs` — `module_ids_list_file_operations` (replaces
  `module_ids_lists_demo_in_a_debug_build`).
- `crates/e2e/tests/sandboxes/run.rs` — the volumes per case, the operation's end, `check_expected`'s `mode` and
  `locked`, `Restore` clearing the locked flag.
- `crates/e2e/tests/lines/mod.rs` — the three operation lines.
- `crates/e2e/tests/sandboxes.rs` — `TESTED` `["demo", "file-operations", "panels"]`; `the_file_operations_cases_hold`;
  the line tests.
- `crates/e2e/Cargo.toml` — `[dev-dependencies]` gain `commander-macos` and `commander-system` if not there
  (`LocalVolumes`, `set_flags`).
- `fixtures/sandboxes/file-operations.toml` (new) — the cases below.
- `fixtures/sandboxes/golden/file-operations.txt`, `file-operations.json` (new); `demo.json`, `panels.json` rewritten
  (their `actions` and `keymap` hold the module's eight actions); `demo.txt`, `panels.txt` only if a line changes —
  all by `UPDATE_GOLDEN=1 npm run test:e2e:core`, each diff read.
- `app/ui/e2e/sandbox-cases.ts`, `app/ui/e2e/sandboxes.spec.ts` — the operation steps played.
- `docs/testing.md`, `docs/architecture/README.md`, `docs/architecture/modules.md` — below.

## Produces

```rust
// crates/e2e/tests/sandboxes/run.rs
/// The volumes of a case: `LocalVolumes`, or a `FakeVolumes` answering, for every path under the sandbox, the
/// sandbox's own `LocalVolumes` facts with the case's `VolumeSpec` laid over them (`limits` rebuilt with
/// `DestinationLimits::of(file_system, name_max, case_sensitive, file_size_bits)`).
pub(crate) fn volumes_of(case: &Case, sandbox: &Path) -> Result<Arc<dyn Volumes>, String>;
// End gains:
/// An operation's end: its `operation-finished`, then a `Ready` `panel-changed` of each panel whose folder the
/// operation touched (read from the snapshot taken when the operation started) — plan's call 8.
End::Operation { panels: Vec<PanelId> }
```

`run_case` builds `Host { probe, clock, volumes: volumes_of(case, &sandbox)? }`. A `run` step whose events bring an
`operation-started`, and an `answer` step while an operation runs (the `Answered { cancel: true }` end included: a
Cancel on an operation's question ends the operation too), end at `End::Operation` with both panels when unsure.
`Restore`'s `Drop` also clears `UF_IMMUTABLE` on every path the case file locks (`set_flags(fd, 0)`), before the
modes are given back.

`check_expected`: `mode` — `symlink_metadata(path).permissions().mode() & 0o777` equals it (`home/ro mode 0o555`);
`locked` — `is_locked(st_flags)` matches (`home/l.txt locked`, `home/l.txt unlocked`).

**The lines** (`lines/mod.rs`; bytes and the time left left out, so the golden does not depend on the disk's speed):

```text
operation-started id=<n> kind=<kind> title=<text_line>
operation-progress id=<n> phase=<phase> items=<done>/<total or ?>
operation-finished id=<n> outcome=<done|cancelled|failed|refused> summary=<text_line> lines=[<kind>:<text_line> …]
```

A refused or failed outcome adds ` reason=<text_line>`. The throttle runs on the runner's `FakeClock`, which never
moves: a run's progress lines are its first progress, each phase change and its last — deterministic.

**The cases** (`fixtures/sandboxes/file-operations.toml`), negatives first; each case lays out its own folder
(`home/n<k>/…`, `home/p<k>/…`) so no path is written twice; the panels `open` into the case's folders first, the
right panel being the destination:

| Kind     | Case                                                                                                              |
| -------- | ----------------------------------------------------------------------------------------------------------------- |
| negative | a delete cancelled changes nothing (`trash`, Cancel)                                                              |
| negative | a permanent delete answered with its default changes nothing (`delete`, the default `cancel`)                     |
| negative | a Trash that cannot take the item deletes nothing on Cancel (`[case.volume] trash = false`; Confirm, then Cancel on the no-Trash question) |
| negative | a copy onto an existing file answered Skip keeps it                                                               |
| negative | "replace if older" for all skips a newer item (the existing file younger by its `age`)                            |
| negative | Resume is refused on a file that is not a prefix (the `resume` answer refused, then Skip)                         |
| negative | a locked item is never replaced without its own answer (`locked = true`; Skip on the protected question; `after` `locked = true`) |
| negative | a copy into its own child is refused                                                                              |
| negative | a read-only volume is refused (`read-only = true`)                                                                |
| negative | Cancel on a conflict question leaves no half file                                                                 |
| negative | a name the destination refuses is listed and not written (`a:b.txt`, `file-system = "msdos"`)                    |
| negative | a name that differs only in case from an existing one is a conflict on a case-insensitive disk, kept on Skip (`photo` into a folder holding `PHOTO`) |
| negative | a 5 GB file is refused by a volume of 32-bit file sizes (a sparse `size = 5368709120`, `file-size-bits = 32`)     |
| negative | a FIFO is refused (`[[case.fifo]]`)                                                                               |
| negative | a new folder with a taken name is asked again (`taken` refused under its field, then Cancel)                      |
| negative | a new file never replaces (`a.txt` refused under its field, then Cancel)                                          |
| positive | a new folder is made and the cursor lands on it                                                                   |
| positive | a new file is made empty and the cursor lands on it                                                               |
| positive | a tree is copied                                                                                                  |
| positive | a tree is moved                                                                                                   |
| positive | a copy by mask `*.txt` creates no empty folder                                                                    |
| positive | a copy under a new name stays in its folder                                                                       |
| positive | a file is renamed                                                                                                 |
| positive | Replace writes the new file                                                                                       |
| positive | Keep both numbers the new file                                                                                    |
| positive | Rename the existing keeps both                                                                                    |
| positive | Resume completes a checked prefix                                                                                 |
| positive | a move within the volume moves the file                                                                           |
| positive | a delete goes to the sandbox's Trash                                                                              |
| positive | the permanent delete after the no-Trash question removes exactly the listed item                                  |
| positive | a copy of a link copies the link, never its target                                                                |
| positive | a copy with verify on writes the file                                                                             |
| positive | a locked item is replaced after its own answer (`after` `locked = false`)                                         |
| positive | a permanent delete removes a tree                                                                                 |

The UI: `sandbox-cases.ts`' `SandboxStep` events include the operation events; `sandboxes.spec.ts` — after a `run`
or an `answer` step whose events hold `operation-finished`, the outcome's summary (`translateText` of its `summary`)
is visible in the frame's status, its lines behind Details; a `question-asked` of the transfer, the no-Trash or the
name question shows its dialog with the core's fields; the rows of each panel after the step are those of the JSON's
`folders` (the re-listed folder).

## Tests

- `crates/e2e/tests/sandboxes.rs`, negative: `an_operation_line_never_holds_a_path_of_the_machine` (an
  `operation-finished` whose line holds a `TextArg::Path` under the sandbox is written relative to it, as
  `text_line` does), `a_mode_that_does_not_hold_is_reported` (`check_expected` of `mode = 0o644` on `0o600`: `Err`
  naming both), `a_locked_expectation_on_an_unlocked_file_fails`; positive: `the_file_operations_cases_hold`
  (`assert_feature("file-operations")`), `the_operation_lines_name_phase_and_items` (`event_line` of each event
  equals its form above), `a_case_volume_is_answered_for_the_sandbox` (`volumes_of` with `file-system = "msdos"`:
  `facts(<sandbox>/home)` is `msdos`, case insensitive, `max_file_size` 4 GiB − 1), `every_case_file_has_its_test`
  and `every_registered_module_has_a_case_file` (kept, now with `file-operations`).
- `app/tauri/src/compose/tests.rs`: positive `module_ids_list_file_operations` (debug: `["file-operations", "demo"]`;
  release: `["file-operations"]`); `tests/config.rs` unchanged count (no command added).
- `app/ui/e2e/sandboxes.spec.ts`: every case of `file-operations.json` in both browsers, negatives first (the
  existing loop).

## Checks

- `cargo nextest run -p commander-e2e -p commander-app`
- `npm run test:e2e:core` before `UPDATE_GOLDEN` (fails only on the new and the changed goldens), then
  `UPDATE_GOLDEN=1 npm run test:e2e:core`, every golden diff read (`demo.json` and `panels.json` change only in
  `actions` and `keymap`), then `npm run test:e2e:core` again
- `npm run test:e2e:ui`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`, `npm run check:crate-deps`, `npm run check:machete`
- `npm run sandbox -- file-operations` once (into the repository's ignored `sandbox/`): its `EXPECTED.md` lists every
  case, the volume cases marked runner-only

## Docs

- `docs/testing.md`, "Sandboxes": `file-operations` among the tested features; the operation lines and why bytes and
  times are left out; the runner's volumes per case; the operation's end in the runner; the counts.
- `docs/architecture/modules.md`, "Registering": `file-operations` registered in every build, `demo` in a debug build.
- `docs/architecture/README.md`, "Crates": `commander-module-file-operations` registered in every build.

## Commit

`test(e2e): every file operation proved in the sandbox, the module registered`
