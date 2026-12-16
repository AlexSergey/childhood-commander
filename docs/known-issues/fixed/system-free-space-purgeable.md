# The free space may be less than the available space macOS shows

**Status:** fixed ([plan 022, step 02/03](../../plans/022-volumes/02-volumes-as-zones/03-the-space.md)) · **Updated:**
2026-12-14

## Symptom

The free space under a zone's tab can be smaller than the "available" space the system's own windows show for the
same volume, sometimes by many gigabytes on the startup disk.

## Cause

`SystemSpace` (`crates/system/src/probe.rs`) reads the space with `statfs`: free is the blocks an ordinary user may
still take (`f_bavail × f_bsize`). macOS counts as available also the space it can purge on demand (caches, local
snapshots, files kept in the cloud), which `statfs` reports as used.

## What was tried

Nothing yet: `statfs` is the safe, portable answer the design chose (agent's call 6 of plan 003's design), and it never
promises more space than a copy can take.

Measured at the end of plan 003 (2026-12-06, a MacBook Pro with an M3 Pro, macOS 27.2): on the startup disk the
`statfs` figure (`df -k /`, 91 959 360 KiB) is the container's free space `diskutil info /` reports (94.2 GB), so the
gap is the purgeable space alone. The comparison with the "available" figure of the system's own windows needs a
person at the Mac and is part of the user's pending look at the app
([`../../plans/003-base-ui/readme.md`](../../plans/003-base-ui/readme.md), "Conclusions").

## Options left

- Ask the system for the "available for important usage" capacity of the volume, through the macOS calls of
  `commander-macos` (it exists since plan 005 and holds the macOS calls `rustix` lacks), and show it next to (or
  instead of) the `statfs` figure.
- Keep `statfs` and say in the tab's tooltip that purgeable space is not counted.

## The fix

`SystemSpace` and `LocalVolumes::facts` take the available capacity of the volume (`commander_macos::available`) where
macOS says it, and `statfs` where it does not. One rule, `free_on` in `crates/system/src/probe.rs`, gives it to the tab
and to the question of a copy.

Plan 022 first took the capacity "for important usage", which adds the purgeable space. Measured with the user at step
06/03 (2026-12-16): on the startup disk it said 81-82 GB where Finder and `df` said 78 GB, the `statfs` figure. The
user's decision: follow Finder, one number everywhere. The app now reads the plain available capacity
(`NSURLVolumeAvailableCapacityKey`), the figure `statfs` gives (`f_bavail × f_bsize`); a copy is never refused by it,
its note only warns.
