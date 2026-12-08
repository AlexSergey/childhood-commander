# On the real disk, paths under `/tmp`, `/var` and `/etc` are refused

**Status:** parked · **Updated:** 2026-12-08

## Symptom

In a release build, an operation on an item under `/tmp`, `/var` or `/etc` (as a panel shows those folders) is refused
with "through a link", though the user opened that folder in the panel.

## Cause

The reach on the real disk (`crates/operations/src/reach.rs`, `Reach::RealDisk`) walks every path from `/` and refuses
a link on the way. On macOS `/tmp`, `/var` and `/etc` are links into `/private`, so every path below them has a link on
the way. A development build never meets it: it acts only inside a sandbox, whose walk starts at the sandbox's root.

## What was tried

Nothing: the refusal is safe (nothing is written), and the real disk is reached only by a release build, which plan 005
does not ship.

## Options left

- Make the panel's path canonical before an operation (`/private/tmp`), so the walk meets no link.
- Accept the system's own links at the top of the file system as known, and refuse only links below them.
