# 022 — Volumes: disks, memory cards and disk images: design

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, engine, system, macos,
operations, modules, testing, sandbox, e2e, app, ui, scripts, docs

**Updated:** 2026-12-11 — split: the servers, the secrets and the network went to plan
[028](../028-servers/00-design.md); this plan keeps the volumes, to be built after plan 023 (the user, 2026-12-11).
2026-12-13 — the "Implementation" written from the code and macOS's sources; the design corrected where they say
otherwise.
2026-12-14 — checked against the code with plan 023 merged and the disk fixes after it; what the file systems do was
measured on disk images, and the design corrected: HFS+ has no swap, an empty file has no lasting inode on FAT and
exFAT, a lone `._x` is lost there, and the sync before the old goes is built.
2026-12-15 — built up to 06/02; every contract and table changed by a step is here, the rulings made while it was built
among them, and the agent's calls 25 to 37 added.
2026-12-16 — 06/03 measured a real FAT stick and a real NTFS stick through a driver that writes; the ways round are
chosen by the disk's answer on every disk (decision 12).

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
- **Space**: the zone shows the capacity macOS calls available (the plain available capacity, what Finder and `df`
  show, through `commander-macos`; the figure "for important usage" counted purgeable space and was dropped at 06/03 by
  the user's decision), `statfs` when that call fails; a copy's plan checks the same figure. This closes the known issue
  [purgeable space](../../known-issues/fixed/system-free-space-purgeable.md). During an operation the engine reads the
  destination's space again at most once a second.
- **A slow volume delays nothing**: a finished listing is sent before the zones are read again, and each volume's space
  is read on a thread of its own that nobody waits for; a volume that does not answer keeps its last space. This closes
  the known issue [a slow volume delays listings](../../known-issues/fixed/engine-zones-list-delays-listings.md), which
  network mounts make real.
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

A card or a stick is often FAT or exFAT, which lack the two calls our copy rests on (measured): the rename that never
replaces and the atomic swap. **Decided by the user** (decision 7): on such a volume, and there alone, a name is taken
by an empty file of our own first and a Replace is done by renames, each stop told in the report. HFS+, often on an
older external disk, has the first call and lacks the second: there a Replace is three renames that never replace
(decision 9). What the volume cannot keep is said once. No operation goes on into another volume mounted inside a
folder. Nothing old is removed before the new is on the disk for good.

### Testing

- Negatives first: a read-only volume, a full disk, an eject while copying, an eject refused by another app, a volume
  that stops answering mid-listing.
- DiskArbitration and the space call sit behind ports with fakes in `commander-testing`, so the kinds, the dissents
  and a slow volume are tested without a real disk; a sandbox made on a disk image serves the run by hand.
- e2e: the zone tab's marks, eject, unmount and mount, keyboard only. A run by hand with a USB drive, a memory card and
  a disk image before the plan is done.

## Implementation

Written on 2026-12-13 from the code of plan 023 at `f084bf8` (its step 04/04 done), checked again at `613251a`, and from
macOS's headers, manual pages and published sources; checked on 2026-12-14 at `dcc7e71`, with 023 merged. Every contract
below is exact: a step that needs a change to it changes it here first, in the same commit, and names it in its plan's
conclusions. What the file systems do was measured on disk images on 2026-12-14, on macOS 27.2 ("Measured first"); what
needs a real disk or a network waits for 01/01 and 06/03. A step reads the files it changes again.

### What exists and this plan changes

- A volume is a folder of `/Volumes` on another device. `LocalZones::list` and `source` read that folder and every
  volume in it, so a network volume that hangs holds them. The kind, the label and a volume mounted elsewhere are not
  known.
- Between two volumes the disk's executor runs (`run_on`: every zone is on the disk). That stays: a volume has no
  `ZoneFiles`, and `GuardedOperations`, `Reach`, the phases and the questions do not change.
- A delete, and the sources of a move, are not checked for a read-only volume; the other writes are, by the executor.
- **The operations name a file by a rename that never replaces (`RENAME_EXCL`), and replace by an atomic swap
  (`RENAME_SWAP`)**, both in `deletion.rs`; any error but "the name is taken" fails the item, and nothing falls back.
  Measured: FAT and exFAT refuse both with `ENOTSUP`, HFS+ the swap alone. So no file can be copied to FAT or exFAT
  today, from a phone neither, and nothing renamed there; on HFS+ only a Replace fails. A new folder and a new empty
  file are made without a rename. Plan 04 closes it. Network volumes are not measured.
- **A move to another volume removed its source when the copy had the right size, not when the disk had it for good**,
  and a Replace its old file as early. Closed right after plan 023 ([deletion
  safety](../../restrictions/deletion-safety.md), "Nothing old goes before its copy is on the disk").
- `/` itself is mounted read only (the system's sealed volume), though the user's files under it are not. **The startup
  disk is never read only**, whatever its mount says.
- A stick pulled out and another one mounted at the same path between two looks keeps its `ZoneId`. The epoch closes it.

### Measured first

Measured on 2026-12-14 on new images of FAT32, exFAT, HFS+ and APFS, hidden and at a folder of our own (decision 5).
The writing probe of the repository (01/02) gave the answers about files, the same as a throw-away one before it. That
one alone asked FAT16, the other flags, the inode after a new mount, whether two empty files have two inodes, and the
two capabilities. 01/01 asked what macOS says of the disks: the last five rows of the first table. A network volume and
real disks are measured in 06/03.

| Question | Measured | So |
| --- | --- | --- |
| Exclusive rename, of a file and of a folder | FAT, exFAT, NTFS through a driver that writes: `ENOTSUP`, but `EEXIST` when the name is taken. HFS+, APFS: works | the fallback of 04/02 on any disk that answers `ENOTSUP` (decision 12) |
| Swap | FAT, exFAT **and HFS+**, NTFS through a driver that writes: `ENOTSUP`. APFS: works | the Replace of 04/03 on HFS+ too (decision 9), and on any disk that answers `ENOTSUP` (decision 12) |
| **A swap after a refused one of the same name, on FAT** | **hangs in the kernel for good, before it reaches the file system's driver**: in 4 runs of 4, on images of 40 MB and 2 GB, the old file synced or not, locked or not. The refused exclusive rename, plain renames, and on exFAT both refused calls: 100 rounds pass. HFS+ with the swap was not asked over many rounds | a Replace never asks FAT, exFAT or HFS+ for the swap, 04/03; the writing probe never asks FAT |
| A plain rename onto an empty file of ours, also of an empty file | works everywhere; the old name is gone, the bytes are whole, and the attribute of a full file too | 04/02 as designed |
| A plain rename of a folder | onto a free name: works. Onto a file: `ENOTDIR`. Onto a full folder: `ENOTEMPTY`. Onto an empty folder: replaces it | 04/02 as designed |
| Full and plain sync, of a file and of a folder | both work on all of them | `settled` needs no change |
| The time of the syncs, in ms: 1000 new files of 4 KiB written alone; each with a full sync; each with a plain one and a full one for every 128; one full sync of a folder. Four runs on images on a fast disk, so the least it takes | FAT32: 730–1090; 5960–7290; 1070–1750; 1–4. exFAT: 320–540; 4680–5200; 500–700; 1–4. HFS+: 60–95; 7240–8110; 140–280; 4–5. APFS: 60–70; 8600–11620; 150–230; 6–9 | nothing for 04: the groups of `executor/copy/settle.rs` stay, a full sync a file would take about 4 to 60 times as long |
| The inode of a file with something in it | the same after a rename, an append and, on FAT and exFAT, a new mount | identity as today |
| **The inode of an empty file on FAT, exFAT** | one of its own, the same while it keeps its name and stays empty; **another one after a rename, a first write, a cut to nothing and a new mount** | "Itself after a rename", 04/01 |
| The inode of a file held open | the handle and the name show the same one, after a write, a sync, a rename, an empty file too | a handle we hold tells our file, 04/01 and 04/02 |
| The inode of an empty file on FAT, exFAT when its flags are set by path | another one, also when the flags are the same as before; the date stays. Syncs, an open and a close, another file made or removed beside it: the same | a copy is looked at again once its flags are set, 04/02 |
| The handle and the name of our file on FAT, exFAT, after flags, a date, a mode or an attribute set by path, and after listings | **the same inode at both**, each time. Of an empty file that number is another one after each such change, not after a listing | the handle still tells our empty file when another program touched it, 04/02; a number read before is not compared, only the handle now with the name now |
| `._x` beside its `x` on FAT, exFAT | listed; renamed and removed by the system with `x` | left out of a walk |
| **A `._x` without its `x` on FAT, exFAT** | **removed in silence** once `x` is made, as a file, as a folder or by a rename. HFS+, APFS: stays | looked for before `x` is made, 04/04 |
| **A `._x` without marks beside its `x`, when something happens to `x` alone** | FAT, exFAT: as one with marks. `x` renamed or moved: it goes along, whole, as the `._` file of the new name. `x` removed: **removed in silence**. A file without marks renamed onto `x`: **removed**; one with marks: **its marks are there instead**. `x` replaced by three renames: it goes with the old file, and is removed with it. `x` a folder: the same when it is renamed or removed; its move and its replace were not asked. `x` written to: it stays. An attribute on `x` cannot be set then (`ENOATTR`), and it stays. HFS+, APFS: stays whole | as 04/04 assumed; what is done when `x` alone is deleted, moved or replaced is ruled before 04/04 |
| An attribute on our **empty** file, then a file without one renamed onto it | on none of them the finished file has it; on FAT and exFAT no `._` file stays | 04/02 as designed |
| Attributes, and a `._` file, that a new file or folder has by itself | none, on all of them, made by the probe. A program whose files the system marks was not asked; such a `._` file would go with its file as any | 04/02 and 04/04 as designed |
| `._x` and `._y` after a refused exclusive rename of `x` (a free name, the taken name `y`) and a refused swap with `y` | there and whole, with marks and without | the first call of 04/02 and 04/03 is free |
| A date before and after a plain and a full sync, the close, a rename, a full sync of its folder | the same on all of them while the disk stays mounted: one that was set, and the disk's own of a full and of an empty file. The disk's own is read in the disk's steps from the start: no fraction on FAT and HFS+ and an even second on FAT, 10 ms on exFAT | 04/01 and the stamp of 04/03 as designed |
| Dates read back | FAT: down to the even second. exFAT: to 10 ms. HFS+: to the second | `date_step` 2 for `msdos`, else 1 |
| Permissions on FAT, exFAT | every file `0700`, and `chmod` says it is done | one line of the run, 04/04 |
| Flags on FAT, exFAT | the lock and "hidden" are kept, others refused | compared flag by flag, as today |
| A change of case of a name, by the plain rename, on NTFS through a driver that writes | answered done; **the folder lists the old case still**. FAT, exFAT, HFS+, APFS: listed so | read back; one not taken goes by a hidden name of ours, else fails with its line (decision 12) |
| Inodes on NTFS through a driver that writes | every item keeps its own: a full and an empty file after a rename, a first write, a cut to nothing; a folder | the checks of 04/02 hold on either kind of disk |
| Permissions, dates, attributes, the lock on NTFS through a driver that writes | permissions and dates kept; attributes kept by the disk itself, no `._` file; the lock set and **not kept** | the lock's loss is the file's line by the read-back (`Kept::of`) |
| `VOL_CAP_FMT_NO_PERMISSIONS`; `VOL_CAP_INT_EXTENDED_ATTR` | the first set, the second not, on FAT and exFAT alone | `VolumeKeeps` and `sidecars` read them |
| The description of an image | protocol `Virtual Interface`, model `Disk Image`, removable and ejectable, "internal" not said; the same for APFS | "Kinds" holds for images |
| The description of the Mac's own disk | protocol `Apple Fabric`, "internal" yes, removable and ejectable no | "Kinds" holds: `Internal` |
| Which disks the session tells of by itself at the start | every mounted volume, hidden ones too, one the system mounts for itself and marks as network among them, and the partitions nobody mounted; only the system's device folder is no disk. A share of a server was not there: 06/03 | no disk is asked for by its name |
| How a mount is joined to its description | by the path, for every volume there was; FAT too. A share: 06/03 | the short name stays the second way |
| An image that comes and goes | heard, hidden or not: it appears, its path changes, it leaves | the list follows without polling |
| **A volume just connected, before its mount** (and after its unmount, before it leaves) | described as mountable and **without a path** for a moment, also one mounted hidden | listed as not mounted only once it stayed so for 1 s (`SETTLE` of `MacDisks`, zero in the tests), so no tab comes and goes with a plug or with the unmounts of an eject; an unmount the user asked for is listed at once (05/04) |
| Available capacity "for important usage" | 0 on every image, APFS too; on the Mac's own disk more than `statfs` says | `statfs` where it is 0 |

| Not measured yet | Assumed | If not so |
| --- | --- | --- |
| The description of a stick, a card, an external APFS disk | "Kinds" below | the one function of the kinds changes |
| Eject of an external APFS disk, of a disk with two volumes | macOS's one call ejects the whole disk | 05/01 unmounts each volume of the disk first |
| Does reading the kinds and the space ask for access to removable volumes? | no, only reading a folder does | the space is read after the first opening of the zone |
| An error of a refused access | `EPERM`, "You may not open that folder." | its error joins `PermissionDenied` |
| The first table on a network volume | as FAT; perhaps no sync of a folder | its `ENOTSUP` takes the fallbacks as any disk's (decision 12); a disk that syncs nothing keeps every source of a move |
| A disk of an unknown kind, after a refused swap | the next swap of the same name passes, as on exFAT; NTFS through a driver that writes passed the probe's few swaps, two Replaces of one file in a row are for the real-disk gate | **it may hang in the kernel as FAT does**: the risk the user accepted (decision 12, [known issue](../../known-issues/README.md)) |

In 06/03 (2026-12-16) the writing probe ran on two real sticks. A FAT one answered as the FAT image did, row for row;
only the times differ. An NTFS one, through a driver that writes of another maker, answered as the rows above say; its
1000 files took 47 to 55 s whichever way they were synced.

Both probes are `#[ignore]`d tests, run by hand, never by a hook. The writing one
(`crates/operations/src/volume_probe.rs`, compiled in a release build only) needs `COMMANDER_VOLUME_PROBE=<folder>`: an
empty folder on an image that the person attached with `hdiutil attach -nobrowse -mountpoint`, so `/Volumes` is not
touched. It refuses a folder on the device of `/`, of the temporary folder or of the repository, makes one folder of its
own, and removes only what it made, through the deletion point. It has a raw rename of its own
(`volume_probe/ground.rs`), as the one of the deletion point learns a way round and could no longer say what the disk
answers. In 06/03 the same probe runs on a real disk and on a network disk, each with the user's word at that time
(decision 8).

### Where the code lives

| Crate | What |
| --- | --- |
| `commander-core` | `disks.rs` (the ports `Disks` and `SpaceProbe`, `VolumeKind`, `ZoneAct`, `DiskError`, the pure rules), `zone.rs`, `source.rs`, `volume.rs`, `disk.rs`, `menu.rs`, texts |
| `commander-macos` | `disks.rs` and `disks/` (`MacDisks`), `space.rs` (`available`), `volume.rs` (`PathLimits` grows); in `ffi`: the mount table, DiskArbitration, the unmount, the program's name |
| `commander-system` | `local_zones.rs` over `Disks`; `slow_source.rs` (`LimitedSource`); `spaces.rs`; `probe.rs` (`SystemSpace`) |
| `commander-engine` | `zone_worker.rs`, `zone_acts.rs`, `readers.rs`; `zones.rs`, `listing.rs`, `operations.rs` |
| `commander-operations` | `guarded_disks.rs`; the fallbacks in `deletion.rs` and `deletion/`; `sidecar.rs`; `walk.rs`; `volume_probe.rs` |
| `commander-testing` | `FakeDisks`, `FakeSpace`, `FakeVolumes` with the new facts |
| `commander-sandbox`, e2e | `[[case.disk]]`, three steps, `volumes.toml` |
| `commander-app`, `app/ui` | `Host.disks` (`HostDisks`), `Host.space`, `Host.slow`, the rule of the mode, `Info.plist`, two commands; the tab's marks, button and menu in both kits |

**Dependencies.** New: `objc2-disk-arbitration` `=0.3.2` (Zlib OR Apache-2.0 OR MIT) without its default features but
with `DADisk` and `DASession`, from 05/01 on `DADissenter` and `libc` too (a dissenter's status needs it), and as direct
ones of `commander-macos` `objc2-core-foundation` `=0.3.2` and `block2` `=0.6.2`, both in `Cargo.lock` already, with the
features of `objc2-foundation` the unmount (`block2`) and the space key need. Gone: `notify`. Only `LocalZones` uses it,
for the volumes folder; no shown folder is watched today, so no other watch is lost. Plan
[014](../014-editor-and-text-compare/00-design.md) wants file events for an open file and brings its own dependency. The
crate table keeps its rows (`commander-macos` → core; `commander-system` → core, macos). No network crate: macOS mounts
the shares. [Dependencies](../../dependencies.md) in the same commits.

**Guards.** `unsafe` only in `commander-macos`'s `ffi`, one operation a block. `deletion.rs` grows in
`DELETION_POINT_ALLOWLIST` from 8 to 9 (the plain rename of 04/02; the clean-up shares the inner half of `remove`). The
writing probe has a row of its own, `crates/operations/src/volume_probe/ground.rs` with 1 (its raw rename, a release
build's). `clippy.toml` bans thirteen calls more everywhere:
`objc2_foundation::NSFileManager::unmountVolumeAtURL_options_completionHandler`,
`objc2_disk_arbitration::DADisk::{mount, mount_with_arguments, unmount, eject, rename}`, the same five as functions
(`objc2_disk_arbitration::{DADiskMount, DADiskMountWithArguments, DADiskUnmount, DADiskEject, DADiskRename}`),
`libc::unmount` (it has a force) and `libc::mount`. Only `crates/macos/src/ffi/acts.rs` calls the first and
`DADisk::mount`, a row of 2; the row of `ffi.rs` stays 1. The exact paths are those of the pinned bindings; 05/01 proves
each ban with a call the lint must refuse.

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
    /// The same for the volumes of one physical disk (an APFS volume's too); an eject takes them all.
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
    /// The epoch of the listed volume whose file system has the device number `device` (`st_dev`), from memory;
    /// `None` by default and where none listed has it.
    fn epoch_of(&self, device: u64) -> Option<u64> { None }
    /// Waits for the system's answer, at most 60 s, the token looked at every 250 ms. Never forces.
    fn act(&self, disk: &DiskId, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError>;
    /// `act`, once `judge` let the list the act resolves `disk` on through; by default `list`.
    fn act_if(&self, disk: &DiskId, act: ZoneAct, cancel: &CancelToken, judge: &DiskJudge<'_>) -> Result<(), DiskError>;
}

pub type DiskJudge<'a> = dyn Fn(&[DiskInfo]) -> Result<(), DiskError> + 'a;

/// What the zones ask of the system about a volume.
pub trait SpaceProbe: Send + Sync { /// May wait for the disk.
    fn space(&self, root: &Path) -> Option<Space>; }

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
    pub what: Text, /// One that is not is drawn muted (05/04).
    pub mounted: bool }
pub struct ZoneView { /* as today, then: */ pub volume: Option<VolumeView> }

pub trait Zones: Send + Sync {
    // list, source, files, watch as today; `list` and `source` never wait for a disk. Then, with defaults:
    /// Asks for the space of `zone` anew and comes back at once; the watcher is called when it changed.
    fn look_again(&self, zone: &ZoneKey) {}
    /// While `zone` is the mount of `epoch`, the one the act was accepted on; another mount at the key is `Gone`.
    fn act(&self, zone: &ZoneKey, epoch: u64, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError> {
        Err(DiskError::Unsupported)
    }
}
// beside `list`, with a default: whether a zone, mounted or not, has the key now; `LocalZones` answers from the
// disks' list alone, so an act never asks for a space (final review).
fn has(&self, zone: &ZoneKey) -> bool { self.list().iter().any(|listed| listed.key == *zone) }
```

`JoinedZones` hands `look_again` and `act` to the part that has the key. The wire form of a volume's view (`mounted`
comes with 05/04):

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
    "what": { "key": "core.volume.removable", "args": {} },
    "mounted": true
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
keeps apart (`CARD`, `CARD 1`); where names are equal then too (an image in a folder of the home beside a stick in
`/Volumes`), each its whole mount point; the startup disk keeps its label. Of those not mounted, the label and the
system's short name.

**Keys.** The mount point, as today; `unmounted:<DiskId>` for one that is not mounted. Neither can meet a phone's
`phone:`. The engine takes a zone whose key stays and whose `epoch` differs for a gone one and a new one: the panels on
it go home, the run ends, no `ZoneId` is used again. A renamed volume is mounted at another path, so it is the same.

### The Mac's disks (`commander-macos`)

- **`MacDisks::new(deaf) -> io::Result<MacDisks>`** reads the mount table (`getfsstat` with `MNT_NOWAIT`, which never
  waits for a volume), so the startup disk and every mount are there at once; kinds come a moment later, until then a
  volume is `Network` or `Internal` by its flags.
- **One thread**, `commander-disks`, owns the DiskArbitration session and its run loop. Its callbacks (appeared,
  disappeared, the name or the path changed) read the mount table again, put the descriptions to it, swap the list and
  call the watcher when it differs. `epoch` grows when a mount is new, when its device differs, or when the system told
  that the disk left or its path changed in between. Nobody polls. When the session cannot be opened, ends by
  itself or panics, `deaf` is called once with the reason, which the app tells on stderr in one line: the volumes stay
  listed by the mount table as it was read, without acts and without notices.
- **A network volume's source** (`//user@server/share`) holds a user name: it is never kept, shown, logged or put in
  `Debug`. `DiskId`'s `Debug` prints `[disk]` for a network volume.
- **`Eject` and `Unmount`** are macOS's one call for both (`unmountVolumeAtURL`, with "all partitions and eject" for an
  eject, always without macOS's own window). It has no force: an open file refuses it. A refusal names the process;
  `proc_name` gives its program. Its answer comes by a channel.
- **`Mount`** goes through DiskArbitration (no other call mounts): on the caller's thread, in a session of its own whose
  run loop is run in slices of 250 ms. The session is unscheduled before the function returns, so a late answer reaches
  nobody. Each slice is a deadline: a source of another's that fires runs the loop on for what is left of it alone,
  and the token is looked at on every return. No act runs on the main thread (`Unsupported`).
- **`device` is the physical whole disk** an eject takes with every partition on it: of an APFS volume not the
  container the system synthesized (content `EF57347C-…`) but the whole disk of the device DiskArbitration says it is
  on (`kDADiskDescriptionDevicePathKey`, kept only as a number of it), which is the same for the whole disk, its
  partitions and its containers. So an exFAT partition beside an APFS volume is taken by the eject of either: in use
  for `zone-in-use`, its readers cancelled, judged by the guard and by "a disk one of whose volumes is the Mac's". Where
  that disk is not described, or no device is said, the whole disk of its own.
- **Errors**: busy (`UnmountBusyError`, `kDAReturnBusy`, `EBUSY`) → `InUse`; `kDAReturnNotFound`, `NotMounted` → `Gone`;
  anything else → `Refused` with the system's text, or its code when it gives none.
- **`available(root) -> Option<u64>`**: the plain available capacity (`NSURLVolumeAvailableCapacityKey`, what Finder
  and `df` show); `None` when the call fails or says 0.
- `close(limit)` stops the run loop and joins the thread; the app calls it at the quit after the phones.

### The zones of the disk (`commander-system`)

`LocalZones::new(disks: Arc<dyn Disks>, probe: Arc<dyn SpaceProbe>, limits: SlowLimits)`, the limits from 03/03 on.
`VolumeProbe` goes; `SpaceProbe` stands in the core, as the tests' fakes know only the core. `SystemSpace` takes
`available` and falls back to `statfs`, its total always `statfs`'s. `LocalVolumes::facts` takes its `free` from the
same function, so the question and the tab say one number. With the folder go `Paths.volumes`, `Places.volumes`, both
`startup_root`s (the startup disk comes from `Disks`) and `LocalZones::live`; the line on stderr and its entry in [the
hacks](../../hacks/README.md) are now about a session that cannot be opened.

`LocalZones` leaves out a disk that is not mounted until 05/04 lists it; its `root` is then the empty path, and no path
is ever looked for under it. `MacDisks` lists a volume as not mounted only once it stayed so for 1 s (`SETTLE`, zero in
the tests), so no tab comes and goes at a plug or with the unmounts of an eject, none of whose volumes is listed as not
mounted while it runs; an unmount the user asked for is listed at once.

- **The space** (`spaces.rs`): `look_again` starts a thread `commander-space` for that volume; when one is under way the
  space is read once more after it. Nobody waits for the answer: the last space stays until another one comes, however
  late, and it is told when it differs. One that could not be read keeps the last. At most one thread a mount, so a dead
  volume costs one; an answer for an earlier mount is dropped.
- **A network volume is read through `LimitedSource`**: the listing runs on a thread `commander-slow-listing`, its
  entries in pages of 32. Five seconds without an entry read or an end, counted from the last entry and not the last
  page, is `SourceError::NotAnswering`, and the volume's state with it. A cancel is heard at once. While that thread
  still hangs, every other listing of the volume is refused at once. When it comes back with an answer (a listing, or
  "not found", "not a folder", "not allowed"), or any later listing is answered, the volume is `Ready` and the watcher
  is called; what it listed is dropped, as it is of a moment that is over. A failure, a panic and a cancelled listing
  that came back are no answer: the next listing asks anew, nothing polls. A volume on a cable has no limit: a sleeping
  disk may take ten seconds to turn. Nor has a share reached by a path of the startup disk's zone: [a known
  issue](../../known-issues/system-dead-share-through-the-startup-disk.md).
- **A folder whose reading breaks off is never shown as whole**: an error of the folder's own read ends the listing, on
  every disk (today it is swallowed). An entry that cannot be looked at is left out on a disk on a cable, as today; on a
  network volume it ends the listing, unless it is gone or not allowed. When one was gone, the folder is looked at once
  more at the end, on every disk: gone or another one, the listing fails.
- A listing of a network volume that waits for the user's answer to macOS's question about access is refused so too
  after 5 s, and its panel lists again by itself, once, when the user allowed it; one of a disk on a cable waits for the
  answer. Whether and when macOS asks is seen in 06/03.
- **Locks**: the list of `MacDisks`, the spaces, the states: each held for a moment, none while a disk is read or a
  watcher called. `MacDisks` holds one lock over a look's read of the mount table (`MNT_NOWAIT`) and takes its list's
  under it, never the other way; the others are taken alone.

### The engine

- **One worker reads the zones**, `commander-zones`: the watcher and the end of a listing only send it a wake, many
  wakes are one look, and shutdown ends it. So a ready panel is sent before the zones are read, no thread of an adapter
  ever holds the engine, and three known issues close ([a slow
  volume](../../known-issues/fixed/engine-zones-list-delays-listings.md), [purgeable
  space](../../known-issues/fixed/system-free-space-purgeable.md), [the
  watcher](../../known-issues/fixed/system-watcher-holds-the-engine.md)).
- **The space again**: `look_again` after each listing for its zone, by the operation's progress for the destination's,
  which is sent at most once a second, and at the end of a run for every zone it named.
- **Refused when accepted** (`request`), before anything is planned: an operation that writes to a read-only zone
  (`Operation::written()`: the destination; of a move and a delete, the items too),
  `core.operation.refused.read-only-zone`; one with a zone that is `NotAnswering`, `NotMounted` or leaving, with that
  state's text. The state is looked at first, of every zone it names, also one it only reads: leaving or not mounted,
  then not answering, then read only. A phone's own states keep the words of its executor.
- **A folder typed in the question** may be on a volume the operation does not name, and the engine learns it only from
  the report. `OperationProgress` gains `written_to: Option<PathBuf>`, told once the question is answered and never sent
  to the UI; the mounted zone with the longest root above it joins the run's zones, so an eject there is refused and its
  going ends the run. One that is leaving by then ends the run before it writes. A folder typed for a phone is the
  phone's and joins nothing. A typed folder of a read-only volume is refused by the executor, as today.
- **The last listing.** A panel keeps its rows when a listing fails, as today; `PanelView` gains `stale: bool`: it has
  rows, and its zone is `NotAnswering` or its own last listing was not answered. For a zone opened anew the engine
  keeps the last listing of each network zone in memory (`State.last_listings`, one per zone, the newest whatever its
  folder, dropped with the zone): an `open_zone` that ends `NotAnswering` shows it with its own folder, stale. When the
  zone is `Ready` again a stale panel is listed again (where a last listing stands in for another folder the user asked
  for, the newest one asked for), the selection kept, **once**: if that is not answered either, it stays marked until
  the user's next open, so a volume that always answers a little late makes no endless turn. The user lists a stale
  panel again in place by the last part of its path (`open_ancestor` at the folder's own depth, which does nothing on
  a current panel), the cursor and the selection kept; that neither uses nor gives back the one try.
- **A volume that goes away.** During a listing: the panel that shows it goes home, one that only waited keeps its
  folder and says "gone", as today. During an operation: the run is cancelled, its question closed, and it ends "the
  place of the operation is gone" with its report. While it only asks its question, before it told the acting phase, it
  is cancelled as by the user's Cancel, its question closed without a word (the user's decision at 06/03). A folder left
  at the mount point is never written to: "Files on other disks", 4.
- **Acts**: `Engine::act_on_zone(zone, act) -> Result<(), CommandError>`, accepted or refused at once:

| Case | Answer |
| --- | --- |
| the zone is unknown | `unknown-zone`, as today |
| something is being done to the zone already: the same act, or an unmount during an eject | accepted, nothing more is done |
| something else is being done to the zone, or to another zone the act takes | `CommandError::DiskBusy { zone }`, `disk-busy`, the busy zone's name |
| the act is not offered for it | `CommandError::ZoneActNotOffered { zone, act }`, `zone-act-not-offered` |
| an operation has a zone that the act takes, but one that only asks its question and has not acted (then it is cancelled, its question closed) | `CommandError::ZoneInUse { zone, operation: Text }`, `zone-in-use` |

  **An eject takes every zone of the `device`; an unmount and a mount their own zone alone.** Then, under the same lock,
  for an eject and an unmount: the zones it takes are **leaving** (their notice says so; opening, reading and operations
  there are refused, `SourceError::Leaving`), their listings, sizings, counts, breakdowns and list reads are cancelled,
  and a panel that was opening a folder there shows its old one. A module's action and a user's program are not
  cancelled: macOS refuses for what they hold open. The worker `commander-zone-act` waits until none of our readers is
  left there, at most 2 s, its token looked at every 50 ms (`Readers`, a count per zone held by each reading thread),
  and calls `Zones::act` with the epoch it accepted; just before, under the lock, the zone is looked at again: another
  id or epoch at its key ends the act as gone. Only a listing that reads a leaving zone is let go: a panel that shows
  the disk while it opens another place keeps that open. If a reader is still there macOS refuses, as for any other
  program: nothing is forced. After a failure the zones are no longer leaving, their panels are listed again, and
  `Event::ZoneActFailed { zone: ZoneId, reason: Text }` is in the notice line. A success needs no event: the disk's
  going is told by the zones, and the panels go home; the tab keeps its notice until the zones are read, so it never
  looks usable in between.
- **Two volumes of one disk**: an eject takes both, so the notice of both says it and a run on either refuses it. Where
  the two are not known to be one disk, macOS refuses for the open file.

### A development build

`GuardedDisks` (`commander-operations`) stands in front of `Disks` with a `DiskRule`: a dry run does no act (`Nothing`);
a sandbox acts on disk images alone (`ImagesOnly`, judged through `Disks::act_if` on the list the act itself resolves
the disk on) or, in the tests, on simulated disks (`Simulated`); `All` exists only in a release build
(`#[cfg(not(debug_assertions))]`). The app chooses it by its mode and by `Host.disks` (`Real` or
`Simulated`), as the rule of the phones is chosen. Listing is not guarded.

### Files on other disks (`commander-operations`)

1 and 2 are **the user's decisions 7, 9 and 12**. On the Mac's own disk they change nothing: **each way round is chosen
by the disk's answer, on any file system**. The first is reached by the error `ENOTSUP` of the exclusive rename, and
that error alone. The second by the `ENOTSUP` of the swap, the folder of the old item held open over the call, asked
again for every item; where that folder cannot be opened the error stays the answer. **The swap is never asked for on
`msdos`, `exfat` and `hfs`**, by `fstatfs` of the opened folder: on FAT a refused one makes the next one of the same
name hang for good ("Measured first"), so the file system is asked before it; when that cannot be told, nothing is
done. Any other error stays an error and the item fails as today. 3 is decision 12 too: **a change of case is read
back** from the folder's list; one the disk answered done and did not take (NTFS through a driver that writes) goes by
a free hidden name of ours, `.<name>.ccold-<run>-<n>`, each step the rename of 1, and is read back again; else the item
gets its first name back and the run ends with `core.report.failed.case-not-taken`, with
`core.report.kept.case-not-taken` and the path where it could not.

1. **A name that never replaces** (`rename_new`). For a folder: nothing is at the new name, then the plain rename, which
   the system itself refuses onto a file or a folder with something in it (at worst an empty folder made in that instant
   goes). For a file or a link: an empty file is made at the new name exclusively (a taken name is `Exists`), held open,
   looked at again (still that one, still empty, else `Exists` and it is left), and the finished file renamed onto it.
   All of it happens in the folder opened once, by its descriptor, so a disk that goes meanwhile never turns it into a
   folder of the Mac's own. After a failure the empty file is removed, by the same descriptor, only while it is still
   that one, empty, and the finished file still at its old name: a rename that failed may have been done. One that
   cannot be removed has its line (`core.report.left-empty`) and is never tried again, as a Retry would ask the user
   about our own file.
2. **A Replace** (`swap(renames, new, old, answered, aside) -> Swapped`; `aside` gives a free hidden name
   `.<name>.ccold-<run>-<n>` in the old one's folder, `Swapped` says `AtOnce` or `ByRenames`): the old one goes aside,
   the new one takes the name, the old one takes the path the new one came from (its temporary name; in a move within
   the volume the source's own): what a swap leaves, so what the callers do after a success does not change. Each of the
   three is the rename of 1; on HFS+ that is the system's own exclusive rename, with no empty file. The new file is
   complete, checked and handed to the disk before the first. No step removes or writes over a file with something in
   it, but for the instant named in decision 7; the old one is removed last, by the caller, once the new one is on the
   disk for good. **A move within the volume too**, after `ByRenames`: the new file and its folder are synced and looked
   at again before the old one goes, as three renames on a disk without a journal have no order. After one atomic swap
   it goes at once, as today. What the user answered about is told by `answered`, the kind, device, inode, size and date
   read before the question: FAT gives the inode of a deleted file to the next one. A rename that failed may have been
   done, so both its names are looked at before the next step. What changed since the answer is asked about again, a few
   times, then the item fails with `core.report.failed.being-written`.

   | It stops | What is there | What is done |
   | --- | --- | --- |
   | before the first, or the first fails | the old one at its name, the new one where it was | the item fails as today; a temporary file is removed |
   | after the first, what went aside is not the item the user answered about (kind, size, date, and the inode unless it is empty) | that item aside | it gets its name back; `Exists`, and the callers ask again instead of failing the item (a saved list fails, as today) |
   | the second fails, or another program took the name | the old one aside, the new one where it was | the old one gets its name back; when that fails too, `LeftAside`, `placed: false` |
   | the third fails | the new one at its name, the old one aside | nothing is removed; `LeftAside`, `placed: true` |
   | the old one cannot be removed at the end | both | it gets a visible free name and its line, as today |
   | the cable is pulled, or the disk stops answering | the last state the disk wrote | no more acts; both places of the old one are looked at again: the line names the one that holds it, both when neither look tells (`left-either`), or `core.report.kept.replaced-unknown` (`kept.replaced-unknown-unlocked` when its lock could not be set back) when neither holds it. `DiskFiles` names the hidden path then, its `LeftAside` having one place |
   | the app or the Mac dies | the same | **nobody tells it**: the old one may be under its hidden name alone |

   `RenameError::LeftAside { path, placed, empty, error }` is new for the three callers (`copy/file.rs`, `transfer.rs`,
   `write.rs`) and, without `error`, as `ZoneError::LeftAside`, for `DiskFiles`; `empty` is an empty file of ours that
   stays too, `error` why it stopped. It is never tried again. The old one gets a visible free name by one try, and the
   line names where it is then. With `placed: false` a copy's temporary file is removed and a move's source stays; with
   `placed: true` nothing is removed, and the item counts as done. A lock taken off goes back on the old item where it
   lies, never on what is at the name now. Its line is `core.report.left-aside`, or `core.report.left-either` with both
   places when nobody can tell at which of two it is. Both lines of 1 and 2 set `Run::has_changed`: such a run never
   ends `Refused`. An old item aside joins `Dues` only after the third rename, when it lies where a swap leaves it
   (`OldItem::swapped`). **A lock cleared for a Replace**: an item written to right after gets it back, by its identity,
   and is asked about again (in `DiskFiles`: `Changed`); one that went away meanwhile gets
   `core.report.failed.left-unlocked`, and so does, in `DiskFiles`, an old item back at its name whose lock cannot be
   set back; an old item no longer anywhere it was put cannot get its lock back, and its line says so
   (`core.report.kept.replaced-unknown-unlocked`). **A move within the volume** removes the old file only while the
   moved one is at the name, looked at right before; `discard` removes only the file this run wrote, and another one at
   its hidden name stays, said (`core.report.kept.another`). **The items of a permanent delete** are held by kind,
   device, inode, size and date on `msdos` and `exfat` and where the facts cannot be read (a freed inode goes to the
   next file), elsewhere by their inode as before. **An item written to all the time** is asked about again a few times,
   then fails with `being-written`, on every disk.
3. **What such a disk keeps.** `VolumeFacts` gains `keeps: VolumeKeeps { permissions: bool, date_step: u8 }` and
   `sidecars: bool`, read by `PathLimits` with `getattrlist` (`VOL_CAP_FMT_NO_PERMISSIONS`, no
   `VOL_CAP_INT_EXTENDED_ATTR`, or nothing said of it, which fails closed; the step is 2 for `msdos`, else 1).
   `Kept::of` takes `&VolumeKeeps`: a date within the step is kept, and where a disk has no permissions their loss, the
   owner's, the ACL's and the flags' are **a line of the run** (`core.report.kept-partly-disk`) instead of one per
   file, naming only what the read-back shows a copy lost (`Kept::disk_text`), each kind the first time (06/03, UI-9:
   never the marks, which FAT and exFAT keep in `._` files). A lost flag is named by itself: the locked one, the hidden
   one, the others (`core.metadata.locked`, `.hidden`, `.other-flags`; `core.metadata.flags` where nobody knows which).
   A walk on a volume with `sidecars` leaves out `._x` when `x` is in the same folder, and an item `._x` of the user's
   when `x` is one too: the system copies, moves and removes it with its file. Only one that holds marks (its
   first four bytes are `00 05 16 07`) is left out: another file that only has such a name is the user's, and is copied,
   moved and named as an item of its own. **A `._x` that lies alone stops nothing** (decision 13, which overrules
   decision 10): an item `x` is made, renamed, copied, moved or given its name back beside it as in Finder, with no
   look, no question and no line; macOS removes it or takes it for the marks of `x`. An item `._x` is not written to
   such a volume while `x` is there or comes in the same run, as it would turn into the marks of `x`:
   `core.report.skipped.sidecar`, and a move keeps its source; a new folder, a new file or a rename of that name asks
   its name again with that text. Such a plan's left-out item carries `LeftOut` (`Refused`
   or `Skipped`), never sent to the UI, which picks its report line's kind. **A `._x` without marks** goes with `x` on
   such a disk when `x` is renamed, moved, removed or replaced: where `x` itself would be removed or replaced (a
   permanent delete, a Replace, the source of a move to another volume or of a merge, in both executors) while it is
   beside `x`, `x` is left alone with `core.report.failed.beside-sidecar` (`ZoneError::BesideSidecar` in `DiskFiles`);
   when both are items, `._x` is acted on first, and within the volume `x` moves first and takes it along. **A delete**
   that took a `._x` with marks as part of its `x` keeps it whenever `x` stays, a cancel aside, with
   `core.report.kept.marks`. **A folder that holds `._` files alone** is removed by macOS with them, on every disk, so
   the removal of an empty folder lists it first; a moved folder's source that stays always has a line
   (`core.report.kept.new-items`). The `._` support of a volume is read once per device and epoch in a run, never with
   the space; one that cannot be read, or does not say, has `._` files. **A panel never lists** a `._x` that holds marks
   beside its `x` on such a volume, also with hidden files shown (the user's decision at 06/03): `LocalFolderSource`
   holds each file `._x` back until the folder's names are known; a lone one, or one without marks, is listed. The
   names' rule is the core's (`sidecar_names.rs`), for the listing and the operations alike. A folder's size and its
   counts come from the same listing, so they leave such a `._x` out too.
4. **Never into another disk.** The walk looks at each folder's device: one that differs from its parent's and is a
   mount point (`statfs` of the folder names the mount point, held by device and inode, so the system's own joined
   folders are not meant, and what cannot be told is one) is one refused line (`core.report.refused.mount-point`) and is
   never entered; a permanent delete then keeps the folders above it. Nothing is merged into one at the destination
   either. This closes [that known issue](../../known-issues/fixed/operations-walk-crosses-mount-points.md). Before a
   file, a folder or a name is made, its folder's device is the plan's, else the run ends `core.operation.zone-gone`: a
   mount point left behind by a pulled disk is a folder of the Mac's own. The port `Volumes` gains `device` and
   `is_mounted_at` for both, and `epoch(device)`: the epoch the disks' table gives the listed volume on that device
   (`Disks::epoch_of`, from memory, `None` without a table, for the startup disk's data and a hidden mount). macOS gives
   a device number again to the next disk, at the same path too, so the number alone is no identity: a run takes the
   device and its epoch together (`SameDisk::read`, the epoch read before the facts of its destination, before its
   question), and each look before a make compares both; the `._` and read-only answers kept for a run are kept by both
   too. **A move's source** that is gone counts as moved only on the disk (device and epoch) of its top item's folder as
   its copy began; else, and when that disk was not known, it stays with `core.report.kept.source-disk-gone` (where the
   disk was not known, the words "its disk went away" may be a guess; nothing is lost). **An old item that hides on a
   disk that went** is said at its hidden path (`core.report.kept.replaced`). **What the walk meets at act time**, a
   mount point in `resolve` (`copy.rs`) or `move_item` (`transfer.rs`), is a `Skipped` line with the words of
   `refused.mount-point`; at plan time, in a merge and in a removal it is `Refused`. **A removal never crosses a
   device** (04/05, after its review): `remove_tree` and a move's source removal refuse an entry on another device than
   its root item's folder, its folders kept; the walk lists a folder through the descriptor it checked.
5. **Itself after a rename.** Settled copies, what the run placed and the old file of a Replace are told by their inode,
   and an empty file on FAT and exFAT gets another one at every rename. Without this an empty file moved to a stick
   would keep its source and say that the disk did not confirm it, and a later item could replace one the run just
   placed. So no inode is compared across a rename of our own: the item is looked at right after it, and that look is
   what is kept. It is taken for ours when the kind, the size and the date are those of the file before, and the inode
   too unless the file is empty. The places: `place` (`copy/file.rs`), `move_item` and `replace` (`transfer.rs`, which
   keep the inode the source had), `keep` (`copy/old.rs`), the new list in `write.rs`, and in `zones/` `renamed_item`
   and `swap` (`disk_files.rs`), `finish`, `at_its_name`, `put_away` and `make_visible` (`place.rs`). This is no
   fallback: it holds on every file system. What a swap put aside is held against the look right before it: another
   program's file that came to the name in that instant stays, visible and said, on every disk.

**Nothing old goes before the new is on the disk for good** is built (right after plan 023: `executor/copy/settle.rs`,
`system.rs`; [deletion safety](../../restrictions/deletion-safety.md)): the copies of a group are synced, each is looked
at again, then the old files and the sources go. Both syncs work on FAT, exFAT and HFS+, so it holds there unchanged;
its time is in "Measured first". A plain move within a volume is not synced, on FAT neither: a pulled cable may lose its
entry, as with any program.

`DiskFiles` (plan 023) calls the same `rename_new` and `swap`, so a copy from a phone to a stick works by them too. The
Trash does not change: `MacTrash` asks macOS, and a volume without one gets the question of a permanent delete, as
today.

### What each kind does

| | External, removable, image | Network | Read only (NTFS) | Not mounted |
| --- | --- | --- | --- | --- |
| Browsing, sizes, lists | as today | with the limit of 5 s | as today | refused, "not mounted" |
| Copy from it | as today | as today; a hang holds that run alone, the window goes on | as today | — |
| Copy to it, rename | exFAT, FAT: by the fallbacks (decision 7); HFS+: the Replace alone (decision 9) | fails as today until 06/03 measured one | refused at once | — |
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
  "Eject CARD", out of the tab order and `aria-hidden`: the keyboard and a screen reader have `⌘E` and the menu.
- **The menu**: a right-click on a tab, and the context menu's key while a tab has the focus, pop up `zone_menu` by the
  same native popup; its items are named `z:` and their wire form.
- **A stale panel**: its status line starts with "Not current", and its rows are muted; not by colour alone.
- Both kits, the mock, the bindings and the goldens change in the step that changes the IPC. The core is unchanged by a
  theme: the kit's contract gains `ZoneTabModel.{volume, eject, menu}`, `PanelModel.stale`, `StatusBarProps.stale` and
  the mark `data-zone` of each tab.

### Privacy and access

macOS asks the user once before the app reads a folder of a removable or a network volume. `app/tauri/Info.plist` gives
the reason in English (`NSRemovableVolumesUsageDescription`, `NSNetworkVolumesUsageDescription`): "To show and copy the
files on this disk when you open it." Nothing on a volume is read unasked but its name, its kind and its space. The app
itself still connects to nothing: what macOS mounted is macOS's connection.

### Limits

| What | Limit |
| --- | --- |
| the space of a volume | none: nobody waits for it, the last one stays |
| a listing of a network volume | 5 s since the last entry read; a slow link that moves has no limit |
| our own readers before an eject | 2 s |
| an eject, an unmount, a mount | 60 s and one slice of 250 ms (a stick writes its cache first); `core.disk.no-answer`, the system may still do it |
| looking at a token | every 250 ms |
| at the quit | inside the 5 s of today; a thread that hangs in the system is left to the process's end |

The limit of a listing is given by the app (`SlowLimits { listing }`, `Host.slow`): zero in the tests of a volume that
does not answer, `Duration::MAX` in every host that lists a network disk which does. The 60 s and the 250 ms are
constants of `commander-macos`, the 2 s one of the engine's own `Limits`; their tests give them through private
parameters.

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
| `core.source.leaving` | This disk is being ejected or unmounted. |
| `core.zone-act.eject` / `.unmount` / `.mount` | Eject / Unmount / Mount |
| `core.command.eject-zone.name` | Eject |
| `core.command.eject-zone.description` | Eject the disk the panel shows. |
| `core.error.zone-in-use` | “{zone}” is in use: {operation}. Wait for its end or cancel it. |
| `core.error.zone-act-not-offered` | That cannot be done to “{zone}”. |
| `core.error.disk-busy` | “{zone}” is being ejected, unmounted or mounted. Try again when it is done. |
| `core.disk.in-use` | “{zone}” was not ejected: a file on it is open. |
| `core.disk.in-use-by` | “{zone}” was not ejected: {program} uses it. |
| `core.disk.not-unmounted` | “{zone}” was not unmounted: a file on it is open. |
| `core.disk.not-unmounted-by` | “{zone}” was not unmounted: {program} uses it. |
| `core.disk.busy` | macOS is busy with “{zone}”. Try again in a moment. |
| `core.disk.refused` | macOS refused for “{zone}”: {detail} |
| `core.disk.no-answer` | macOS has not finished with “{zone}” yet. Do not unplug it while its tab is here. |
| `core.disk.gone` | “{zone}” is not there any more. |
| `core.disk.development` | A development build does not do that to “{zone}”. |
| `core.report.kept-partly-disk` | That disk does not keep {lost}. (`core.disk-keeps.*`: permissions, owners, access rules, locked flags, hidden flags, other flags, flags) |
| `core.report.left-empty` | An empty file “{name}” was left on that disk. |
| `core.report.left-aside` | “{name}” was being replaced and that stopped: the old one is “{old}”. |
| `core.report.left-either` | The “{name}” that was there is now “{one}” or “{other}”: look at both. |
| `core.report.failed.being-written` | “{name}” was not replaced: it is being written to. |
| `core.report.skipped.sidecar` | “{name}” was left out: that disk would take it for the marks of “{of}”. |
| `core.report.failed.beside-sidecar` | “{name}” was left alone: macOS would remove “{sidecar}” with it, which is a file of its own. |
| `core.report.kept.marks` | “{name}” was kept: it holds the marks of “{of}”, which was not deleted. |
| `core.report.kept.another` | Another file took the place of the unfinished copy of “{name}” and was left at {kept}. |
| `core.report.kept.replaced-unknown` | The replaced “{name}” was not removed, but it is no longer where it was put aside: where it is now is not known. |
| `core.report.kept.replaced-unknown-unlocked` | The replaced “{name}” was not removed, but it is no longer where it was put aside and its lock could not be set back: where it is now is not known. |
| `core.report.kept.source-disk-gone` | “{name}” was copied, but its disk went away before the original was to go: the original stays on it. |
| `core.operation.refused.read-only-zone` | “{zone}” is read only; nothing was done. |
| `core.operation.refused.no-room` | That needs {needed}, and the destination has {free} free; nothing was done. |
| `core.report.refused.mount-point` | “{name}” is another disk, and was left alone. |
| `core.report.failed.case-not-taken` | “{name}” was not renamed: the disk did not take the new case of its name. |
| `core.report.kept.case-not-taken` | “{name}” could not get its name back after the disk did not take the new case and was left at {kept}. |
| `ui.zone.eject` | Eject {name} |
| `ui.zone.read-only` | Read only |
| `ui.panel.not-current` | Not current |
| `ui.panel.list-again` | List this folder again |

### Test doubles and fixtures

- **`FakeDisks`**: a `Disks` in memory: `with(DiskInfo)`, `plug`, `unplug`, `remount(id)` (the same path, another
  epoch), `refusing(act, DiskError)`, `held(act)` (a `Gate`), `acts()`. A successful act does to the list what macOS
  would: an eject takes every volume of the `device`. `disk(root, label, kind)` builds an ordinary one,
  `startup_volume(root, label)` the startup disk. A refusal that was never asked fails `assert_kept()`. Born in 02/01,
  its acts in 05/01.
- **`FakeSpace`**: `with(prefix, Space)`, `set`, `held(prefix)`; **`FakeVolumes`** knows the new facts, with
  `fat_volume(device)` and `exfat_volume(device)` beside `apfs_volume`, and `mounted(folder)` and `now_on(prefix,
  device)` for a disk inside a folder and one that went. **`FakeZones`** gains `set_state`, `looks` and the acts.
- **The fallbacks** are tested on a temporary folder, where macOS does support the flags: the three calls of
  `deletion.rs` go through a crate-private `Renames` value that `Executor` and `DiskFiles` hold (born in 04/01, as an
  inode that changes can be shown by nothing else), `System` from `new` and `Plain` under `cfg(test)`, which answers
  `ENOTSUP` to a flag (to both, or as HFS+ to the swap alone), passes a plain rename on and fails the one a test names:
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
disks, acts only on images, writes only in the sandbox's `home`. No command makes a sandbox on an image yet: the copies
to FAT were tried by whole runs on images by hand (the conclusions); 06/03 says whether one is wanted.

### Docs changed by the plan

[Architecture](../../architecture/README.md) (the zones, the threads, the IPC), [deletion
safety](../../restrictions/deletion-safety.md) (a name without the exclusive rename, the old file aside, the `._` files,
never into another disk, what a development build ejects), [privacy](../../restrictions/privacy.md) (what is read
unasked, a network volume's user name), [dependencies](../../dependencies.md), [testing](../../testing.md),
[signing](../../deferred/signing-and-notarization.md) (`Info.plist`), [the hacks](../../hacks/README.md), the known
issues above, [the folder watches](../../known-issues/fixed/system-folder-watches-answer-slowly.md) moved to `fixed/`,
[a lone `._x`](../../known-issues/operations-lone-sidecar-is-lost-on-fat-and-exfat.md) accepted (decision 13), [nothing
copied to FAT, exFAT and SMB](../../known-issues/operations-nothing-is-copied-to-network-disks.md) cut to the network
disks, new ones for [a run that hangs on a dead network
volume](../../known-issues/operations-run-hangs-on-a-dead-network-disk.md), [the size of a folder that holds a mount
point](../../known-issues/fixed/engine-sizing-walks-into-mounted-volumes.md) and [a lock not set back in
silence](../../known-issues/operations-lock-not-set-back-is-silent.md), and plan [028](../028-servers/00-design.md):
its shares are zones of `VolumeKind::Network`, its servers take `NotAnswering`, `stale` and `Zones::act` for the
disconnect.

### Plans

| # | Plan | Steps | After | What |
| --- | --- | --- | --- | --- |
| 01 | `01-measured-first` | 2 | 023 | what macOS says of the disks, what other file systems do |
| 02 | `02-volumes-as-zones` | 3 | 01/01 | the list, the kinds and read only, the space |
| 03 | `03-slow-volumes` | 4 | 02 | the zones' worker, the space beside it, the limit, the last listing |
| 04 | `04-files-on-other-disks` | 5 | 01 | itself after a rename, the name, the Replace, what is kept, never into another disk |
| 05 | `05-eject-and-mount` | 4 | 02, 03 | the system's calls, the engine, the tab, what is not mounted |
| 06 | `06-cases-and-docs` | 3 | all | `volumes.toml`, the docs, real disks by hand |

Twenty-one steps, one commit each, but 03/03, 04/04, 04/05 and 05/03, which land as two (part A, part B); each commit
builds and passes. A step that changes the IPC does all of it (core, engine,
app, bindings, UI, the mock, the goldens).

1. **`01-measured-first`**
   1. *The disks macOS names*: `disks.rs` of the core with its pure rules, `MacDisks` reading (the mount table, the
      session, the list, the watch, the epoch), its `act` answering `Unsupported` until 05/01; the dependencies, the
      reading probe; its answers in the table above.
   2. *What other disks do with files*: the writing probe as a test of the repository, on images of four file
      systems; its answers are those of the table (a difference goes back to the user before 04/02), and the time of the
      syncs.
2. **`02-volumes-as-zones`**
   1. *The list*: `LocalZones` over `Disks`, names, keys, the epoch in `ZoneTable`, mounts elsewhere, hidden ones,
      `FakeDisks`, `Host.disks`, `SpaceProbe` in place of `VolumeProbe`; `notify`, the volumes folder in the app and in
      the tests, and what hangs on it ("The zones of the disk") go.
   2. *Kinds and read only*: `VolumeInfo`, `VolumeView`, the refusal in `request`, the tab's icons, lock and bubble,
      `Info.plist`.
   3. *The space*: `available`, the fallback, one number in the tab and the question.
3. **`03-slow-volumes`**
   1. *The zones' worker*: the wake, the panel sent first, shutdown.
   2. *The space beside it*: `look_again`, a thread a mount, the space during an operation.
   3. *The limit of a listing*: `LimitedSource`, `NotAnswering`, `stale`, the refusals, listed again when it answers.
   4. *The last listing*: kept per network zone, shown for a zone opened anew.
4. **`04-files-on-other-disks`**
   1. *Itself after a rename*: no inode compared across a rename of our own, in both executors.
   2. *The name*: `rename_new` and the rename without the flag, the line, the guard's number.
   3. *The Replace*: `swap` by three renames, every line of its table, the callers,
      `DiskFiles` on the same.
   4. *What the disk keeps*: `VolumeKeeps`, the dates, one line for the permissions, the `._` files, a lone one
      never lost (overruled by decision 13).
   5. *Never into another disk*: the mount points of a walk, the device before each make.
5. **`05-eject-and-mount`**
   1. *The system's calls*: `MacDisks::act`, the errors, `GuardedDisks`, the bans and their proof.
   2. *The engine*: `act_on_zone`, `Readers`, leaving, the event, the refusals, the typed folder's zone; the command
      of the IPC.
   3. *The tab*: the button, `zone_menu`, `⌘E`, both kits, e2e by the keyboard.
   4. *Not mounted*: such a partition listed and muted, Mount in its menu.
6. **`06-cases-and-docs`**
   1. *The cases*: `[[case.disk]]`, the steps, `volumes.toml`, its goldens, the UI's play.
   2. *The docs* listed above.
   3. *Real disks by hand* (a USB stick and an external SSD, decision 8), on a release build: the writing probe first, a
      network disk's file system added to the fallbacks when it passed; a stick, a card, an image and a network volume;
      every operation with copies of files made for it; a cable pulled while copying; the network cut while listing; an
      eject with a file open elsewhere; then `npm run pre-push`, the conclusions and the user's look.

**In parallel.** The steps are built one after the other, 01/01 to 06/03. What could run beside: 04 touches
`commander-operations`, the facts of `commander-core` and `commander-macos`, and no zone: it can run beside 02 and 03,
in a worktree of its own. 05/01 can run beside 03. 04/01 comes first, then 04/02, 04/03, 04/04 and 04/05: the look for a
lone `._x` in the fallback is 04/04's. In order by themselves: 02/01 → 02/02 → 02/03 (one `LocalZones`), 03/01 → 03/02 →
03/03 → 03/04 (one `listing.rs`), 05/02 → 05/03 → 05/04. The useful builds: after 02 the volumes show truly, after 04 a
stick takes files, after 05 it ejects.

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

The user's decisions of 2026-12-13 (the recommended ones, on the user's instruction "take the recommended answers"):

4. **This plan is also about files on such disks**: what keeps a copy from FAT, exFAT and network volumes is closed here
   (plan 04), its measuring step first. How: decision 7.
5. **Measured on disk images**: small images may be attached for step 01/02, at a folder of our own and hidden from the
   list of disks.
6. **Other partitions of the Mac's own disk** are shown and used, without Eject, Unmount and Mount: macOS may ask for an
   administrator's password there, and the app never does.
7. **How a file gets its name on a disk without the exclusive rename** (the user's yes of 2026-12-13): an empty file of
   our own takes the name and the finished file is renamed onto it; a Replace is three renames. On FAT and exFAT alone,
   once 01/02 measured them; a network file system only after the probe ran on one (06/03). No file that was there
   before is replaced without its question. What it costs: what another program writes into our empty file in that
   instant is lost; a pulled cable, or the app's end in that moment, can leave an empty file under the real name, or the
   old file of a Replace under a hidden name, and after the app's end no report says so.
8. **The disks for the last step** (the user, 2026-12-13): a USB stick and an external SSD; no memory card and no
   network disk was named. Writing to each needs the user's word at that time, with files made for it. Without a network
   disk the way of decision 7 stays off there, and copies to network disks go to the known issues.

The user's decisions of 2026-12-14 (the recommended ones, on the user's instruction "check the design of plan 022
against the code, work on your own, take the recommended decisions"):

9. **A Replace on HFS+ is three renames too**, as HFS+ was measured to have no swap. Each is the system's own exclusive
   rename, so no empty file is made and nothing of another program's is replaced. The cost is that of decision 7 for the
   old file alone: after a pulled cable or the app's end in that moment it may stay under a hidden name.
10. *Overruled by decision 13.* **A `._x` that lies alone on a FAT or exFAT disk is never lost by us**: `x` is not made
    beside it, and the report says why. Asking was the other way; a question about a file most programs hide is one few
    can answer.
11. **The agent's calls below are taken as they stand.**

The user's decision of 2026-12-16, in 06/03, after a real NTFS stick through a driver that writes refused every copy
and every Replace:

12. **A Replace, and every copy, must work on all file systems**: the way round is chosen by the system's answer, not
    by the disk's name. On any disk the `ENOTSUP` of the exclusive rename goes the way of decision 7, and the `ENOTSUP`
    of the swap the three renames; FAT, exFAT and HFS+ are still never asked for a swap. A change of case is read back;
    one the disk did not take goes by a hidden name of ours and is read back again, else it fails with its line and is
    never said done. A lock the disk did not keep is said. What it costs: a disk of a kind nobody measured may hang in
    the kernel after a refused swap as FAT does; the user accepts it.

The user's decision of 2026-12-16, in 06/03 (ruling C43, UI-11), after a new folder `x` was refused on a FAT stick for a
`._x` that lay there alone:

13. **A `._x` that lies alone never stops an item named `x`**, as in Finder: `x` is made, renamed, copied or moved
    there, and an old item gets its name back, with no look, no question and no line; macOS removes `._x` or takes it
    for the marks of `x`. What stays: a `._x` beside its `x` goes with it and is not listed (UI-8), an item `._x` is not
    written beside its `x`, and `x` beside a `._x` of its own is left alone where it would be removed or replaced. What
    it costs: a lone `._x` may be lost, as with Finder; the user accepts it.

The user's decision of 2026-12-16, in 06/03 (UI-13), after a copy onto a FAT image that could not fit began and failed
halfway:

14. **A copy that cannot fit is refused before anything is written**, as Finder does, not begun and failed halfway:
    the words say how much is needed and how much is free. Overrules the agent's call 14 for the disks. How it is built
    (with the agent's calls 38 to 40): a copy or a move that needs more bytes than the plain available space of its
    volume (the figure under the tab) ends `core.operation.refused.no-room` ("That needs {needed}, and the destination
    has {free} free; nothing was done.") before its question; a typed destination so short is said under its field.
    It covers a copy to another disk and a copy within one volume that does not clone (FAT, exFAT, HFS+); a move within
    one volume needs nothing. A Replace needs the new item's whole size, as it is written before the old one goes. One
    rule, `no_room` in the core, for both executors (`executor/plan.rs`, and `zones/plan.rs` onto another disk); a
    space unknown refuses nothing, and a full disk ends a file with its own line as before.

## Agent's calls (taken by decision 11)

1. **The way around the missing rename is not among these calls**: it is the user's decision 7. The other two ways
   looked at:
   looking first and renaming after, without the empty file, is simpler and could replace a file of another's; refusing
   such disks is the safe answer if the user says no. The proposed way makes an exception to [no half file under a real
   name](../../restrictions/deletion-safety.md), written there by 04/02.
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
14. *Overruled by decision 14 for the disks.* The question of a copy compares with the available capacity too, as the
    tab shows it. Apple warns that this number is no promise; it stays a note, and a full disk ends that file as today.
15. Only a listing marks a network volume as not answering, a slow space never does, so a busy link during a copy is not
    taken for a dead one.
16. A run that hangs inside the system on a dead network volume cannot be cancelled until macOS gives up; the window
    goes on, and it is written down as a known issue.
17. The fallbacks work only on file systems the probe measured, by name; any other keeps today's error.
18. The sync before a move's source goes was a step more than was asked about; it is built already, for every disk.
    Moves to a disk on a cable get slower; without it a pulled cable can lose a file that was "moved".
19. An empty file on FAT or exFAT that somebody wrote to between the question and the act is another file: it is asked
    about again.

## Agent's calls (to check)

Made on 2026-12-14 while the steps were written, each already in the text above; the user has not seen them. 1 to 11
only keep more of the user's files than the design asked for.

1. **A Replace in a move within a disk without the swap syncs** the new file and its folder before the old one goes
   (04/03).
2. **A `._x` without marks is the user's file** and is copied, moved and said as one (04/04).
3. **What a swap put aside is held against the look right before it**, on every disk, APFS too: a file that another
   program put at the name in that instant stays, visible and said (04/01).
4. The item the user answered about is told by its size and date too, not by its inode alone (04/03).
5. **An old file left aside gets a visible name** by one try, as any old file that stays does today (04/03).
6. A rename that failed is looked at before anything follows from it: it may have been done (04/02, 04/03).
7. An empty file of ours that stays is never tried again, so the user is not asked about it (04/02).
8. The clean-up of our empty file goes by the folder opened before, never by a path (04/02).
9. Nothing is merged into a folder at the destination at which another disk is mounted (04/05). An item that is a mount
   point itself is refused; opening it and copying what is in it works.
10. The lock of an old file goes back only on that very item, where it lies (04/01, 04/03).
11. An item `._x` that the user copies beside its `x` is left out with a line, as it would turn into the marks of `x`
    (04/04). A rename beside a lone `._x` asked for another name until decision 13.
12. **A folder whose reading breaks off fails its listing**, on every disk; today the part is shown as the whole
    (03/03).
13. A plain move within a FAT disk is not synced, as no program's is: a pulled cable may lose the entry. A program that
    saves by a rename onto our empty file in the instant of decision 7 loses that whole file. Both are named in the
    deletion safety. After the app's end nobody looks for files left aside: their names say `.ccold-`.
14. An unmount and a mount concern their own zone alone, so an operation on the other volume of the disk does not refuse
    them; only an eject takes the disk (05/02).
15. A network volume that answers too late is listed again by itself once, then waits for the user (03/03). The last
    listing shown may be of another folder than the one asked for; its path says so (03/04).
16. One thread a mount reads the space, without a limit of its own: nobody waits for it (03/02).
17. A session of DiskArbitration that cannot be opened is told in one line on stderr; the volumes stay listed, without
    acts (01/01, 02/01).
18. The writing probe has one raw rename of its own, in a release build alone (01/02).
19. `DADisk::rename`, `libc::unmount` and `libc::mount` are banned with the others; the unmount's and the mount's
    refusals have words of their own (05/01).
20. A module's action and a user's program that read the disk are neither cancelled nor waited for at an eject: macOS
    refuses, and names the program (05/02).
21. The path of a folder typed in the question stays in the core and is never sent to the UI (05/02).
22. `VolumeView.mounted` tells the UI which tab is muted; an open of a volume that is not mounted is refused as a
    command (05/04).
23. The cable is pulled on the stick alone, after its own yes, else an image is taken away by force; the first eject,
    unmount and mount of 06/03 are on an image.
24. A mounted volume is told by its device number and the epoch of the disks' table together, everywhere a run or an
    act asks whether it is still the disk: macOS gives the number again to the next disk at the same path. A volume
    renamed during a run is so another disk, and the run ends `zone-gone` (final review).

Made while the steps were built, from 04/04 on, each in the text above or in [deletion
safety](../../restrictions/deletion-safety.md); the user has not seen them either:

25. **The removal of an empty folder lists it first**, on every disk, APFS too: macOS's own removal takes a folder
    that holds `._` files alone together with them. Such a folder is now kept with `core.report.kept.new-items` where
    it went before (04/04).
26. **`x` beside a `._x` without marks is left alone** where it would be removed or replaced, with a line and a key of
    its own (`core.report.failed.beside-sidecar`, `ZoneError::BesideSidecar`), as macOS would remove the `._x` with it
    (04/04).
27. *Overruled by decision 13.* An old item given back the name it held a moment ago was refused over a `._x` that lies
    alone, as any make of `x` was (04/04); now nothing is looked for there.
28. **A volume that does not say whether it keeps extended attributes, or cannot be read, has `._` files**: the looks
    are made, one more on such a volume (04/04, final review).
29. **A mount point met while acting is a `Skipped` line**, one met by the plan, a merge or a removal a `Refused`
    one, with the same words: no new kind of failure (04/05).
30. **A top item that is itself a folder the system joins to its sealed volume** (`/Applications`, `/Users`) is
    refused by the removal rule though the walk calls it no mount point, and a folder replaced by an ordinary one
    between the look and the listing is told with the mount-point words: both on the safe side (04/05).
31. **The mount point that `statfs` names is the path at the mount**: after a folder above it was renamed it may name
    another item, and the walk then enters the folder; the removal still never crosses the device. A stronger rule, "its
    folder is on the sealed system volume", with `statfs` as the fallback, was not built (04/05).
32. **A child of a volume mounted after its folder was opened** is still walked and read; its removal is refused
    (04/05). A walk by descriptors all the way down would close it and is a larger change.
33. **Only a listing that reads the leaving zone is let go**; a panel that shows the disk while it opens another place
    keeps that open (05/02).
34. **An act asked while another act holds a zone of the same disk is refused** with `disk-busy`, naming that zone,
    never dropped; only the same act, or an unmount during an eject, is taken as asked already (05/02).
35. **The eject button is `aria-hidden`**, a button out of the tab order for the mouse; keyboard and screen-reader
    users eject by `⌘E` and the tab's menu. A focusable element under `aria-hidden` is advised against (05/03).
36. **The words of a gone source's disk**: where the disk of a moved item's folder could not be told as its copy began,
    a source that is gone later is kept as one whose disk went away, which may be a guess; it is never counted as moved
    without proof (final review).
37. **What is not said, as a residual**: a lock that cannot be set back on the old file of a stopped Replace ([a known
    issue](../../known-issues/operations-lock-not-set-back-is-silent.md)), and in `DiskFiles` the hidden path named when
    both places of an old item were seen empty ("Files on other disks", 2).

Made in 06/03 with decision 14 (UI-13); the user has not seen them:

38. **Only what cannot fit even with every conflict skipped is refused.** The least a run needs is the bytes of its
    items that meet nothing at the destination; when that fits and the run with every conflict replaced does not, it
    is asked as before with the note (`core.question.transfer.space`), and a file that does not fit then fails with its
    own line. The words of a refusal name that least.
39. **Sizes only**: the files' bytes are compared with the available space, with no file system overhead (FAT's
    clusters, the `._` file macOS writes beside each file there). A copy of many small files may still pass and fail
    halfway; the run's failure line covers it.
40. **A phone or a server is not refused; it keeps the note**: a phone that cannot replace deletes the old item first
    and so makes room as it goes, and its items are looked at one by one before they are sent.
