# 022 — Volumes: disks, memory cards and disk images

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, engine, system, macos,
operations, modules, testing, sandbox, e2e, app, ui, scripts, docs

**Updated:** 2026-12-11 — the servers moved to plan [028](../028-servers/readme.md) (the user's decision); this plan
keeps the volumes. 2026-12-13 — the plans and their steps, from the design's "Implementation". 2026-12-14 — checked
against the code after plan 023, the file systems measured on disk images ([`00-design.md`](./00-design.md), "Measured
first"). Approved by the user the same day. 2026-12-15 — built up to 06/02, the docs checked against the code.

## Goal

Every volume the Mac mounts becomes a zone of the panels: a USB drive, a memory card, an external disk, a disk image
or a network volume, with its label, kind, read-only state and the space macOS calls available; it ejects, unmounts
and mounts from its tab, and a slow volume never delays a listing. The design: [`00-design.md`](./00-design.md).

## Plans

Argued in the design's "Implementation" ([`00-design.md`](./00-design.md)). Twenty-one steps, one commit each, but four
that land as two. They are built one after the other, in the order below, by one implementer at a time. Plan
[023](../023-android-devices/readme.md), which it starts from, is merged.

| # | Plan | Status | Steps | Depends on | What |
| --- | --- | --- | --- | --- | --- |
| 01 | [`01-measured-first`](./01-measured-first/readme.md) | 🔨 in progress | 2 | 023 | what macOS says of the disks, what other file systems do |
| 02 | [`02-volumes-as-zones`](./02-volumes-as-zones/readme.md) | 🔨 waiting for the user's look | 3 | 01/01 | the list, the kinds and read only, the space |
| 03 | [`03-slow-volumes`](./03-slow-volumes/readme.md) | 🔨 waiting for the user's look | 4 | 02 | the zones' worker, the space beside it, the limit, the last listing |
| 04 | [`04-files-on-other-disks`](./04-files-on-other-disks/readme.md) | 🔨 waiting for the user's look | 5 | 01 | itself after a rename, the name, the Replace, what is kept, never into another disk |
| 05 | [`05-eject-and-mount`](./05-eject-and-mount/readme.md) | 🔨 waiting for the user's look | 4 | 02, 03 | the system's calls, the engine, the tab, what is not mounted |
| 06 | [`06-cases-and-docs`](./06-cases-and-docs/readme.md) | 🔨 in progress | 3 | all | `volumes.toml`, the docs, real disks by hand |

1. **Measured first**
   1. [The disks macOS names](./01-measured-first/01-the-disks-macos-names.md)
   2. [What other disks do with files](./01-measured-first/02-what-other-disks-do.md) (on disk images)
2. **Volumes as zones**
   1. [The list](./02-volumes-as-zones/01-the-list.md)
   2. [Kinds and read only](./02-volumes-as-zones/02-kinds-and-read-only.md)
   3. [The space](./02-volumes-as-zones/03-the-space.md)
3. **Slow volumes**
   1. [The zones' worker](./03-slow-volumes/01-the-zones-worker.md)
   2. [The space beside it](./03-slow-volumes/02-the-space-beside-it.md)
   3. [The limit of a listing](./03-slow-volumes/03-the-limit-of-a-listing.md) (two commits)
   4. [The last listing](./03-slow-volumes/04-the-last-listing.md)
4. **Files on other disks**
   1. [Itself after a rename](./04-files-on-other-disks/01-itself-after-a-rename.md)
   2. [The name](./04-files-on-other-disks/02-the-name.md)
   3. [The Replace](./04-files-on-other-disks/03-the-replace.md)
   4. [What the disk keeps](./04-files-on-other-disks/04-what-the-disk-keeps.md) (two commits)
   5. [Never into another disk](./04-files-on-other-disks/05-never-into-another-disk.md) (two commits)
5. **Eject and mount**
   1. [The system's calls](./05-eject-and-mount/01-the-systems-calls.md)
   2. [The engine](./05-eject-and-mount/02-the-engine.md)
   3. [The tab](./05-eject-and-mount/03-the-tab.md) (two commits)
   4. [Not mounted](./05-eject-and-mount/04-not-mounted.md)
6. **Cases and docs**
   1. [The cases](./06-cases-and-docs/01-the-cases.md)
   2. [The docs](./06-cases-and-docs/02-the-docs.md)
   3. [Real disks by hand](./06-cases-and-docs/03-real-disks-by-hand.md) (the controller with the user, never an
      implementer)

06/03 runs on the user's USB stick and external SSD (decision 8).

## Acceptance

- A USB drive, a memory card and an external disk appear with their name, kind and space, and eject from their tab;
  an eject that is blocked says why.
- A read-only volume refuses a write before the operation is planned.
- A network volume that stops answering is reported within seconds, the window stays responsive and the last listing
  stays shown, marked as not current.
- A file, an empty one too, copies to a FAT, an exFAT and an HFS+ disk and back, and replaces one
  there. Nothing that was there is replaced without the question. After a cable pulled meanwhile every old file is
  whole, at its name or where the report says.
- A `._x` that lies alone on a FAT or exFAT disk is there after every operation (overruled by the user's decision 13 of
  the design: it stops nothing, as in Finder).
- A move to another disk removes its source only when the disk has the copy for good.
- The known issues on purgeable space, on a slow volume delaying listings, on the volumes' watcher and on a walk into a
  mounted volume are closed.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

**Not done yet**: 06/03, the disks by hand, has not run. Steps 01/01 to 06/02 are built, reviewed and, where they
write, run on disk images; the conclusions of each plan say what was measured and decided.

**The acceptance, as it stands**:

- A USB drive, a memory card and an external disk with their name, kind and space, ejected from their tab, a blocked
  eject saying why: built and played on simulated disks (`volumes.toml`); eject, unmount and mount tried once on an
  image of ours. Real disks: 06/03.
- A read-only volume refuses a write before the operation is planned: built, in the engine and in the executor.
- A network volume that stops answering is told within 5 s, the window goes on, the last listing is shown, marked: built
  and tested on simulated volumes; no real share was at hand.
- A file, an empty one too, to and from FAT, exFAT and HFS+, replaced there, nothing replaced without the question:
  built, run whole on images. A cable pulled during a copy: 06/03.
- A `._x` that lies alone on FAT or exFAT is there after every operation: built, run on images; dropped in 06/03 by the
  user's decision 13 (it stops nothing, as in Finder).
- A move to another disk removes its source only when the disk has the copy for good: built before this plan, and it
  holds on those disks.
- The known issues on purgeable space, a slow volume, the volumes' watcher and a walk into a mounted volume are closed.
- `npm run pre-push` and the docs: 06/03 runs the first; the second is 06/02.

**What the design gained while it was built** (each change is in [`00-design.md`](./00-design.md), where its contract
is): the space's port in the core, one thread a mount and no waiter; a listing's limit counted from the last entry, a
cancel that is no answer, a folder read in part never shown whole; a stale panel listed again in place, and the folder
asked for tried before the one shown; a volume told by its device and its epoch together, everywhere a run or an act
asks, the act carrying the epoch it was accepted on; an eject that takes the whole physical disk; a disk that does not
say whether it keeps marks has `._` files; a volume not mounted listed after 1 s, one the user unmounted at once; the
read-only refusal of a delete and a move in the executor, by the flag alone; the file answered about held by its
identity, size and date on every disk, a permanent delete's items so on FAT and exFAT; the swap never asked on FAT,
exFAT and HFS+; a removal that never crosses a device; `x` left alone beside a `._x` without marks; an act on a busy
disk refused (`disk-busy`); `Zones::has`; and the lines that say where an old file, a source whose disk went and a
delete's marks are (`kept.replaced-unknown`, `kept.source-disk-gone`, `kept.marks`). The agent's calls 25 to 37 wait
for the user's look.
