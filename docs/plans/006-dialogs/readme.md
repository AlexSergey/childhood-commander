# 006 — Dialogs: confirmations and conflicts

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, ui, testing, docs

## Goal

One dialog system where the core asks a typed question and every theme draws it: confirming a delete, a copy or a move,
an existing item at the destination, a new folder's name, an error. The design: [`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

## Acceptance

- Every dialog is usable from the keyboard alone; the default answer is never destructive.
- The sandbox cases answer the questions in their steps.
- Screenshots of every dialog in every state.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
