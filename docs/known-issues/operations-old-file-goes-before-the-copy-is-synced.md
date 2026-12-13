# The old file goes before its copy is on the disk for good

**Status:** open, to be fixed right after plan 023 (the user, 2026-12-13) · **Updated:** 2026-12-13

## Symptom

Found by reading, not seen. A file is moved to another volume, or copied over an old one with Replace, without the
verify. The report says that it is done. When the cable of the volume is pulled or the power goes right then, the new
file may be empty or cut, and the file it stands for is gone already.

## Cause

The disk's executor compares the size of the written copy (`check`, `crates/operations/src/executor/copy/file.rs`),
which the system answers from its memory. It does not ask for the bytes to be put on the disk. Then it removes the old
one:

- a move to another volume removes the source (`copy_moving` in `crates/operations/src/executor/copy.rs`, `remove_moved`
  in `executor/transfer.rs`);
- a Replace removes the old file after the swap (`swap_into_place` and `put_away_old`, `executor/copy/file.rs`).

Only the verify syncs the copy, as it reads it back past the cache (`open_uncached`,
`crates/operations/src/disk_copier.rs`). That is a plain `fsync`, which does not ask the disk to empty its own memory. A
saved list is synced before it takes its name (`executor/write.rs`). A move within one volume copies nothing.

The executor of the zones does it as it should be on the Mac's side: a full sync before a file counts as written, and
the folder synced before the source of a move goes (`DiskFiles`, `crates/operations/src/zones/disk_files.rs`).

## What was tried

Nothing on the disk's executor: plan 023 leaves its code as it is.

## Options left

- Sync the written file before it takes its name, and its folder before the source of a move goes, as `DiskFiles` does;
  where a volume has no full sync, a plain one. What it costs with many small files is not measured.
