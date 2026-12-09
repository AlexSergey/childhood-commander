# 027 — Copy and move in the background

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-09 · **Modules:** core, engine, operations, testing,
sandbox, e2e, app, ui, docs

## Goal

A copy or a move can run in the background, started so from its confirmation — which now lists what will be copied,
its size and the free space — or sent there from its progress; the background operations show in a strip at the
bottom of the window, expandable and stoppable, three running at once and up to ten in all. The design:
[`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

## Acceptance

- The confirmation lists the items, their count and size, the destination and its free space, and offers "Copy in
  the background".
- A copy in the background leaves the panels free; its line in the strip expands to the full progress and Stop
  cancels it, leaving no half file.
- A copy in front can be moved to the background and brought back.
- A fourth to a tenth operation waits and starts by itself when one ends; an eleventh is refused with the core's
  text, nothing of it planned or written.
- A question of a background operation never covers another dialog; two operations never act on the same items.
- Every case passes in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
