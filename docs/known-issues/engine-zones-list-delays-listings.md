# A slow volume can delay every panel's listing

**Status:** open · **Updated:** 2026-12-13

## Symptom

Not seen yet; expected on a network mount that stopped answering. A panel's listing is read, but the panel stays
`Loading` until the space of every mounted volume has been read, and the other panel's listings wait behind it too.

The phones wait too: their thread tells the engine of every change of its list, and the engine reads all zones again on
that thread, the volumes among them. While a volume does not answer, no phone is opened and no plug of one is heard.

## Cause

Each finished listing ends in `refresh_zones` (`crates/engine/src/listing.rs`, the end of `finish`), which sends the
ready panel only together with the zones it reads again: `Zones::list()` runs `statfs` on the startup disk and on every
volume (`SystemProbe`, `crates/system/src/probe.rs`). The call runs under the engine's `watching` lock
(`refresh_table`, `crates/engine/src/engine.rs`), which serializes every refresh, the watcher's and each listing's. A
`statfs` that blocks on a stale mount therefore holds the ready event of this listing and of every later one.

`commander-phones` (`crates/mtp/src/zones/keeper.rs`) calls the engine's watcher, `zones_changed`, which runs the same
refresh over `JoinedZones`, so over the volumes as well.

## What was tried

Nothing yet: plan 003 measured only local disks, where the refresh costs a fraction of a millisecond per volume.

## Options left

- Send the ready panel before the zones are read again (its space is then the last one known), and refresh the zones
  on their own after it.
- Read each volume's space on a worker with a time limit; a volume that does not answer keeps its last space (or none)
  and is read again later.
- Refresh the zones after a listing only when the listing's zone is on a volume that may have changed, not on every
  listing.
