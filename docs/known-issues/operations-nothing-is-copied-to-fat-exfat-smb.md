# Nothing can be copied to FAT, exFAT or SMB volumes

**Status:** open · **Updated:** 2026-12-13

## Symptom

Expected from the code, not measured on a real volume. A file copied or moved to a USB stick, a memory card or a network
share with such a file system fails, with a line in the report. It is the same from a phone. A Replace, a rename and a
saved list fail there too. No file is lost: the old file keeps its name, a move keeps its source, and the part that was
written is removed, or named when it cannot be. The folders of a copied tree are made and stay, without their files.

## Cause

Both executors write a file under a hidden name and give it its real one by the exclusive rename (`rename_new`,
`RENAME_EXCL`); a Replace is the atomic swap (`swap`, `RENAME_SWAP`), both in `crates/operations/src/deletion.rs`. The
side of the Mac in a run with a phone uses the same two (`crates/operations/src/zones/disk_files.rs`). Any error but
"the name is taken" fails the item, and nothing falls back to another way. These file systems are expected to refuse
both calls.

A new folder, a new empty file and a Resume need no rename.

## What was tried

Nothing. Plan 023 found it by reading. What was **not measured**: whether macOS refuses the two calls on each of these
file systems, and by which error.

## Options left

- Plan [022](../plans/022-volumes/readme.md) is to solve it: it measures the two calls first, then takes a name there in
  another way that replaces nothing. The user agreed to a way of their own for such volumes on 2026-12-13.
- A plain rename in place of the exclusive one is no option: it replaces in silence what took the name meanwhile.
