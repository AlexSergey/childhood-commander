# Copying from damaged media

**Since:** 2026-12-10

## Problem

An old USB stick, a scratched disc or a failing memory card gives read errors part way through a file. A normal copy
stops at the first one and the whole file is lost, though most of it could still be read.

## Direction

- A rescue mode of the copy, chosen explicitly for the items shown (never by default): each read error is retried a
  few times, then the unreadable block is skipped, filled with zeros in the copy, and the copy goes on.
- The report lists, per file, how many bytes could not be read and where, so the user knows which copies are whole
  and which are damaged; a damaged copy is marked in its name or a note beside it, never passed off as whole.
- The source is only read, never written or "repaired"; the copy goes through `commander-operations` as any copy,
  with its temporary name and its progress, and can be cancelled.
- Open: the block size and the retries (smaller blocks around an error to save more); a second pass that retries only
  the missing parts; how the damaged parts are recorded (a side file listing the ranges); plans
  [005](../plans/005-first-operations/00-design.md) and [020](../plans/020-background-operations/00-design.md) as homes.
