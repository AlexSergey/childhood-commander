# 005 — The first operations: new folder, copy, move, delete

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** operations, core, engine, system,
modules, testing, sandbox, app, ui, docs

**Updated:** 2026-12-07 — additions from the feature catalogue; plan 006 hands this plan the question port, the
question builders, the run policies and the name checks ([`00-design.md`](./00-design.md), "What plan 006 hands this
plan"). 2026-12-08 — a volume without a Trash, names and sizes a destination refuses.

## Goal

New folder, copy, move and delete, planned before they act, confirmed by the user, executed only by
`commander-operations`, with progress, cancel and a report. The design: [`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

## Acceptance

- Every operation's cases pass in the sandbox, negatives first.
- A delete goes to the Trash by default; nothing is replaced without asking.
- A cancelled operation leaves no half-written file under a real name.
- A new file never replaces an existing item; a copy under a new name stays in its folder.
- A copy by mask copies only the matching files and creates no empty folder.
- A copy keeps dates, permissions, extended attributes and Finder tags; what a destination cannot keep is reported.
- With verify on, a written file whose hash differs is failed and never takes the real name.
- A delete the Trash cannot take deletes nothing until the user chooses the permanent delete and confirms it.
- A name, a case clash or a size the destination refuses is listed in the plan before anything is written.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
