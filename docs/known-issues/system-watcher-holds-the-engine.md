# The volumes watcher holds the engine while it refreshes the zones

**Status:** parked · **Updated:** 2026-12-12

## Symptom

None today. If the `Engine` were dropped while a mount or an eject is being handled, its last reference would be
released on the file events' thread, and dropping the engine there would stop the volumes watcher from its own
thread, which waits for itself.

## Cause

The watcher's callback (`LocalZones::start`, `crates/system/src/local_zones.rs`) runs on the thread of the file
events and calls the engine's watcher, `zones_changed` (`crates/engine/src/engine.rs`), which upgrades its `Weak`
reference to the engine for the whole `refresh_zones`. While it runs, that thread holds a strong reference.

The phones' thread, `commander-phones` (`crates/mtp/src/zones/keeper.rs`), calls the same watcher and is a second one
that holds the engine so. `PhoneZones` may be dropped on it: it does not wait for itself and ends after the call.

It cannot happen now: the app keeps the `Engine` in Tauri's state until the process exits, so it is never dropped
while the watcher runs. It would become reachable if an engine were ever dropped and created again in one process.

## What was tried

Nothing: the case is unreachable, and the fix adds a thread to the engine.

## Options left

- The callback only sends a message to a channel that an engine worker drains; the worker refreshes the zones, so the
  file events' thread never holds the engine. Do this when an engine may be dropped during the app's life.
