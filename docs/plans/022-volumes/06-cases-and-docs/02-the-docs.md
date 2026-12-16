# 022/06/02 — The docs

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** docs

Every doc the design names read against what was built, and completed where a step left it short (each step updated the
docs its change affects). No code changes: a check that finds a defect has it fixed in a commit of its own before this
one. Real disks and network volumes are still to be tried, so whatever rests on images alone says so. The design:
[`../00-design.md`](../00-design.md), "Docs changed by the plan", "Privacy and access".

## Consumes

Every step of 022 up to 06/01, the conclusions of 01 to 05.

## Files

- `docs/architecture/README.md`
  - "Layers": `Paths` without `volumes` and `startup_root`, `Host.disks`, the port `Disks` behind `LocalZones` and
    `GuardedDisks` in front of it; the number of commands.
  - "Crates": the core's `disks.rs` (`Disks`, `SpaceProbe`); `commander-macos`' `MacDisks`, `available`, the larger
    `PathLimits`, what its `ffi` calls now; `commander-system`'s `LocalZones` over `Disks`, `LimitedSource`, the spaces,
    `SystemSpace`, no watcher and no `notify`; `commander-engine`'s workers; `commander-operations`' `GuardedDisks` and
    fallbacks; `commander-testing`'s `FakeDisks` and `FakeSpace`.
  - "Zones": what is listed and what is not, the names, the keys, the epoch, the kinds, the acts of each; the notices in
    place of the folder watch; who reads the zones and when; the space, its thread, when it is read again; a network
    volume's limit, `NotAnswering`, the stale panel, the last listing; leaving; a volume that is not mounted. The
    sentences on `/Volumes`, `VolumeProbe`, `statfs` "after each listing" and the file events go.
  - A table of the threads this plan added (`commander-disks`, `commander-zones`, `commander-space`,
    `commander-slow-listing`, `commander-zone-act`): who starts it, what it waits for, its limit, who ends it; and which
    locks are never held together.
  - "Modules and operations": the refusals when accepted (a read-only zone, a zone that is leaving, not answering or not
    mounted), `written_to` of a typed folder, the fallbacks and where they hold, what a disk keeps, the mount points.
  - "Events and commands": `act_on_zone`, `zone_menu`, `zone-act-failed`, `ZoneView.volume`, `PanelView.stale`, the new
    refusals, `EjectZone`.
  - "Development builds and sandboxes": the modes' paths without `/Volumes`, the `DiskRule` of each mode in a table as
    the phones' has.
  - "UI": the tab's marks, button and menu, the muted stale panel, the kit's contract.
- `docs/restrictions/deletion-safety.md`, each rule with what enforces it and its tests by name:
  - "Only on an explicit action": a read-only zone refuses before anything is planned.
  - "Overwrite is asked": what went aside is checked to be the item the user answered about, else the question again.
  - "One single deletion point": the plain rename, the count 9 of `deletion.rs`, the probe's row of 1, the bans on
    mounting, unmounting and ejecting.
  - "No half file under a real name": **the one exception on the disk**: on FAT and exFAT an empty file of ours has the
    name for an instant; a Replace there and on HFS+ is three renames. **What remains, in these words**: what another
    program writes into our empty file in that instant is lost; after a pulled cable, or the app's end in that moment,
    an empty file may be left under the real name, or the old file of a Replace under a hidden name, and after the app's
    end no report says so. A program that saves by a rename onto our empty file in that instant loses its whole file.
  - "Nothing old goes before its copy is on the disk": that it holds on those disks, the time measured in 01/02, a
    network disk that syncs nothing.
  - New, "A `._x` that lies alone": never lost by us, where it is looked for, the instant that remains; one without
    marks goes with its `x` when the user deletes or moves `x` alone.
  - New, "Never into another disk": a mount point is not entered; a folder left behind by a pulled disk is not written
    to.
  - "A development build writes only inside a sandbox": it ejects, unmounts and mounts disk images alone, and in a dry
    run nothing.
- `docs/restrictions/privacy.md`, "Disks" (rule, why, enforced by): what is read unasked of a volume (its name, its
  kind, its space), no folder before the user opens one; the source of a network mount, which holds a user name, never
  kept; macOS's question about access and our two sentences in `Info.plist`; an unreachable place's last listing in
  memory alone; a share is macOS's connection, the app makes none; the probes' words.
- `docs/dependencies.md` — against `Cargo.lock` and `cargo metadata --locked`: the three crates in, `notify` and what it
  alone brought out, every "Used by", the number of packages, the date.
- `docs/testing.md` — the fakes, the two probes, the images, `fixtures/disks/`, the cases, what no hook starts, that no
  test lists, mounts or ejects the Mac's disks; the sentences on `crates/system/tests/watching.rs` and on volumes
  folders go with them.
- `docs/deferred/signing-and-notarization.md` — in "What doing it needs": `Info.plist` has two reasons that the signed
  bundle must keep; with the first signed build, a look that macOS asks with them and that ejecting needs no
  entitlement.
- `docs/hacks/README.md` — "A volumes folder not watched is told on stderr" became "Disks that are not heard are told on
  stderr" (02/01).
- `docs/known-issues/` — to `fixed/`, each with the step that fixed it, its row moved and every link to it:
  - `system-free-space-purgeable.md` (02/03), `engine-zones-list-delays-listings.md` (03/01, 03/02),
    `system-watcher-holds-the-engine.md` (03/01), `system-folder-watches-answer-slowly.md` (02/01: nothing is watched
    any more; the app's start is looked at in 06/03),
    `operations-lone-sidecar-is-lost-on-fat-and-exfat.md` (04/04), `operations-walk-crosses-mount-points.md` (04/05).
  - `operations-nothing-is-copied-to-fat-exfat-smb.md` is fixed for FAT, exFAT and HFS+ by 04/02 and 04/03 and **stays
    open for network disks**: renamed `operations-nothing-is-copied-to-network-disks.md`, its symptom and cause cut to
    what is left, not measured.
  - New, `operations-run-hangs-on-a-dead-network-disk.md`: a run inside the system on a network volume that died cannot
    be cancelled before macOS gives up; the window goes on.
- `docs/plans/028-servers/00-design.md` — its shares are zones of `VolumeKind::Network`; its servers take
  `NotAnswering`, `stale`, the last listing and `Zones::act` for the disconnect; what is built, and where.
- `docs/plans/021-commands/00-design.md` is history and stays. `docs/plans/014-editor-and-text-compare/00-design.md` —
  one line: it brings its own file events, `notify` is gone.
- `docs/goal.md`, `README.md` — read; a sentence only if they list what the app opens.
- `docs/plans/022-volumes/00-design.md` — every change a step made to a contract is there (each step changes it first);
  this step lists them for the conclusions. The statuses of the plans and the steps. `docs/plans/README.md` — 022's row
  stays 🔨 in progress.

## Produces

The docs as the code is, and for the controller the list of the design's changes and of what the steps left for 06/03.

## Tests

None new.

## Checks

- Every path, type and key a changed page names exists: `git grep` for each, one by one; the number of commands against
  `app/tauri/src/lib.rs`, the counts of the allowlist against `scripts/check-crate-deps.ts`, the cases against
  `volumes.toml`, every key of the design's "Dictionary keys" against the core's and the UI's English
- `git grep -nE "VolumeProbe|SystemProbe|startup_root|\bnotify\b" -- docs ':!docs/plans' ':!docs/known-issues/fixed'`
  is empty, and `/Volumes` stands only where a mount point is meant
- `git grep -nE "thirty-(eight|nine)" -- docs ':!docs/plans'` is empty: the commands are forty
- No doc names a disk's maker, label or server, or another program: `git diff main -- docs` read whole
- Every relative link of a changed page leads to a file, the moved known issues' too
- `npm run check:crate-deps`, `npm run check:deny`, `npm run check:machete`, `npm run test:scripts`,
  `npm run check:typos`

## Docs

Every file above.

## Commit

`docs(docs): plan 022 — the docs checked against the volumes`
