# Test cases by hand

The checks a person runs on a real Mac **before every release**: what the autotests cannot hold (the system's Trash,
Finder, the real window, real volumes, the keyboard on real hardware, quitting). They are kept and grown from release
to release; a walk by hand of a single plan is a one-off, these are run again every time.

A bug found by a run gets its fix and an autotest where one can hold it, and a case here when only a person can see it.
A defect we keep for now goes to [`../known-issues/`](../known-issues/README.md) and its case says so.

## Format

One file per area, `<area>.md`, with its setup, then its cases: an id (a short prefix of the area and a number, such
as `CP-01`), the steps, what must happen. A case an agent runs is written in the form of
[testing](../testing.md), "Checks by hand": its columns, its stops, who does each act.

## Files

| File                     | Area                                                                                                         |
| ------------------------ | ------------------------------------------------------------------------------------------------------------ |
| [`volumes.md`](./volumes.md) | Disks, memory cards and disk images: the acts an agent runs through the tools, with the user at the Mac |

## Results

The results of each run, one column per release: ✔️ passed · ❌ failed (the link says what was done) · ⚠️ passed with a
known issue · — not run.

| Case   | What |
| ------ | ---- |
| VO-06 | [`volumes.md`](./volumes.md): a tree copied to the disk and back, verified |
| VO-07 | [`volumes.md`](./volumes.md): a conflict: skip, keep both, Replace, a name in another case |
| VO-08 | [`volumes.md`](./volumes.md): locked files copied over each other |
| VO-09 | [`volumes.md`](./volumes.md): renames, a taken name |
| VO-10 | [`volumes.md`](./volumes.md): a new folder, a new file, the moves, a copy under a new name |
| VO-11 | [`volumes.md`](./volumes.md): a move of a selection and back |
| VO-12 | [`volumes.md`](./volumes.md): a lone `._x` beside a new `x` |
| VO-13 | [`volumes.md`](./volumes.md): a tag kept, a `._` file trashed with its file |
| VO-14 | [`volumes.md`](./volumes.md): to the Trash and a permanent delete |
| VO-15 | [`volumes.md`](./volumes.md): the space going down; a cancelled copy leaves whole files |
| VO-16 | [`volumes.md`](./volumes.md): a copy larger than the free space refused |
| VO-19B | [`volumes.md`](./volumes.md): a disk image taken away during a copy, a Replace and a move |
| VO-21 | [`volumes.md`](./volumes.md): a read-only image refuses writes |
| VO-22 | [`volumes.md`](./volumes.md): two images of one name |
| VO-23 | [`volumes.md`](./volumes.md): an image mounted inside a folder is left alone |
| VO-SP | [`volumes.md`](./volumes.md): the speeds beside `cp` |
