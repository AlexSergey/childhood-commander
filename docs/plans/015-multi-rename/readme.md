# 015 — Multi-rename

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, modules, operations, macos,
engine, store, app, ui, testing, sandbox, e2e, docs

## Goal

Rename many files at once by one rule — masks of pieces, a counter, dates, find and replace, the case — with a
preview of every new name, conflicts caught before anything is renamed, and the renames run as one operation through
`commander-operations` that records each change for the journal of plan 020. The design:
[`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

## Acceptance

- No rename ever replaces an existing item: a conflict is shown in the preview and blocks the run, and a race at the
  last moment is refused by the system call itself.
- Swapped names (`a → b`, `b → a`) and case-only renames work; a cancelled or failed run leaves no item under a
  temporary name.
- A thousand files are previewed and renamed without blocking the interface.
- Every case passes in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
