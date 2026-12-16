# 029/06/01 — The form

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** docs

The form of a check by hand an agent can run, written in [testing](../../../testing.md) and in [the test
cases](../../../test-cases/README.md), and its first file: `docs/test-cases/volumes.md`, plan 022's acts left for later
(19b, 21 to 23 on disk images; 12, 13 and 16 again on the FAT stick; the SSD's acts 6 to 16; the speeds), each with its
stop, who does it, the tools and their arguments, what the window and the journal must say, and what only the user
sees. The design: [`../00-design.md`](../00-design.md), "How a hand check is written so an agent can run it"; decision
8; agent's call 39.

**After this step** 06/03 has a list it can run act by act; nothing is run here.

## Consumes

- 02/01 to 02/03: the tools, their arguments and results as the design's table gives them (`read_window`,
  `read_report`, `read_log`, `read_trace`, `list_commands`, `run_command`, `open_zone`, `open`, `open_parent`,
  `activate_panel`, `put_cursor`, `select`, `answer`, `cancel_operation`, `wait_until`), `agentMay` on each answer of
  the question, the refusal `needs-the-user`.
- 03/03: the line of an agent's configuration in `docs/testing.md`.
- 05/02 to 05/04: the journal's acts and their words (05/02's and 05/03's tables), `read_trace`, the Help menu's
  "Write a debug journal of operations".
- As built: the ids of the module `file-operations` (`copy`, `copy-as`, `move`, `rename`, `make-folder`, `make-file`,
  `trash`, `delete`, `move-to-new-folder`) and the core commands (`select-all`, `compare-panels`,
  `size-selected-folders`, `eject-zone`); the words of `crates/core/locales/en.json`; plan 022's step 06/03 (its
  "Before the disks" and its acts) and its findings, as its readme's conclusions give them.

## Files

- `docs/testing.md` — a section "Checks by hand", after "Sandboxes".
- `docs/test-cases/README.md` — "Format" gains the form; "Files" and "Results" their rows.
- `docs/test-cases/volumes.md` (new).
- `docs/plans/022-volumes/06-cases-and-docs/03-real-disks-by-hand.md` — under its acts, one line: the acts left for
  later (19b, 21 to 23, 12, 13 and 16 again on the FAT stick, the SSD's 6 to 16, the speeds) are run from
  `docs/test-cases/volumes.md` by an agent (plan 029).

## Produces

### `docs/testing.md`, "Checks by hand"

- A check by hand is a table of acts, kept with the release checks in `docs/test-cases/` (agent's call 39); each row:

  | Column | What it holds |
  | --- | --- |
  | # | the case's id (`VO-12`), and a letter for each act of it |
  | Stop | the stop that must have the user's yes in the chat before it (S1…), or none |
  | Who | `agent` (the tools; the controller's own commands in the Terminal, written `shell:`), `user` (a cable, a macOS prompt, Finder, System Settings, a destructive answer in the window) or `both` (the agent acts, the user looks or answers) |
  | Do | the tools and their arguments: commands by id, entries and tabs by name; a `user` act in words |
  | Read and expect | what `read_window`, `read_report` or `read_trace` must show, in the window's words and the journal's |
  | The user looks | what only eyes can tell (an icon, the hover, macOS's own words), or none |

- **The stops are the controller's, in the chat**: the agent asks, waits for the user's own words; a yes to one stop
  is not a yes to the next, nor to another disk. The interface knows no stop; the check does.
- **A destructive answer is written as such**: the agent runs the act up to its question, says so in the chat, and the
  user clicks the answer in the window; the agent then waits (`wait_until`) and reads the report. The agent never tries
  an answer whose `agentMay` is false.
- **The field of a question** is named by its `id` as `read_window` gives it, never guessed.
- **A long run** answers `running`, or a wait ends by its limit (60 s): the agent waits again, as often as needed.
- **Something else seen stops the list**: the agent writes what it read beside what was expected, and the controller
  decides with the user before the next act. A file found not whole stops the whole check.
- **Before a check**: a release build, the agent's configuration (the line above) read by a new session of the agent,
  and the user's two switches in the Help menu, "Let an agent control this window" and "Write a debug journal of
  operations"; the agent checks both by `read_window` (`agent`) and `read_trace` (`on`).
- What no tool reaches (a cable, Finder, macOS's prompts, the clock of a speed) is the user's or the shell's, said so in
  its row.

### `docs/test-cases/README.md`

"Format" keeps one file per area with its setup and its cases, and adds: a case an agent runs is written in the form
of [testing](../testing.md), "Checks by hand" (its columns, its stops, who does each act). "Files": `volumes.md`,
"Disks, memory cards and disk images: the acts an agent runs through the tools, with the user at the Mac". "Results":
one row per case of `volumes.md` (`VO-06` to `VO-16`, `VO-19B`, `VO-21` to `VO-23`, `VO-SP`), no column yet: 06/03 adds
the first.

### `docs/test-cases/volumes.md`

`tool(…)` is a call of that tool; `L` and `R` are the panels `left` and `right`; `<…>` is read from the window first
(a field's `id`, a question's `id`, a tab's name). "The disk" is the disk of the run: the SSD for `VO-06` to `VO-16`,
the FAT stick for `VO-12`, `VO-13` and `VO-16` too, an image where a row says so. Its file system is read once from
the Terminal (`diskutil info`, its "Type") and decides the rows that depend on it.

**Setup** (no disk plugged in, no yes needed):

1. `npm run build`; the app started from the built bundle; the bridge in the agent's configuration, the agent's
   session started after it.
2. The user turns on "Let an agent control this window" and "Write a debug journal of operations" (Help menu).
   `read_window()`: `agent.place` `real-disk`. `read_trace()`: `on` true.
3. shell: the act folder, in a place the user names, on the Mac's disk: `a.txt`, `b.txt`, `empty.txt` (empty),
   `photo.jpg`, `case/PHOTO.JPG`, `locked.txt` (locked) and `plain/locked.txt` (not locked), `tagged.txt` (a tag),
   `x`, `tree/` (three levels, an empty folder and an empty file in it), a name with an accent, a long one,
   `a:b.txt` and `what?.txt`, `big.bin` (2 GB), `thousand/` (1 000 files of 100 kB), `fill/` (clones of `big.bin`,
   `cp -c`, more than the FAT stick holds free), the empty folders `back/`, `from-ro/`, `copies/` and
   `Commander/inner/disk/`; beside it `MANIFEST.txt`, the size and the hash of every file.
4. shell: images of our own, made as in plan 022: an exFAT one of 3 GB; a FAT32 one attached read only
   (`hdiutil attach -readonly`); two FAT32 ones of one volume name; a FAT32 one of 1 GB; one for `VO-23`, attached at
   `Commander/inner/disk` of the act folder (`hdiutil attach -mountpoint`), a file in it with its hash.
5. L shows the act folder (`open_zone(L, <the Mac's tab>)`, then `open` down its path); R the place of the case.

**Stops**:

| Stop | Before | What is asked |
| --- | --- | --- |
| S1 | the first act that writes to the FAT stick | its folder `Commander`, made by the user; go? |
| S2 | the first act that writes to the SSD | is a fresh backup of the SSD made? Its folder `Commander`; go? |
| S3 | each force detach of `VO-19B` | the image named (its mount point read twice) is ours; may it be taken away now? |
| S4 | the end | may what the check made be deleted? The user deletes `Commander` on each disk, or says the app may |

**On disk images** (no stop but S3):

| # | Stop | Who | Do | Read and expect | The user looks |
| --- | --- | --- | --- | --- | --- |
| VO-19B a | S3 | both | `open_zone(R, <the exFAT image>)`; `put_cursor(L, "big.bin")`; `run_command(L, "file-operations.copy")`; `wait_until("question-asked")`; `answer(<id>, "confirm")`; `read_window()` until `operation.bytes.done` > 0; shell: `hdiutil detach -force <its mount point>` | `read_report()`: outcome `failed`, "The place of the operation is gone."; `read_window(R)`: the home folder, its notice "The place is gone; showing your home folder."; `read_trace()`: the run `copy`, its last call answered an errno or `failed`, its end `failed` | none |
| VO-19B b | — | agent | shell: the image attached again; `open_zone(R, <the exFAT image>)` | no `big.bin` in R's rows; shell: `ls -la` shows no half file under a real name; nothing was written in `/Volumes` in the image's place | none |
| VO-19B c | S3 | both | shell: an old `big.bin` (another file, its hash noted) put on the image; the copy of `a`; the user answers Replace in the window; `read_window()` until `operation.bytes.done` > 0; shell: the force detach | as `a`; after the image is back: the old `big.bin` whole at its name, or where the report's line says ("“big.bin” was being replaced and that stopped: the old one is “…”."); `read_trace()`: `Way("three-renames")` `file-system-without-swap`, no `Call("rename-swap")` | the question names both files |
| VO-19B d | S3 | both | `put_cursor(L, "thousand")`; `run_command(L, "file-operations.move")`; `answer(<id>, "confirm")`; `read_window()` until `operation.items.done` ≥ 100; shell: the force detach | as `a`; after the image is back: each of the 1 000 files whole on one side at least (shell: the hashes of `MANIFEST.txt`), no half file under a real name | none |
| VO-21 a | — | both | `read_window()` | the read-only image's zone: `readOnly` true | the lock on its tab |
| VO-21 b | — | agent | `open_zone(R, <the read-only image>)`; `put_cursor(L, "a.txt")`; `run_command(L, "file-operations.copy")` | refused at once, no question: "“<its tab>” is read only; nothing was done."; `read_trace()`: no `Call` of that run | none |
| VO-21 c | — | agent | `put_cursor(R, <a file of it>)`; `run_command(R, "file-operations.trash")`; then `run_command(R, "file-operations.rename")` (its form answered `confirm` with a new name, if it is asked) | each refused as `b`; nothing on the image changed | none |
| VO-21 d | — | agent | `open(L, "from-ro")`; `run_command(R, "file-operations.copy")`; `answer(<id>, "confirm")`; `wait_until("operation-ended")` | `read_report()`: `done`; shell: the copy's hash is the original's | none |
| VO-22 | — | both | shell: the two images of one name attached; `read_window()`; `open_zone(L, <the first's tab>)`; `open_zone(R, <the second's tab>)` | two zones, each its own `name` (`open_zone` refuses neither `ambiguous-zone`); each panel lists its own image's files | two tabs, each its own name |
| VO-23 a | — | both | `read_window()`; `open(L, "Commander")`; `put_cursor(L, "inner")`; `run_command(L, "size-selected-folders")`; `read_window(L)` until the row `inner` has its size | a zone for the image; `inner`'s size is that of shell `du -skx` of it: without the image's files | a tab for it |
| VO-23 b | — | agent | `open(R, "copies")`; `run_command(L, "file-operations.copy")`; `answer(<id>, "confirm")`; `wait_until("operation-ended")` | `read_report()`: the line "“disk” is another disk, and was left alone." | none |
| VO-23 c | — | both | `run_command(L, "file-operations.delete")`; the user confirms the permanent delete in the window; `wait_until("operation-ended")` | the same line; the image's tab still there; shell: the image's file whole (its hash); `read_trace()`: no `Call("remove")` below the mount point | the question names `inner` |

**On the FAT stick** (after S1; R in its `Commander`):

| # | Stop | Who | Do | Read and expect | The user looks |
| --- | --- | --- | --- | --- | --- |
| VO-12 a | S1 | agent | shell: in `Commander`, the folders `v12a`, `v12b`, `v12c`, each holding a `._x` alone, and `v12c/y`; `open(R, "v12a")`; `run_command(R, "file-operations.make-folder")`; `answer(<id>, "confirm", values { <the name field>: "x" })` | done, no other question, no line in `read_report()`; R lists `x`, not `._x`; `read_trace()`: `Call("make-folder")` of `x` answered `ok` | none |
| VO-12 b | — | agent | `open(R, "v12b")`; `put_cursor(L, "x")`; `run_command(L, "file-operations.copy")`; `answer(<id>, "confirm")`; `wait_until("operation-ended")` | `done`, no line; R lists `x`; `read_trace()`: `Call("rename-exclusive")` to `x` answered `ok` | none |
| VO-12 c | — | agent | `open(R, "v12c")`; `put_cursor(R, "y")`; `run_command(R, "file-operations.rename")`; `answer(<id>, "confirm", values { <the name field>: "x" })` | done, no line; R lists `x`, not `y` | none |
| VO-12 d | — | agent | shell: `ls -la` of the three folders | `x` in each; `._x` gone or holding the marks of `x`, as macOS leaves it after Finder | none |
| VO-13 a | — | both | shell: the folder `v13`; `open(R, "v13")`; `put_cursor(L, "tagged.txt")`; `run_command(L, "file-operations.copy")`; `answer(<id>, "confirm")`; `wait_until("operation-ended")` | `done`; no line says the marks were lost (a "That disk does not keep …" line names only what was); shell: `xattr -l` of the copy shows its tag | the tag on the copy in Finder |
| VO-13 b | — | both | `put_cursor(R, "tagged.txt")`; `run_command(R, "file-operations.trash")`; the user confirms in the window; `wait_until("operation-ended")` | the question and the report name no `._` file; shell: no `._tagged.txt` left | the question names `tagged.txt` alone |
| VO-13 c | — | both | the copy of `a` again; `open_parent(R)`; `put_cursor(R, "v13")`; `run_command(R, "file-operations.trash")`; the user confirms | `done`; shell: `v13` gone whole, nothing of it left in `Commander` | none |
| VO-16 | — | agent | `read_window()` (the stick's free `space`); `open(L, "fill")`; `run_command(L, "select-all")`; `run_command(L, "file-operations.copy")` | refused before anything is written: "That needs …, and the destination has … free; nothing was done."; shell: `Commander` unchanged; `read_trace()`: `Look("room")` `too-little`, the end `refused`, no `Call` | none |

**On the SSD** (after S2; R in its `Commander`; `VO-12` and `VO-13` only when its file system is FAT or exFAT; `VO-16`
on the 1 GB image, never on the SSD):

| # | Stop | Who | Do | Read and expect | The user looks |
| --- | --- | --- | --- | --- | --- |
| VO-06 a | S2 | agent | `put_cursor(L, "tree")`; `run_command(L, "file-operations.copy")`; `answer(<id>, "confirm", values { <the field "Verify each file after copying">: true })`; `wait_until("operation-ended")` | `done`; on FAT and exFAT one line "That disk does not keep …", and `a:b.txt` and `what?.txt` each refused with its reason; `read_trace()`: `Way("bytes")` `other-volume`, a `Sync("full")` per file | none |
| VO-06 b | — | agent | `open(L, "back")`; `put_cursor(R, "tree")`; `run_command(R, "file-operations.copy")`; `answer(<id>, "confirm")`; then `open(L, "tree")`, `open(R, "tree")`, `run_command(L, "compare-panels")` | each copy whole, the empty file and the empty folder too: no row selected by the compare; shell: the hashes of `MANIFEST.txt` | none |
| VO-07 a | — | agent | `put_cursor(L, "photo.jpg")`; `run_command(L, "file-operations.copy")`, confirmed; again, `answer(<id>, "skip")`; again, `answer(<id>, "keep-both")` | as answered: skipped; a second file of its own name | none |
| VO-07 b | — | both | the copy again; the user answers Replace in the window; then `open(L, "case")`, `put_cursor(L, "PHOTO.JPG")`, the copy | after the Replace the new one at the name and no hidden file (shell `ls -la`); on a disk that ignores case a conflict for `PHOTO.JPG`; `read_trace()`: on APFS `Way("swap")` and `Call("rename-swap")` `ok`; on exFAT or HFS+ `Way("three-renames")` `file-system-without-swap` | `agentMay` false on Replace: the agent did not try it |
| VO-08 | — | both | `plain/locked.txt` copied, then `locked.txt` over it (the user: Replace); then `plain/locked.txt` over the locked one (the user: Replace, then the protected question's yes) | as on the Mac's disk: each asked; the lock where it was (shell `ls -lO`); on a disk that keeps no lock, the line that says so | the protected question's words |
| VO-09 | — | agent | `run_command(R, "file-operations.rename")` with its form, on a file, on `empty.txt`, on a folder; `a.txt` to `A.txt`; one onto a taken name | each done; the taken name: the form's problem "“…” is already taken here.", nothing renamed | none |
| VO-10 | — | agent | `file-operations.make-folder`; `make-file`; `move` between two folders of the disk; `move-to-new-folder`; `copy-as`; each with its form or confirm | as on the Mac's disk; shell: each whole | none |
| VO-11 | — | agent | `select(L, ["b.txt", "empty.txt", "tree"])`; `run_command(L, "file-operations.move")`, confirmed; then back into `back` | the sources gone only at the end of each run; each file whole (hashes) | none |
| VO-14 | — | both | `run_command(R, "file-operations.trash")` on a file made for it; `run_command(R, "file-operations.delete")` on another; the user confirms each | the first in the disk's Trash (shell `ls -la .Trashes`), the second gone; nothing else gone | the permanent delete's question |
| VO-15 a | — | both | `put_cursor(L, "big.bin")`; the copy, confirmed; `read_window()` twice while it runs | the disk's zone `space` goes down; `done`, whole (hash) | the tab's space going down |
| VO-15 b | — | agent | `put_cursor(L, "thousand")`; the copy, confirmed; `read_window()` until `operation.items.done` ≥ 100; `cancel_operation()`; `wait_until("operation-ended")` | `cancelled`; shell: whole files only, no half file, no hidden file of ours | none |
| VO-16 | — | agent | as on the FAT stick, R on the 1 GB image | as on the FAT stick | none |

**The speeds** (`VO-SP`; the controller's clock in the shell before the command and after its `wait_until`, each wait
repeated until reached; twice each):

| # | Stop | Who | Do | Read and expect | The user looks |
| --- | --- | --- | --- | --- | --- |
| VO-SP a | — | agent | `big.bin` copied to each disk and back; `thousand` copied to each disk and back; `thousand` moved to each disk | each `done`; the times written to plan 029's conclusions | none |
| VO-SP b | — | agent | shell: the same copies by `cp` | their times beside the app's | none |
| VO-SP c | — | agent | `open(R, "thousand")` on each disk; `wait_until("panel-listed", R)` | listed; the time written | none |

A move that takes more than twice its copy is told to the user as a question, with what could be done. The end: after
S4 the `Commander` folders go (the user, or the app on the user's word), the images are detached and removed, the act
folder goes; each disk is ejected by `run_command(R, "eject-zone")` as its last act.

## Tests

None: no code changes.

## Checks

- `npx prettier --check docs/testing.md docs/test-cases docs/plans/022-volumes/06-cases-and-docs`
- `npm run check:typos`, `npm run check:repo`
- Read once for a label, a serial number, a maker, a model, a file name of the user's, a product's name: none

## Docs

The files above.

## Commit

`docs(docs): the form of a check an agent runs, and the volumes' acts in it`

## Notes from the implementation

- The text of the acts above is the step's brief; [`docs/test-cases/volumes.md`](../../../test-cases/volumes.md), as
  corrected by 06/02 after the step's review, is the one the check follows: each stop names the acts it covers, the
  speeds come after S1 and S2, the SSD's cable is never pulled and the SSD is ejected only by `eject-zone` after the
  user's yes at S4, the permanent delete of `Commander` is the user's own click, and a running operation's counts are
  read as `operation.bytes.done` and `operation.items.done`.
