# More archive formats

**Since:** 2026-12-07

## Problem

Plan [016](../plans/016-archives/00-design.md) reads and writes ZIP, TAR, GZ, TGZ and 7Z and reads RAR. Other formats
turn up: BZ2, XZ and ZSTD compressed tars, disk images (ISO, DMG), CAB and older formats.

## Direction

- Each one more format behind the archive crate of plan 016, through a library under an allowed licence
  ([`../restrictions/dependencies.md`](../restrictions/dependencies.md)); read-only first.
- A disk image may rather be mounted by macOS and shown as a volume (plan
  [022](../plans/022-connections/00-design.md)).
- Open: which formats the user actually meets.
