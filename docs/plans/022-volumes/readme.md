# 022 — Volumes: disks, memory cards and disk images

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, system, macos,
operations, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-11 — the servers moved to plan [028](../028-servers/readme.md) (the user's decision); this plan
keeps the volumes.

## Goal

Every volume the Mac mounts becomes a zone of the panels: a USB drive, a memory card, an external disk, a disk image
or a network volume, with its label, kind, read-only state and the space macOS calls available; it ejects, unmounts
and mounts from its tab, and a slow volume never delays a listing. The design: [`00-design.md`](./00-design.md).

## Plans

1. **Volume kinds**: the kind and read-only state from DiskArbitration, `Capability::Write`, the zone tab's marks.
2. **Space**: the available capacity, the `statfs` fallback, the space read again during an operation.
3. **A slow volume delays nothing**: zones read off the listing's path with a time limit, the last listing of an
   unreachable network volume kept and marked.
4. **Eject, unmount and mount**: ⌘E, the tab's button and right-click menu, what blocks an eject said.

## Acceptance

- A USB drive, a memory card and an external disk appear with their name, kind and space, and eject from their tab;
  an eject that is blocked says why.
- A read-only volume refuses a write before the operation is planned.
- A network volume that stops answering is reported within seconds, the window stays responsive and the last listing
  stays shown, marked as not current.
- The known issues on purgeable space and on a slow volume delaying listings are closed.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
