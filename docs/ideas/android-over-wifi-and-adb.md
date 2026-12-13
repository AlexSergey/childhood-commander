# Android phones over Wi-Fi, and their whole file system

**Since:** 2026-12-07

## Problem

Plan [023](../plans/023-android-devices/00-design.md) connects Android phones over USB by MTP, which sees only the
shared storage and needs a cable.

## Direction

- **Over Wi-Fi**: the phone as a connection the user sets up, under the network rule
  ([`../restrictions/privacy.md`](../restrictions/privacy.md)); paired once, never found or reached by itself.
- **The whole file system**: the developer bridge over USB, for users who turn on the phone's developer options: faster
  than MTP, sees more, keeps dates.
- Both by the seam that plan 023 built: one more part of `JoinedZones` whose files are a `ZoneFiles`, driven by the
  `ZoneExecutor` ([architecture](../architecture/README.md), "Zones" and "Modules and operations").
- Open: whether either is needed once MTP over USB works on the user's phones.
