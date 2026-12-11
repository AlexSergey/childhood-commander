# 009/04 — The breakdown and the new folder

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, operations,
file-operations, sandbox, e2e, app, ui, docs

Where the space goes: for the folder under the cursor, its folders and files listed by size, largest first, each with
its share of the whole; Enter on a folder's line goes into it, Backspace back, Escape closes. The core holds the request,
the view and its ordering (`breakdown.rs`, pure); the engine walks each child folder on a worker with 02's walk and
throttle and publishes `BreakdownChanged`; the UI draws it in place of the panel's rows. Then move to a new folder: one
operation, `MoveToNewFolder`, whose name question names the items and is the confirmation; the executor makes the
folder and moves the items into it; the ninth action of `file-operations` requests it. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core": `breakdown.rs`, `operation.rs`,
`name_question.rs`; "The engine": Breakdown, Move to a new folder; "The operations"; "The module `file-operations`";
"The UI"; "Dictionary keys"; "The sandbox cases"); decisions 9, 10, 15, 16 and 17; agent's calls 7, 16 and 17.

**Depends on:** 01 (`KeyCommand::ShowBreakdown`, the command `show-breakdown` and its place, `OperationReport.done`,
`FieldKind::Text.suggestions`), 02 (`SizeView`, `walk`, `Tally`, the `Throttle`, `Clock::millis`), 03 (`Operation::
WriteText` and `OperationKind::WriteText`, so the kinds here come after it).

## Steps

| #   | Step                                                                              | Status      | Consumes                 |
| --- | --------------------------------------------------------------------------------- | ----------- | ------------------------ |
| 01  | [The breakdown's core and engine](./01-the-breakdowns-core-and-engine.md)         | ✔️ done     | 01/01, 02/01, 02/02      |
| 02  | [The breakdown on screen](./02-the-breakdown-on-screen.md)                        | ✔️ done     | 04/01, 01/01, 02/01      |
| 03  | [The operation `MoveToNewFolder`](./03-the-move-to-new-folder-operation.md)       | ✔️ done     | 01/03, 03/04             |
| 04  | [The action move to a new folder](./04-the-move-to-new-folder-action.md)          | ✔️ done     | 04/03, 01/01             |

The steps run in the order of the table, after plan 03's last step: 01 gives the core's view and the engine's walk
(and, since the snapshot and the events carry the view, the regenerated bindings and the UI's reducer); 02 is the IPC
command `breakdown` and everything drawn; 03 is the operation, the executor and the engine's landing; 04 the module's
action that requests it, with its sandbox cases.

## Agent's calls (to check)

Taken while writing the steps (2026-12-11); each is also a gap reported to the controller:

1. **`BreakdownView.title` and `BreakdownOthers.text`** (`Text`): the core's keys `core.breakdown.title` and
   `core.breakdown.others` must be emitted by the core, so the view carries them; the controller's ruling C6 accepted
   both, and the design's contract carries them (cross-check, 2026-12-11).
2. **The pure builder `breakdown_view`** with `BreakdownItem` and `LevelState` (`Listing`, `Listed`, `Unreadable`) in
   the core: the ordering, the shares and the 500-line cut are rules, so they live in the core and are tested there;
   the engine's `Level` keeps a `LevelState` and derives "done" instead of a `done` flag.
3. **A folder the breakdown cannot list** shows no lines and the whole `Counted { bytes: 0, partial: true }`.
4. **`Snapshot.breakdown` and `BreakdownChanged` change the wire in 04/01**: that step regenerates the bindings,
   gives the UI's reducer `breakdown-changed` and the fixtures `breakdown: null`; 04/02 adds the command.
5. **The breakdown's UI e2e** is its own spec, `app/ui/e2e/breakdown.spec.ts` (04/02), not part of plan 05's
   `selection.spec.ts`.
6. **A share** is formatted by a new `formatShare` (`app/ui/src/i18n/format.ts`), a percentage with at most one
   decimal, in the locale's words.
7. **`MoveToNewFolder`'s executor** is `make::run_into_new_folder`; the move after the plan is the new
   `transfer::move_planned` (the tail of `run_move`, which now calls it). A plan refused after the folder was made
   (an item gone) refuses the run and leaves the empty folder.

## Conclusions

Built in four steps, commits `3d73eb0..794f50d`. The breakdown: the core's pure `breakdown_view` orders the lines
(largest first), computes the shares in per mille and cuts at 500 lines with the rest summed; the engine walks each
child folder on a worker with the sizing's walk and throttle and publishes `BreakdownChanged`; the UI draws it in
place of the panel's rows (`useBreakdown`, the kits' `Breakdown`), the keymap paused while it is open. Move to a new
folder: one operation, `MoveToNewFolder`, whose name question names the items and is the confirmation; the executor
makes the folder exclusively and moves the items into it; the ninth action of `file-operations` requests it.

Decided during the build: the breakdown's words come from the core (C6); a plan refused after the folder was made
fails the run with its report and leaves the folder. Caught by the reviews: the guard refused every real move into a
new folder (the new folder was not yet there to admit) and a refusal after the folder was made was reported as nothing
changed (both fixed in `cb69b6f`). Hand check pending: the breakdown of a large folder (↑ ↓, Enter into a folder,
Backspace back, Escape), move to a new folder from the File menu and the right-click menu.
