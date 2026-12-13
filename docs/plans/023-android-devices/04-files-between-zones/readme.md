# 023/04 — Files between zones

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** core, operations, mtp, testing, e2e,
app, scripts, docs

The operations that touch a phone: a second executor over `ZoneFiles`, with the same questions, lines and progress as
the disk's. First what may be changed and the one place that changes it, then the Mac as one more `ZoneFiles`, then
copying from a phone, copying to one, deleting and naming, and last the moves. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core: zones", "The operations", "What each feature does on
a phone", "Dictionary keys", "Test doubles and fixtures"); decisions 8 and 9; agent's calls 3, 4, 6, 10–14, 16, 18
and 20.

**Depends on:** 02 (the session, the names, the dates, `FakePhone`) and 03 (`ZoneFiles`, `ZonePlaces`, `ZoneOperations`,
`JoinedZones`, `Host.usb`, the tree of handles).

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The reach and the deletion point](./01-the-reach.md) | ✔️ done | 03/01, 02/02 |
| 02 | [The files of a phone](./02-the-files-of-a-phone.md) | ✔️ done | 04/01, 03/03, 02/03 |
| 03 | [The Mac's side](./03-the-macs-side.md) | ✔️ done | 04/01 |
| 04 | [Copy from a phone](./04-copy-from-a-phone.md) | ✔️ done | 04/01–04/03, 03/02 |
| 05 | [Writing on a phone](./05-writing-on-a-phone.md) | ✔️ done | 04/02 |
| 06 | [Replace by two renames](./06-replace-by-two-renames.md) | ✔️ done | 04/04, 04/05 |
| 07 | [Copy to a phone](./07-copy-to-a-phone.md) | ✔️ done | 04/06 |
| 08 | [Delete, new, rename](./08-delete-new-rename.md) | ✔️ done | 04/07 |
| 09 | [Moves across devices](./09-moves-across-devices.md) | ✔️ done | 04/07, 04/08 |
| 10 | [Moves and copies within](./10-moves-and-copies-within.md) | ✔️ done | 04/08, 04/09 |

The steps run in this order, the large ones in parts with a commit each; each builds and passes, and what was not
finished stayed `Unavailable` in the dispatch until 10. No source is removed before 09; no item of the user is replaced
or deleted on a phone before 07.

| After | On a phone |
| --- | --- |
| 01 | nothing new |
| 02 | a saved list on the phone loads; every operation is still refused |
| 03 | nothing new |
| 04 | copy from a phone to the Mac; every other operation says "not available yet" |
| 05, 06 | nothing new: writing and replacing are built and tested, a phone as the destination is still refused |
| 07 | copy to a phone and between two phones (a release build, or the tests' own phone) |
| 08 | permanent delete, new folder, new file, rename, save a list; the Trash refused |
| 09 | move both ways and between two phones |
| 10 | move and copy within one, under a new name, to a new folder |

## What holds in every step

1. **One writer.** Only `crates/operations/src/deletion.rs` calls `ZoneFiles::{remove, rename, move_to, swap}`, on
   `ZoneAdmitted` tokens; only `crates/mtp/src/files.rs` sends what deletes, renames or moves on a phone.
2. **Admitted right before each act.** A token is made for one act and used by it; no token outlives a question.
3. **Checked right before each act, by the side that acts.** `PhoneFiles` asks the phone about the item again inside the
   same turn as the act, so no other work of ours comes between them. What an app on the phone does in that instant is
   beyond the protocol; the deletion safety page says it.
4. **The old goes last.** A replaced item and a moved source are removed only after what stands for them is whole,
   checked, under its name and opened there: an info or an answer alone proves no file (`zones/proof.rs`, 06). The one
   exception is a phone that cannot rename, after its own question (07).
5. **Never again by itself.** Only a refusal that says that nothing began means "not done" (02/03, `ActError::NotDone`):
   an act that ends `Unconfirmed` or `Gone` is unknown, is not repeated and is said so. This holds also when it was the
   check before the act that got no answer (`Silent`): one word too careful, never one too sure.
6. **A clean-up is not the user's cancel.** Removing a leftover, giving an old item its name back and finishing the
   renames of a replacement go on after a cancel, each with a token of their own that is never set and the adapter's
   time limits.
7. **After the first act nothing is "refused".** A reach that refuses in the middle ends the run `Failed` with its
   report, as a `Refused` end carries none (the disk's known issue
   [`operations-replace-refused-leaves-hidden-old`](../../../known-issues/fixed/operations-replace-refused-leaves-hidden-old.md)
   is not repeated).
8. **A run holds its phones' sessions** from its plan to its end or its cancel (04/02, `PhoneFiles`), without a limit: a
   phone whose events failed is opened anew only after it. `Stuck` and a pulled cable end a run at once all the same.
9. **The disk's code.** `GuardedOperations`, `Reach`, `Executor`, `DiskPorts` and their tests keep their behaviour and
   their text. Steps 01 and 03 change the visibility of what they reuse (eleven lines), nothing else; 03's check proves
   it.

## Where each thing is tested

`commander-operations` may not depend on `commander-mtp` (the crate table), so there are three layers:

| Layer                                     | Over                                 | Proves                                                          |
| ----------------------------------------- | ------------------------------------ | --------------------------------------------------------------- |
| `crates/operations/tests/it/zones/`       | `MemoryZoneFiles`, a sandbox on disk | the executor's order of acts, every failure, cancel and unplug  |
| `crates/mtp/tests/it/files/`, unit tests  | `FakePhone` alone                    | the requests of one act and the check right before it           |
| `crates/e2e/tests/it/phones/`             | `ZoneExecutor` on `FakePhone`s       | the whole order on the wire, no `DeleteObject` too early        |

Every test on a `FakePhone` ends with its `assert_kept()` (02/02): no rule broken, no fault that never happened.

In the steps' tables **R** is a zone with `Placing::Rename`, **D** one with `Placing::Direct`.

## Agent's calls (to check)

1. **A changed file is a changed item** (03): on the disk a file's `ItemId` holds its status-change time, so a file
   touched between the question and its act is skipped (`core.report.skipped.changed`), never read or removed as it was.
2. **The delete-first question comes after the conflict's** (07), as the protected one comes before it: a Replace, also
   one given "for all", only leads to it. It is shown as a conflict (the two items, its own title and message), so it is
   always asked and the window's contract does not change.
3. **A saved list never replaces a file on a D phone** (08): its text exists only in memory, so nothing is deleted for
   it; Keep both and Skip are offered.
4. **Keep both in a move within a phone** (10) numbers the source first, in its own folder, then moves it: whatever
   stops it, the item has a visible name.
5. **The verify reads both sides again** (04), as the disk's does, so it reads a phone's file twice over the cable.

## Conclusions

All ten steps are built; the user has not looked at the result yet, and no step of this sub-plan ran on a real phone.

- Every operation of the app works on a phone, on fake ones. The Trash is refused, and so is what a phone has no ability
  for, always before the question.
- **No run of the two tables of every request lost a file**: one move between two devices, and one Replace within a
  phone by a copy, by a move and by a move that is a copy, with an unplug, a silence and a refusal at each request, also
  when one of the two files was only an entry in the list.
- **An answer proves nothing.** Most of the code beyond the plain acts is there because a phone may call done what its
  disk does not have: the first bytes are read before and after, and a name in doubt is taken by nothing for the rest
  of the run.
- What the fake phones cannot tell is for [05/03](../readme.md): the time of a copy within the phone, and whether 4 MiB
  in one `SendPartialObject` is taken, as 16 bytes were.
