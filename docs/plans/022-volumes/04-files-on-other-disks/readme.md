# 022/04 — Files on other disks

**Status:** 🔨 in progress, waiting for the user's look · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core,
operations, system, macos, testing, scripts, docs

A file, an empty one too, is copied to, renamed and replaced on a FAT, an exFAT or an HFS+ disk, and nothing that was
there is lost for it. First what an item is told by after a rename of our own, as FAT and exFAT give an empty file
another inode each time; then the name that never replaces, the Replace by three renames, what such a disk keeps, and
last that nothing goes on into another disk. The design: [`../00-design.md`](../00-design.md), "Files on other disks",
"Measured first", "Test doubles and fixtures"; decisions 7 to 10; agent's calls 17 to 19.

**Depends on:** 01/02, whose answers are those of the design's first table. Any other answer about a rename, a swap, an
inode or a `._x`: 02 and 03 are not begun before the user has seen it. 01/02 also answers the five questions of the
design's second table that name it: where one is not as assumed, the controller rules before the step it breaks.

**This is the most dangerous plan of 022**: it changes how the user's files are named and replaced.

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [Itself after a rename](./01-itself-after-a-rename.md) | ✔️ done | 01/02 |
| 02 | [The name](./02-the-name.md) | ✔️ done | 04/01, 01/02 |
| 03 | [The Replace](./03-the-replace.md) | ✔️ done | 04/01, 04/02, 01/02 |
| 04 | [What the disk keeps](./04-what-the-disk-keeps.md) | ✔️ done | 04/02, 04/03, 01/02 |
| 05 | [Never into another disk](./05-never-into-another-disk.md) | ✔️ done | 04/01, 04/04 |

Strictly in this order. 04 and 05 land as two commits each, part A and part B, each building and passing and a task of
its own. 03 is one task, as its part B is small; it may land as two commits.

## What holds in every step

- **On the Mac's own disk (APFS) the calls stay as they are**: the exclusive rename and the atomic swap, by path. A way
  round is reached only by `ENOTSUP` of the call it stands for, and only on a file system named in the design
  (`msdos`, `exfat`; `hfs` for the Replace alone). Every other error, and every other file system, fails as today.
- **No look of `executor/copy/settle.rs` is weakened.** 01 changes what is compared, never whether it is compared. What
  is not surely ours is never removed: it stays and has its line.
- **Only `deletion.rs` removes, replaces or renames.** Its row in `DELETION_POINT_ALLOWLIST` goes from 8 to 9 in 02 and
  stays there.
- **What is left is said**: an empty file of ours, an old file aside, a temporary file. Each such line sets
  `Run::has_changed`, so the run never ends `Refused`.
- **No test needs a real disk.** The ways round run on a temporary folder through `Renames::Plain`. What a real FAT does
  is 01/02's and 06/03's.
- Two executors, one rule: what both need (`is_renamed`, the names of an old file, a lone `._x`) is one function.

## Conclusions

Built on 2026-12-14 and 15, 04/04 and 04/05 in two commits each, after many review rounds. A file, an empty one too,
is copied, moved, renamed and replaced on FAT, exFAT and HFS+, from a phone too, and a `._x` that lies alone is never
lost by us.

- **Decided while it was built** (in the design and in [deletion safety](../../../restrictions/deletion-safety.md)):
  a move within a volume removes the old file of a Replace only while the new one is in place, and `discard` only the
  file the run wrote; the file answered about is held by kind, device, inode, size and date on every disk, the items of
  a permanent delete so on FAT and exFAT; an item written to all the time is "being written to"; the swap is never
  asked on FAT, exFAT and HFS+; `x` beside a `._x` without marks is left alone where it would be removed or replaced; a
  folder of `._` files alone is not removed with them; a removal never crosses a device, and the walk lists a folder
  through the descriptor it checked; the read-only refusal reads the flag alone, once per device. The final review
  added that a disk is told by its device and its epoch together (macOS gives the number to the next disk), that a
  volume which does not say whether it keeps marks has `._` files, and that no line names the wrong place of an old
  file, a source whose disk went or the marks a delete kept.
- **On disk images, by hand**: whole runs of both executors on new images of FAT32, exFAT and HFS+, one at a time with
  a watchdog. On 04/03's code the phone's 48 cases passed on the three and every single Replace of the disk's executor
  was as expected; a folder moved within FAT and exFAT with Replace for all left `._._x` files and no line, which 04/04
  found to be macOS's marks on every new file and fixed. After 04/04 and after 04/05 part A both runs passed on the
  three, with no hang. The run on the final code hung on exFAT, but not in our code: the image test's own clean-up,
  `rm -rf` of a folder that held only the user's `._u`, entered macOS's removal of `._` files inside the removal of
  the folder, which never came back (seen in a sample of `rm` and in the system's log). On new images that removal
  deletes a lone `._u` (measured), and some 7 000 rounds of the same calls, on new images, did not hang again. The app
  never takes that path: it lists a folder before removing it and removes none that holds anything (deletion safety, "A
  `._x` that lies alone"). The image tests were run again on the docs' commit (784f07c3) with a clean-up that removes
  the entries first, depth first: both passed on FAT32, exFAT and HFS+, with no hang.
- **What it costs on the Mac's own disk**: a copy of 10 000 files of 4 KiB within one APFS volume, release build,
  three rounds: 4.21 to 4.46 s before 04/05 part B's look at the device before each make, 4.25 to 4.29 s after it.
- **Known issues**: [a walk into a mounted volume](../../../known-issues/fixed/operations-walk-crosses-mount-points.md)
  is closed; [a lone `._x`](../../../known-issues/operations-lone-sidecar-is-lost-on-fat-and-exfat.md) was closed
  here and is parked again since 06/03 (the user's decision 13);
  [nothing copied to network disks](../../../known-issues/operations-nothing-is-copied-to-network-disks.md) stays open
  for them alone; new: [the size of a folder that holds a mount
  point](../../../known-issues/fixed/engine-sizing-walks-into-mounted-volumes.md) and [a lock not set back in
  silence](../../../known-issues/operations-lock-not-set-back-is-silent.md).
- **Left to 06/03**: the writing probe on the stick and on a share, and a share's file system added to the ways round
  only if it passes; a share that rounds dates late would keep every source of a move.
