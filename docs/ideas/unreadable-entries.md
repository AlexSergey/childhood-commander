# Unreadable entries shown with their error

**Since:** 2026-12-10

## Problem

When the metadata of an entry cannot be read (a permission, a broken file system entry, a network error), the listing
leaves it out without a word (`entry_of` in `crates/system/src/local_source.rs` returns `None`). The user does not
know the folder holds more than is shown, and a selection or a copy of "everything" silently misses it.

## Direction

- The entry stays in the list under its name, marked as unreadable, with the reason in words (the core's text) where
  the size and date would be.
- Operations skip it with a line in their report rather than not seeing it; the panel's summary counts it.
- Open: which kind it takes (a new `EntryKind` or a flag); how it sorts; plans
  [007](../plans/007-sorting-tabs/00-design.md) or [018](../plans/018-properties-and-columns/00-design.md) as a home.
