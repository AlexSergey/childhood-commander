# A lock that cannot be set back after a Replace stopped is not said

**Status:** open · **Updated:** 2026-12-15

## Symptom

Read in the code. A Replace of a locked file that the user answered "Yes, replace" about takes the lock off the old
file right before it is put aside. When the Replace stops before the end (the disk refused a rename, the run was
cancelled) the old file is given back its name, or a visible one, and its lock is set again. When that last act fails,
no line of the report says that the old file is now unlocked. The file is whole, at the place the report names. On the
Mac's side of a run with a phone the same holds for an old file left aside: its line names where it is, not that its
lock is off.

## Cause

The disk's executor sets the lock back on the old file where a stopped Replace left it by `relock`
(`crates/operations/src/executor/ours.rs`), which does not answer whether it could; after it the file is taken as whole
all the same. `DiskFiles::not_swapped` (`crates/operations/src/zones/disk_files.rs`) does not look at the answer of its
`lock` for an old file aside either. What is said:

- a lock that was taken off and not given back because the item went away meanwhile (`core.report.failed.left-unlocked`,
  `Unlocked`, `executor/conflict.rs`), on both sides;
- on the Mac's side of a run with a phone, an old file back at its name whose lock cannot be set back
  (`failed.left-unlocked`), as one that was not renamed at all;
- in the disk's executor, an old file that is no longer anywhere it was put: as nobody knows where it is, its lock
  cannot be set back, and its line says so (`core.report.kept.replaced-unknown-unlocked`, `lost`,
  `executor/copy/old.rs`).

## What was tried

Noted by the final review of plan 022; its last round made the two cases above loud (the old file back at its name
on a phone's run, the old file no longer where it was put).

## Options left

- Let `relock` and the `lock` of `DiskFiles::not_swapped` answer, and give each of their callers a line that says the
  lock is off beside the one it has (`core.report.failed.left-unlocked` says the file was not replaced, so an old file
  aside needs a text of its own).
