# 005/01 — The contracts: the operation, the exact names, the progress and the questions

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** core, operations, engine, system,
testing, modules, e2e, app, ui, docs

Every type the executor of plan 03 and the module of plan 04 meet, changed before either exists, each through the whole
stack so every commit builds and passes. The operation grows (a new file, a destination that is a folder or one item
under a new name, the copy's options, the mask `NamePattern`, its kind moved into the core); entries keep the system's
exact name, so no path is ever joined from a lossy one; the progress tells its phase, the current item and the time
left, the report carries typed lines and the cursor's landing name, and the engine sends a start event, a summary and
the running operation in the snapshot; the questions the executor asks are added (the name question, the transfer's
three fields, the no-Trash question, the answered destination, the pattern rule, the refused names and the notes), the
protected "for all" is kept per reason, and an action declares several default keys. Nothing writes a file yet.

The design: [`../00-design.md`](../00-design.md), "Implementation" ("What exists and this plan changes", "The
operation", "Exact names", "The questions this plan adds", "Progress, outcome and the report", the `default_keys` line
of "The module `file-operations`", "Dictionary keys", "Tests"); agent's calls 9, 10, 15, 17, 18, 20 and 21 of the
design; review focus 6 (names at the edge: a non-UTF-8 name, a new folder named `.` or `a/b`) and 7 (a copy `Into` its
own folder is planned by 03, the `As` contract here) of [the global plan](../readme.md).

**Depends on:** nothing of this global plan; plan 006 (the question port, the builders, `RunPolicies`, `NameSet`,
`free_name`) and plan 004 (the reach, the dry run, the guard) are built. Plan 02 implements the ports beside these
contracts; plan 03 runs them; plan 04 draws what step 03 stores.

## Steps

| #   | Step                                                                 | Status      | Consumes        |
| --- | -------------------------------------------------------------------- | ----------- | --------------- |
| 01  | [The operation grown](./01-the-operation-grown.md)                   | ✔️ done     | plans 004, 006  |
| 02  | [Exact names](./02-exact-names.md)                                   | ✔️ done     | 01/01           |
| 03  | [Progress, report and outcome through the stack](./03-progress-report-and-outcome.md) | ✔️ done     | 01/01, 01/02 |
| 04  | [The questions added and several keys per action](./04-the-questions-added.md) | ✔️ done     | 01/01, 01/03 |

The steps run in the order of the table: 02 changes `Panel::listed`, which 03's landing calls; 03 and 04 both change
the bindings, `crates/core/locales/en.json` and the UI's fixtures. Steps 03 and 04 change an IPC contract and each does
the whole change in its commit (the core, the engine, the regenerated bindings, the UI's `ipc/`, `state/`, `logic/`,
both kits and the e2e fixtures).

## Agent's calls (to check)

1. **`OperationKind` moves to the core with `Serialize` only in step 01**; it gains `TS` in step 03, when
   `OperationStarted` and `OperationView` put it on the wire, so no TypeScript type exists before its first user (01/01,
   01/03).
2. **The kind of an `As`**: `Copy` with `As` is `CopyAs` wherever its folder is; `Move` with `As` is `Rename` only with
   one item whose parent is the `As` folder, else `Move` (01/01). The module proposes `As` only in the item's own folder
   (plan 04).
3. **A new folder or a new file always has a plain, non-empty start name** (the controller's ruling): the module
   proposes the core's "New folder" or "New file" made free in the folder (plan 04), so `check_listed` refuses an
   empty name, `would_be_acts` joins `parent.join(name)` like any other act, and the guard admits it as a new path;
   the executor asks the name question with it proposed and admits the answered name again right before the create
   (plan 03) (01/01).
4. **`is_plain_name` takes an `&OsStr`**, so an `As` name that is not UTF-8 (the module's own exact name) is checked as
   it is; `MakeFolder` and `MakeFile` pass their `String` as `OsStr` (01/01).
5. **Going up keeps the exact folder name**: `Panel::ancestor` joins the exact components of the path below the root,
   `Arrival::Up.left` and the panel's `land_on` become `OsString`, and `listed` compares the row's path's
   `file_name()`, so a non-UTF-8 folder is found again after `..` (01/02). The design names `listed`'s join only; the
   ancestor builds paths from lossy segments the same way.
6. **A FIFO stays listed as a file** and carries no mark: the executor's walk reads every source with
   `symlink_metadata` itself (`commander-operations` may not depend on `commander-system`), so the design's
   `a_fifo_is_listed_as_a_file_and_marked_special_for_the_walk` becomes `a_fifo_is_listed_as_a_file` (01/02).
7. **`OperationView.progress` is an `Option`**: the snapshot may be taken between `OperationStarted` and the first
   progress (01/03).
8. **The title is `operation_title(&Operation) -> Text`** (`report.rs`): `core.operation.title.<kind>` with `count`
   the number of items (1 for a new folder or file); the design names the key, not the function (01/03).
9. **The landing folder comes from the operation**: `report.land_on` is a name only; the engine lands it in the
   panel showing `parent` (`MakeFolder`, `MakeFile`) or the `As` folder (`Copy`, `Move`); an `Into` copy lands nowhere.
   A destination the user typed is not in the operation, so the report also carries `written_to` (never sent), which
   the engine adds to the touched folders (01/03).
10. **`OperationReport` derives `Default`** (`ByteSize` already does), so every builder of a report writes
    `..OperationReport::default()` (01/03).
11. **The UI stores the start and the summary** as `operation: { id, kind, title, progress: null | OperationProgress }`
    and `lastOutcome: null | { id, outcome, summary }` (the id lets plan 04's Close keep the closed one);
    `operation-started` clears `lastOutcome`; `useOperation` reads a missing progress as "0 of unknown" until plan 04
    rewrites it (01/03).
12. **`RunPolicies` keeps two stored protected decisions** (`locked`, `read_only`), not a map: `Why` has three
    values and `NotOwner` is never stored (01/04).
13. **A refused name's `reason` already names the item** (`LimitProblem::text(name)`); the kits draw the reasons as
    a list and use `name` as the row's key only (01/04).

## Conclusions

Built in 4 steps, 5 commits (step 02 with its review's fix), on `feat/005-first-operations` (`e1c5b51`, `d5149a5`,
`88193aa`, `e0e473e`, `4d2bf0b`).

- **Built**: `Operation::MakeFile`, `Destination` (`Into`, `As`), `CopyOptions`, `NamePattern` (`parse`, `matches`,
  `is_everything`), `Operation::kind()` with `OperationKind` in the core, `check_listed` and `would_be_acts` for the
  new shapes (01); `Entry::from_os`, `exact` and `os_name`, the panel joining every row and every ancestor from the
  exact name, the known issue fixed and moved, the deferred item removed (02); the grown `OperationProgress` (`Phase`,
  `current`, `seconds_left`), `OperationReport.lines` with `ReportLine`, `land_on` and `written_to`,
  `OperationStarted`, `OperationFinished.summary`, `Snapshot.operation`, the throttle's time left and the landing
  after a run, through the bindings, the UI's `ipc/` and `state/` and the fixtures (03); `name_question`,
  `transfer_fields`, `no_trash_question`, `destination_answer`, `conflicts_note`, `space_note`, `TextRule::Pattern`,
  the transfer body's refused names and notes, the protected "for all" per `Why`, `ActionDescriptor.default_keys` and
  `ActionView.keys`, and the core's `core.field.destination.label` in place of the UI e2e's invented label (04).
- **Decided** (the rulings of the reviews): `OperationError::Failed.report` is a `Box<OperationReport>` (clippy's
  `result_large_err`), the wire unchanged; `land_on` is set after the panel's listing is prepared, since that replaces
  a panel that is not ready; a typed destination's `~` is not expanded: it is reported missing, never destructive
  (plan 010's `expand_path` will serve it); the singular wordings of the two new plural keys are the implementer's;
  `destination_answer` checks an empty answer before an unchanged one (the stricter order).
- **Parked** (review minors, none a breach): a few doc comments over 120 columns (`listed.rs`, `guarded.rs`,
  `texts.rs`, the proptest line of `name_pattern.rs`) and a garbled sentence in `Operation::kind`'s doc; the guard's
  test of an `As` or `MakeFile` target outside the sandbox was carried to 03/07; `ancestor` and `path_view` both walk
  a path's components; one test of going up packs three scenarios; a stale `land_on` may move the cursor if the user
  changed folder before the re-listing (the cursor only); `written_to` matches a panel by path, not by zone (an extra
  listing at worst); `first_names` widened to `pub(crate)` with no user outside; the refused items' fixture reason in
  `app/ui/src/test/questions.ts` is a name-field problem; a `toBeDefined()` that cannot fail in
  `question.test.tsx`.
- **Left for later**: nothing deferred.
