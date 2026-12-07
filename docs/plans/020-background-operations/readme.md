# 020 — Background operations, queue and journal

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, operations, store,
macos, testing, sandbox, e2e, app, ui, docs

## Goal

Copies, moves and deletes run in the background or in a queue while the user keeps browsing, with speed, time left,
pause and cancel; every run is written to a journal, and an interrupted one can be resumed at the next launch on the
user's word. Built on plans 005 and 006. The design: [`00-design.md`](./00-design.md).

## Plans

1. The runner: several operations, ids, pause, the strip and its events.
2. Progress: current file, speed and time left from the clock.
3. The queue: queue from the confirmation, reorder, remove, policies chosen in advance.
4. The journal: the store's file, its bounds, the window, saving a report.
5. Resume: interrupted runs found at launch, resume and discard.

## Acceptance

- The panels stay usable while an operation runs; a waiting question never covers another dialog.
- Queued operations run in order; a removed one never runs; overlapping operations are refused unless queued.
- Speed and time left are the core's and deterministic on the fake clock.
- Every run is in the journal item by item; the journal stays within its bounds and can be turned off and cleared.
- A run cut off in the sandbox is offered at the next launch and resumes without rewriting what was done.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
