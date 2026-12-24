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
| [`navigation.md`](./navigation.md) | Filters, history, places, go to folder, both panels, favourites: the acts an agent runs, with the user at the Mac |
| [`viewer.md`](./viewer.md) | The viewer, the quick view and Quick Look: mostly the user's own acts, with an agent that reads the window |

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
| NV-01 | [`navigation.md`](./navigation.md): hidden files shown and left out |
| NV-02 | [`navigation.md`](./navigation.md): the quick filter, the filter by mask, both cleared |
| NV-03 | [`navigation.md`](./navigation.md): quick search typed on the keyboard |
| NV-04 | [`navigation.md`](./navigation.md): back and forward, a folder gone from the history |
| NV-05 | [`navigation.md`](./navigation.md): the Mac's folders and the list of places |
| NV-06 | [`navigation.md`](./navigation.md): go to a folder by its path, its refusals and its completion |
| NV-07 | [`navigation.md`](./navigation.md): swap, mirror, open in the other panel, the linked panels |
| NV-08 | [`navigation.md`](./navigation.md): the panels and the history kept between launches, and not |
| NV-09 | [`navigation.md`](./navigation.md): favourites added, grouped, carried and removed with their folder |
| NV-10 | [`navigation.md`](./navigation.md): a favourite on a disk taken away, and a disk of the same name |
| VW-01 | [`viewer.md`](./viewer.md): the keys on the real keyboard, a Cyrillic layout, the focus back in the panel |
| VW-02 | [`viewer.md`](./viewer.md): a file of 2 GB: its end, the scroll bar, find and its cancel, the memory |
| VW-03 | [`viewer.md`](./viewer.md): encodings, wrap, selection, copy by the key and by the Edit menu, colours |
| VW-04 | [`viewer.md`](./viewer.md): each format of picture, zoom by the wheel and by a pinch, a camera's own files, FAT and exFAT |
| VW-05 | [`viewer.md`](./viewer.md): through a folder of photos, marks, the slideshow |
| VW-06 | [`viewer.md`](./viewer.md): a large table and the trees |
| VW-07 | [`viewer.md`](./viewer.md): a document, its links and the question before the browser |
| VW-08 | [`viewer.md`](./viewer.md): a page: its copy, its links, the web view's menu, no connection to the web |
| VW-09 | [`viewer.md`](./viewer.md): the quick view: a held arrow, the panel given back, the keyboard |
| VW-10 | [`viewer.md`](./viewer.md): the system's thumbnail, the app that opens a file, the Quick Look panel |
| VW-11 | [`viewer.md`](./viewer.md): a disk image and a share taken away while a file is shown |
| VW-12 | [`viewer.md`](./viewer.md): a phone's files, a file in the cloud |
| VW-13 | [`viewer.md`](./viewer.md): light and dark, a narrow window, contrast, motion, VoiceOver |
| VW-14 | [`viewer.md`](./viewer.md): the agent's commands and what it reads, held keys over questions, an older build on the same data |
| VW-15 | [`viewer.md`](./viewer.md): macOS 13 |
