# 023/01 — On the phones

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, mtp, testing, deny, scripts,
docs

The ground of the whole plan, and the answers it waits for. First the crate `commander-mtp` with the protocol's bytes
(containers, three datasets) and the USB link over `nusb`; then two probes run by hand on a real phone: one that only
reads, one that writes in a folder of its own. What they measure fills the design's table "Measured first" and corrects
its assumptions before step 02/01 builds on them. The design: [`../00-design.md`](../00-design.md), "Implementation"
("Measured first", "The core: USB", "The protocol", "Where the code lives").

Its three steps are done on 2026-12-12; the plan is done when the user has looked at the conclusions below.

**Depends on:** nothing of the plan. 01/02 and 01/03 need the user's phone; they run on the first phone now, and the
second phone is measured in 05/03 (the design's open question 1).

## Steps

| #   | Step                                                  | Status      | Consumes     | Needs                                       |
| --- | ----------------------------------------------------- | ----------- | ------------ | ------------------------------------------- |
| 01  | [The containers and the link](./01-the-containers-and-the-link.md) | ✔️ done | —            | no phone                                    |
| 02  | [The reading probe](./02-the-reading-probe.md)        | ✔️ done | 01/01        | the first phone, the user's hands           |
| 03  | [The writing probe](./03-the-writing-probe.md)        | ✔️ done | 01/01, 01/02 | the first phone, a folder the user made, the user's go-ahead |

The steps run in the order of the table, and the code of all three comes before plan 02, which extends it. When the
phone is not at hand, or the user gives no go-ahead, only the **runs** of 01/02 and 01/03 wait: the step is committed
with its code and its tests, "not measured" in the design's table and the status ⏸ hold, and plan 02 goes on with the
design's assumptions. 01/03 runs before any build that writes to a phone is given to anyone.

## What holds in both probes

- **Never by a hook.** Both are `#[ignore]`d tests and, besides, stop at once unless `COMMANDER_PROBE` names them, so a
  bare `--run-ignored` run opens nothing.
- **Nothing of the phone's is printed**: no serial number, maker, model, storage name, file name or path. A line of the
  probe's output is built from a fixed label and numbers; the type has no place for a text of the phone
  (`probe::report::Value`).
- **One phone.** With none or more than one phone that shows its files, the probe says the number and stops.
- **No wait without a limit**: every transfer and every wait for the user's hands has one.

## Conclusions

### The reading probe (01/02)

**Measured on the first phone only**, on 2026-12-12, over USB 2; its Android version was not looked up. The second phone
is measured in 05/03.

| Moment | What was seen |
| --- | --- |
| plugged in, its screen unlocked | no program holds the interface; the claim takes 3 to 10 ms. No storage yet; as File transfer was chosen the phone left USB (`Failed`, 3.8 s after the probe began). A later plug, its storage again not there at first: `StoreAdded` 11 ms after `OpenSession`, in the same session |
| in use, File transfer | all 21 operations of the client offered. 219 entries: the property lists 0.19 and 0.52 s, one info per entry 1.33 and 1.73 s. 13 entries, over four runs: 0.03 to 0.08 s against 0.04 to 0.10 s. A 4 MB file: 23 to 33 MB/s in blocks of 1 MiB, 37 to 40 in blocks of 4 MiB, the second read of the same bytes. 13 files, 20 MB: 26 to 33 MB/s. A read stopped after 2 MB: back in 1.3 s, the next question answered in the same session |
| its screen locked while in use (the user's word) | the same in full, at the same speed |
| plugged in with its screen locked | the probe saw an interface without a storage, then the phone leaving USB (`Failed`, 28 s after the probe began). By the user's account, which they call most likely: not on USB at all while locked, the interface once unlocked, the leave as the access was allowed. One leave, its cause not confirmed. The next run, begun after that, found the phone back: `StoreAdded` after 6 ms, in the same session |
| charging only | an interface without a storage, as when the access is not allowed; as File transfer was chosen it left USB (`Failed`, 6.8 s after the probe began). The next run found it back: `StoreAdded` after 1 ms, in the same session |
| Image Capture open | busy: `ptpcamerad` holds the interface, five tries in 4 s. After a normal quit of the program the service is gone within 1 s and nobody holds the phone |

**The link** works as 01/01 was read: the class requests (cancel, status) answer, every finished send was taken whole,
event packets are of 28 bytes, so none is held back. Claiming again right after our own release worked at the first try
each time. A phone that leaves USB by itself is said as `Failed` first, three times of three; a few ms later the bus
does not list it any more. No run pulled the cable. No run saw the phone return: that it was back is known from the run
after it. 03/02's run saw both in the app, by the user's account: the phone coming back by itself after the access was
allowed, and after the cable was pulled.

**Corrected in the design by it**: "The device and its states" (a locked screen is no state, the phone may leave USB and
come back, who holds the phone), "Measured first", "The core: zones" (`Locked`; nothing of a release), "Time limits" (a
phone that left, as `Failed`), "Phones as zones" (late storages, the property lists), "The IPC and the UI" (the mark, no
button), the dictionary's keys; "Finding a phone" and "The abilities" hold as written. Decisions 10 to 12, calls 39 to
43.

**Not measured by it**: the debugging interface alone, the state `Charging`, which no run showed; Photos or any other
photo program than Image Capture, ending the photo service. The cable, the big file, the 1 000 files and entries and
everything that writes were left to the writing probe, below.

### The writing probe (01/03)

**On the first phone only**, on 2026-12-12, the second in 05/03. One run of each part, but `replug`: its first try met a
phone that was not ready, and its output was overwritten. Over USB 2.0 (480 Mb/s): the speeds are the link's as much as
the phone's.

| Part | What was seen |
| --- | --- |
| `basics` | **No date is kept**: each one sent, with `Z` and without, came back as the moment of writing, by info and by property; after a rename, a move and an edit it was not the one sent either. An empty file is an object. Rename and move keep the handle. **Another case of a name**: a send, a rename and a move each replaced the file there in silence, both handles then giving the new bytes; exactly the same name is refused for a send and a rename, `0x2002`. The edit group works. Names of 254 and 255 bytes are taken, each of `" * : < > ? \ \|` is refused with `0x2002`. The extra element of a property list is the folder's own entry, the last one |
| `cancel` | a send of 64 MiB stopped after 8: back in 1.3 s in the same session, the part gone; the next send worked; a read stopped the same way: 1.3 s |
| `speed` | 2 GiB sent at 41.3 MB/s; read back at 26.4 by 1 MiB, 33.2 by 4 MiB, 40.4 whole. 1 000 files of 100 kB: sent at 7.6 MB/s (5.6 with the probe's questions), read at 9.3. 1 000 entries: the property lists 0.33 and 0.37 s, one info per entry 1.55 and 1.69 s. 1 003 deletes in 11 s |
| `large` | 4 GiB and 1 MiB sent at 42.0 MB/s; the info says "more than fits", the property the true size; the last block as sent |
| `locked` | the screen locked **before** the start (the user's word): 1 GiB sent at 40.7 MB/s, read back at 41.1; a folder, 16 bytes, a rename, a move, a listing and the deletes done |
| `unplug` | the cable pulled after 80 MB: `Failed` 2 ms after the last block was taken, and the bus did not list the phone any more; nothing was sent after it |
| `replug` | the folder of `unplug` is empty by the phone's own list: the phone had removed the part by itself |

Every byte read back was the one sent. After every part but `basics` and `unplug` the phone listed nothing of the run.

**What `basics` left**: its own folder and three more, most likely the three in which another case had replaced a file:
`replug` found three entries of 0 bytes there, as many as the folders left, and a folder has 0 bytes; their names are
only said to be another than the big file's, and it did not look inside. All sixteen files were counted as deleted and
no delete was refused: each second handle was deleted "as done", or the phone did not know it any more. So most likely
the phone went on listing an entry whose file was gone. Which of the two it was, and how long that lasts, is **not
known**; the probe says it now. Nor did it read the second handle after the first one's delete: that both entries lose
their bytes follows from there being one file, it was not seen.

**Corrected in the design by it**: "Measured first" (the dates, the case, the cancel, the speeds, the locked screen, the
bar), "The protocol" (blocks of 4 MiB, the check before `SendObject`, a cut cable), "Paths and handles" (four rules of
every act, two handles of one file), "Dates" (every file compared), "The listing"; calls 44 to 47. No decision of the
user's is contradicted: decision 10 holds for writing as far as it was tried.

**Not measured**: a screen that locks in the middle of a send; a move onto exactly the same name; a change of case of
one file's own name; anything at the storage's **root** (a send, a new folder, a move: what it answers for the parent
there is known from the phones' source alone), two storages; a partial send larger than 16 bytes; blocks over 4 MiB; a
faster link; whether a rename or a move changes the date the phone gave.
