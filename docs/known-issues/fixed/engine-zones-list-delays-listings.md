# A slow volume can delay the news of every zone

**Status:** fixed ([plan 022, step 03/02](../../plans/022-volumes/03-slow-volumes/02-the-space-beside-it.md)) ·
**Updated:** 2026-12-14

## Symptom

Never seen; expected on a network mount that stopped answering. While a volume did not say its space, no zone was seen
to come or go: a disk or a phone plugged in got no tab, the panels on a volume pulled out did not go home, and no tab's
space changed. The app's start waited for such a volume too. Before step 03/01 of the same plan every listing did.

## Cause

`Zones::list()` asked the space of the startup disk and of every volume (`SystemSpace`, `crates/system/src/probe.rs`),
and one worker of the engine, `commander-zones`, reads the zones; the first reading is the engine's start
(`Engine::start`). A call that blocked on a stale mount held that reading and every later one.

## The fix

First the zones were read after the ready panel and by a worker alone ([step
03/01](../../plans/022-volumes/03-slow-volumes/01-the-zones-worker.md)), which freed the listings and the adapters'
threads. Then the space went out of the list: each volume's is read on a thread of its own, `commander-space`
(`crates/system/src/spaces.rs`), that nobody waits for, not at the quit either. The list gives the last space known, or
none. A volume that does not answer costs one thread a mount.
