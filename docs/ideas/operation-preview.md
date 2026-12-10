# The result of an operation shown before it runs

**Since:** 2026-12-10

## Problem

A confirmation names what will be copied or moved, but for a big tree, a merge of folders or a synchronisation the
user cannot see what the destination will look like afterwards: which folders merge, which files would be replaced,
what ends up where.

## Direction

- From the confirmation of a big copy, move or synchronisation, "Preview the result" opens the destination as it will
  be, as a virtual folder in a panel: the user walks it folder by folder, new, replaced and merged items marked, before
  a byte is written.
- The preview is built from the plan the operation already makes (plan [005](../plans/005-first-operations/00-design.md)'s
  planning, plan [017](../plans/017-compare-sync-and-file-tools/00-design.md)'s actions); nothing is written or
  touched.
- The operation then runs what was previewed; what changed on the disk since is re-checked at the act, as every
  operation already does, and reported.
- Open: from what size the button shows; how conflicts not yet answered are drawn; plans
  [027](../plans/027-background-copy/00-design.md) and 017 as homes.
