# 022 — Volumes: disks, memory cards and disk images

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** core, engine, system, macos,
operations, modules, testing, sandbox, e2e, app, ui, scripts, docs

**Updated:** 2026-12-11 — the servers moved to plan [028](../028-servers/readme.md) (the user's decision); this plan
keeps the volumes. 2026-12-13 — the plans and their steps, from the design's "Implementation".

## Goal

Every volume the Mac mounts becomes a zone of the panels: a USB drive, a memory card, an external disk, a disk image
or a network volume, with its label, kind, read-only state and the space macOS calls available; it ejects, unmounts
and mounts from its tab, and a slow volume never delays a listing. The design: [`00-design.md`](./00-design.md).

## Plans

Argued in the design's "Implementation" ([`00-design.md`](./00-design.md)). Twenty-one steps, one commit each; their
files are written when the design is approved. It starts when plan [023](../023-android-devices/readme.md) is merged.

| # | Plan | Status | Steps | Depends on | What |
| --- | --- | --- | --- | --- | --- |
| 01 | `01-measured-first` | 📝 draft | 2 | 023 | what macOS says of the disks, what other file systems do |
| 02 | `02-volumes-as-zones` | 📝 draft | 3 | 01/01 | the list, the kinds and read only, the space |
| 03 | `03-slow-volumes` | 📝 draft | 4 | 02 | the zones' worker, the space beside it, the limit, the last listing |
| 04 | `04-files-on-other-disks` | 📝 draft | 5 | 01 | the name, the Replace, what is kept, never into another disk, the sync |
| 05 | `05-eject-and-mount` | 📝 draft | 4 | 02, 03/01 | the system's calls, the engine, the tab, what is not mounted |
| 06 | `06-cases-and-docs` | 📝 draft | 3 | all | `volumes.toml`, the docs, real disks by hand |

1. **Measured first**
   1. The disks macOS names
   2. What other disks do with files (on disk images)
2. **Volumes as zones**
   1. The list
   2. Kinds and read only
   3. The space
3. **Slow volumes**
   1. The zones' worker
   2. The space beside it
   3. The limit of a listing
   4. The last listing
4. **Files on other disks**
   1. The name
   2. The Replace
   3. What the disk keeps
   4. Never into another disk
   5. For good before the old goes
5. **Eject and mount**
   1. The system's calls
   2. The engine
   3. The tab
   4. Not mounted
6. **Cases and docs**
   1. The cases
   2. The docs
   3. Real disks by hand

04 can be built beside 02 and 03. Two questions are open (the design's "Open questions"): steps 04/01 and 04/02 wait for
01/02 and the user's answer to the first, 06/03 for the user's disks, the second. No other step waits.

## Acceptance

- A USB drive, a memory card and an external disk appear with their name, kind and space, and eject from their tab;
  an eject that is blocked says why.
- A read-only volume refuses a write before the operation is planned.
- A network volume that stops answering is reported within seconds, the window stays responsive and the last listing
  stays shown, marked as not current.
- If the user agrees to the first open question: a file copies to a FAT and an exFAT disk and back, and replaces one
  there. Nothing that was there is replaced without the question. After a cable pulled meanwhile every old file is
  whole, at its name or where the report says.
- A move to another disk removes its source only when the disk has the copy for good.
- The known issues on purgeable space, on a slow volume delaying listings, on the volumes' watcher and on a walk into a
  mounted volume are closed.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
