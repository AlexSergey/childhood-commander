# 002/02/05 — Module actions

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** engine

`run_action`: the engine resolves the target from the panel's state, runs the module on its own thread with its
context, and turns the outcomes into events, a navigation or an operation request. The design:
[`../00-design.md`](../00-design.md), "A module".

## Consumes

Step 04: `Engine`, its state and listings; step 02: `Registry::action`; plan 01: `Module`, `ModuleContext`,
`ModuleSettings`, `Outcome`, `ModuleError`, `Target`, `Applies`, `ViewId`, `Event::{ModuleShows, ViewClosed,
ActionFailed}`.

## Files

- `crates/engine/src/actions.rs` — the action runner: one action at a time; a thread `commander-action` per run; the
  module called under `std::panic::catch_unwind` (`AssertUnwindSafe` over the module reference and the context), so a
  panicking module fails alone.
- `crates/engine/src/engine.rs` — `run_action`, `close_view`; `shutdown` also cancels and waits for a running action.
- `crates/engine/src/testing.rs` (`#[cfg(test)]`) — `TestModule` gains scripted outcomes, a held run (a `Gate`) and a
  panicking run; `engine_on` takes the modules to register. The tests of this step are unit tests in `actions.rs` and
  `engine.rs`.
- `crates/engine/tests/support/mod.rs` — `engine_on` takes the modules to register too (both helpers change
  together; the integration tests of step 04 pass none).

## Produces

```rust
impl Engine {
    /// Refuses an unknown action (`UnknownAction`), an action whose `Applies` the target does not meet
    /// (`NotApplicable`), a second action while one runs (`ActionRunning`); returns once the run has started.
    pub fn run_action(&self, action: &ActionId, panel: PanelId) -> Result<(), CommandError>;
    /// Closes a module view the UI shows: `ViewClosed`; `UnknownView` for an id never shown or already closed.
    pub fn close_view(&self, view: ViewId) -> Result<(), CommandError>;
}
```

- The context: the engine's `Clock`, the `FolderSource` of the panel's zone, the module's `ModuleSettings` (the
  descriptors' defaults until step 03/04) and the run's `CancelToken`.
- After the run, outcomes are applied in order: `Show` → a new `ViewId`, `ModuleShows`; `Navigate` → the panel opens
  the location (a zone that is gone is skipped and reported as `ActionFailed` with `core.panel.zone-gone`); `Request`
  → kept for step 06 (until then reported as `ActionFailed` with `core.operation.unavailable`).
- `ModuleError::Failed { reason }` → `ActionFailed { reason }`; a panic → `ActionFailed` with `core.module.failed`;
  `ModuleError::Cancelled` (at shutdown) → nothing.

## Tests

- Negative: `an_unknown_action_is_refused`, `an_entry_action_without_a_cursor_is_not_applicable`,
  `a_second_action_while_one_runs_is_refused` (a held module), `a_failing_module_reports_its_reason`,
  `a_panicking_module_fails_alone_and_the_engine_goes_on`, `closing_an_unknown_view_is_refused`,
  `closing_a_view_twice_is_refused`.
- Positive: `a_shown_view_is_published_with_a_fresh_id`, `the_module_gets_the_cursor_and_the_selection`,
  `the_module_reads_through_the_panel_zone_source`, `a_navigation_opens_the_location_in_the_panel`,
  `closing_a_view_publishes_view_closed`, `an_action_can_run_again_after_the_first_ends`.

## Checks

- `cargo nextest run -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None.

## Commit

`feat(engine): run module actions and show their views`

## Notes from the implementation

- A module that fails or panics loses every outcome it reported before (no partial operation request): safety before an
  informational view.
- The review added two engine checks: a `Navigate` must stay in its zone, be absolute, have no `..` and lie under the
  zone's root; every text a module shows or fails with must be in its own namespace (a foreign failure reason is
  replaced by `core.module.failed`). A navigation for a panel the user moved since the start is dropped.
- The zone's source is asked outside the state lock, so the lock order `watching` → `state` holds for a real adapter
  too.
