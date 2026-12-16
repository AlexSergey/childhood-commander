# A disk of an unknown kind may hang in the kernel after a refused swap

**Status:** parked · **Updated:** 2026-12-16

## Symptom

Not seen; read in the code and measured on FAT alone.

A Replace on a disk whose file system has no swap, and is none of FAT, exFAT and HFS+, asks the system for the swap,
and goes the three renames on its refusal. On FAT a refused swap makes the next swap of the same name hang in the
kernel for good, so a second Replace of the same file would never end, and nothing in the app could stop it. A disk of
another kind may do the same.

Nothing is lost by it: the refused swap changes nothing, and the first Replace is done by the three renames.

## Cause

The way round is chosen by the disk's answer (the user's decision 12 of plan
[022](../plans/022-volumes/00-design.md)): `swap` in `crates/operations/src/deletion.rs` asks every disk but those of
`SWAPPED_BY_RENAMES` (`msdos`, `exfat`, `hfs`), so that a Replace works on every file system. Which kinds hang after a
refused swap is known only for those measured: FAT does, exFAT does not over 100 rounds. NTFS through a driver that
writes passed the probe's few swaps, not yet the second swap of one name after a refused one in a loop: the real-disk
gate of 06/03 asks two Replaces of one file in a row.

## What was tried

The probe of the disks (`crates/operations/src/volume_probe.rs`) asked FAT, exFAT, HFS+ and APFS on images, and a real
FAT stick and a real NTFS stick in plan 022, step 06/03. Remembering a disk as one without a swap after its first
refusal would not help: the hang comes with the second swap of the same name, and the first is the one asked.

## Options left

- Measure each new kind with the probe and add the one that hangs to `SWAPPED_BY_RENAMES`.
- Never ask a disk that is not APFS for a swap: every Replace there would be three renames, as on FAT, also where the
  disk has one; the user chose to ask.
