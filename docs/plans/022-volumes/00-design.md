# 022 — Volumes: disks, memory cards and disk images: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, system, macos,
operations, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-11 — split: the servers, the secrets and the network went to plan
[028](../028-servers/00-design.md); this plan keeps the volumes, to be built after plan 023 (the user, 2026-12-11).

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits; secondary
things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user, 2026-12-07).

It takes up the idea of 2026-12-04 of **connecting places** — every place files live in becomes a zone when it is
connected, "a USB flash drive, a memory card, an external disk, an FTP server, and more of the kind", each a tab at the
top of the panels with its free space, working like a folder (the user, 2026-12-04). The servers of that idea are plan
[028](../028-servers/00-design.md).

On 2026-12-11 the user asked for removable drives after plan 023 and agreed to split the plan: "007, 023, and after
that maybe removable drives?" — the volumes stay here, the servers became plan 028.

## Goals

1. **Volumes as first-class zones**: the label, the kind (external, removable — a USB drive, a memory card —, network,
   disk image), read only when macOS mounts it so (a drive formatted for another system), the space macOS calls
   available, refreshed while a copy runs; eject from the zone's tab and from its right-click menu, saying what
   blocks it; a partition of a connected disk that is not mounted is shown and mounted on request (the user,
   2026-12-08).
2. **Slow volumes handled**: a network volume (mounted by macOS, for example a share the user mounted in Finder) that
   does not answer is reported within seconds, never freezes the panel or the window, and its last listing is still
   shown, marked as not current, until it answers again.

## Non-goals

- Servers, saved connections, the Keychain and the network guard: plan [028](../028-servers/readme.md), which mounts
  SMB and WebDAV shares as volumes of this plan.
- Android phones: plan [023](../023-android-devices/readme.md).
- Formatting, partitioning or repairing a disk: Disk Utility's work.

## Design

### Volumes (`commander-system`, `commander-macos`)

- `ZoneKind::Volume` carries `VolumeKind { External, Removable, Network, DiskImage }` and `read_only: bool`, read from
  the mount's flags and the disk's description (DiskArbitration, through the `ffi` of `commander-macos`). A read-only
  volume's source lacks the new `Capability::Write`, so the operations refuse a write before planning it.
- **Space**: the zone shows the capacity macOS calls available ("available for important usage", through
  `commander-macos`), `statfs` when that call fails; a copy's plan checks the same figure. This closes the known issue
  [purgeable space](../../known-issues/system-free-space-purgeable.md). During an operation the engine reads the
  destination's space again at most once a second.
- **A slow volume delays nothing**: a finished listing is sent before the zones are read again, and each volume's space
  is read on a worker with a time limit (2 s); a volume that does not answer keeps its last space. This closes the known
  issue [a slow volume delays listings](../../known-issues/engine-zones-list-delays-listings.md), which network mounts
  make real.
- **An unreachable network volume** fails fast: its listing is refused within the time limit, and the panel keeps the
  last listing it had, marked as not current and read only, until the volume answers again. Plan 028's servers reuse
  the same mark.
- **Eject** (`eject_zone { zone }`, ⌘E, a button on the tab, the zone tab's right-click menu of plan
  [021](../021-commands/00-design.md)): refused while an operation uses the zone (its text names
  it); otherwise DiskArbitration unmounts then ejects, and a dissent (a file open by another app) is shown in the
  system's words. Eject is not destructive and asks nothing; the panels on the zone move home as today.
- **Unmount and mount** (the user, 2026-12-08): the zone tab's right-click menu also offers Unmount (the volume
  unmounted, the disk left attached, so its other partitions stay) and, for a partition DiskArbitration lists as not
  mounted, Mount; such a partition is shown greyed in the zones until it is mounted. Both go through DiskArbitration,
  refused while an operation uses the volume, and ask nothing.

### Testing

- Negatives first: a read-only volume, a full disk, an eject while copying, an eject refused by another app, a volume
  that stops answering mid-listing.
- DiskArbitration and the space call sit behind ports with fakes in `commander-testing`, so the kinds, the dissents
  and a slow volume are tested without a real disk; the sandbox mounts a disk image of its own for the run by hand.
- e2e: the zone tab's marks, eject, unmount and mount, keyboard only. A run by hand with a USB drive, a memory card and
  a disk image before the plan is done.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **The space shown is macOS's available capacity**, `statfs` as the fallback; both known issues on space close here.

The user's choices of 2026-12-10, from a look at the ideas of other file managers:

2. **An unreachable place fails fast** and shows its last known listing, marked, rather than waiting on the network.

The user's decisions of 2026-12-11:

3. **The plan is split**: the volumes stay in 022, built after plan 023; the servers are plan 028, a draft not yet
   ordered.

## Agent's calls (to check)

1. Eject asks nothing; ⌘E as in Finder.
2. The space during an operation is read at most once a second; the slow-volume limit is 2 s.
3. Unmount and Mount sit beside Eject in the zone tab's right-click menu; an unmounted partition is shown greyed, not
   hidden.
4. The last listing of an unreachable place is kept in memory for the session only, never written to disk, and is
   read only while it is marked.
