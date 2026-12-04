# 002 — Base architecture

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, store, operations,
modules, testing, e2e, app, ui, docs

## Goal

The architecture every feature is built on: a strict separation of the UI and the core, the UI ready for themes that
replace components and not only colours, localization from the start, and every feature in its own module talking to
the core through its contracts — proven end to end on a made-up module. The design:
[`00-design.md`](./00-design.md).

## Plans

Written after the design is approved; the outline is in the design, "Plans (after approval)".

## Acceptance

- The demo module's action runs from a key press to a view drawn by the modern kit, through the engine, in the app and
  in the e2e tests.
- A test-only second kit draws the same state and sends the same commands.
- Every text on screen comes from a dictionary; a missing English key fails a test.
- A module added from the template builds, registers with one line and passes the module harness.
- `npm run pre-push` passes; the architecture docs describe what was built.

## Conclusions

Not built yet.
