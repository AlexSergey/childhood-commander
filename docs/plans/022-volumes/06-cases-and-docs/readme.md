# 022/06 — Cases and docs

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** sandbox, e2e, ui, operations, docs

The global plan proved and closed. The case file `volumes.toml` plays what a person does with a disk on simulated ones,
negatives first, and the UI replays what it can; every doc the design names is read against what was built; then the
user's USB stick and external SSD are tried by hand on a release build, and the conclusions are written. The design:
[`../00-design.md`](../00-design.md), "The sandbox cases", "Docs changed by the plan", "Measured first", decision 8;
"Acceptance" of [the global plan](../readme.md).

**Depends on:** every earlier plan of 022.

## Steps

| #   | Step                                            | Status      | Consumes             | Needs                                                |
| --- | ----------------------------------------------- | ----------- | -------------------- | ---------------------------------------------------- |
| 01  | [The cases](./01-the-cases.md)                  | ✔️ done     | 02, 03, 05           | no disk                                              |
| 02  | [The docs](./02-the-docs.md)                    | ✔️ done     | every step before it | no disk                                              |
| 03  | [Real disks by hand](./03-real-disks-by-hand.md) | ✅ approved | 01/01, 01/02, 06/01, 06/02 | the stick, the SSD, the user, a go-ahead for each |

The steps run in the order of the table. 06/03 is the controller's with the user, never an implementer's. Without the
disks it waits (⏸ hold) and the plan is not done.

## Conclusions

- **01, the cases**: `volumes.toml`, 11 negative and 8 positive cases on simulated disks, each a golden report; the UI
  replays all but n8, n11, p3, p6 and p8 (the native menu of a tab, a cable). p3 does not open the second volume
  after its mount; a case may do so later.
- **02, the docs**: every page the design names was read against the code on 2026-12-15 and completed: the
  architecture (the disks behind the zones, the threads and the locks, files on other disks, the refusals), deletion
  safety (a read-only zone, the one exception on the disk and what remains, a lone `._x`, never into another disk, the
  nine calls of the deletion point), privacy, dependencies, testing, signing, the known issues (three new, one cut to
  network disks), plan 028's shares and plan 014's file events. The design holds every contract as built, its
  dictionary every key, and the agent's calls 25 to 37.
- **03, real disks by hand** has not run: it is the controller's with the user, on a release build, and needs the
  stick and the SSD. Besides its own list it checks what the steps left: the reading probe on both disks (the kinds,
  the whole disk of an APFS container beside another partition), the writing probe on the stick and, if one is at hand,
  on a share; whether macOS asks for access and when, the provenance mark, the app's start; the 1 s of a volume not
  mounted, the tab menu's position and focus after Escape, a right-click on a tab under a module's view; the first
  eject, unmount and mount on an image, then the stick and the SSD; the release clippy; and the image gate on the final
  code.
