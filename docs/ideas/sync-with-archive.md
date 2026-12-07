# Synchronising a folder with an archive

**Since:** 2026-12-07

## Problem

A folder backed up into a ZIP grows out of date; bringing the archive up to date means packing it again whole.

## Direction

- The synchronisation of plan [017](../plans/017-compare-sync-and-file-tools/00-design.md) with an archive of plan
  [016](../plans/016-archives/00-design.md) on one side: compare, preview, then only the changed entries written
  into the archive.
- Open: which formats allow updating in place; how a failed update leaves the old archive intact (a new archive
  written beside it, then swapped).
