# The size of a folder counts a volume mounted inside it

**Status:** fixed (a fix outside any plan, 2026-12-18: [the engine's walk](../../../crates/engine/src/walk.rs)) ·
**Updated:** 2026-12-18

## Symptom

Read in the code. A folder that holds the mount point of another volume (a disk image attached at a folder of the home,
a share mounted inside a folder) is sized and counted with all that volume holds: the size of the folder, the count of
its entries and the space breakdown are too large, and the walk reads the other disk's names. A slow volume makes the
count slow. Nothing is written and nothing is lost.

## Cause

The engine's walk (`crates/engine/src/walk.rs`, used by the sizing, the count and the breakdown) lists each folder
through the zone's `FolderSource`, which tells a folder by its kind alone, not by its device. The operations' walk
(`crates/operations/src/executor/walk.rs`) does look at the device and never enters a mount point (plan 022, step
04/05), so a copy, a move and a delete do not.

## What was tried

Nothing: found by the review of plan 022, step 04/05, and left as it reads only.

## Options left

None: the first option was built.

## The fix

The first option. `Entry` has `other_volume`: the local source sets it for a folder at which another volume is mounted,
by the rule the operations' walk asks too (`is_mounted_at` in `crates/system/src/local_volumes.rs`: the devices differ
and the folder is its volume's mount point, or that cannot be told). The engine's walk counts such a folder as one
folder, size 0, and never lists it; the folder the user points at (the walk's top, a breakdown's level) is walked
whatever its volume. A breakdown line of a mount point counts as itself. Other sources leave the mark unset; the test
fake sets it with `FakeFolderSource::with_mount_point`.

The options considered before the fix:

- Give the listing's entries the device of each folder, and let the engine's walk count a folder on another device as
  itself, as a link is.
- Leave it: macOS's own windows count the same.
