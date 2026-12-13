# 023/05 — Cases and docs

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** sandbox, e2e, ui, docs

The global plan proved and closed. The case file `android.toml` plays every operation on simulated phones, negatives
first, and the UI replays the cases it can; every doc the design names is read against what was built; then both of the
user's phones are tried by hand on a release build, their speed is measured, and the conclusions are written. The
design: [`../00-design.md`](../00-design.md), "Implementation" ("The sandbox cases", "Docs changed by the plan",
"Measured first"), "Testing"; "Acceptance" of [the global plan](../readme.md).

**Depends on:** every earlier plan of 023. 01/03 must have run on the first phone before 05/03 writes to any phone.

## Steps

| #   | Step                                                  | Status      | Consumes                              | Needs                                  |
| --- | ----------------------------------------------------- | ----------- | ------------------------------------- | -------------------------------------- |
| 01  | [The cases](./01-the-cases.md)                        | ✔️ done     | 02/02, 02/04, 03/01–03/03, 04/01–04/10 | no phone                               |
| 02  | [The docs](./02-the-docs.md)                          | ✔️ done     | every step before it                  | no phone                               |
| 03  | [Both phones by hand](./03-both-phones-by-hand.md)    | ✅ approved | 05/01, 05/02, 01/02, 01/03            | both phones, the user, a go-ahead for each phone |

The steps run in the order of the table. Without the second phone 05/03 waits (⏸ hold) and the plan is not done.

## Conclusions

01 and 02 are done, 03 is open: no phone was opened for this part.

- **01**: 39 cases on simulated phones, 19 negative and 20 positive; the UI plays 33 of them.
- **02**: the pages were mostly right, as each step wrote its own part. What was wrong is in
  [its notes](./02-the-docs.md), "Notes from the check".
