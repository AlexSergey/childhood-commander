# Nothing may be copied to a network disk

**Status:** open · **Updated:** 2026-12-16

## Symptom

Read in the code; no network disk was measured.

A share mounted by macOS whose file system has no rename that never replaces, and refuses it with another error than
`ENOTSUP`: a copy, a move, a rename, a saved list and a Replace there fail. The folders of a copied tree are made and
stay, without their files. One that refuses the swap alone so: a Replace fails. A share that answers `ENOTSUP` takes
the ways round, as any disk does.

No file is lost: the old file keeps its name, a move keeps its source, and the part that was written is removed, or
named when it cannot be.

FAT, exFAT and HFS+ (a USB stick, a memory card, an older disk) were in this issue too, and are solved by plan
[022](../plans/022-volumes/00-design.md), steps 04/02 and 04/03; any disk that answers `ENOTSUP`, NTFS through a driver
that writes among them, by its decision 12.

## Cause

Both executors write a file under a hidden name and give it its real one by the exclusive rename (`rename_new`,
`RENAME_EXCL`); a Replace is the atomic swap (`swap`, `RENAME_SWAP`), both in `crates/operations/src/deletion.rs`.
Where these are missing there is a way round, an empty file of ours that takes the name (`deletion/by_name.rs`) and a
Replace by three renames (`deletion/by_renames.rs`), taken on the disk's answer `ENOTSUP` on any file system. Any
other error stays an error. Whether a share refuses the calls, with which error, and what it does instead, is not
known.

## What was tried

Nothing on a share: plan 022 measured FAT32, FAT16, exFAT, HFS+ and APFS on disk images ("Measured first" of its
design). A network disk was not at hand for it (its decision 8).

## Options left

- Run the writing probe of the disks on a share, with the user's word (plan 022, step
  [06/03](../plans/022-volumes/06-cases-and-docs/03-real-disks-by-hand.md)), and take its own error for the ways round
  when it means the same. Until then any error but `ENOTSUP` stays an error.
- A plain rename in place of the exclusive one is no option: it replaces in silence what took the name meanwhile.
