# 018 — Properties, permissions, tags and columns

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, operations, macos,
system, store, modules, testing, sandbox, app, ui, docs

## Goal

See everything macOS knows about an item and change it safely: a properties view (size, counts, kind, where, dates,
permissions, owner, flags, tags, extended attributes, and for an app its signature, notarization, quarantine and
architectures), a change of permissions, owner, flags, tags and dates for one
item or a group, symbolic links and Finder aliases, and the columns of each panel chosen by the user and sortable by
any of them. Every change is an `Operation` run by `commander-operations` after a confirmation. The design:
[`00-design.md`](./00-design.md).

## Plans

1. **Metadata in the core**: `Metadata`, the `Column` set, the `MetadataSource` port, its adapters in
   `commander-system` and `commander-macos`, the fakes.
2. **Columns per panel**: the chosen columns and their widths kept by the store, sorting by any column (plan 007's
   `Sort` grown), the column chooser.
3. **The properties view**: the module `properties`, Get info for one item or a group.
4. **Changing attributes**: `Operation::ChangeAttributes`, its planning, confirmation and executor; the dialog.
5. **Links**: the module `links`, `Operation::MakeLink` (symbolic link, Finder alias), following a link.
6. **Sandboxes, end to end and the docs.**

## Acceptance

- Every change (permissions, owner, group, flags, tags, dates, an extended attribute removed, a link made) runs only
  after a confirmation that names the items and the change, and is executed by `commander-operations` alone.
- A recursive change never descends through a link; an item the user may not change is reported with the reason,
  never forced.
- A signed and notarized app, an unsigned one and a downloaded one in quarantine each show what they are, with the
  architectures of the app.
- Each panel keeps its own columns and sort between launches; the UI never sorts.
- The cases of `properties`, `attributes` and `links` pass in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
