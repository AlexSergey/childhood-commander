# 022/01 — Measured first

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, macos, operations, scripts, docs

The ground of the global plan, and the two probes whose answers it rests on. First the port `Disks` with its pure rules
and `MacDisks`, which reads what macOS says of the disks and hears them come and go; then a writing probe, run on disk
images alone, that asks what FAT, exFAT, HFS+ and APFS do with names, inodes, marks and syncs. A throw-away probe gave
the answers of the design's table already: these two make them repeatable, and fill what it left open. The design:
[`../00-design.md`](../00-design.md), "Measured first", "The core: disks", "The Mac's disks"; decisions 5 to 7 and 9.

**Depends on:** plan [023](../../023-android-devices/readme.md), merged.

**After this plan** nothing looks different: the app composes `MacDisks` from 02/01 on.

## Steps

| #   | Step                                                          | Status      | Consumes | Needs                                |
| --- | ------------------------------------------------------------- | ----------- | -------- | ------------------------------------ |
| 01  | [The disks macOS names](./01-the-disks-macos-names.md)        | ✔️ done     | —        | this Mac; its disks are only read    |
| 02  | [What other disks do with files](./02-what-other-disks-do.md) | ✔️ done     | —        | four small images the runner makes   |

The steps run in the order of the table. 02/01 needs 01/01; plan 04, its first step too, needs 01/02.

## What holds in both probes

- **Never by a hook.** Both are `#[ignore]`d tests and, besides, stop at once unless the environment names them, so a
  bare `--run-ignored` run reads no disk and writes nothing.
- **Nothing of the user's is printed**: no label, path, serial number, maker, model, server or user name. A line is made
  of fixed words and numbers; the type of a line has no place for another text.
- **An answer that is not the design's goes to the design first.** The step stops and says which row differs. A row that
  decides how a file gets its name (01/02) goes back to the user before 04/02 is built; any other that breaks a step of
  04 is ruled by the controller before that step.

## Conclusions

Both probes are built and ran on 2026-12-14 on macOS 27.2; their answers are the design's "Measured first" (the design
was corrected by them first).

- **01/01, what macOS says of the disks**, read on this Mac's own disk and on disk images alone: every row the step
  asked held but one. A volume is described, mountable and without a path, for a moment before its mount and after its
  unmount; it would come and go as a tab at each plug. That was ruled while 05/04 was built: such a volume is listed as
  not mounted only after 1 s (`SETTLE`), and one the user unmounted at once.
- **01/02, what other disks do with files**, on new images of FAT32, FAT16, exFAT, HFS+ and APFS: no row of the first
  table differs from the throw-away probe before it, and the five questions on `._x` came out as assumed. Found on the
  way and measured by bare calls: on FAT a refused swap makes the next swap of the same name hang in the kernel for
  good, so no Replace asks FAT, exFAT or HFS+ for the swap, and the probe never asks FAT. The times of the syncs are in
  the design's table: a full sync for each file would take about four to sixty times as long as the groups of
  `settle.rs`, so nothing changed there.
- **Not measured, left to 06/03**: a stick, a card, an external APFS disk and a share; whether the volumes of an
  external disk with an APFS container beside another partition are told as one whole disk (`device`, the final
  review's fix); whether macOS asks for access when only the kinds and the space are read; the provenance mark on a real
  stick; a share remounted at one path between two looks. So this plan stays in progress until 06/03 has run.
