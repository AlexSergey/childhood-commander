# 012 — Search

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, search, engine, system, macos,
store, operations, app, ui, testing, sandbox, e2e, docs

## Goal

Find files by name, masks, content, regular expression, size, dates, attributes and tags, in one or several places,
with Spotlight's index as a fast path and duplicates as a mode of their own. The results stream into a panel as a
virtual folder, where every usual operation works on them. The design: [`00-design.md`](./00-design.md).

## Plans

1. **The pattern language and the walk**: `NamePattern` in the core, the crate `commander-search`, the walk over
   several roots, names, kinds, sizes, dates, depth, hidden files, links never followed.
2. **The results panel**: the results listing as a panel, operations on it, going to a found file, stop and progress.
3. **Content**: plain text and regular expressions, case, whole words, encodings, "does not contain", binary files,
   the matching line.
4. **Attributes, tags, Spotlight's index**: the attributes criteria, the `FileIndex` port in `commander-macos`, the
   index checked against the disk.
5. **Duplicates, search within results, saved searches**.

## Acceptance

- Every criterion's cases pass on fixture trees and in the sandbox, negatives first; no search follows a link or
  leaves its roots.
- A search never blocks the interface: results appear while it runs, and Esc stops it at once.
- A result found through Spotlight's index is always checked against the disk before it is shown.
- Copy, move, delete and view work on the results panel as on a folder.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
