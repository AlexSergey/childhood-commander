# 005 — The first operations: new folder, copy, move, delete

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** operations, core, engine, system,
modules, testing, sandbox, app, ui, docs

## Goal

New folder, copy, move and delete, planned before they act, confirmed by the user, executed only by
`commander-operations`, with progress, cancel and a report. The design: [`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

## Acceptance

- Every operation's cases pass in the sandbox, negatives first.
- A delete goes to the Trash by default; nothing is replaced without asking.
- A cancelled operation leaves no half-written file under a real name.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
