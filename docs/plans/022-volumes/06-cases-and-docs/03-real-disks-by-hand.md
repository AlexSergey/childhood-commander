# 022/06/03 — Real disks by hand

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** macos, operations, docs

The last step of the global plan: the user's USB stick and external SSD (decision 8) read and written by the probes,
then shown in the two panels of a **release build**, every operation on files made for it, a cable pulled in the middle
of a copy, an eject with a file open elsewhere, the speeds, the conclusions, the full checks, the user's look. The
design: [`../00-design.md`](../00-design.md), "Measured first", "Testing"; "Acceptance" of [the global
plan](../readme.md).

## Who does what, and where the agent stops

**This step is the controller's, with the user at the Mac. It is never given to an implementer.** An agent may run the
checks and the build of "Before the disks", fix a defect found, and write the conclusions. **There it stops and
reports**: it does not start the app, attaches no image, and runs nothing that names a real disk.

The controller asks in the chat and **waits for a yes in the user's own words** at each of these. A yes to one is not a
yes to the next, nor to the other disk:

| Stop | Before | What is asked |
| --- | --- | --- |
| S1 | the reading probe with the disks plugged in | may it read what macOS says of them? Nothing on them is opened |
| S2 | the writing probe, **once for each disk** | the folder the user made on it; that it is empty; go? |
| S3 | the acts that write, **once for each disk** | the folder `Commander` on it; go? |
| S4 | act 19, the pulled cable | is **everything** on that stick to be lost without harm? Without a clear yes: on an image (19b) |
| S5 | the end | may what was made be deleted? The user deletes `Commander`, or says that the app may |

- **Nothing is formatted, erased, partitioned or repaired**, whatever a disk's file system is. A kind of file system
  that neither disk has is tried on an image.
- **Nothing is written outside the folder `Commander`** the user made on a disk, and the Mac's folder of act files.
- **The cable of the SSD is never pulled**, only the stick's. A cable pulled while a disk writes can damage the disk's
  own tables, and with them files that nobody touched; no program can promise otherwise.
- **The first eject, unmount and mount of the whole step are on an image of ours** (act 20, then 17 and 18 there), as no
  test ever made these calls. Then the stick, then the SSD.
- No label, file name, maker, model or serial number of the user's goes to the repository, a commit or a report. The
  disks are "the stick" and "the SSD", with their file system.

## Consumes

01/01: `disks::probe::reads_the_disks`. 01/02: `volume_probe::asks_a_disk`, the images' commands. 04: the fallbacks and
their list of file systems. 05: eject, unmount, mount. 06/01, 06/02: the cases pass, the docs are checked. The release
mode of `compose` (`DiskRule::All`).

## Files

- `docs/plans/022-volumes/00-design.md` — the second table of "Measured first" filled or said to be not measured.
- `docs/plans/022-volumes/{01-measured-first,…,06-cases-and-docs}/readme.md` and `readme.md` — the conclusions, the
  statuses; `docs/plans/README.md` — the row, once the user has looked.
- `fixtures/disks/{stick,ssd}.toml` (new) — their descriptions, without names and serial numbers.
- `docs/known-issues/`, `docs/deferred/`, `docs/testing.md` — what was found and is lived with; the numbers of tests.
- `crates/…` — only a rule of the kinds that a real disk proves wrong, or a measured constant, with its test; a defect
  is fixed in a commit of its own before this one, with a test that fails first.

## Produces

### 1. Before the disks

No disk is plugged in, no word of the user's is needed.

- `npm run pre-push`, `npm run test:e2e`, every golden and screenshot unchanged;
  `cargo clippy --release --workspace --all-targets --locked -- -D warnings`; `cargo nextest run --release
  -p commander-app -p commander-macos -p commander-operations`.
- `npm run build`; the app is started from the built bundle, not from `npm run dev`.
- The Mac's folder of act files, made by the controller in a place the user names: `a.txt`; `b.txt`; an empty file;
  `photo.jpg`, a copy; a tree of three levels with an empty folder and an empty file; names with an accent, a long one,
  one with `:` and one with `?`; a file with a lock, one with permissions `0600`, one with a tag; one file of 2 GB and
  1 000 of 100 kB, generated. A list of their sizes and hashes beside it.
- Three images, FAT32, exFAT and HFS+, of 3 GB, made as in 01/02 but attached by a double click, so they are seen; and
  one image with **two** volumes.

### 2. The probes

After S1: `COMMANDER_DISKS_PROBE=now` with both disks in, then `watch` while the user ejects one in Finder and plugs it
in again. After S2, on each disk: `COMMANDER_VOLUME_PROBE=<the empty folder>`, as in 01/02. Each must end `left: 0`.

| Question of the design | From |
| --- | --- |
| how the stick and the SSD describe themselves; is an APFS disk's protocol its cable's | the lines of `now`; the two fixtures |
| are the volumes of a disk with APFS known to be one disk | `same whole disk` |
| the writing table, on a real FAT, exFAT or other disk | the writing probe, held against the design's, row by row |
| the time of the syncs on a real stick | the same; what a move of 1 000 files costs by it |

**An answer that differs stops the step**; the controller decides with the user, and the acts do not begin. A file
system that is not `msdos`, `exfat`, `hfs` or `apfs` gets no fallback by this step alone.

**The network disk**: the user named none (decision 8), so it is not measured and stays out of the fallbacks: the known
issue on network disks stays open, and acts 24 and 25 are left out and said so. Should the user have one after all, it
has its own S1, S2 and S3, and the result is written; the fallback for it is a change of the code, with its tests.

### 3. The disks in the app

The user does each act, or says the controller may; the screen is held against "what must be seen". **W** writes to the
disk, after S3 alone. "The disk" is each of the two in turn unless one is named; what neither has is done on an image.

| # | | Do | What must be seen |
| --- | --- | --- | --- |
| 1 | | Start the app with no disk in; plug the stick in, then the SSD | a tab each within a second or two, its name, its icon, its space; the panels where they were; the window at once, however busy the Mac |
| 2 | | Hold the pointer over each tab, then focus it by the keyboard | its kind in words: removable, external; "Read only" only for one that is |
| 3 | | Open the disk for the first time | macOS asks for the access, with our sentence; **note whether it asked already at act 1**, before anything was opened |
| 4 | | Say no to it once (System Settings takes it back), open the disk again; then allow it | "You may not open that folder." or the words that are there; the panel keeps its folder; after the yes it opens |
| 5 | | Compare the space under the tab with Finder's | the same figure, for the startup disk too |
| 6 | W | Copy the tree to the disk with the check on, then back to another folder of the Mac; compare the two with the panels' compare, then the hashes | whole, the empty file and the empty folder too; on FAT and exFAT **one** line on permissions and marks; the names with `:` and `?` refused with their reason |
| 7 | W | Copy `photo.jpg` again: Skip; again: Keep both; again: Replace; then `PHOTO.JPG` | as asked; after the Replace the new one under the name and no hidden file (`ls -la`); a conflict for the other case |
| 8 | W | Replace by the locked file, and a locked file by another | as on the Mac's disk: asked, the lock where it was |
| 9 | W | Rename a file, an empty file and a folder; another case of a name; a rename onto a taken name | done; the taken name refused; nothing lost |
| 10 | W | New folder; new file; move between two folders of the disk; move into a new folder; copy under a new name | as on the Mac's disk |
| 11 | W | Move from the Mac to the disk and back: `b.txt`, the empty file, the tree | the source gone only at the end; each whole |
| 12 | W | On FAT or exFAT: put `._x` there alone with the Terminal, then make a folder `x`, copy a file `x`, rename one to `x` | each left out with its line; `._x` there with its bytes after each |
| 13 | W | On FAT or exFAT: a file with a tag, copied there; then its delete, and the delete of its folder | no `._` line in a question or a report; nothing left; the folder gone whole |
| 14 | W | To the Trash, then Delete permanently, each on a file made for it | in the disk's Trash, or the question for a permanent delete; only that item gone |
| 15 | W | Copy the 2 GB file there, watch both tabs; cancel in the middle of another | the space of the disk goes down while it runs; after the cancel nothing left, not a hidden file |
| 16 | W | Fill an **image**, not a disk: copy more than fits | the note in the question; that file fails by its line; what was there is whole |
| 17 | | On an image first, then on the disk. While a copy to it asks its question, then while it runs: eject by the button, by `⌘E`, by the menu | refused, naming the operation; the copy goes on |
| 18 | | On an image first, then on the disk. Open a file of it in another program; eject | refused, the program named, or the system's words; the disk stays. Close it: the eject works, the panels go home, macOS does not complain as the cable is pulled |
| 19 | W | **After S4, the stick alone**: copy the 2 GB file to it and pull the cable; the same during a Replace of it; the same during a move of the 1 000 files. Plug it in after each | the panel home, the run ended with its report; nothing written to a folder of the Mac's in its place (look at the mount point's parent); **every old file whole**, at its name or where the report says; every source of the move on one side whole; no half file under a real name |
| 19b | W | Without the yes of S4: the same on the exFAT image, taken away by the controller with `hdiutil detach -force` on that image's own mount point, its name read twice | the same. It says nothing of a real cable: written so |
| 20 | | **Before every other eject.** The image with two volumes: one in each panel; unmount one by the menu; mount it again; eject | one tab greyed, saying how to mount it; back after Mount; the eject takes both, both panels home |
| 21 | | Open an image that is read only; copy to it, delete on it, rename on it; copy from it | a lock on the tab; the first three refused at once; the last one works |
| 22 | | Two images of one name at once | two tabs with names of their own, each its files |
| 23 | | Mount an image inside `Commander` of the Mac's folder (`hdiutil attach -mountpoint`, an image made for it), then size, copy and delete permanently the folder above | a tab; the folder's size without the image; a line that it is another disk; the image's files whole |
| 24 | | A network disk, if there is one: open it, then cut the network while it lists and while it is shown | within 5 s "does not answer", the window alive, the last rows muted and marked; after the network is back, current by itself |
| 25 | W | The same: copy to it and from it | from it: works. To it: fails with a line as today, nothing lost, unless the fallback was added |
| 26 | | Pull the stick out while nothing runs, plug it into another port; eject, plug in again | its tab goes and comes; a panel on it goes home |
| 27 | | Put the Mac to sleep with the disk in a panel; wake it | the tab there, the listing works, the window never waits |
| 28 | | Quit while a copy to the disk runs | the app ends within its 5 s; no half file under a real name |

An act that shows anything else stops the list: it is written down, fixed with a test on a fake that fails first, and
the list goes on from the first act the fix touches. **An old or a source file that is not whole stops the step for
good**: no further act writes to a disk until the user and the controller have decided.

### 4. The speeds

In the app, by the operation's own start and end, twice each: the 2 GB file and the 1 000 files copied to each disk and
from it, and the 1 000 files **moved** to it. Beside them the same copy made with `cp`, so what the app adds is seen,
and what the syncs cost a move. A folder of 1 000 entries listed. There is no bar yet: the numbers are written, and a
move that takes more than twice the copy is told to the user as a question, with what could be done.

The acts left for later (19b, 21 to 23, 12, 13 and 16 again on the FAT stick, the SSD's 6 to 16, the speeds) are run
from [`docs/test-cases/volumes.md`](../../../test-cases/volumes.md) by an agent (plan 029).

### 5. The end

After S5 `Commander` goes from each disk, the images are detached and removed, the act files go. Each disk is ejected by
the app as its last act.

In the global plan's `readme.md`, "Conclusions": what was built, in how many commits; the table of the disks in words;
the speeds; what such disks do not keep; the assumptions that fell and what replaced them; the known issues; what was
**not** tried (a memory card, a network disk, whatever else was left out); what the user has still to look at. In each
plan's `readme.md` its own.

## Tests

None new, but one per defect found (a fake that does what the real disk did), and
`every_recorded_description_has_its_kind` with the two fixtures.

## Checks

- "Before the disks" above; after the last change `npm run pre-push` again, on the branch's last commit
- `git diff main` read once for a label, a file name of the user's, a server, a maker, a model, a serial number: none
- `hdiutil info` names none of the images; nothing of ours is on either disk

## Docs

Every file above. The plan is ✔️ done only when the user has looked; until then its row stays 🔨 in progress.

## Commit

`docs(docs): plan 022 — real disks tried by hand, the speeds and the conclusions`
