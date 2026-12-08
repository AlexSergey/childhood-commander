# A walk goes on into a volume mounted inside a folder

**Status:** parked · **Updated:** 2026-12-08

## Symptom

A folder that holds a mount point (a disk image or a network volume mounted inside it, not under `/Volumes`) is walked
into that volume. A permanent delete of the folder removes the mounted volume's files too, a move across volumes removes
them after copying them, a copy copies them, and the question's size counts them.

## Cause

The executor's walk (`crates/operations/src/executor/walk.rs`, `walk`) reads each entry with `symlink_metadata` and
never follows a link, but it does not compare an entry's device with its folder's, so a folder on another device is
walked like any other.

## What was tried

Nothing yet. Every removal still goes through the single deletion point, after the question that names the items and
counts what was found; nothing is removed that the walk did not list, and a mount point inside a user's folder is rare
on macOS (volumes mount under `/Volumes`).

## Options left

- Stop the walk at a device change: keep the mount point as an item of its own (listed, refused with a line, never
  walked), so an operation never reaches into another volume it was not given.
- Refuse the whole operation when a walk meets a mount point, with the reach's words.
