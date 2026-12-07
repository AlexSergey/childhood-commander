# 017 — Comparing and synchronising folders, file tools

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, compare, digest, engine,
operations, system, modules, store, app, ui, testing, sandbox, e2e, docs

## Goal

Compare two folders through all their subfolders and make them the same, one way or both ways, with every action
shown and confirmed before anything is written; and the small file tools: checksums made and verified, files split
and combined, two files compared by content. The design: [`00-design.md`](./00-design.md).

## Plans

1. **Compare and synchronise folders**: the crate `commander-compare`, the compare view, the sync plan, its run
   through `commander-operations`.
2. **File tools**: the crate `commander-digest`, the module `file-tools` (checksums, split, combine, compare by
   content), the copy's "verify after copying".

## Acceptance

- Nothing is written before the user confirms the listed actions; an item that changed since the compare is skipped
  and reported, never overwritten.
- A replaced or deleted item goes to the Trash; deleting what one side lacks is a separate, explicit choice.
- Checksums written by the app are verified by the app and by the common command-line tools of macOS.
- A split file combined again has the original's checksum; a missing part is reported before anything is written.
- Every case passes in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
