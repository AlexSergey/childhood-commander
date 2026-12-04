# 002/02/04 — The engine and browsing

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** engine

`Engine`: the ports, the state behind one lock, the listing threads, the zones' watch and the browsing commands. Every
command returns at once; a listing reports through `PanelChanged`. The design: [`../00-design.md`](../00-design.md),
"Zones", "The panels' model lives in the core", "Events and commands".

## Consumes

Step 02: `Registry`, `EventBus`; step 03: `ZoneTable`, `Panels`, `IdCounter`; plan 01: `Zones`, `Clock`,
`Operations`, `FolderSource`, `CancelToken`, `Snapshot`, `Event`, `CommandError`; step 01's fakes (dev).

## Files

- `crates/engine/src/engine.rs` — `Engine`, `Ports`, `EngineConfig`.
- `crates/engine/src/state.rs` — `State` (zones, panels, ids, the running listings' cancel tokens) behind
  `Mutex<State>`; `lock()` maps a poisoned lock to `CommandError::Internal`, the paths that must finish (a listing's
  end, `shutdown`) take the data as it was left.
- `crates/engine/src/listing.rs` — `start_listing(inner, panel, location)`: cancels the panel's running listing, marks
  the panel `Loading` (publishes `PanelChanged`), spawns a thread named `commander-listing` that lists through the
  zone's `FolderSource` and, if not cancelled meanwhile, stores the result and publishes `PanelChanged`.
- `crates/engine/src/error.rs` — `EngineError`.
- `crates/engine/src/testing.rs` (`#[cfg(test)]`, for unit tests in `src/`) — `engine_on(tree: &[Node])`: an engine
  over `FakeZones` with one startup disk and a `FakeFolderSource`, `FakeClock`, `RecordingOperations`;
  `next_event(&Receiver, |e| …)` waits for a matching event (10 s guard).
- `crates/engine/tests/support/mod.rs` — the same two helpers for the integration tests, built only on the engine's
  public API and `commander-testing` (a `#[cfg(test)]` module of `src/` is not compiled for `tests/*.rs`). Later steps
  that change a helper change both (steps 02/05 and 03/04).
- `crates/engine/tests/browsing.rs` — the integration tests below (`mod support;`).
- **Debug**: the workspace lints `missing_debug_implementations` under `-D warnings`; a public type holding a trait
  object gets a hand-written `Debug` (`f.debug_struct(..).finish_non_exhaustive()`), never an `#[allow]`. Here: `Ports`,
  `Engine`.

## Produces

```rust
/// The adapters the engine runs on, injected by the app (or the tests).
pub struct Ports { pub zones: Arc<dyn Zones>, pub clock: Arc<dyn Clock>, pub operations: Arc<dyn Operations> }
/// What the app looks up once: the home folder both panels start in.
pub struct EngineConfig { pub home: PathBuf }

pub struct Engine { .. }                           // Arc<Inner>; Drop calls shutdown
impl Engine {
    /// Reads the zones, watches them, starts both panels' listings at the home folder of the startup disk.
    pub fn new(registry: Registry, ports: Ports, config: EngineConfig) -> Result<Self, EngineError>;
    pub fn subscribe(&self) -> Receiver<Event>;
    pub fn snapshot(&self) -> Result<Snapshot, CommandError>;     // locale English, theme `modern` until 03/04
    pub fn open_zone(&self, panel: PanelId, zone: ZoneId) -> Result<(), CommandError>;      // the zone's root
    pub fn open_entry(&self, panel: PanelId, entry: EntryId) -> Result<(), CommandError>;
    pub fn move_cursor(&self, panel: PanelId, to: CursorMove) -> Result<(), CommandError>;
    pub fn toggle_select(&self, panel: PanelId, entry: EntryId) -> Result<(), CommandError>;
    pub fn activate_panel(&self, panel: PanelId) -> Result<(), CommandError>;
    /// Cancels every running piece of work and waits for it at most 5 s.
    pub fn shutdown(&self);
}
#[derive(Debug, thiserror::Error)]
pub enum EngineError { NoStartupDisk, Spawn { message: String } }
```

- **The zones' watch**: the watcher holds a `Weak` of the engine's inner state; on a call it reads `list()`, refreshes
  the table, publishes `ZonesChanged`, and for each zone gone cancels its listings and moves each panel showing it to
  the home folder and lists it there; when that listing is ready, its status stays `core.panel.zone-gone` (not the
  usual summary) until the next command on that panel, so the core's text saying why is still on screen.
- Commands that change a panel publish `PanelChanged` with the new view; `activate_panel` publishes
  `ActivePanelChanged`. A command on a panel still `Loading` is refused with `UnknownEntry` (it has no entries yet).

## Tests

Integration tests in `crates/engine/tests/browsing.rs` (public API, on the fakes):

- Negative: `does_not_start_without_a_startup_disk`, `opening_a_stale_entry_is_refused`,
  `opening_a_file_is_refused_as_not_a_folder`, `opening_an_unknown_zone_is_refused`,
  `a_new_listing_cancels_the_running_one` (a held source: the first listing never publishes),
  `an_unreadable_folder_shows_the_source_text_and_keeps_the_panel`, `a_vanished_zone_moves_its_panels_home` (the final
  ready view of the moved panel has the status `core.panel.zone-gone`).
- Positive: `both_panels_start_listing_the_home_folder`, `the_snapshot_holds_both_panels_zones_keymap_and_actions`,
  `opening_a_folder_lists_it`, `moving_the_cursor_publishes_the_panel`, `toggling_the_selection_publishes_the_panel`,
  `activating_a_panel_publishes_it`, `a_new_zone_is_published_with_a_fresh_id`, `dropping_the_engine_shuts_it_down`,
  `the_zone_gone_status_gives_way_to_the_summary_after_the_next_command`.

Unit tests in `src/state.rs` and `src/engine.rs` (they need internals):

- Negative: `a_poisoned_state_is_an_internal_error`, `shutdown_gives_up_on_a_listing_that_does_not_stop` (a source
  that ignores the cancel, a short deadline set through a `#[cfg(test)]` constructor).

## Checks

- `cargo nextest run -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None (the engine's API is described in plan 07).

## Commit

`feat(engine): the engine, its listings and the browsing commands`

## Notes from the implementation

- Added beyond the step: `workers.rs`, which counts and joins every engine thread (a panic counts as an end) and refuses
  new threads after shutdown; and an outbox in the one state: every change queues its events under the lock and one
  sender sends them in order after it is released, so events reach the UI in the order of the changes.
- `start_listing` takes an `Arrival` (`Opened`, `ZoneGone`), so a panel moved home by a vanished zone carries its status
  before its listing can finish. `activate_panel` keeps the zone-gone status (it publishes no `PanelChanged`); a cursor
  move on a loading panel is a harmless `Ok`.
- The review's minors on the defined-state rule were fixed in the step.
