# 005/01/03 — Progress, report and outcome through the stack

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** core, operations, engine, testing,
app, ui

The IPC of a running operation grows in one commit: the progress tells its phase, the item being handled and the time
left (computed by the engine from its clock); the report carries typed lines and, never sent, the name the panel lands
on and the folder a typed destination wrote to; the engine sends `OperationStarted` with the operation's kind and title
when it launches a run, the summary with the outcome, and the running operation in the snapshot, so a UI that connects
mid-run draws it. After a run the panel showing the new or renamed item puts its cursor on it. The UI stores all of it;
plan 04 draws it. The deferred item "Showing an operation's outcome in the UI" stays open until plan 04 draws the
outcome.

The design: [`../00-design.md`](../00-design.md), "Implementation" ("Progress, outcome and the report", the
`report.rs` and engine tests, "Dictionary keys" for the titles and the outcomes); agent's call 21; [this
plan's](./readme.md) calls 1 and 7–11.

## Consumes

01/01: `Operation::kind`, `OperationKind`, `Destination`. 01/02: `Panel::listed(.., land_on: Option<&OsStr>)`,
`Panel::land_on(OsString)`. Plan 002: `Event`, `Snapshot`, `Throttle`, `end`, `RunningOperation`,
`RecordingOperations`. Plan 004: the dry run's report (`GuardedOperations::dry_run`). Plan 006: `TextArg`, the catalog.

## Files

- `crates/core/src/operation.rs` — `OperationProgress` (no longer `Copy`), `Phase`, `OperationReport` (`bytes_done`,
  `lines`, `land_on`, `written_to`, `Default`), `ReportLine`, `LineKind`; `OperationKind` gains `TS`.
- `crates/core/src/report.rs` (new) — `summary`, `operation_title`.
- `crates/core/src/event.rs` — `Event::OperationStarted`; `OperationFinished.summary`.
- `crates/core/src/command.rs` — `Snapshot.operation`, `OperationView`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the titles and the summaries.
- `crates/core/src/lib.rs` — `mod report;`, exports `LineKind`, `OperationView`, `Phase`, `ReportLine`,
  `operation_title`, `summary`.
- `crates/operations/src/guarded.rs` (+ `guarded/tests.rs`) — the dry run's refusals become `Refused` lines.
- `crates/engine/src/operations.rs` — `RunningOperation` keeps `kind`, `title` and the last progress; `request` queues
  `OperationStarted`; `Throttle` sends a phase change at once and fills `seconds_left`; `end` queues the summary, adds
  `report.written_to` to the touched folders and lands `report.land_on`; the tests.
- `crates/engine/src/engine.rs` — `snapshot_of` fills `operation`.
- `crates/testing/src/recording_operations.rs` — the grown report and progress (`step` gains `phase: Acting`).
- `app/tauri/tests/bindings.rs` — lists `OperationKind`, `Phase`, `OperationView`, `ReportLine`, `LineKind`;
  `app/ui/src/ipc/bindings.generated.ts` regenerated.
- `app/ui/src/state/core-state.ts`, `app/ui/src/state/reduce.ts` (+ `reduce.test.ts`) — `operation-started`, the
  grown `operation-progress` and `operation-finished`, `snapshot-loaded` takes `snapshot.operation`.
- `app/ui/src/logic/use-operation.ts` (+ `use-operation.test.tsx`) — reads the stored shape; a missing progress is
  "0 of unknown".
- `app/ui/src/test/fixtures.ts`, `app/ui/e2e/fixtures/browse.ts`, `app/ui/e2e/fixtures/demo.ts`,
  `app/ui/e2e/fixtures/screens.ts` (`operationRunning`) — the grown progress, `operation: null` in every snapshot.

## Produces

```rust
// commander-core — as the design spells them
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct OperationProgress {
    pub phase: Phase,
    #[ts(type = "number")] pub items_done: u64,
    #[ts(type = "number | null")] pub items_total: Option<u64>,
    pub bytes_done: ByteSize, pub bytes_total: Option<ByteSize>,
    pub current: Option<String>,
    #[ts(type = "number | null")] pub seconds_left: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "kebab-case")]
pub enum Phase { Planning, Confirming, Acting, Verifying }
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct OperationReport {
    #[ts(type = "number")] pub items_done: u64,
    pub bytes_done: ByteSize,
    pub lines: Vec<ReportLine>,
    pub dry_run: bool,
    #[serde(skip)] #[ts(skip)] pub land_on: Option<OsString>,
    /// The folder actually written when the user typed another destination than the proposed one (plan 03 sets it).
    #[serde(skip)] #[ts(skip)] pub written_to: Option<PathBuf>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct ReportLine { pub kind: LineKind, pub text: Text }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "kebab-case")]
pub enum LineKind { Failed, Skipped, Refused, KeptPartly }

// report.rs
/// `core.outcome.<kind>.<end>`: `count` = `items_done` (plural), `failed` = the `Failed` lines (Done, Cancelled,
/// Failed); a `Refused` outcome is `core.outcome.<kind>.refused` with no argument.
pub fn summary(kind: OperationKind, outcome: &OperationOutcome) -> Text;
/// `core.operation.title.<kind>`, `count` the number of items (1 for a new folder or file), plural.
pub fn operation_title(operation: &Operation) -> Text;

// event.rs
Event::OperationStarted { operation: OperationId, kind: OperationKind, title: Text },   // "operation-started"
Event::OperationFinished { operation: OperationId, outcome: OperationOutcome, summary: Text },

// command.rs
pub struct Snapshot { /* … */ pub operation: Option<OperationView> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct OperationView { pub id: OperationId, pub kind: OperationKind, pub title: Text,
                           pub progress: Option<OperationProgress> }
```

- **The engine**: `request` queues `OperationStarted` right after it accepts the run (a refusal queues only
  `OperationFinished` with the refused summary). `Throttle` keeps the last sent progress's phase, the clock second and
  `bytes_done` of the first `Acting` progress; a progress whose phase differs from the last sent is sent at once; else
  the rule of today (one per clock second, the last kept). It overwrites `seconds_left`: `None` until at least one
  clock second has passed since the first acting progress, or without `bytes_total`, or with no byte done since;
  else `(bytes_total − bytes_done) × elapsed_secs / (bytes_done − first_bytes)`, rounded up, saturating. The
  last progress is kept in `RunningOperation` for the snapshot. `end` queues `OperationFinished` with `summary(kind,
  &outcome)`; the panels to list again are those showing a touched folder (`touched_folders` and
  `report.written_to`), and the panel showing the landing folder
  (`parent` of `MakeFolder` and `MakeFile`, the `As` folder of `Copy` and `Move`) gets `land_on(report.land_on)`
  before its listing is prepared.
- **The dry run**: each refusal is `ReportLine { kind: Refused, text: error.text() }`; `bytes_done` 0.
- **The UI**: `RunningOperation = { id, kind, title, progress: null | OperationProgress }`; `operation-started` sets it
  with `progress: null`; `operation-progress` keeps `kind` and `title` and sets `progress` (a progress with no started
  operation of its id is ignored: no kind or title is invented; a UI that connects mid-run gets it from the snapshot);
  `operation-started` also clears `lastOutcome`; `operation-finished` sets `lastOutcome: { id, outcome, summary }` and
  clears `operation`; `snapshot-loaded` sets
  `operation` from `snapshot.operation`. `useOperation` returns the same `OperationModel` as today, `done` 0 and
  `total` `null` while `progress` is `null`.
- **Dictionary** (`en.json`, the catalog), plural on `count` where it has one:
  `core.operation.title.make-folder` "New folder", `.make-file` "New file", `.copy` "Copying {count} items",
  `.move` "Moving {count} items", `.rename` "Renaming", `.copy-as` "Copying under a new name", `.trash` "Moving {count}
  items to the Trash", `.delete-permanently` "Deleting {count} items"; `core.outcome.<kind>.done` (for example
  `core.outcome.copy.done` "Copied {count} items."), `.cancelled` ("Cancelled after {count} items."), `.failed`
  ("Stopped after {count} items; {failed} failed."), `.refused` ("Nothing was copied.") for each of the eight kinds.

## Tests

- core `operation.rs`, negative: `a_report_never_sends_land_on` (`land_on` and `written_to` set: both left out of
  the JSON);
  positive: `outcome_serializes_tagged_kebab` and `a_report_serializes_dry_run_as_camel_case` grown with `bytesDone`
  and `lines`, `a_progress_serializes_its_phase_kebab_case`.
- core `report.rs`, negative: `a_refused_outcome_has_no_counts`, `a_cancelled_copy_says_how_far_it_went`; positive:
  `each_kind_has_its_done_summary` (all eight), `failed_counts_only_failed_lines` (one `Failed`, one `Skipped` →
  `failed` 1), `the_title_counts_the_items`, `every_summary_key_is_in_english`.
- core `event.rs`, positive: `operation_started_serializes_kebab_case` (`type` `operation-started`, `kind` `copy`),
  `operation_finished_carries_its_summary`.
- operations `guarded/tests.rs`: `a_dry_run_lists_each_refusal_as_a_failure` becomes
  `a_dry_run_lists_each_refusal_as_a_refused_line`.
- engine `operations.rs`, negative: `a_progress_without_a_second_has_no_time_left`, `a_phase_change_is_sent_at_once`
  (planning then acting within one clock second: both sent), `a_refused_request_sends_no_start`; positive:
  `operation_started_carries_its_title`, `the_snapshot_holds_the_running_operation` (between two progresses of a held
  `RecordingOperations`: `snapshot.operation` has the id, the kind and the last progress),
  `the_summary_comes_with_the_outcome`, `time_left_follows_the_fake_clock` (100 of 400 bytes at the first acting
  progress, 200 at `FakeClock` + 2 s → `(400 − 200) × 2 / (200 − 100)` = 4 seconds left),
  `the_panel_lands_on_the_new_folder` (a `MakeFolder { name: "New folder" }` answered with `land_on: Some("new")`: the
  panel's cursor is on `new`), `a_typed_destination_is_listed_again` (a `RecordingOperations` answering `written_to:
  Some(<right panel's folder>)` for a copy `Into` another folder of the left panel: the right panel is listed again).
- UI `state/reduce.test.ts`, negative cases: `ignores a progress with no started operation`, `keeps lastOutcome when a
  refused request finishes without a start`; positive cases: `stores a started operation`, `keeps the title across
  progress`, `stores the summary with the outcome` (and the operation's id), `clears the last outcome when the next
  operation starts`, `takes the running operation from the snapshot`.
- UI `logic/use-operation.test.tsx`, negative cases: `reads a started operation without progress as 0 of unknown`;
  positive cases: the existing ones on the grown progress.

## Checks

- `cargo nextest run -p commander-core -p commander-operations -p commander-engine -p commander-testing`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo nextest run -p commander-e2e` (the goldens do not change: no case runs an operation)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/state src/logic src/ipc src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`, `npm run test:e2e:ui`

## Docs

`docs/architecture/README.md`, "Events and commands": `OperationStarted`, `OperationFinished.summary`,
`Snapshot.operation`, the progress's phase and time left (the engine's). `docs/deferred/operation-outcome-in-ui.md`
gains the line that the summary and the lines are stored and wait for plan 04's kits. The design already records
`OperationView.progress` as an `Option`, `operation_title` and `written_to` ([this plan's](./readme.md) calls 7–9).

## Commit

`feat(engine): an operation's start, phase, time left and summary, through the stack`
