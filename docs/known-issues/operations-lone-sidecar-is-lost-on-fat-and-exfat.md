# A file `._x` that lies alone on a FAT or exFAT disk is lost when `x` is made beside it

**Status:** parked (the user's accepted risk, decision 13 of [plan 022](../plans/022-volumes/00-design.md)) ·
**Updated:** 2026-12-16

## Symptom

On a FAT or exFAT disk a folder holds a file `._x` and no `x`. Once anything named `x` is made, renamed, copied or moved
there, `._x` is gone or has become the marks of `x`, with no error and no line in the report. Finder does the same.

## Cause

macOS keeps the marks of `x` in `._x` on such disks, and takes a `._x` that was there before for a leftover. Measured on
2026-12-14 on disk images: `mkdir`, an exclusive create and a plain rename each remove it. On HFS+ and APFS it stays.

## What was tried

Plan [022](../plans/022-volumes/00-design.md), step 04/04: before `x` was made on a volume with `._` files, in both
executors, `._x` was looked for in the folder opened for the act; when it was there the item was left out with a line,
and a rename, a new folder or a new file asked its name again. On a real FAT stick in 06/03 that refused a new folder
`x` for a `._x` the user had never seen, and the user did not accept it: the app acts as Finder does (decision 13,
ruling C43). The look, its line and its key were removed.

## Options left

None wanted: a `._x` beside its `x` still goes with `x` and is not listed, an item `._x` is still not written beside its
`x`, and `x` beside a `._x` of its own is still left alone where it would be removed or replaced. Only a lone `._x` may
be lost, as with Finder.
