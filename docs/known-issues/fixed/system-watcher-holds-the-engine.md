# The volumes watcher holds the engine while it refreshes the zones

**Status:** fixed ([plan 022, step 03/01](../../plans/022-volumes/03-slow-volumes/01-the-zones-worker.md)) ·
**Updated:** 2026-12-14

## Symptom

None was seen. If the `Engine` were dropped while a mount or an eject is being handled, its last reference would have
been released on the thread of the disks, and the engine would have ended there, its workers waited for. The disks'
thread does not wait for itself: `MacDisks` is stopped by a drop without waiting.

## Cause

`MacDisks` (`crates/macos/src/disks.rs`) called the engine's watcher (`crates/engine/src/engine.rs`) on its thread
`commander-disks`, and the watcher upgraded its `Weak` reference to the engine for the whole reading of the zones. While
it ran, that thread held a strong reference.

The phones' thread, `commander-phones` (`crates/mtp/src/zones/keeper.rs`), called the same watcher and was a second one
that held the engine so. `PhoneZones` may be dropped on it: it does not wait for itself and ends after the call.

It could not happen: the app keeps the `Engine` in Tauri's state until the process exits, so it was never dropped while
the watcher ran.

## The fix

The watcher only wakes a worker of the engine, `commander-zones` (`crates/engine/src/zone_worker.rs`), and returns at
once. What it keeps (`ZoneWakes`) holds nothing of the engine. The worker upgrades its `Weak` reference for one look at
the zones; it may be the last to drop the engine's inner part, which joins no thread of the engine. The ports go with
it, and `PhoneZones` waits for `commander-phones` there, inside its own limit.
