# 011 — Folder tabs in the panels

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, store, app, ui, testing,
sandbox, docs

## Goal

Tabs of folders over each panel: opened, closed, renamed, locked, moved or copied to the other panel, switched by
keys, reopened after a close, saved as named sets and kept between launches. Each tab keeps its own folder, cursor,
selection, sort, filter, history and view mode; the core owns the tabs as it owns the panels. The design:
[`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

## Acceptance

- A panel shows the tab row from its second tab; new, close, next, previous, `⌘1`–`⌘9`, move and copy to the other
  panel, rename and lock work from the keys and the mouse.
- A locked tab never leaves its folder: going into a subfolder opens a new tab.
- Closed tabs are reopened from the recently closed list; tab sets are saved, opened and removed, and opening a set
  loses no tab.
- The tabs come back after a restart; a tab whose folder or volume is gone says so and is never dropped silently.
- An inactive tab holds no listing; switching to it reads its folder again and restores its cursor and selection by
  name.
- The `folder-tabs` case file passes in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
