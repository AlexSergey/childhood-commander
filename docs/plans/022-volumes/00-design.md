# 022 — Volumes: disks, memory cards and disk images: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** core, engine, system, macos,
operations, modules, testing, sandbox, e2e, app, ui, scripts, docs

**Updated:** 2026-12-11 — split: the servers, the secrets and the network went to plan
[028](../028-servers/00-design.md); this plan keeps the volumes, to be built after plan 023 (the user, 2026-12-11).
2026-12-13 — the "Implementation" written from the code and macOS's sources; the design corrected where they say
otherwise.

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

- A volume's zone carries its `VolumeKind { Internal, External, Removable, Network, DiskImage }` and whether it is read
  only, read from the mount's flags and the disk's description (DiskArbitration, through the `ffi` of
  `commander-macos`). The engine refuses a write to a read-only zone before the operation is planned.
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
- **Eject** (`act_on_zone`, ⌘E, a button on the tab, the zone tab's right-click menu of plan
  [021](../021-commands/00-design.md)): refused while an operation uses the zone (its text names
  it); otherwise macOS unmounts then ejects, never by force, and a refusal (a file open by another app) names the
  program, or is shown in the system's words. Eject is not destructive and asks nothing; the panels on the zone move
  home as today.
- **Unmount and mount** (the user, 2026-12-08): the zone tab's right-click menu also offers Unmount (the volume
  unmounted, the disk left attached, so its other partitions stay) and, for a partition DiskArbitration lists as not
  mounted, Mount; such a partition is shown greyed in the zones until it is mounted. Both are macOS's own calls,
  refused while an operation uses the volume, and ask nothing.

### Files on volumes of other systems (`commander-operations`)

A card or a stick is often FAT or exFAT, which are expected (01/02 measures it) to lack the two calls our copy rests on:
the rename that never replaces and the atomic swap. **Proposed, not decided** ("Open questions", 1): on such a volume,
and there alone, a name is taken by an empty file of our own first and a Replace is done by renames, each stop told in
the report. What the volume cannot keep is said once. No operation goes on into another volume mounted inside a folder.
Nothing old is removed before the new is on the disk for good.

### Testing

- Negatives first: a read-only volume, a full disk, an eject while copying, an eject refused by another app, a volume
  that stops answering mid-listing.
- DiskArbitration and the space call sit behind ports with fakes in `commander-testing`, so the kinds, the dissents
  and a slow volume are tested without a real disk; a sandbox made on a disk image serves the run by hand.
- e2e: the zone tab's marks, eject, unmount and mount, keyboard only. A run by hand with a USB drive, a memory card and
  a disk image before the plan is done.

## Implementation

Written on 2026-12-13 from the code of plan 023 at `f084bf8` (its step 04/04 done), checked again at `613251a`, and from
macOS's headers, manual pages and published sources. Every contract below is exact: a step that needs a change to it
changes it here first, in the same commit, and names it in its plan's conclusions. What a disk does was read, not tried;
plan 01 measures it before the rest relies on it ("Measured first"). The plan starts when 023 is merged: a step reads
the files it changes again.

### What exists and this plan changes

- A volume is a folder of `/Volumes` on another device. `LocalZones::list` and `source` read that folder and every
  volume in it, so a network volume that hangs holds them. The kind, the label and a volume mounted elsewhere are not
  known.
- Between two volumes the disk's executor runs (`run_on`: every zone is on the disk). That stays: a volume has no
  `ZoneFiles`, and `GuardedOperations`, `Reach`, the phases and the questions do not change.
- A delete, and the sources of a move, are not checked for a read-only volume; the other writes are, by the executor.
- **The operations name a file by a rename that never replaces (`RENAME_EXCL`), and replace by an atomic swap
  (`RENAME_SWAP`)**, both in `deletion.rs`; any error but "the name is taken" fails the item, and nothing falls back.
  That is read in our code. That FAT, exFAT and network volumes refuse both with `ENOTSUP` is **expected, not
  measured**: if so, no file can be copied to them today, from a phone neither, and nothing renamed there. Only a new
  folder and a new empty file are made without a rename. Plan 04 closes it.
- **A move to another volume removes its source when the copy has the right size, not when the disk has it for good**:
  the disk's executor never syncs (only its verify does, and a written list). A cable pulled in that moment can lose
  both. It is so for every external disk today, whatever its file system; a Replace removes the old file as early. 04/05
  closes it.
- `/` itself is mounted read only (the system's sealed volume), though the user's files under it are not. **The startup
  disk is never read only**, whatever its mount says.
- A stick pulled out and another one mounted at the same path between two looks keeps its `ZoneId`. The epoch closes it.

### Measured first

01/01 prints what macOS says of the disks that are there; 01/02 writes on small disk images (FAT, exFAT, HFS+, APFS) and
nothing else. A network volume and real cards are measured in 06/03.

| Question | Assumed until measured | If not so |
| --- | --- | --- |
| Exclusive rename and swap on FAT, exFAT, HFS+ | refused on FAT and exFAT, `ENOTSUP`; work on HFS+ | where they work the fallbacks are never reached; another error code joins `ENOTSUP` |
| A plain rename onto an empty file of ours, and of a folder onto a free name | works on FAT and exFAT | 04/01 stops and the design is taken up again with the user |
| The same, when the finished file is empty too (both may have one inode, and a rename of a file onto itself does nothing) | the name is taken, the old name is gone | an empty file is named by its exclusive make, and the finished one removed |
| A plain rename of a folder onto a file, and onto a folder with something in it | refused | folders are not renamed on such a disk |
| A full sync of a file and of a folder on each file system, and its time with 1000 small files | works, or only a plain one | 04/05 says which; a disk that syncs neither keeps every source of a move |
| Is an item's inode the same after a rename, a write, a new listing? | yes, but all empty files of a FAT volume may share one | the identity of an item there is its name, size and date too |
| `._` files beside their file | listed, and gone with it | nothing is left out of a walk |
| A `._x` without its `x`, and a new `x` beside it | it becomes part of the new `x` | it is looked for before a name is taken, and is a taken name |
| Dates read back | FAT: in steps of 2 s; exFAT: to the second | `date_step` is set by what is seen |
| Permissions read back on FAT, exFAT | the same for every file | the line of 04/03 is dropped |
| The description of an image, a stick, a card, an external APFS disk | "Kinds" below | the one function of the kinds changes |
| Eject of an external APFS disk, of a disk with two volumes | macOS's one call ejects the whole disk | 05/01 unmounts each volume of the disk first |
| Available capacity on exFAT, FAT, HFS+, network | 0 or none: `statfs` is used | the rule holds unchanged |
| Does reading the kinds and the space ask for access to removable volumes? | no, only reading a folder does | the space is read after the first opening of the zone |
| An error of a refused access | `EPERM`, "You may not open that folder." | its error joins `PermissionDenied` |

Both probes are `#[ignore]`d tests, run by hand, never by a hook. The writing one
(`crates/operations/src/volume_probe.rs`, compiled in a release build only) needs `COMMANDER_VOLUME_PROBE=<folder>`: an
empty folder on an image that the person attached with `hdiutil attach -nobrowse -mountpoint`, so `/Volumes` is not
touched. It refuses a folder on the device of `/` or of the temporary folder, makes one folder of its own, and removes
only what it made, through the deletion point. In 06/03 the same probe runs on a real disk and on a network disk, each
with the user's word at that time ("Open questions", 2).

### Where the code lives

| Crate | What |
| --- | --- |
| `commander-core` | `disks.rs` (the port `Disks`, `VolumeKind`, `ZoneAct`, `DiskError`, the pure rules), `zone.rs`, `source.rs`, `volume.rs`, `disk.rs`, `menu.rs`, texts |
| `commander-macos` | `disks.rs` and `disks/` (`MacDisks`), `space.rs` (`available`), `volume.rs` (`PathLimits` grows); in `ffi`: the mount table, DiskArbitration, the unmount, the program's name |
| `commander-system` | `local_zones.rs` over `Disks`; `slow_source.rs` (`LimitedSource`); `spaces.rs`; `probe.rs` (the space alone) |
| `commander-engine` | `zone_worker.rs`, `zone_acts.rs`, `readers.rs`; `zones.rs`, `listing.rs`, `operations.rs` |
| `commander-operations` | `guarded_disks.rs`; the fallbacks in `deletion.rs`; `walk.rs`; `volume_probe.rs` |
| `commander-testing` | `FakeDisks`, `FakeSpace`, `FakeVolumes` with the new facts |
| `commander-sandbox`, e2e | `[[case.disk]]`, three steps, `volumes.toml` |
| `commander-app`, `app/ui` | `Host.disks`, the rule of the mode, `Info.plist`, two commands; the tab's marks, button and menu in both kits |

**Dependencies.** New: `objc2-disk-arbitration` `=0.3.2` (Zlib OR Apache-2.0 OR MIT) without its default features but
with `DADisk`, `DADissenter`, `DASession` and `libc` (a dissenter's status needs it), and as direct ones of
`commander-macos` `objc2-core-foundation` `=0.3.2` and `block2` `=0.6.2`, both in `Cargo.lock` already, with the
features of `objc2-foundation` the unmount (`block2`) and the space key need. Gone: `notify`. Only `LocalZones` uses it,
for the volumes folder; no shown folder is watched today, so no other watch is lost. Plan
[014](../014-editor-and-text-compare/00-design.md) wants file events for an open file and brings its own dependency. The
crate table keeps its rows (`commander-macos` → core; `commander-system` → core, macos). No network crate: macOS mounts
the shares. [Dependencies](../../dependencies.md) in the same commits.

**Guards.** `unsafe` only in `commander-macos`'s `ffi`, one operation a block. `deletion.rs` grows in
`DELETION_POINT_ALLOWLIST` from 8 to 9 (the plain rename of 04/01; the clean-up calls `remove`). `clippy.toml` bans
`objc2_foundation::NSFileManager::unmountVolumeAtURL_options_completionHandler`,
`objc2_disk_arbitration::DADisk::{mount, mount_with_arguments, unmount, eject}` and the same four as functions
(`objc2_disk_arbitration::{DADiskMount, DADiskMountWithArguments, DADiskUnmount, DADiskEject}`) everywhere; only
`crates/macos/src/ffi.rs` may call the first and `mount`, so its row goes from 1 to 3. The exact paths are those of the
pinned bindings; 05/01 proves each ban with a call the lint must refuse.

### The core: disks (`commander-core`)

```rust
// crates/core/src/disks.rs
/// What a volume is on.
#[serde(rename_all = "kebab-case")]
pub enum VolumeKind { /// Another partition of the Mac's own disk.
    Internal, External, /// A USB stick, a memory card.
    Removable, Network, DiskImage }

/// What can be done to a zone as a whole.
#[serde(rename_all = "kebab-case")]
pub enum ZoneAct { /// Every volume of its disk unmounted, the disk let go; of a network volume, its unmount.
    Eject, /// This volume alone; the disk stays.
    Unmount, Mount }

/// What the system says of a disk; `None` where it says nothing.
pub struct DiskDescription { pub label: Option<String>, pub network: bool, pub removable: Option<bool>,
    pub ejectable: Option<bool>, pub internal: Option<bool>, pub protocol: Option<String>, pub model: Option<String> }
impl DiskDescription { /// Pure: the first rule of "Kinds" that holds.
    pub fn kind(&self) -> VolumeKind; }

/// The system's short name of a volume (`disk4s1`), or a network volume's mount point. In memory only.
pub struct DiskId(String);

/// One volume, mounted or not.
pub struct DiskInfo {
    pub id: DiskId,
    /// The same for the volumes of one whole disk; an eject takes them all.
    pub device: String,
    pub label: String,
    pub kind: VolumeKind,
    /// Where it is mounted; `None` for one that is not.
    pub root: Option<PathBuf>,
    /// Another number at each mount, so a path mounted anew is another place.
    pub epoch: u64,
    pub read_only: bool,
    /// The disk the system starts from.
    pub startup: bool,
}

pub type DisksWatcher = Box<dyn Fn() + Send + Sync>;

pub trait Disks: Send + Sync {
    /// The volumes known now, from memory; never waits for a disk. The startup disk is always there.
    fn list(&self) -> Vec<DiskInfo>;
    /// Called after the list changed, with no lock held; replaces an earlier one.
    fn watch(&self, watcher: DisksWatcher);
    /// Waits for the system's answer, at most `limits::ACT`, the token looked at every 250 ms. Never forces.
    fn act(&self, disk: &DiskId, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError>;
}

pub enum DiskError {
    /// Something on it is open; the program when the system names it.
    InUse { program: Option<String> },
    /// The system's own words.
    Refused { detail: String },
    /// No answer within the limit; the system may still do it.
    NoAnswer, Cancelled, Gone, Unsupported,
    /// This build does not do it to that disk.
    Development,
}
impl DiskError { pub fn text(&self, zone: &str, act: ZoneAct) -> Text; }

// crates/core/src/zone.rs
pub enum ZoneState { /* as today, then: */
    /// A network volume that did not answer.
    NotAnswering,
    /// A volume of a connected disk that is not mounted.
    NotMounted }
/// What a volume is, for its tab; `None` for the startup disk, a phone, a server.
pub struct VolumeInfo { pub kind: VolumeKind, pub read_only: bool, pub device: String, pub acts: Vec<ZoneAct> }
pub struct ZoneInfo { /* as today, then: */ pub epoch: u64, pub volume: Option<VolumeInfo> }
#[serde(rename_all = "camelCase")]
pub struct VolumeView { pub kind: VolumeKind, pub read_only: bool, pub can_eject: bool, /// Its kind, worded.
    pub what: Text }
pub struct ZoneView { /* as today, then: */ pub volume: Option<VolumeView> }

pub trait Zones: Send + Sync {
    // list, source, files, watch as today; `list` and `source` never wait for a disk. Then, with defaults:
    /// Asks for the space of `zone` anew and comes back at once; the watcher is called when it changed.
    fn look_again(&self, zone: &ZoneKey) {}
    fn act(&self, zone: &ZoneKey, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError> {
        Err(DiskError::Unsupported)
    }
}
```

`JoinedZones` hands `look_again` and `act` to the part that lists the key. The wire form of a volume's view:

```json
{
  "id": 4,
  "kind": "volume",
  "name": "CARD",
  "parts": null,
  "space": { "free": 1, "total": 2 },
  "notice": null,
  "volume": {
    "kind": "removable",
    "readOnly": false,
    "canEject": true,
    "what": { "key": "core.volume.removable", "args": {} }
  }
}
```

`ZoneKind` keeps its four plain values: it orders the tabs and names the icons, and the kind of a volume beside it
changes neither. `Capability::Write` is not added: nothing reads the capabilities, and `read_only` says it where the
engine decides.

**Kinds**, the first rule that holds: network → `Network`; protocol `Virtual Interface` or model `Disk Image` →
`DiskImage`; removable, ejectable, or protocol `Secure Digital` → `Removable` (before the next one, as a card in the
Mac's own reader is on an internal device); internal → `Internal`; else `External`.

**Acts**: `Network`: `Eject` (worded the same, it unmounts). `External`, `Removable`, `DiskImage`: `Eject`, `Unmount`.
Not mounted: `Mount` alone. `Internal` and the startup disk: none (decision 6).

**What is listed.** Of the mounts: the startup disk, then every one but those macOS hides (`MNT_DONTBROWSE`), snapshots
and names that start with a dot, **wherever it is mounted**; an image at a folder of the home is a zone as one in
`/Volumes`. Not mounted: volumes the system calls mountable, on a disk that is not internal, but EFI partitions and the
APFS volumes `Preboot`, `Recovery`, `VM` and `Update`.

**Names.** The label. Where two listed volumes have one label, each shows the last part of its mount point, which macOS
keeps apart (`CARD`, `CARD 1`); of those not mounted, the label and the system's short name.

**Keys.** The mount point, as today; `unmounted:<DiskId>` for one that is not mounted. Neither can meet a phone's
`phone:`. The engine takes a zone whose key stays and whose `epoch` differs for a gone one and a new one: the panels on
it go home, the run ends, no `ZoneId` is used again. A renamed volume is mounted at another path, so it is the same.

### The Mac's disks (`commander-macos`)

- **`MacDisks::new() -> io::Result<MacDisks>`** reads the mount table (`getfsstat` with `MNT_NOWAIT`, which never waits
  for a volume), so the startup disk and every mount are there at once; kinds come a moment later, until then a volume
  is `Network` or `Internal` by its flags.
- **One thread**, `commander-disks`, owns the DiskArbitration session and its run loop. Its callbacks (appeared,
  disappeared, the name or the path changed) read the mount table again, put the descriptions to it, swap the list and
  call the watcher when it differs. `epoch` grows when a mount is new, when its device differs, or when the system told
  that the disk left or its path changed in between. Nobody polls.
- **A network volume's source** (`//user@server/share`) holds a user name: it is never kept, shown, logged or put in
  `Debug`. `DiskId`'s `Debug` prints `[disk]` for a network volume.
- **`Eject` and `Unmount`** are macOS's one call for both (`unmountVolumeAtURL`, with "all partitions and eject" for an
  eject, always without macOS's own window). It has no force: an open file refuses it. A refusal names the process;
  `proc_name` gives its program. Its answer comes by a channel.
- **`Mount`** goes through DiskArbitration (no other call mounts): on the caller's thread, in a session of its own whose
  run loop is run in slices of 250 ms. The session is unscheduled before the function returns, so a late answer reaches
  nobody.
- **Errors**: busy (`UnmountBusyError`, `kDAReturnBusy`, `EBUSY`) → `InUse`; `kDAReturnNotFound`, `NotMounted` → `Gone`;
  anything else → `Refused` with the system's text, or its code when it gives none.
- **`available(root) -> Option<u64>`**: the capacity "for important usage"; `None` when the call fails or says 0.
- `close(limit)` stops the run loop and joins the thread; the app calls it at the quit after the phones.

### The zones of the disk (`commander-system`)

`LocalZones::new(disks: Arc<dyn Disks>, probe: Arc<dyn SpaceProbe>, limits: SlowLimits)`. `VolumeProbe::device` goes,
and the trait is `SpaceProbe { fn space(&self, root: &Path) -> Option<Space> }`; `SystemSpace` takes `available` and
falls back to `statfs`, its total always `statfs`'s. `LocalVolumes::facts` takes its `free` from the same function, so
the question and the tab say one number. With the folder go `Paths.volumes`, `Places.volumes`, both `startup_root`s (the
startup disk comes from `Disks`), `LocalZones::live`, the line on stderr and its entry in
[the hacks](../../hacks/README.md).

`LocalZones` leaves out a disk that is not mounted until 05/04 lists it; its `root` is then the empty path, and no path
is ever looked for under it.

- **The space** (`spaces.rs`): `look_again` starts a thread `commander-space` for that volume unless one is under way,
  and a waiter beside it with the limit of 2 s. An answer in time is kept and told when it differs. After the limit the
  last space stays, the late answer is taken when it comes. At most one pair of threads a volume, so a dead one costs
  two.
- **A network volume is read through `LimitedSource`**: the listing runs on a thread `commander-slow-listing`, its
  entries in pages of 32. Five seconds without a page or an end is `SourceError::NotAnswering`, and the volume's state
  with it. A cancel is heard at once. While that thread still hangs, every other listing of the volume is refused at
  once. When it comes back with a listing, or any later listing succeeds, the volume is `Ready` and the watcher is
  called. A volume on a cable has no limit: a sleeping disk may take ten seconds to turn.
- A listing that waits for the user's answer to macOS's question about access is refused so too after 5 s, and its
  panel lists again by itself once the user allowed it.
- **Locks**: the list of `MacDisks`, the spaces, the states: each held for a moment, none while another is taken, none
  while a disk is read or a watcher called.

### The engine

- **One worker reads the zones**, `commander-zones`: the watcher and the end of a listing only send it a wake, many
  wakes are one look, and shutdown ends it. So a ready panel is sent before the zones are read, no thread of an adapter
  ever holds the engine, and three known issues close ([a slow
  volume](../../known-issues/engine-zones-list-delays-listings.md), [purgeable
  space](../../known-issues/system-free-space-purgeable.md), [the
  watcher](../../known-issues/system-watcher-holds-the-engine.md)).
- **The space again**: `look_again` after each listing for its zone, and by the operation's progress for the
  destination's, which is sent at most once a second.
- **Refused when accepted** (`request`), before anything is planned: an operation that writes to a read-only zone
  (`Operation::written()`: the destination; of a move and a delete, the items too),
  `core.operation.refused.read-only-zone`; one with a zone that is `NotAnswering`, `NotMounted` or leaving, with that
  state's text.
- **A folder typed in the question** may be on a volume the operation does not name, and the engine learns it only from
  the report. `OperationProgress` gains `written_to: Option<PathBuf>`, told once the question is answered; the mounted
  zone with the longest root above it joins the run's zones, so an eject there is refused and its going ends the run. A
  typed folder of a read-only volume is refused by the executor, as today.
- **The last listing.** A panel keeps its rows when a listing fails, as today; `PanelView` gains `stale: bool`, true
  while its zone is `NotAnswering`. For a zone opened anew the engine keeps the last listing of each network zone in
  memory (`State.last_listings`, one per zone, dropped with it): an `open_zone` that ends `NotAnswering` shows it,
  stale. When the zone is `Ready` again a stale panel is listed again, the selection kept.
- **A volume that goes away.** During a listing: the panel that shows it goes home, one that only waited keeps its
  folder and says "gone", as today. During an operation or its question: the run is cancelled, its question closed, and
  it ends "the place of the operation is gone" with its report. A folder left at the mount point is never written to:
  "Files on other disks", 4.
- **Acts**: `Engine::act_on_zone(zone, act) -> Result<(), CommandError>`, accepted or refused at once:

| Case | Answer |
| --- | --- |
| the zone is unknown | `unknown-zone`, as today |
| the act is not offered for it | `CommandError::ZoneActNotOffered { zone, act }`, `zone-act-not-offered` |
| an operation, also one waiting for an answer, has a zone of the same `device` | `CommandError::ZoneInUse { zone, operation: Text }`, `zone-in-use` |
| the zone is leaving already | accepted, nothing more is done |

  Then, under the same lock: the zones of the device are **leaving** (their notice says so; opening, reading and
  operations there are refused, `SourceError::Leaving`), their listings, sizings, counts, breakdowns and list reads are
  cancelled, and a panel that was opening a folder there shows its old one. The worker `commander-zone-act` waits until
  none of our readers is left there, at most 2 s (`Readers`, a count per zone held by each reading thread), and calls
  `Zones::act`. If a reader is still there macOS refuses, as for any other program: nothing is forced. At the end the
  zones are no longer leaving; a failure is `Event::ZoneActFailed { zone: ZoneId, reason: Text }` in the notice line. A
  success needs no event: the disk's going is told by the zones, and the panels go home.
- **Two volumes of one disk**: an eject takes both, so the notice of both says it and a run on either refuses it. Where
  the two are not known to be one disk, macOS refuses for the open file.

### A development build

`GuardedDisks` (`commander-operations`) stands in front of `Disks` with a `DiskRule`: a dry run does no act (`Nothing`);
a sandbox acts on disk images alone (`ImagesOnly`) or, in the tests, on simulated disks (`Simulated`); `All` exists only
in a release build (`#[cfg(not(debug_assertions))]`). The app chooses it by its mode and by `Host.disks` (`Real` or
`Simulated`), as the rule of the phones is chosen. Listing is not guarded.

### Files on other disks (`commander-operations`)

1 and 2 are **proposed**: they wait for the user ("Open questions", 1). On the Mac's own disk they change nothing: each
fallback is reached only by the error `ENOTSUP` of the call it stands for, and only on a file system 01/02 measured
(`msdos`, `exfat`, by `fstatfs` of the opened folder). Elsewhere the error stays an error and the item fails as today. A
network file system joins that list in 06/03, when the probe ran on one.

1. **A name that never replaces** (`rename_new`). For a folder: nothing is at the new name, then the plain rename, which
   the system itself refuses onto a file or a folder with something in it (at worst an empty folder made in that instant
   goes). For a file or a link: an empty file is made at the new name exclusively (a taken name is `Exists`), closed,
   looked at again (still that one, still empty, else `Exists` and it is left), and the finished file renamed onto it.
   All of it happens in the folder opened once, by its descriptor, so a disk that goes meanwhile never turns it into a
   folder of the Mac's own. A failure removes the empty file through `remove` only while it is still that one and empty,
   else its line says that it is there (`core.report.left-empty`).
2. **A Replace** (`swap(new, old, aside)`, `aside` a free temporary name in the old one's folder): the old one goes
   aside, the new one takes the name, the old one takes the path the new one came from (its temporary name; in a move
   within the volume the source's own): what a swap leaves, so what the callers do after a success does not change. Each
   of the three is the rename of 1. The new file is complete, checked and synced before the first. No step removes or
   writes over a file with something in it, but for the instant named in open question 1; the old one is removed last,
   by the caller, after 5.

   | It stops | What is there | What is done |
   | --- | --- | --- |
   | before the first, or the first fails | the old one at its name, the new one where it was | the item fails as today; a temporary file is removed |
   | after the first, what went aside is not the item the user answered about (kind, size, date) | that item aside | it gets its name back; `Exists`, and the callers ask again instead of failing the item |
   | the second fails, or another program took the name | the old one aside, the new one where it was | the old one gets its name back; when that fails too, `LeftAside`, `placed: false` |
   | the third fails | the new one at its name, the old one aside | nothing is removed; `LeftAside`, `placed: true` |
   | the old one cannot be removed at the end | both | it gets a visible free name and its line, as today |
   | the cable is pulled, or the disk stops answering | the last state the disk wrote | no more acts; `LeftAside` names where each was seen last |
   | the app or the Mac dies | the same | **nobody tells it**: the old one may be under its hidden name alone |

   `RenameError::LeftAside { path, placed }` is new for the three callers (`copy/file.rs`, `transfer.rs`, `write.rs`)
   and, as `ZoneError::LeftAside`, for `DiskFiles`. It is never tried again. With `placed: false` a copy's temporary
   file is removed and a move's source stays; with `placed: true` nothing is removed, and the item counts as done. A
   lock taken off goes back on the old item where it lies, never on what is at the name now. Its line is
   `core.report.left-aside`.
3. **What such a disk keeps.** `VolumeFacts` gains `keeps: VolumeKeeps { permissions: bool, date_step: u8 }` and
   `sidecars: bool`, read by `PathLimits` with `getattrlist` (`VOL_CAP_FMT_NO_PERMISSIONS`, no
   `VOL_CAP_INT_EXTENDED_ATTR`; the step is 2 for `msdos`, else 1). `Kept::of` takes `&VolumeKeeps`: a date within the
   step is kept, and where a disk has no permissions their loss, the owner's, the ACL's and the flags' are **one line of
   the run** (`core.report.kept-partly-disk`) instead of one per file. A walk on a volume with `sidecars` leaves out
   `._x` when `x` is in the same folder, and an item `._x` of the user's when `x` is one too: the system copies, moves
   and removes it with its file.
4. **Never into another disk.** The walk looks at each folder's device: one that differs from its parent's and is a
   mount point (by the mount table, so the system's own joined folders are not meant) is one refused line
   (`core.report.refused.mount-point`) and is never entered; a permanent delete then keeps the folders above it. This
   closes [that known issue](../../known-issues/operations-walk-crosses-mount-points.md). Before a file, a folder or a
   name is made, its folder's device is the plan's, else the run ends `core.operation.zone-gone`: a mount point left
   behind by a pulled disk is a folder of the Mac's own.
5. **Nothing old goes before the new is on the disk for good.** Before a move to another volume removes a source, and
   before a Replace removes the old file on a volume that does not clone or is not its source's, the new file, its
   folder and each folder the run made above it are synced, by the rule of `settled` (plan 023: a full sync, a plain one
   only where the disk knows no full one). It moves from `zones/disk_files/system.rs` to where both executors reach it.
   A sync that fails keeps the source or the old file, with a line (`core.report.kept.not-settled`). This is no
   fallback: it holds on every file system and waits for no answer. Its cost is measured before and after
   ([rules](../../rules.md), 3).

`DiskFiles` (plan 023) calls the same `rename_new` and `swap`, so a copy from a phone to a stick works by them too. The
Trash does not change: `MacTrash` asks macOS, and a volume without one gets the question of a permanent delete, as
today.

### What each kind does

| | External, removable, image | Network | Read only (NTFS) | Not mounted |
| --- | --- | --- | --- | --- |
| Browsing, sizes, lists | as today | with the limit of 5 s | as today | refused, "not mounted" |
| Copy from it | as today | as today; a hang holds that run alone, the window goes on | as today | — |
| Copy to it, rename | exFAT, FAT: by the fallbacks, if the user agrees | fails as today until 06/03 measured one | refused at once | — |
| New folder, new file | as today | as today | refused at once | — |
| Delete to the Trash | by macOS, else the question | mostly the question | refused at once | — |
| Eject, unmount, mount | eject, unmount | eject | as its disk | mount |

### The IPC and the UI

- **Commands**: `act_on_zone { zone, act }` and `zone_menu { zone } -> Vec<MenuItem>`. `MenuItem` gains `ZoneAct { act,
  zone, title, enabled }` (`"kind":"zone-act"`), as a command of the keymap can not name a zone of this session.
  **Event**: `ZoneActFailed`. **Key command**: `EjectZone` (`eject-zone`), `⌘E` in both presets, the File menu's last
  group, the palette; the UI turns it into `act_on_zone` with the active panel's zone.
- **The tab**: the icon of its kind (a new one for a card, a network disk and an image; the others as today), a lock
  when read only. The bubble gains a line: the kind, and "Read only". One not mounted is drawn muted, without the
  exclamation mark, with its notice; it can be pressed, which says the notice.
- **The button**: after each tab that can be ejected, outside the tab's own button (a button holds no button), named
  "Eject CARD", out of the tab order: the keyboard has `⌘E` and the menu.
- **The menu**: a right-click on a tab, and the context menu's key while a tab has the focus, pop up `zone_menu` by the
  same native popup; its items are named `z:` and their wire form.
- **A stale panel**: its status line starts with "Not current", and its rows are muted; not by colour alone.
- Both kits, the mock, the bindings and the goldens change in the step that changes the IPC. The core is unchanged by a
  theme: the kit's contract gains `ZoneTabModel.{volume, eject, menu}` and `PanelModel.stale`.

### Privacy and access

macOS asks the user once before the app reads a folder of a removable or a network volume. `app/tauri/Info.plist` gives
the reason in English (`NSRemovableVolumesUsageDescription`, `NSNetworkVolumesUsageDescription`): "To show and copy the
files on this disk when you open it." Nothing on a volume is read unasked but its name, its kind and its space. The app
itself still connects to nothing: what macOS mounted is macOS's connection.

### Limits

| What | Limit |
| --- | --- |
| the space of a volume | 2 s, then the last one stays |
| a listing of a network volume | 5 s without a page of 32 entries |
| our own readers before an eject | 2 s |
| an eject, an unmount, a mount | 60 s (a stick writes its cache first); `core.disk.no-answer`, the system may still do it |
| looking at a token | every 250 ms |
| at the quit | inside the 5 s of today; a thread that hangs in the system is left to the process's end |

Every limit is a `Duration` given by the app (`SlowLimits`), zero in the tests.

### Dictionary keys

| Key | English |
| --- | --- |
| `core.volume.internal` | Disk in this Mac |
| `core.volume.external` | External disk |
| `core.volume.removable` | Removable disk |
| `core.volume.network` | Network disk |
| `core.volume.disk-image` | Disk image |
| `core.source.not-answering` | This disk does not answer. What you see may be out of date. |
| `core.source.not-mounted` | This disk is not mounted. Choose Mount in the menu of its tab. |
| `core.source.leaving` | This disk is being ejected. |
| `core.zone-act.eject` / `.unmount` / `.mount` | Eject / Unmount / Mount |
| `core.command.eject-zone.name` | Eject |
| `core.command.eject-zone.description` | Eject the disk the panel shows. |
| `core.error.zone-in-use` | “{zone}” is in use: {operation}. Wait for its end or cancel it. |
| `core.error.zone-act-not-offered` | That cannot be done to “{zone}”. |
| `core.disk.in-use` | “{zone}” was not ejected: a file on it is open. |
| `core.disk.in-use-by` | “{zone}” was not ejected: {program} uses it. |
| `core.disk.refused` | macOS refused for “{zone}”: {detail} |
| `core.disk.no-answer` | macOS has not finished with “{zone}” yet. Do not unplug it while its tab is here. |
| `core.disk.gone` | “{zone}” is not there any more. |
| `core.disk.development` | A development build does not do that to “{zone}”. |
| `core.report.kept-partly-disk` | That disk does not keep permissions, owners and marks. |
| `core.report.left-empty` | An empty file “{name}” was left on that disk. |
| `core.report.left-aside` | “{name}” was being replaced and that stopped: the old one is “{old}”. |
| `core.report.kept.not-settled` | “{name}” was copied, but the disk did not confirm it; the original was kept. |
| `core.operation.refused.read-only-zone` | “{zone}” is read only; nothing was done. |
| `core.report.refused.mount-point` | “{name}” is another disk, and was left alone. |
| `ui.zone.eject` | Eject {name} |
| `ui.zone.read-only` | Read only |
| `ui.panel.not-current` | Not current |

### Test doubles and fixtures

- **`FakeDisks`**: a `Disks` in memory: `with(DiskInfo)`, `plug`, `unplug`, `remount(id)` (the same path, another
  epoch), `refusing(act, DiskError)`, `held(act)` (a `Gate`), `acts()`. A successful act does to the list what macOS
  would: an eject takes every volume of the `device`. `disk(root, label, kind)` builds an ordinary one. A refusal that
  was never asked fails `assert_kept()`.
- **`FakeSpace`**: `with(prefix, Space)`, `held(prefix)`; **`FakeVolumes`** knows the new facts, with
  `fat_volume(device)` and `exfat_volume(device)` beside `apfs_volume`.
- **The fallbacks** are tested on a temporary folder, where macOS does support the flags: the three calls of
  `deletion.rs` go through a crate-private `Renames` value that `Executor` and `DiskFiles` hold, `System` from `new` and
  `Plain` under `cfg(test)`, which answers `ENOTSUP` to a flag, passes a plain rename on and fails the one a test names:
  a test for each line of the table of the Replace. They are unit tests in `src`. What a real FAT does is 01/02's and
  06/03's.
- **No test a hook runs lists the Mac's disks**, mounts, ejects or opens `/Volumes`: `MacDisks` is made by
  `Host::system` alone and by the reading probe. Its rules (the kind, what is listed, the names, the epoch, the errors)
  are pure functions with tests; the descriptions seen in 01/01 are kept as `fixtures/disks/*.toml`, without names and
  serial numbers. A build machine's own disks are never asserted.
- **A slow volume** is a `FakeFolderSource` behind a `Gate` with a limit of zero: no test waits for time.

### The sandbox cases

`fixtures/sandboxes/volumes.toml` (feature `volumes`, a core feature). A case may hold disks, whose root is a folder of
the sandbox's `home`, and three steps are new beside 023's `open-zone`:

```toml
[[case.disk]]
name = "CARD"
kind = "removable"
root = "card"                    # below `home`; left out for one that is not mounted
device = "one"                   # the same for two volumes of one disk
read-only = false
space = { free = 1_000, total = 8_000 }
refuses = { eject = "in-use" }   # what the system answers

[[case.step]]
do = "zone-act"                  # panel, zone, act; also `unplug-disk`, `plug-disk` (disk)
panel = "left"
zone = "CARD"
act = "eject"
```

Negatives first: a copy, a delete and a move refused on a read-only volume; an eject refused for an operation that waits
for its answer, named; an eject refused by the system; an eject not offered; a volume not mounted, opened; a disk
unplugged while its question is open. Then: two volumes of one name; an eject of a disk with two volumes, both panels
home; unmount, and mount again; a copy to a volume and back. `npm run dev:sandbox -- volumes` shows the Mac's real
disks, acts only on images, writes only in the sandbox's `home`; a sandbox made on an image tries the copies to FAT.

### Docs changed by the plan

[Architecture](../../architecture/README.md) (the zones, the threads, the IPC), [deletion
safety](../../restrictions/deletion-safety.md) (a name without the exclusive rename, the old file aside, never into
another disk, the sync before the old goes, what a development build ejects), [privacy](../../restrictions/privacy.md)
(what is read unasked, a network volume's user name), [dependencies](../../dependencies.md),
[testing](../../testing.md), [signing](../../deferred/signing-and-notarization.md) (`Info.plist`), [the
hacks](../../hacks/README.md), the four known issues above moved to `fixed/`, a new one for a run that hangs on a dead
network volume, and plan [028](../028-servers/00-design.md): its shares are zones of `VolumeKind::Network`, its servers
take `NotAnswering`, `stale` and `Zones::act` for the disconnect.

### Plans

| # | Plan | Steps | After | What |
| --- | --- | --- | --- | --- |
| 01 | `01-measured-first` | 2 | 023 | what macOS says of the disks, what other file systems do |
| 02 | `02-volumes-as-zones` | 3 | 01/01 | the list, the kinds and read only, the space |
| 03 | `03-slow-volumes` | 4 | 02 | the zones' worker, the space beside it, the limit, the last listing |
| 04 | `04-files-on-other-disks` | 5 | 01 | the name, the Replace, what is kept, never into another disk, the sync |
| 05 | `05-eject-and-mount` | 4 | 02, 03/01 | the system's calls, the engine, the tab, what is not mounted |
| 06 | `06-cases-and-docs` | 3 | all | `volumes.toml`, the docs, real disks by hand |

Twenty-one steps, one commit each; each builds and passes. A step that changes the IPC does all of it (core, engine,
app, bindings, UI, the mock, the goldens).

1. **`01-measured-first`**
   1. *The disks macOS names*: `disks.rs` of the core with its pure rules, `MacDisks` reading (the mount table, the
      session, the list, the watch, the epoch), its `act` answering `Unsupported` until 05/01; the dependencies, the
      reading probe; its answers in the table above.
   2. *What other disks do with files*: the writing probe on images of four file systems; the table filled, the
      assumptions corrected, and **the user asked before 04/01** (open question 1).
2. **`02-volumes-as-zones`**
   1. *The list*: `LocalZones` over `Disks`, names, keys, the epoch in `ZoneTable`, mounts elsewhere, hidden ones,
      `FakeDisks`, `Host.disks`, `SpaceProbe` in place of `VolumeProbe`; `notify`, the volumes folder in the app and in
      the tests, and what hangs on it ("The zones of the disk") go.
   2. *Kinds and read only*: `VolumeInfo`, `VolumeView`, the refusal in `request`, the tab's icons, lock and bubble,
      `Info.plist`.
   3. *The space*: `available`, the fallback, one number in the tab and the question.
3. **`03-slow-volumes`**
   1. *The zones' worker*: the wake, the panel sent first, shutdown.
   2. *The space beside it*: `look_again`, the limit, the space during an operation.
   3. *The limit of a listing*: `LimitedSource`, `NotAnswering`, `stale`, the refusals, listed again when it answers.
   4. *The last listing*: kept per network zone, shown for a zone opened anew.
4. **`04-files-on-other-disks`**
   1. *The name* (**waits for the user**): `rename_new` and the rename without the flag, the line, the guard's number.
   2. *The Replace* (**waits for the user**): `swap` by three renames, every line of its table, the callers,
      `DiskFiles` on the same.
   3. *What the disk keeps*: `VolumeKeeps`, the dates, one line for the permissions, the `._` files.
   4. *Never into another disk*: the mount points of a walk, the device before each make.
   5. *For good before the old goes*: the sync before a move's source and a replaced file are removed, its time.
5. **`05-eject-and-mount`**
   1. *The system's calls*: `MacDisks::act`, the errors, `GuardedDisks`, the bans and their proof.
   2. *The engine*: `act_on_zone`, `Readers`, leaving, the event, the refusals, the typed folder's zone; the command
      of the IPC.
   3. *The tab*: the button, `zone_menu`, `⌘E`, both kits, e2e by the keyboard.
   4. *Not mounted*: such a partition listed and muted, Mount in its menu.
6. **`06-cases-and-docs`**
   1. *The cases*: `[[case.disk]]`, the steps, `volumes.toml`, its goldens, the UI's play.
   2. *The docs* listed above.
   3. *Real disks by hand* (**waits for the user's disks**), on a release build: the writing probe first, a network
      disk's file system added to the fallbacks when it passed; a stick, a card, an image and a network volume; every
      operation with copies of files made for it; a cable pulled while copying; the network cut while listing; an eject
      with a file open elsewhere; then `npm run pre-push`, the conclusions and the user's look.

**In parallel.** 04 touches `commander-operations`, the facts of `commander-core` and `commander-macos`, and no zone: it
can run beside 02 and 03, in a worktree of its own. 05/01 can run beside 03. 04/03, 04/04 and 04/05 need neither 04/01
nor 04/02, so they can come first while the user's answer is awaited; 04/02 comes after 04/01 and 04/05. In order by
themselves: 02/01 → 02/02 → 02/03 (one `LocalZones`), 03/01 → 03/02 → 03/03 → 03/04 (one `listing.rs`), 05/02 → 05/03 →
05/04. The useful builds: after 02 the volumes show truly, after 04 a stick takes files, after 05 it ejects.

## Open questions

1. **How does a file get its name on a disk without the exclusive rename?** Proposed ("Files on other disks", 1 and 2):
   an empty file of our own takes the name and the finished file is renamed onto it; a Replace is three renames. No file
   that was there before is replaced without its question. But what another program writes into our empty file in that
   instant is lost. A pulled cable, or the app's end in that moment, can leave an empty file under the real name, or the
   old file of a Replace under a hidden name, and after the app's end no report says so. **Recommended: yes, on FAT and
   exFAT alone, once 01/02 measured them**, a network file system only after the probe ran on one (06/03). With a no,
   such disks stay without copies, as today. **Waiting for it: 04/01 and 04/02**, asked with the measurements of 01/02;
   no other step waits.
2. **Which disks are there for the last step?** A USB stick, a memory card, an external disk with two partitions, a
   network disk: only the user knows. **Recommended: at least a stick or a card, and one network disk.** Writing to each
   needs the user's word at that time, with files made for it. Without a network disk its fallback stays off, and its
   copies go to the known issues. **Waiting for it: 06/03** alone.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **The space shown is macOS's available capacity**, `statfs` as the fallback; both known issues on space close here.

The user's choices of 2026-12-10, from a look at the ideas of other file managers:

2. **An unreachable place fails fast** and shows its last known listing, marked, rather than waiting on the network.

The user's decisions of 2026-12-11:

3. **The plan is split**: the volumes stay in 022, built after plan 023; the servers are plan 028, a draft not yet
   ordered.

The user's decisions of 2026-12-13 (the recommended ones, on the user's instruction "take the recommended answers"):

4. **This plan is also about files on such disks**: what keeps a copy from FAT, exFAT and network volumes is closed here
   (plan 04), its measuring step first. How is not decided by it: "Open questions", 1.
5. **Measured on disk images**: small images may be attached for step 01/02, at a folder of our own and hidden from the
   list of disks.
6. **Other partitions of the Mac's own disk** are shown and used, without Eject, Unmount and Mount: macOS may ask for an
   administrator's password there, and the app never does.

## Agent's calls (to check)

1. **The way around the missing rename is not among these calls**: it is open question 1. The other two ways looked at:
   looking first and renaming after, without the empty file, is simpler and could replace a file of another's; refusing
   such disks is the safe answer if the user says no. The proposed way makes an exception to [no half file under a real
   name](../../restrictions/deletion-safety.md), written there by 04/01.
2. Eject asks nothing; ⌘E as in Finder.
3. The space during an operation is read at most once a second; the limits are those of "Limits".
4. Unmount and Mount sit in the zone tab's right-click menu, Eject there and on the tab; an unmounted partition is shown
   greyed, not hidden, and pressing it mounts nothing.
5. The last listing of an unreachable place is kept in memory for the session only, never written to disk, and is
   read only while it is marked.
6. `VolumeInfo` beside `ZoneKind::Volume`, no `Capability::Write`: one fact in one place.
7. `VolumeKind::Internal`, a fifth kind: another partition of the Mac's own disk is none of the four.
8. Eject and Unmount through Foundation, which names the program that blocks; DiskArbitration for the kinds, the notices
   and Mount. DiskArbitration's public answer names no program.
9. The notices replace the watch of the volumes folder, and `notify` goes: one way, and it sees a volume mounted
   anywhere.
10. Never a forced unmount, not even offered.
11. The 5 s limit is for network volumes alone.
12. A renamed volume is a new place: the panels on it go home.
13. A development build ejects disk images only.
14. The question of a copy compares with the available capacity too, as the tab shows it. Apple warns that this number
    is no promise; it stays a note, and a full disk ends that file as today.
15. Only a listing marks a network volume as not answering, a slow space never does, so a busy link during a copy is not
    taken for a dead one.
16. A run that hangs inside the system on a dead network volume cannot be cancelled until macOS gives up; the window
    goes on, and it is written down as a known issue.
17. The fallbacks work only on file systems the probe measured, by name; any other keeps today's error.
18. A step more than was asked about (04/05): the sync before a move's source goes. Moves to a disk on a cable get
    slower; without it a pulled cable can lose a file that was "moved".
