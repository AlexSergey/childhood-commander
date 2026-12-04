# 002/02/06 — One operation at a time

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** engine

An operation a module requested runs through the `Operations` port, one at a time, off the commands' thread; it can
be cancelled, streams its progress and always ends in a defined state. Browsing never waits for it. The design:
[`../00-design.md`](../00-design.md), "Events and commands" ("One operation at a time"); the deletion-safety rule
"Only on an explicit action, on exactly the shown selection".

## Consumes

Step 05: the action runner and its `Request` outcomes with their `Target`; plan 01: `Operations`, `Operation`,
`OperationId`, `OperationProgress`, `OperationOutcome`, `OperationError`, `Event::{OperationProgress,
OperationFinished}`, `CommandError::{Busy, NotRunning, NotListed}`; step 01's `RecordingOperations`.

## Files

- `crates/engine/src/operations.rs` — the operation runner: `Idle` or `Running { id, cancel, zones, thread }`; a
  thread `commander-operation`; progress throttled by the `Clock` (agent's call 6 of this plan); the panels whose
  folder the operation touched are listed again when it ends.
- `crates/engine/src/check.rs` — `check_listed(operation, target, other_folder: &Location) -> Result<(),
  CommandError>`: every source must be the location of an entry of the target (the cursor's or the selection's); a
  destination or a parent must be the target's folder or `other_folder`, the other panel's folder (a copy to the
  other panel is the common case); anything else is `NotListed`. The engine passes the other panel's folder from its
  state when the module's run ends.
- `crates/engine/src/engine.rs` — `cancel_operation`; a `Request` outcome goes to the runner; the zones' watch ends an
  operation on a zone that is gone; `shutdown` cancels and waits for the operation.

## Produces

```rust
impl Engine {
    /// Cancels the running operation `operation`: `NotRunning` when it is not the one running (or none is).
    pub fn cancel_operation(&self, operation: OperationId) -> Result<(), CommandError>;
}
```

- A request while an operation runs → `OperationFinished { outcome: Refused { reason: core.error.busy } }` under a
  fresh id (the module's command has returned already; the refusal still reaches the UI).
- The run's result maps through `OperationOutcome::from`; a zone gone during the run → `Failed` with
  `core.operation.zone-gone` and the port's report so far.
- `OperationProgress` events: the first one at once, then at most one per clock second, the last one always.

## Tests

- Negative: `a_request_outside_the_listing_is_refused_as_not_listed`, `a_request_naming_another_folder_is_refused`,
  `a_second_operation_while_one_runs_is_refused_busy`, `cancelling_when_idle_is_not_running`,
  `cancelling_another_id_is_not_running`, `a_cancelled_operation_ends_cancelled_with_its_report`,
  `an_unavailable_operation_ends_refused`, `a_vanished_zone_fails_its_operation`,
  `browsing_does_not_wait_for_a_running_operation` (a held operation; `move_cursor` answers at once).
- Positive: `a_requested_operation_is_handed_to_the_port_as_built`, `progress_is_throttled_by_the_clock`,
  `the_last_progress_is_always_sent`, `a_finished_operation_lists_the_touched_panels_again`,
  `shutdown_cancels_the_running_operation`.

## Checks

- `cargo nextest run -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None.

## Commit

`feat(engine): one operation at a time, cancellable, with progress`

## Notes from the implementation

- The listed check (`check_listed`) also refuses a new folder's name that is not one plain name, against path traversal.
  The review ruled the sources: the selection when something is selected, else exactly the cursor's entry.
- A request is checked when the action's run ends, against the panel's current listing, so an entry the panel left while
  the module ran is refused. A port that panics or fails after its zone vanished ends `Failed` with the right text.
- The final review moved `check_listed` into the core (`crates/core/src/listed.rs`), so the module harness applies the
  same rule.
- Deferred to plan 005: a relist after an operation loses the cursor and the selection.
