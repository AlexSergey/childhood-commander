# 022/02 — Volumes as zones

**Status:** 🔨 in progress, waiting for the user's look · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core,
engine, system, macos, testing, e2e, app, ui, docs

Every volume macOS mounts becomes a zone wherever it is mounted, from the port `Disks` instead of the folder `/Volumes`:
with its label, its kind, its lock when it is read only, and the space macOS calls available. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core: disks", "The zones of the disk", "The engine", "The
IPC and the UI", "Privacy and access", "Test doubles and fixtures"); decisions 1 and 6; agent's calls 6, 7, 9, 12 and
14.

**Depends on:** 01/01 (`Disks`, `DiskInfo`, `VolumeKind`, `MacDisks`).

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The list](./01-the-list.md) | ✔️ done | 01/01 |
| 02 | [Kinds and read only](./02-kinds-and-read-only.md) | ✔️ done | 02/01 |
| 03 | [The space](./03-the-space.md) | ✔️ done | 02/01 |

In this order, one commit each: all three change `LocalZones`.

| After | The user sees |
| --- | --- |
| 01 | the labels, volumes mounted outside `/Volumes`; a stick put in place of another is another place |
| 02 | the icon of the kind, a lock, the bubble; a write to a read-only volume refused before it is planned |
| 03 | the space macOS calls available, the same number in the tab and in the question |

## What holds in every step

1. **No test lists the Mac's disks.** `MacDisks` is made by `Host::system` alone (and 01/01's own probe). Every test has
   a `FakeDisks` over a temporary folder.
2. **`Disks::list` is memory.** Whoever calls it may hold no lock of its own, but never waits for a disk by it.
3. **No lock over a watcher.** The watcher is cloned out of its lock and called with none held.
4. **The space still blocks.** Until 03/02 `LocalZones::list` reads each volume's space on its caller's thread, as
   today: a dead network volume holds the list until then. No step of this sub-plan may claim otherwise in a document.

## Conclusions

Built as designed, each step one commit, on 2026-12-14 and 15.

- **01, the list**: `LocalZones` over the port `Disks`, `MacDisks` in the app, `FakeDisks` in every test; the volumes
  folder, its watch and the crate that made it are gone, and with them [the folder watches that answer
  slowly](../../../known-issues/fixed/system-folder-watches-answer-slowly.md). A volume mounted anywhere is a zone; a
  key that stays with another epoch is another place.
- **02, kinds and read only**: `VolumeInfo`, `VolumeView`, the icons, the lock and the bubble; a write to a read-only
  zone is refused when it is requested. A read-only volume reached by a path of the startup disk's zone was left to the
  executor then; 04/05 refuses it there before the question (by its read-only flag alone, once per device).
- **03, the space**: the capacity macOS calls available, `statfs` where it says 0 (as on every image), one number for
  the tab and the question (`free_on`); `Volumes::device` was born here, earlier than the design said, so that the facts
  are not read where a device is all that is wanted. [The purgeable
  space](../../../known-issues/fixed/system-free-space-purgeable.md) is closed.
- Left to 06/03: the kinds of a real stick, card and SSD (`fixtures/disks/`), and whether reading the space asks for
  access.
