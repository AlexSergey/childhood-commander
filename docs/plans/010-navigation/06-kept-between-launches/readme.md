# 010/06 — Kept between launches

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, store, testing, e2e,
app, docs

The panels open where they were left, with their history, their masks and the recent folders, kept in `session.json`
on this Mac alone. First the port and the file, then the start that reads them back and the worker that writes them
after every landing. The design: [`../00-design.md`](../00-design.md), "Kept between launches", "The store", "The
engine" (the start, Kept), "Safety and privacy"; decisions 6 and 7; agent's calls 6, 16, 17 and 19.

**Depends on:** 02 (`History`, the recent folders, `clear_history`), 01/02 (the panel's mask), 05 (the plan's order).

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The port and the session file](./01-the-port-and-the-session-file.md) | ✅ approved | 02/01, 02/03, 01/02 |
| 02 | [Where they were left](./02-where-they-were-left.md) | ✅ approved | 06/01, 02/01, 02/03, 01/01, 01/02 |

Strictly in this order; one commit each.

## What holds in every step

- **Navigation never writes a user's file** (ruling C3): only `session.json` in the app's data folder, written
  atomically by the store; a newer file is never written over; a broken one is kept aside as `session.broken.json`
  (then `-2` … `-9`) before the next save, never written over silently.
- **What is kept names a zone by its `ZoneKey`**, never by the session's `ZoneId`. A path that is not valid UTF-8 is
  never kept in the file; it stays in this launch's memory.
- **No test touches the real home, the real data folder or a real disk** (ruling C5): the engine runs on
  `MemoryNavigation`, the store on a `FixtureTree`.
- **No path is logged** in the debug journal (ruling C6); a failed write of the session is silent.

## Conclusions

Built in two commits (`8fac7951`, `9327bdc2`) and one fix (`c29982e9`: a start without a session fails as before when
the home folder is missing), 2026-12-18. The user has not looked yet (08/03).

- **Measured** (rule 3, 06/02): a release build of a throw-away test (never committed), 1 000 opens in turn of two
  folders (an open, then up) of the left panel on the fakes' tree, the session written by `FileNavigationStore` into a
  temporary data folder; three runs each on this Mac. Before 06/02: 102–103 ms for the 1 000 opens (about 103 µs an
  open), no write. After: 89–91 ms (about 90 µs an open, within the noise of the run before), 16 to 18 writes in all
  (one after the start's landings, 14 to 16 during the opens, at most one at the shutdown), as the saver writes the
  latest session alone while a write is under way; the shutdown waits 2–9 ms for the last write. What needs the real
  app falls to the controller at 08/03 (ruling C12).
- **Saves are serial** (ruling C22): `FileNavigationStore` holds one lock around each save, from its look at the file
  to its write, so the shutdown's write and `commander-session` never keep the same broken file aside twice.
- **A panel left on a stick** is found by its mount point at the start, as the UUIDs come in later: see the conclusions
  of [07](../07-favourites/readme.md).
