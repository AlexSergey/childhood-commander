# A file `._x` that lies alone on a FAT or exFAT disk is lost when `x` is made beside it

**Status:** open · **Updated:** 2026-12-14

## Symptom

On a FAT or exFAT disk a folder holds a file `._x` and no `x`. Once anything named `x` is made or renamed there, `._x`
is gone, with no error and no line in the report. With this app a new folder or a new empty file does it; a copy or a
rename fails there before it can ([nothing is copied to FAT](./operations-nothing-is-copied-to-fat-exfat-smb.md)).

## Cause

macOS keeps the marks of `x` in `._x` on such disks, and takes a `._x` that was there before for a leftover. Measured on
2026-12-14 on disk images: `mkdir`, an exclusive create and a plain rename each remove it. On HFS+ and APFS it stays.

## What was tried

Nothing yet.

## Options left

- Plan [022](../plans/022-volumes/00-design.md), "Files on other disks", 3: a lone `._x` is looked for before
  `x` is made, and the item is left out with a line.
