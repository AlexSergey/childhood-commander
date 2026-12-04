# 004 — Sandbox mode

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** testing, sandbox, operations,
core, app, ui, scripts, e2e, docs

## Goal

A development build that lives inside a git-ignored sandbox folder built from the features' case files, so nothing
during development can touch the real disk; the same cases drive the autotests and the checks by hand. The design:
[`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

## Acceptance

- `npm run dev:sandbox -- <feature>` opens the app inside the sandbox; outside one, a development build writes nothing.
- Every case file is run by an autotest; a registered module without one fails.
- Nothing outside the sandbox changes in any test.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
