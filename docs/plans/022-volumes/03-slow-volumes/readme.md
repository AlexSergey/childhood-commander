# 022/03 — Slow volumes

**Status:** 🔨 in progress, waiting for the user's look · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core,
engine, system, testing, e2e, app, ui, docs

A volume that answers slowly, or not at all, delays nothing but itself. First the zones are read by a worker of the
engine, after the panel is sent; then each volume's space on a thread of its own; then a listing of a network volume
ends within a limit and says so; last, such a volume shows what it held when it last answered. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The zones of the disk", "The engine", "The IPC and the UI",
"Limits"); decision 2; agent's calls 3, 5, 11, 15 and 16.

**Depends on:** 02 (`LocalZones` over `Disks`, `VolumeInfo`, `SpaceProbe`).

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The zones' worker](./01-the-zones-worker.md) | ✔️ done | 02/01 |
| 02 | [The space beside it](./02-the-space-beside-it.md) | ✔️ done | 03/01, 02/03 |
| 03 | [The limit of a listing](./03-the-limit-of-a-listing.md) | ✔️ done | 03/01, 02/02 |
| 04 | [The last listing](./04-the-last-listing.md) | ✔️ done | 03/03 |

In this order, one commit each, 03 two (part A, part B): all four change `crates/engine/src/listing.rs` or the look of
the zones.

## The threads after this sub-plan

| Thread | Whose | Lives | Ends at the quit |
| --- | --- | --- | --- |
| `commander-zones` | the engine | from its start to `shutdown` | told by its wake; a look under way is waited for inside the engine's 5 s |
| `commander-space` | `LocalZones` | one answer of one volume; at most one a mount | not waited for: it holds nothing the app needs |
| `commander-slow-listing` | `LimitedSource` | one listing of a network volume | not waited for; its waiter hears the cancel |
| `commander-listing` and the engine's others | the engine | as today | as today |

## What holds in every step

1. **Lock order.** The engine's state, the wakes, the spaces, the answers of the network volumes, the list of `Disks`:
   each is held for a moment, none while another is taken, none while a disk is read, none while a watcher is called.
   The one exception is the count of the engine's workers, a leaf taken inside the wakes' lock.
2. **A thread that may hang owns little**: the port it calls, and a `Weak` to what it would tell. It never holds the
   engine, `LocalZones` or a lock.
3. **A late answer names what it answers**: the key and the epoch. It is dropped when the mount is another one now.
4. **A limit of zero in the tests of a volume that does not answer**: whoever is to be late waits at a `Gate`. Every
   other host of a test has `Duration::MAX`: with zero a network disk that does answer might be called silent. No test
   sleeps or measures time.

## Conclusions

Built as designed, 03/03 in two commits, on 2026-12-14. Decided while it was built (each in the design):

- The 5 s of a listing count from the last entry read, not the last page, so a slow link that moves is never called
  dead. A cancelled listing is no answer of a volume. A folder whose reading breaks off fails its listing on every
  disk, and when an entry was gone the folder is looked at once more at the end.
- The user lists a stale panel again in place by the last part of its path; where a kept listing stands in for the
  folder asked for, the one try by itself lists the folder asked for.
- Closed: [a slow volume delays every listing](../../../known-issues/fixed/engine-zones-list-delays-listings.md),
  [the watcher holds the engine](../../../known-issues/fixed/system-watcher-holds-the-engine.md), and right after 03/04
  [an open that fails during the refresh after a
  run](../../../known-issues/fixed/engine-failed-open-loses-the-refresh-after-a-run.md).
- Left as they are: [a dead share reached through the startup disk has no
  limit](../../../known-issues/system-dead-share-through-the-startup-disk.md); a user's program and a list file read
  on a silent volume wait as macOS does, unlimited. A real share that falls silent is 06/03's.
