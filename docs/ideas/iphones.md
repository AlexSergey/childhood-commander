# iPhones as folders

**Since:** 2026-12-07

## Problem

Plan [023](../plans/023-android-devices/00-design.md) makes Android phones places of the panels; an iPhone's files
(its apps' shared documents, its photos) are as hard to reach on the Mac without Finder's sync screen.

## Direction

- The same seam as plan 023, which is built: a phone is one more part of `JoinedZones`
  (`crates/core/src/joined_zones.rs`) with a `FolderSource` for each zone, and its files are a `ZoneFiles`
  (`crates/core/src/zone_files.rs`) that the `ZoneExecutor` (`crates/operations/src/zones.rs`) drives. See
  [architecture](../architecture/README.md), "Zones" and "Phones".
- The protocols an iPhone speaks over USB are different from Android's; what can be reached (apps' file sharing,
  photos read-only) and under which licence must be surveyed first.
- Open: whether macOS's own access through Finder and the Files app leaves anything worth building.
