# 007 — Sorting by the column tabs

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-06 · **Modules:** core, engine, ui, store, docs

**Updated:** 2026-12-07 — additions from the feature catalogue.

## Goal

The column headers of a panel are tabs that sort it by name, extension, size or date, reversed on a second click; the
order is the core's and each panel keeps its own. The design: [`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

## Acceptance

- A click or a key sorts the panel; the cursor stays on its entry.
- Each panel's sort survives a restart.
- Names sort as in Finder, numbers by value.
- With "Folders before files" off, folders and files sort together.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
