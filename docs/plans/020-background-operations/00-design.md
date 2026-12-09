# 020 — Background operations, queue and journal: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, operations, store,
macos, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-09 — the background itself (copy and move, the strip, three at once) moves to plan
[027](../027-background-copy/00-design.md); this plan keeps the queue, pause, speed, the journal and resume.

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

## Goals

1. **Operations in the background**: built for copy and move by plan
   [027](../027-background-copy/00-design.md) (the user, 2026-12-09); this plan adds delete and builds on its runner.
2. **A queue**: the confirmation of plan 005 offers "Queue" beside "Start"; queued operations run one after another,
   in an order the user may change; a queued item can be removed before it starts.
3. **Progress that says enough**: items and bytes done of the total, the current file, the speed and the time left;
   pause, resume and cancel for each operation.
4. **Errors that wait, not stop the world**: an operation in the background that meets a conflict or an error pauses
   on its question (plan [006](../006-dialogs/00-design.md)); the question is shown when the user opens it or as the
   next dialog, never over a dialog already open. The conflict and error policies may be chosen in advance in the
   confirmation, so a long run need not stop.
5. **Resume an interrupted operation**: after a crash, a forced quit or a disconnected volume, the next launch lists
   what was interrupted and offers to resume it or to discard its leftovers — never on its own.
6. **The journal**: a record of every operation (what, from where, to where, when, how it ended, item by item with
   the reason of each failure, what was replaced), shown in a window of its own, a run's report savable as a text
   file. It is the base of the idea [Undo](../../ideas/undo.md).
7. **A preview before a run**: the confirmation can list the plan item by item (copied, replaced, skipped, created)
   before anything is written.

## Non-goals

- The operations themselves, the temporary names, verify and what a copy keeps: plan
  [005](../005-first-operations/00-design.md). The dialogs and their answers: plan 006.
- Undo and Redo: the idea [Undo](../../ideas/undo.md), which this plan's journal prepares.
- Checking the results of a synchronisation: plan [017](../017-compare-sync-and-file-tools/00-design.md).
- Operations on remote places: plan [022](../022-connections/00-design.md), which uses this queue.
- System notifications when a long operation ends: a later idea.

## Design

### The runner in the engine

Plan 002 runs "one operation at a time". This plan replaces that with `Runner` (`crates/engine/src/runner.rs`): each
started operation gets an `OperationId` and a `RunState = Planning | Waiting(QuestionId) | Running | Paused | Queued
| Done | Cancelled | Failed`. A started operation runs at once on its own worker, up to three at a time (plan 027's
runner; more wait as if queued); queued ones run one after another in the queue's order. The executor of plan 005 is unchanged: it
already stops between items and inside a big file at the next block; pause is the same check holding instead of
stopping.

- **Commands**: `pause_operation { id }`, `resume_operation { id }`, `cancel_operation { id }` (gains the id),
  `move_queued { id, to }`, `remove_queued { id }`, `show_operation { id }`, `get_journal { page }`,
  `save_report { id }`, `resume_interrupted { id }`, `discard_interrupted { id }`.
- **Events**: `OperationProgress { id, progress }`, `OperationsChanged { items: Vec<OperationView> }` (the strip),
  `OperationFinished { id, outcome }`, `InterruptedFound { items }` at launch.
- `OperationProgress` gains `current: Option<PathView>`, `speed: Option<ByteRate>`, `left: Option<Duration>`. Speed
  and time left are the core's: a moving average over the last ten seconds of `bytes_done` samples taken from the
  `Clock` port, so tests drive them with the fake clock. The UI draws them, never computes them.
- **Two operations on the same items**: the runner refuses to start an operation whose sources or destination
  overlap a running or queued one's (a move of a folder still being copied), with the core's text; it queues it
  instead when the user chose "Queue".
- **Panels**: the folders an operation changes are re-read by the watcher as today; a panel's selection follows
  plan 009 (done items unselected).
- **Quitting** with operations running or queued asks, naming them; quitting cancels them between items, each
  journaled as interrupted.
- **Sleep**: while an operation runs, a power assertion keeps the Mac from idle sleep (`IOPMAssertionCreateWithName`,
  a `PowerAssertion` port, implemented in `commander-macos::ffi`); released when the last one ends.

### The journal

- `commander-store` keeps `journal.jsonl` in the app's data folder: one JSON line per event of a run (`started` with
  the operation and its options, `item` with its result `Done | Skipped | Replaced | Failed(reason key) | Kept::Partly`
  and its from and to paths, `finished`), written as they happen, so a crash leaves a journal that says how far a run
  came. Each line has the `Clock`'s time.
- **What undo needs** is in it: for a move the old and new paths, for a delete to the Trash the item's place in the
  Trash, for a copy the created paths, for a replace that it cannot be undone.
- **Kept bounded**: the last 30 days and at most 10 000 lines; older lines dropped at launch. A settings switch turns
  the journal off (then resume after a crash is not possible, said under the switch); a button clears it. Nothing of
  it leaves the Mac ([`../../restrictions/privacy.md`](../../restrictions/privacy.md), which gains a line for it when
  built); file contents are never journaled.
- **The journal window**: runs newest first, filter by outcome, each run expanding to its items; a run's report saved
  as a text file through `Operation::WriteText` of plan 009, asked like any write.

### Resume

At launch the store reads the journal's runs that have `started` and no `finished`. `InterruptedFound` lists them;
the user picks resume or discard. Resume plans the operation again against the disk as it is now (plan 005's plan
step): items journaled `Done` whose destination still matches by size and date are skipped; a file whose temporary
copy is left in the destination is continued only when its bytes are a prefix of the source (the check of plan 006's
"resume" answer), else written again; everything else is asked as usual. Discard removes the leftover temporary
files through the single deletion point, after a confirmation that names them
([`../../restrictions/deletion-safety.md`](../../restrictions/deletion-safety.md)). A delete is never resumed
silently: resuming one shows its confirmation again with what is left.

### Safety

Nothing starts on its own (rules, 8): the queue runs only what the user confirmed, resume only on the user's word. A
background operation acts on exactly the items it was confirmed with; a question it waits on names its operation. The
reach of plan 004 checks every act as today.

### Testing

Negatives first: an overlapping operation refused; a resume whose source changed asks instead of appending; a
temporary file that is not a prefix written again; a journal with a torn last line read up to it; a queued item
removed never runs; a refused power assertion only logged. Then: two operations at once, a queue of three in order,
pause and resume, speed and time left on the fake clock, the journal's lines of a run, resume after a cut-off run in
the sandbox (the sandbox case file `fixtures/sandboxes/background-operations.toml`, a run stopped at an item).
e2e: start, shrink to the strip, browse, answer a waiting question, cancel.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **An operation runs at once in the background; "Queue" puts it after the others**, one queue for the app.
2. **At most three operations at once, ten in all** (plan 027, the user, 2026-12-09; was four); more wait their turn.
3. **A waiting question never interrupts**: it is shown when the user opens its operation or when no dialog is open.
4. **The conflict and error policies can be set in the confirmation** for the whole run.
5. **Resume is offered at launch, never automatic**, and re-plans against the disk as it is now.
6. **The journal is on by default, kept 30 days or 10 000 lines**, can be turned off and cleared, stays on the Mac.
7. **Undo stays an idea**; the journal records what it will need.
8. **The Mac does not idle-sleep while an operation runs.**

## Agent's calls (to check)

1. Speed is a moving average over ten seconds; the time left is shown only after two seconds of samples.
2. Overlapping operations are refused unless queued, rather than locking paths.
3. The journal is JSON lines, appended as a run goes, so a crash costs at most its last line.
4. The strip shows each operation's name, its bar and its time left; the full dialog opens with a click or ⌘J.
5. System notifications on finish go to a later idea: they need a notification plugin and a permission.
