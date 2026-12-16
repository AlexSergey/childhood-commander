# 029/06 — Checks an agent runs

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** docs

A check by hand written in a form an agent can run: each act as tools and their arguments, what the window and the
journal must say, the stops where the user's own yes is needed in the chat, and what only the user's eyes or hands can
do. Its first use is plan 022's acts left for later, run by the agent through the tools with the user at the Mac. The
design: [`../00-design.md`](../00-design.md), "How a hand check is written so an agent can run it", "Docs changed by
the plan", "Plans" 6; decision 8; agent's calls 36 and 39.

**Depends on:** every step before it: 01 to 05. 03 is the controller's alone, with the user present; it is never given
to an implementer.

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The form](./01-the-form.md) | ✔️ done | 02/01 to 02/03, 03/03, 05/02 to 05/04 |
| 02 | [The docs](./02-the-docs.md) | ✔️ done | 01 to 05, 06/01 |
| 03 | [The check with the user](./03-the-check-with-the-user.md) | ✅ approved | all |

Strictly in this order; one commit each.

## What holds in every step

- **No label, serial number, maker, model or file name of the user's** goes to the repository, a commit or a report.
  The disks are "the FAT stick" and "the SSD", with their file system; the files are those the check makes.
- **Nothing is formatted, erased, partitioned or repaired.** Nothing is written outside the folder `Commander` the user
  made on a disk, the Mac's act folder and the images the check makes.
- **The SSD's cable is never pulled**, and nothing writes to it before the user said in the chat that a fresh backup is
  made.
- 01 and 02 start no app, attach no image and touch no disk.

## Conclusions

06/01 and 06/02 built (`8eca98ca` and this step's commit); 06/03 waits for the run with the user.

- **The form** of a check by hand is in [testing](../../../testing.md), "Checks by hand"; plan 022's acts left for later
  are [`docs/test-cases/volumes.md`](../../../test-cases/volumes.md): the tools and their arguments, the window's and
  the journal's words of each act, who does it, and the stops S1 to S4. Its review asked for the SSD's rule in words:
  its cable is never pulled, nothing writes to it before a fresh backup, and it is ejected only by `eject-zone` after
  the user's yes.
- **The docs** were read against the code as built: the final review's findings on the docs, the controller's rulings
  as agent's calls 59 to 78, the entries of `deferred/` and `known-issues/` the plan left, and an idea, a view of the
  journal in plan 013's viewer.
