# A walk goes on into a volume mounted inside a folder

**Status:** fixed ([plan 022, step
04/05](../../plans/022-volumes/04-files-on-other-disks/05-never-into-another-disk.md)) · **Updated:** 2026-12-15

## Symptom

A folder that holds a mount point (a disk image or a network volume mounted inside it, not under `/Volumes`) is walked
into that volume. A permanent delete of the folder removes the mounted volume's files too, a move across volumes removes
them after copying them, a copy copies them, and the question's size counts them.

## Cause

The executor's walk (`crates/operations/src/executor/walk.rs`, `walk`) reads each entry with `symlink_metadata` and
never follows a link, but it does not compare an entry's device with its folder's, so a folder on another device is
walked like any other.

## What was tried

Plan [022](../../plans/022-volumes/00-design.md), "Files on other disks", 4, built in step 04/05 (part A): `walk`
asks the port `Volumes` of each folder, the item itself too, whether another volume is mounted at it
(`is_mounted_at`: `false` at once on the device of the folder it is in; else `statfs` of the folder names the mount
point of its volume, held by device and inode, so a folder the system joins is none; what cannot be told is one).
Such a folder is listed as `FoundKind::Mounted` and never read: the plan of a copy or a move leaves it out with
`core.report.refused.mount-point`, a permanent delete keeps it and the folders above it with that line, an item that
is one is refused before the question, and nothing is merged into one at the destination, in both executors.

Before the fix, every removal still went through the single deletion point, after the question that names the items
and counts what was found; nothing was removed that the walk did not list, and a mount point inside a user's folder is
rare on macOS (volumes mount under `/Volumes`).

## Options left (before the fix)

- Stop the walk at a device change: keep the mount point as an item of its own (listed, refused with a line, never
  walked), so an operation never reaches into another volume it was not given.
- Refuse the whole operation when a walk meets a mount point, with the reach's words.
