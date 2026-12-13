# 023 — Android phones as folders: design

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, engine, mtp, operations, macos,
testing, sandbox, e2e, app, ui, deny, scripts, docs

**Updated:** 2026-12-12 — the "Implementation" written from the code and the protocol's sources; the design corrected
where they say otherwise (charging only, the zone's key, what an ability gives, the threads). Approved by the user the
same day. Split into steps the same day: what the split changed of a contract is in place below and listed in "Agent's
calls (to check)". The first phone was read the same day (step 01/02): its answers are in "Measured first", and what
they changed is in place below (decisions 10 to 12, calls 39 to 43). Read against the code on 2026-12-13 (step 05/02),
and once more after the fixes of the final review.

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits; secondary
things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user, 2026-12-07).

It takes up the user's most important idea, of 2026-12-04, carried here whole and deleted: a long-standing pain of the
user is that there is no good way on the Mac to work with an Android phone's files. The user has two Android phones
and wants to connect them and work with them as with a folder — browse, copy both ways, move, delete, view — right in
the panels (the user, 2026-12-04).

## Goals

1. **A phone is a place a panel opens**: each connected phone, and each storage on it (the internal one, a memory
   card), is a zone by its own name; both phones at once, one in each panel or both in one.
2. **The seam exists** (plan [002](../002-base-architecture/00-design.md)): a phone is one more `FolderSource`, and
   its writes go through `commander-operations` with the confirmations, conflicts and progress of plans
   [005](../005-first-operations/readme.md) and [006](../006-dialogs/readme.md); the panels, the viewer (plan
   [013](../013-viewer/readme.md)) and the themes need no change but the mark on a phone that is not ready.
3. **What makes it hard is planned for**: macOS's own photo import service claiming the phone, a locked phone, a phone
   set to charging only, no partial writes, no rename on some phones, slow listings of big folders, dates a phone does
   not keep — each shown plainly, never silently lost; a phone unplugged mid-operation ends it in a defined state.
4. **Tested without a phone**, then by hand on both of the user's phones.

## Non-goals

- Over Wi-Fi: a network connection, allowed only as a connection the user sets up
  ([privacy](../../restrictions/privacy.md)); a later idea, by plan [028](../028-servers/readme.md)'s rules.
- iPhones by the same seam, ADB access (developer options, the whole file system), a special view for photos
  (thumbnails are plan [025](../025-appearance/readme.md)'s view modes): later ideas.
- What the catalogue's phone app does beyond the phone as a place (its own editor, archives, cloud): other plans.

## Design

### The protocol: our own MTP client over USB

Android phones share their files over USB by MTP, which macOS does not support by itself. The candidates compared:

| Way                            | For                                                                  | Against                                                                                                    |
| ------------------------------ | -------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| Our own MTP client over `nusb` | every phone in "File transfer", no setup; MIT/Apache crates; control | the most work                                                                                              |
| An existing MTP library        | less work                                                            | the known ones are LGPL, which [rule 7](../../rules.md) does not allow in the app; or bind `libusb` (LGPL) |
| ADB over USB                   | fast, sees more of the file system                                   | the user must turn on the developer options and approve a key on each phone; a debugging channel           |

Recommended and decided: **our own MTP client**, written from the published MTP specification and Android's documented
extensions, over `nusb` (pure Rust, IOKit underneath, no `libusb`; its licence checked when it is added). ADB stays a
later idea for those who want more than the shared storage.

### Where the code lives

- **`commander-mtp`** (`crates/mtp`, new, may depend on core; a row in the crate table and the crate guard): the
  protocol over a `UsbLink` trait (bulk in, bulk out, interrupt in, with time limits), so the same code runs on `nusb`
  and on the fake device. It holds `PhoneZones` (a `Zones` for the phones) and, per storage, a `FolderSource` and the
  `ZoneFiles` write port, which this plan adds (built before plan [028](../028-servers/00-design.md), whose servers
  implement it too). No `unsafe` of our own: `nusb` holds it.
- **One composite `Zones`** (`JoinedZones`, in the core, composed by the app) joins `LocalZones` and `PhoneZones` (plan
  028's remote zones join it later); a phone's zone is `ZoneKind::Phone`, its `ZoneKey` a fingerprint of the phone's
  serial number and the storage's id, its name "<phone> — <storage>" from the device's own strings, its space from the
  storage's info.
- **The operations** drive `ZoneFiles` as for a server; the single deletion point calls its `remove`, so nothing else
  deletes on a phone.

### The device and its states

- **Found by events, never by polling**: `nusb`'s hot-plug watch. After each of its wakes, and when a phone said that it
  is gone, the list is read again past pauses of 250 ms, 1 s and 3 s, as a phone may show its interfaces after its plug
  is told; then nothing is read until the next one. Measured on the first phone and one Mac (03/02, 2026-12-12): of six
  times it came onto USB it was listed twice with the news (2 and 8 ms after it) and four times only by the look at
  250 ms (253 to 256 ms); the later looks were not needed. An MTP interface is the still-image class or a vendor
  interface named "MTP". The zones change on plug, unplug and the device's own events (storage added or removed, which
  Android sends when the phone is unlocked).
- **States shown on the zone's tab, in the core's words**: no access to the files (not allowed on the phone yet, or
  charging only: both show an MTP interface without a storage, so one notice says what to do: unlock the phone, allow
  access to its files, or choose File transfer), charging with the debugging interface alone, busy (another program
  holds the interface), no longer answering. Such a tab has an exclamation mark, and its words on hover and on focus
  (decision 11).
- **A locked screen is no state.** The first phone, its access allowed before, was listed and read in full with its
  screen locked. A phone that answers is never shown as locked, and nothing ends a session or an operation because the
  screen locked (decision 10). A phone **plugged in** with its screen locked was not on USB at all until it was
  unlocked (by the user's account), so the app cannot show it.
- **A phone may leave USB and come back** when File transfer is chosen (seen twice) or the access is allowed (seen
  twice, by the user's account, the second time in the app, 03/02), or may show its storages without leaving. Both are
  handled: its one tab goes and its storages come, with no error in a panel.
- **macOS's photo import service** holds the phone only while a program such as Image Capture is open, and let go
  within a second of its closing on the first phone. The app never stops a system service: a busy phone's words say to
  close Image Capture or Photos (decisions 5 and 12).

### The client

- One session per phone, one transaction at a time on the caller's worker thread, every transaction with a time limit; a
  phone that stops answering ends the session, its zone saying so.
- **The device's abilities** (`GetDeviceInfo`'s supported operations) become the zone's facts: rename (setting
  the object's file name) and with it temporary names, moves, reads by blocks (the 64-bit partial get, for the viewer
  too), copies within the phone (the partial send); dates only when the phone keeps the date it was sent, which is
  checked for every file sent, not assumed.
- **Listing**: MTP names objects by handles, not paths; the client keeps a path-to-handle map per session, filled as
  folders are listed and dropped on the device's change events. A big folder is listed in pages (the bulk property
  list when the phone has it, else the object infos one by one), streamed and cancellable.
- **Writes**: a copy to the phone sends the object's info then its data, under a temporary name where the phone can
  rename, else under the real one; a cancelled or failed send deletes the partial object through the deletion point and
  says so in the report. A move on the phone uses the move operation when supported, else copy then delete after the
  copy is verified (its size read back). A rename unsupported is refused before planning, in the core's words.
- **Delete**: a phone has no Trash: a delete to the Trash is refused with that reason; the permanent delete is the
  user's separate choice with its own confirmation ([deletion safety](../../restrictions/deletion-safety.md)).
- **Reading**: `ZoneFiles::open` streams an object for plan 013's viewer and plan 005's copy from the phone.

### Safety and privacy

No folder or file is read from a phone before the user opens its zone; nothing of a phone is stored but the panels' last
folders. Its name and its storages are read when it is plugged in, as a disk's are. A development build browses a phone
but writes to it only in a sandbox case with the fake device: the reach refuses every write to a real phone in a debug
build, as the phone is outside the sandbox's `home`.

### Testing

- **Negatives first**: a phone unplugged mid-listing and mid-copy, a locked phone, charging only, a busy interface, a
  transaction that times out, a malformed container, a rename unsupported, a date not kept, a full storage.
- **Protocol**: container encoding and decoding on recorded byte fixtures (`fixtures/mtp/`), fuzzed for panics.
- **The fake device** (`FakePhone` in `commander-testing`): a `UsbLink` that answers MTP from a fixture tree, with
  switchable abilities (no rename, no partial writes, dates dropped) and failures on cue; the sandbox's case file
  `fixtures/sandboxes/android.toml` runs every operation on it.
- **By hand**: both of the user's phones, one in each panel, every operation, an unplug mid-copy; speed measured (MB/s
  for one big file and for many small ones) and written in the conclusions.

## Implementation

Written on 2026-12-12 from the code at `07766cd`. Every contract below is exact: a step that needs a change to it
changes it here first, in the same commit, and names it in its plan's conclusions. What a phone does is taken from the
MTP 1.1 specification and the source of Android's own MTP server; a maker may ship another one, so plan 01 measures it
on the user's phones before the rest relies on it ("Measured first").

### What exists and this plan changes

- `ZoneKind::Phone`, its icon and its words exist; a zone has no state ("locked", "busy").
- **The operations ignore the zone.** The guard, the reach and the executor read `location.path` alone: a phone's
  `/DCIM/a.jpg` handed to them would act on the Mac's `/DCIM/a.jpg`. So an operation that touches a phone never reaches
  them: it goes to a port of its own ("The operations").
- The executor is local through and through (device and inode, `rustix`, clones, the swap). Its behaviour and its tests
  stay as they are; a second executor, generic over `ZoneFiles`, takes every operation with a side that is not the disk.
- `Capability::PartialWrites` in the code means "leaves no half-written file behind a failed write", and nothing reads
  the capabilities yet. The code's meaning is kept; partial reads and edits are facts of the zone, not a capability.
- Four places read a listed path as the Mac's whatever its zone: loading a selection list, user commands, saving a
  list, and the engine's end of an operation. Plan 03 and plan 04 close them.

### Measured first

Plan 01 needs the user's phones. Each answer and what it changes. The first phone was read and written to on 2026-12-12
over USB 2.0 (480 Mb/s, packets of 512 bytes), so a speed below is the link's as much as the phone's; its Android
version was not looked up. The second phone is measured in 05/03. A number below is that one phone's alone, most of them
of one run.

| Question | Assumed until measured | First phone (2026-12-12) | If not so |
| --- | --- | --- | --- |
| Does macOS's photo service hold the interface at plug-in? | it may (`ptpcamerad`, a program of the user's, matches it) | no: no holder at any plug, the claim taken at the first try in 3 to 10 ms. With Image Capture open the service holds it (busy, 5 tries in 4 s) and is gone within 1 s of a normal quit. Photos and any other photo program: not measured | step 03/04 is closed, "busy" stays as a state (decision 12) |
| Does ending that service free the phone, without rights? | yes, until it is asked for again | not measured: closing the program is enough, so it was not tried | the notice says how to free the phone by hand (decision 5 stands: nothing automatic) |
| Is the interface class 6/1/1 (or vendor) with the text "MTP"? | yes | yes: 6/1/1, "MTP", three endpoints, event packets of 28 bytes | the rule of "Finding a phone" is widened by what is seen, never to every still-image device |
| What do locked and "charging only" look like? | the same: an MTP interface without storages | charging only, and access not allowed yet: an MTP interface without storages; the debugging interface alone was never seen. Screen locked after the access was allowed: everything works. Plugged in with the screen locked: not on USB at all, by the user's account; the probe saw only what came after | the notices are split |
| Is a storage there right after `OpenSession`? | yes | not after a plug: none at first, `StoreAdded` 1 to 11 ms later | a short wait before the state is said ("Phones as zones") |
| What does a phone look like that leaves USB? | `Gone` | `Failed` first, three times, the phone no longer listed a few ms later; each time it left by itself: twice as File transfer was chosen, once as the access was allowed, by the user's account. The cable pulled in the middle of a send, once: the same, `Failed` 2 ms after the last block was taken, then no longer listed | both `Failed` and `Gone` are accepted; the bus's list is asked what a `Failed` means |
| Abilities: rename, move, 64-bit reads, edits, property list | all (Android 10 and later) | all 21 operations offered, and those the probe used work. Rename and move keep the handle. An edit writes at offsets and cuts. A file of 4 GiB and 1 MiB: its size right by the property, its last block read back. Names of 254 and 255 bytes taken; `" * : < > ? \ \|` refused, `0x2002` | the fallbacks of "The abilities" |
| Listing: the property list or one info per object? | one info per object | 1 000 entries: the property lists 0.33 and 0.37 s, one info per entry 1.55 and 1.69 s: 4 to 5 times faster. 219 entries: 0.19 and 0.52 s against 1.33 and 1.73 s. Each list has one element more than the handles: the folder's own entry, the last one | the property lists, which are built (03/03) |
| Are dates kept? | yes from Android 10, no on 8 | **no**: every date sent, with `Z` and without, came back as the moment of writing, by info and by property. After a rename, a move and an edit it was not the one sent either; whether these change it again cannot be told, as all came within a minute | the assumption does not hold: `keeps_dates` is false there; the question says so once it is known, and each file has the report's line "copied without the modification date" |
| Does the cancel request bring the phone back? | yes, within 5 s | yes, in 1.3 s and in the same session, for a read and for a send; the part of the file sent was gone, its handle too | a cancel ends the session and opens a new one |
| MB/s both ways: one 2 GB file, 1 000 files of 100 kB | no number promised | one file of 2 GiB: sent at 41.3; read back at 26.4 in blocks of 1 MiB, 33.2 in blocks of 4 MiB, 40.4 whole in one transaction. 4 GiB and 1 MiB sent at 42.0. 1 000 files of 100 kB: sent at 7.6 (5.6 with the probe's questions around each), read back whole at 9.3; with their folders 1 003 objects deleted in 11 s. Every byte came back as sent | reads go by blocks of 4 MiB; the bar is below |
| Does it work with the screen locked? | not asked | yes, both ways, at the same speed. Locked before the start (the user's word): 1 GiB sent at 40.7 MB/s and read back at 41.1, a folder, a small file, a rename, a move, a listing, the deletes. A screen that locks in the middle of a send: not tried (05/03) | decision 10 asks for both |
| `PHOTO.JPG` sent beside `photo.jpg` | would empty the old one | it does: both handles then give the bytes just sent. A rename and a move onto another case replace the file there as silently. Exactly the same name: a send and a rename are refused, `0x2002`; a move was not tried | the check before a write stays: nothing but it protects the file there |
| What does a cut send leave? | perhaps a part | after the cable was pulled at 80 MB, nothing: the phone's own list of the folder was empty once it was back. One run: nothing is promised from it | a part is named in the report, never looked for (`Leftover::Unknown`) |

**One file, two handles.** After a replacement by another case the folder still lists both entries, and reading either
gives the bytes of the one file there is. Of `basics`, three folders and the probe's own could not be deleted, most
likely the three where this had happened. All sixteen files were counted as deleted and **no delete was refused**: the
phone answered each second handle's delete as done, or did not know the handle any more, and most likely still listed an
entry. Which of the two, and for how long such an entry stays, is **not known**; the probe says it now, for 05/03. That
the delete of one entry takes the bytes of the other was not read back either: it follows from there being one file.
What the app does about it: "Paths and handles".

**The speed bar** (agent's call 5), for a link of USB 2.0, at 80 % of what the probe reached, on the release build: a
file of 2 GB to the phone 33 MB/s (of 41.3), from it 26 (of 33.2, by blocks of 4 MiB); 1 000 files of 100 kB to it 4.5
(of the 5.6 with a question before and after each, as the app asks them), from it 7 (of 9.3, rounded down for the app's
questions, which the probe did not ask there). 05/03 holds the app to it
and measures a faster link, if a phone and a port have one.

**Without the phones** everything but steps 01/02, 01/03 and 05/03 is built and tested on the assumptions above, which
the fake phone can switch off one by one. The plan is not done, and no build that writes to a phone is given to anyone,
before 01/03 has run on both phones.

The probe (`crates/mtp/src/probe.rs` and `probe/`) is two `#[ignore]`d tests, run by hand and never by a hook, as the
measurements of plan 007 are. The reading one changes nothing and prints no serial number and no file name. The writing
one is compiled only in a release profile (a development build never writes outside a sandbox) and asks for a folder the
user made on the phone for it; it makes one new folder inside, works only in that, and removes only the objects it made,
by their handles; it gets a row of its own (`crates/mtp/src/probe/writing.rs`) in the deletion point's allowlist when
step 04/02 bans those calls. The code of both lands in its step even when no phone is at hand or the user gives no
go-ahead: plan 02 extends it; only the runs wait.

### Where the code lives

| Crate                          | What                                                                                                                                                                                                 |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `commander-core`               | `zone_files.rs` (`ZoneFiles` and its types), `joined_zones.rs`, `usb.rs` (the USB ports), `zone_operations.rs`, `local_time.rs`, `ZoneState`, texts, the delete-first question                    |
| `commander-mtp` (`crates/mtp`) | `codes`, `codec`, `container`, `datasets` (pure); `session`; `tree` (paths and handles); `names`, `dates`; `folders` (`FolderSource`); `files` (`ZoneFiles`); `zones` (`PhoneZones`); `usb` (`nusb`) |
| `commander-operations`         | `zone_reach.rs`; `zones/` (`ZoneExecutor`: `plan`, `place`, `copy`, `delete`, `make`, `transfer`, `disk_files`); four functions more in `deletion.rs`                                                |
| `commander-engine`             | the places of an operation, the choice of its port, lists and user commands by zone                                                                                                 |
| `commander-macos`              | in `ffi`: `local_time_to_utc`; `composed` (`NSString`'s canonical composition)                                                                                  |
| `commander-testing`            | `FakePhone`, `FakeUsbBus`, `MemoryZoneFiles`                                                                                                                                                         |
| `commander-sandbox`, e2e       | `[case.phone]`, five steps, `android.toml`                                                                                                                                                          |
| `commander-app`, `app/ui`      | `Host.usb`, `Host.phone_rules`, the composition; the zone tab's mark and notice                                                                                                                           |

**Dependencies and guards.** `commander-mtp` depends on `commander-core`, `nusb` `=0.2.9` (Apache-2.0 OR MIT, no
features), `futures-core` (its hot-plug stream), `thiserror` and `blake3` (both used already). New in `Cargo.lock`:
`nusb`, `io-kit-sys` (MIT OR Apache-2.0) and `mach2` (BSD-2-Clause OR MIT OR Apache-2.0), all inside [rule
7](../../rules.md). Rows: `['commander-mtp', ['commander-core']]` in `TABLE` of `scripts/check-crate-deps.ts` and in the
architecture's crate table; `{ crate = "nusb", wrappers = ["commander-mtp"] }` in `deny.toml` `[bans]`, so no other
crate reaches USB; the scope `mtp` for commits; the three crates in [dependencies](../../dependencies.md). The crate
root has `#![forbid(unsafe_code)]`.

**Signing.** USB needs an entitlement only for an App Sandbox app, which this app is not; taking a device from its
driver needs another one, which is never done. The hardened runtime's page names nothing about USB: checked with the
first signed build, a line in [signing](../../deferred/signing-and-notarization.md).

### The core: zones (`commander-core`)

```rust
// crates/core/src/zone.rs
/// Whether a zone can be used now.
pub enum ZoneState {
    #[default] Ready,
    /// A phone that shows no storage: the access to its files is not allowed yet, or its USB mode is not File transfer.
    /// The two look the same. A locked screen alone is not this: a phone that answers is `Ready`.
    Locked,
    /// A phone that shows only its debugging interface. Not seen on the first phone: charging only, it was `Locked`.
    Charging,
    /// Another program holds the phone.
    Busy,
    /// It stopped answering.
    Silent,
}
impl ZoneState { pub fn refusal(self) -> Option<SourceError>; }          // None for Ready
impl ZoneKind { /// The startup disk and the volumes: paths of the Mac's file system.
    pub fn is_on_disk(self) -> bool; }
pub struct ZoneInfo { /* as today, then: */ pub state: ZoneState, pub parts: Option<ZoneParts> }
pub struct ZoneView { /* as today, then: */ pub parts: Option<ZoneParts>, pub notice: Option<Text> }
/// The halves of the name of one storage of a device; a tab with little room shortens the device's.
pub struct ZoneParts { pub device: String, pub storage: String }

pub trait Zones: Send + Sync {
    // list, source, watch as today, then, both with a default so no adapter of the disk changes:
    /// The files of `zone` for the operations; `None` for a zone on the disk and for one that is gone.
    fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> { None }
}

// crates/core/src/joined_zones.rs; pure, no IO
/// Several `Zones` as one: the lists in order; a key belongs to the first part that lists it.
pub struct JoinedZones { /* Vec<Arc<dyn Zones>> */ }
impl JoinedZones { pub fn new(parts: Vec<Arc<dyn Zones>>) -> Self; }     // implements Zones; `watch` reaches every part

// crates/core/src/source.rs: SourceError gains, each with its code and text
Locked, Charging, Busy, Silent,
/// The zone answers now: its storages are listed as zones of their own.
Answered,
```

`notice` is the refusal's text: the UI words nothing. A part's keys never meet another's: a disk's key is its path, a
phone's starts with `phone:`; plan 028 takes a prefix of its own.

**`ZoneFiles`**, the one write port of every place that is not the disk:

```rust
// crates/core/src/zone_files.rs
/// What makes an item itself, opaque: equal only for the same item within one connection of its zone.
pub struct ItemId(String);
pub struct ZoneItem { pub path: PathBuf, pub kind: EntryKind, pub size: ByteSize, pub modified: Option<Timestamp>,
    pub id: ItemId, /// Asked before it is replaced.
    pub protected: Option<Why>,
    /// The listed names of the other entries of its folder whose names are one with its own by the zone's rule, written
    /// otherwise: perhaps one file with several entries. Empty on the disk.
    pub one_file_with: Vec<OsString>,
    /// The listed names of the other items of its folder with exactly its name on the zone. Empty on the disk.
    pub twins: Vec<OsString>,
    /// Whether it is listed under the name it has on the zone. `true` on the disk.
    pub own_name: bool }
/// How a finished file takes its name.
pub enum Placing {
    /// An atomic swap (the disk).
    Swap,
    /// A rename onto a free name (a phone that renames, a server).
    Rename,
    /// Only by writing under the real name.
    Direct,
}
pub struct ZoneFacts {
    /// Two zones with one value share one connection: bytes are never streamed between them. `None` for the disk.
    pub device: Option<String>,
    pub read_only: bool, pub free: Option<ByteSize>, pub limits: DestinationLimits, pub placing: Placing,
    /// Moves an item between its folders by itself.
    pub moves: bool,
    /// Copies an item within the device (`copy_within`).
    pub copies_within: bool,
    /// `None` until a write was read back.
    pub keeps_dates: Option<bool>,
}
pub struct NewFile { pub size: ByteSize, pub modified: Option<Timestamp> }
/// So many of a file's first bytes prove it; a phone's reader asks for no more first.
pub const FIRST_BYTES: u64 = 64 * 1024;
/// What a failed write left behind; the deletion point removes it, never the adapter.
pub enum Leftover { Nothing, /// Boxed, so the `Result` of a write stays small.
    Item(Box<ZoneItem>), /// The zone went away before it could be asked.
    Unknown }
pub struct WriteFailure { pub error: ZoneError, pub left: Leftover }

pub trait ZoneFiles: Send + Sync {
    fn facts(&self) -> Result<ZoneFacts, ZoneError>;
    /// The item at `path`, asked of the zone now, by the zone's own rule of equal names.
    fn look(&self, path: &Path, cancel: &CancelToken) -> Result<Option<ZoneItem>, ZoneError>;
    fn children(&self, folder: &ZoneItem, cancel: &CancelToken) -> Result<Vec<ZoneItem>, ZoneError>;
    /// The bytes of `item` from its start; a failure inside `read` is an `io::Error` holding the `ZoneError`. A phone
    /// is asked for a byte of an empty file before this answers.
    fn open<'a>(&'a self, item: &ZoneItem, cancel: &'a CancelToken) -> Result<Box<dyn Read + Send + 'a>, ZoneError>;
    /// Writes exactly `new.size` bytes as a new file; `Exists` when the name is taken, nothing sent.
    fn write_new(&self, path: &Path, new: &NewFile, bytes: &mut dyn Read, cancel: &CancelToken,
        written: &mut dyn FnMut(u64)) -> Result<ZoneItem, WriteFailure>;
    fn make_folder(&self, path: &Path) -> Result<ZoneItem, ZoneError>;
    /// Onto a free name of the same folder; never replaces.
    fn rename(&self, item: &ZoneItem, name: &OsStr) -> Result<ZoneItem, ZoneError>;
    /// Into `folder` of the same device under its own name; never replaces.
    fn move_to(&self, item: &ZoneItem, folder: &ZoneItem) -> Result<ZoneItem, ZoneError>;
    /// A file, or a folder found empty right before.
    fn remove(&self, item: &ZoneItem) -> Result<(), ZoneError>;
    /// Whether two items of this zone are at one place: by their ids (the default), or by their whole paths under the
    /// zone's rule of names. Asks nothing (04/02).
    fn same_place(&self, a: &ZoneItem, b: &ZoneItem) -> bool { a.id == b.id }
    /// `path` as a key: two paths have one key when the zone takes them for one name by its rule. Asks nothing (04/06).
    fn path_key(&self, path: &Path) -> String;                           // by default the path's own text
    // With a default that answers `Unsupported`:
    fn swap(&self, new: &ZoneItem, old: &ZoneItem) -> Result<(), ZoneError>;
    /// `item` of another zone of the same `device` (or of this one), copied to the free `path`.
    fn copy_within(&self, item: &ZoneItem, path: &Path, cancel: &CancelToken, written: &mut dyn FnMut(u64))
        -> Result<ZoneItem, WriteFailure>;
    fn set_permissions(&self, item: &ZoneItem, mode: u32) -> Result<(), ZoneError>;   // plans 018 and 028
}
/// At most `limit` bytes of the file `path`, as `ContentSource::read_head` answers.
pub fn zone_head(files: &dyn ZoneFiles, path: &Path, limit: u64, cancel: &CancelToken) -> Result<Head, ContentError>;
```

Every act takes the `ZoneItem` the plan saw; an adapter refuses with `Changed` one whose `id` is of an earlier
connection or whose name, folder, kind or size is no longer the same.

`ZoneError`: `Cancelled`, `Gone`, `Silent`, `Unconfirmed`, `Busy`, `Locked`, `NotFound`, `Changed`, `Exists`,
`NotEmpty`, `NoSpace`, `TooLarge`, `PermissionDenied`, `Unsupported`, `OnlySaid`, `Failed { kind: String }`. An act
whose result nobody knows is `Unconfirmed` (`core.report.unknown`), never `Silent`: `Silent` is a question without an
answer, which changed nothing. `text(&self, name, zone) -> Text` gives the
report's words ("Dictionary keys"), `source(&self) -> SourceError` a listing's.

**For the plans after this one.** 022's volumes are disks: `LocalZones` inside `JoinedZones`, the disk's executor, no
`ZoneFiles`; its `Capability::Write`, its greyed partitions and its "not current" mark are new variants of `Capability`
and `ZoneState`. 028 adds one more part to `JoinedZones` and implements `ZoneFiles`; `ZoneExecutor`, the deletion point
and the engine do not change for it; its rule for loopback servers is a `ZoneRule` ("The reach").

### The core: USB

```rust
// crates/core/src/usb.rs; implemented by `NusbBus` (commander-mtp) and `FakeUsbBus` (commander-testing)
pub struct UsbPhone { pub id: UsbId, pub vendor: u16, pub product: u16, pub serial: Option<String>,
    pub maker: Option<String>, pub model: Option<String>, pub shows: PhoneInterface }   // `Debug` hides the serial
pub enum PhoneInterface { Files { number: u8 }, Debugging }
pub trait UsbBus: Send + Sync {
    /// The phones plugged in now; a list that cannot be read is the last one that was.
    fn phones(&self) -> Vec<UsbPhone>;
    /// Calls `changed` on every plug and unplug and a few times after it, then no more. Started before the first
    /// `phones`.
    fn watch(&self, changed: Box<dyn Fn() + Send + Sync>);
    /// The same few calls again: a phone said that it is gone.
    fn look_again(&self);
    /// Claims the interface, within 5 s (`TimedOut`); never takes it from its holder (`Busy`).
    fn open(&self, phone: UsbId) -> Result<(Box<dyn UsbLink>, Box<dyn UsbEvents>), UsbError>;
}
pub trait UsbLink: Send {
    fn packet(&self) -> usize;
    /// One transfer; an empty one is a zero-length packet. Only the last of a phase may be short.
    fn send(&mut self, bytes: &[u8], limit: Duration) -> Result<(), UsbError>;
    /// Up to `into.len()` bytes (a multiple of the packet), fewer when a short packet came. After `TimedOut` the
    /// transfer is still under way and no byte is lost: the next `receive` of the same length takes it up, and
    /// `clear_halts` drops it. So a long wait is cut in slices.
    fn receive(&mut self, into: &mut [u8], limit: Duration) -> Result<usize, UsbError>;
    /// The still-image class's cancel (0x64) and status (0x67) requests; both pipes' halts cleared.
    fn cancel(&mut self, transaction: u32, limit: Duration) -> Result<(), UsbError>;
    fn status(&mut self, limit: Duration) -> Result<u16, UsbError>;
    fn clear_halts(&mut self) -> Result<(), UsbError>;
}
pub trait UsbEvents: Send { fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, UsbError>; }
pub enum UsbError { Busy, Gone, TimedOut, Stalled, Failed }
```

**Finding a phone.** `Files`: an interface of class 6/1/1, or of a vendor class, with three endpoints (bulk in, bulk
out, interrupt) **and** the interface text "MTP". A still-image interface without that text is a camera or a phone in
photo mode and is left to the system. `Debugging`: no such interface, but Android's debugging one (255/66/1). Anything
else is not a phone to us: it is never opened and never shown. For a text the phone does not have, the library gives
that of its hub: a text its hub says too is not taken for the phone's, so no hub's serial number gets into a key and no
hub's name on a tab.

### The protocol (`commander-mtp`)

```rust
/// A handle of an object; `0` and `0xFFFF_FFFF`, which mean "everything" or "the root", can never be one.
pub(crate) struct Handle(u32);      impl Handle { fn new(raw: u32) -> Option<Self>; }
pub(crate) struct Container { kind: ContainerKind, code: u16, transaction: u32 }
pub(crate) struct Decoder<'a>;      // u8..u64, strings, arrays; every read checks what is left, no count is trusted
pub(crate) struct DeviceInfo; StorageInfo; ObjectInfo;                       // the datasets read and written
pub(crate) enum MtpError { Refused { code: u16 }, Malformed, Cancelled, Link(UsbError), SourceEnded }

pub(crate) struct Session { /* the link behind a turn, the abilities, the epoch */ }
impl Session {
    /// Waits for its turn, the token looked at meanwhile: one transaction at a time, first come first served.
    fn turn<T>(&self, cancel: &CancelToken, work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>)
        -> Result<T, MtpError>;
    /// `None` at once when somebody has the turn or waits for it; `Notice::Idle` is told when it is free.
    fn turn_if_free<T>(&self, stop: &CancelToken, work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>)
        -> Option<Result<T, MtpError>>;
}
pub(crate) enum SessionEnd { Gone, Silent, /// It answers, but did not come back from a cancel.
    Stuck, Closed }
impl Turn<'_> {
    fn ask(&mut self, operation: Op, params: &[u32]) -> Result<[u32; 5], MtpError>;
    fn read(&mut self, operation: Op, params: &[u32], data: &mut dyn FnMut(&[u8]) -> Flow)
        -> Result<[u32; 5], MtpError>;
    fn write(&mut self, operation: Op, params: &[u32], size: u64, data: &mut dyn Read,
        written: &mut dyn FnMut(u64)) -> Result<[u32; 5], MtpError>;
}
```

- **Containers.** Little endian, a 12-byte header; a data phase longer than `u32` has length `0xFFFF_FFFF` and ends with
  a short packet. A phase whose length divides by the packet ends with an empty one, sent and awaited. A header alone in
  the first packet is accepted. A response whose transaction is not the one asked, a count larger than the bytes left
  or a string without its end is `Malformed`: the session ends, the zone is `Silent`.
- **Sizes over 4 GiB.** `ObjectInfo` holds `u32`; `0xFFFF_FFFF` means "ask property `0xDC04`", a `u64`. Sending: the
  info says `0xFFFF_FFFF`, the true size only drives our loop. The free space is compared with the true size before
  anything is sent, as the phone cannot.
- **Reading** goes by `GetPartialObject64`, 64 KiB first, then in blocks of 4 MiB, each a transaction of its own: a
  cancel stops between two blocks, and the other panel's listing gets its turn. On the first phone that is a quarter
  faster than by 1 MiB and a fifth slower than the whole file in one transaction, which would keep the phone to itself.
  Larger blocks are tried in 05/03. A phone may give a block in smaller parts: what is left is asked in the same turn,
  and only a part without a byte means that the file ended. Without it, `GetObject` in one transaction.
- **Writing** goes by `SendObjectInfo` and one `SendObject`: the only way that can keep the date (the first phone keeps
  none). The storage, the parent and the handle answered to `SendObjectInfo` are checked before any byte: `SendObject`
  names no target and goes where the phone says. Other work on that phone waits for its end. A cancel, or a source that
  ends early, sends the class's cancel request, waits for the status to be ready (5 s), then looks what is left, by the
  handle and in the same session. A phone that does not come back is `Stuck`: `commander-phones` opens it once more
  under a new epoch, and the write answers `Leftover::Unknown` at once. Nothing is ever looked for or deleted by name
  after a new session: the report names it. An announcement alone may leave an entry without a file, which has the name;
  on a storage that ignores case it can stand for an old file. So what we began is handed back to be deleted only when
  the phone, asked anew, shows the name, the folder and the first bytes that were sent (04/05), and is deleted by its
  handle only when the names of the folder, read again right before, hold no other entry of that name; else it is left
  and named.
- **What an act's error means.** For a request that changes the phone "not done" is only a refusal by a code that says
  that nothing began (the list is in 02/03), or `Cancelled` before it was sent. A refusal may also mean "in part":
  `0x2012` deleted some of it, `0x2007` took some of it, and so may any refusal of a file whose bytes were begun.
  Anything else is unknown: it is looked up or said, never assumed and never sent again.
- **Epochs.** Each opened session has a number never used again in the run; `ItemId` is `<epoch>:<handle>`. After a
  replug, an unlock or a reset every older item is `Changed`, so a handle that now means another file is never acted on.

**Time limits.**

| What                                                  | Limit                 | Then                                                                     |
| ----------------------------------------------------- | --------------------- | ------------------------------------------------------------------------ |
| Claiming, opening a session, device and storage info  | 5 s                   | `Silent`                                                                 |
| The same of a phone that takes no command             | up to about 20 s in all | brought back once and asked again, then `Silent`; the other phones wait behind it |
| A small question (info, one property)                 | 10 s                  | `Silent`                                                                 |
| The first byte of a folder's handles or property list | 60 s                  | `Silent`; the token is looked at every 250 ms, so a cancel is quick      |
| One transfer of data (512 KiB), either way            | 15 s                  | `Silent`                                                                 |
| A whole question, all its waits together              | its limit above, and its bytes at 128 KiB/s | `Silent`; a block of 4 MiB has 47 s in all         |
| Closing a session                                     | 3 s in all            | the link is dropped                                                      |
| The answer after a send, a delete, a move, a rename   | 60 s                  | `Silent`, the result unknown: looked up after a reconnect, never assumed |
| Waiting for a turn                                    | none, but the token's | `Cancelled`                                                              |

**The hold.** A phone whose events failed is opened anew, which ends its session. That must not happen between two turns
of one piece of work, so whoever needs several holds the session (`crates/mtp/src/zones/hold.rs`), and the reopening
waits until nobody does. A listing holds it for at most 5 000 questions and begins again in the new session when it was
cut; no other listing begins meanwhile. A run of an operation holds it from its first question to its end or its cancel,
without a limit, as no copy can begin again by itself; listings go on beside it (04/02). Late for that time is what the
phone would have told: a card that came or went on its tabs; a name, a size or a new file until its folder is listed
again. A hold keeps nothing alive: a `Stuck` session and a pulled cable end a run at once.

**A phone that left may be said as `Failed`, not `Gone`.** When the first phone left USB by itself (File transfer
chosen, the access allowed) it was `Failed` first each of the three times, and the bus did not list it any more a few ms
later. So it was when the cable was pulled in the middle of a send, once; the code accepts both. So a session that
ends on an error asks the bus whether the phone is still there before its zone is called `Silent`; the same is asked
before a `Failed` is put into words for a panel or a report.

**A phone left in the middle** of a transaction, by a limit that passed or a program that died, may take no command
until it is told to cancel (by the sources of such phones, not measured). So one cancel request, 250 ms, goes before a
link is dropped there, and an opening without an answer brings the phone back once and asks again. The price: a phone
that is really silent is said so only after up to about 20 s, where it was 5, and `commander-phones` opens no other
phone meanwhile.

`Silent` closes the session. Nothing retries by itself, but the one opening after `Stuck`, and one for each plug when
the phone's events failed: the user's next open of the zone tries again.

**Threads and locks.** `commander-phones` (one) takes the bus's changes, opens sessions, and reads storages; it is the
only thread that changes the list, but for a storage's space, which the thread of a listing of its root stores. It asks
by `turn_if_free`, so a long send never keeps it from hearing a plug. `commander-phone-events` (one per phone) waits on
the interrupt pipe, 1 s at a time so it can end. `commander-usb` (one, the real bus's) waits for the hot plug;
`commander-phone-read` lives as long as a reader on a phone without the partial read. A panic in any of them is caught
and ends no more than its own phone's session or read. Transactions run on the caller's thread (the engine's listing,
sizing and operation workers), never on the UI's. Four locks, never two at once but in this order: the session's turn,
the tree, the list, the hold, which is a leaf. A `PhoneFiles` has three small ones of its own (its session, the names it
read, what it announced), held for a moment, with no other taken in them and nothing asked. `Zones::list`, `source` and
`files` take only the list's lock and never wait for a phone; the engine's watcher is called with no lock held. Dropping
`PhoneZones` stops both kinds of thread, closing the sessions. A copy between two phones reads the one inside the
other's turn: safe while one operation runs at a time; plan [027](../027-background-copy/00-design.md), which runs
three, must refuse a second copy between the same two phones.

### Phones as zones

```rust
// crates/mtp/src/zones.rs
pub struct PhoneZones;      // implements Zones
impl PhoneZones { pub fn new(bus: Arc<dyn UsbBus>, host: HostRules) -> Self; }
/// What the crate needs of the Mac, injected: no `unsafe` and no clock here.
pub struct HostRules {
    /// A name in its composed form (NFC).
    pub composed: fn(&str) -> String,
    /// Local time of this Mac as a moment; `None` when there is no such time.
    pub utc_of: fn(LocalTime) -> Option<Timestamp>,
    /// Waits for a phone's event for at most the limit: `UsbEvents::next`; a test's takes what is there and never
    /// waits.
    pub wait_event: fn(&mut dyn UsbEvents, Duration) -> Result<Option<Vec<u8>>, UsbError>,
}
```

- **What is read unasked.** On a plug the session is opened and the phone's name, its abilities and its storages' names
  and sizes are read, as for a mounted disk. No folder and no file is read before the user opens the zone.
- **The zones.** A ready phone is one zone per storage, named "<phone> — <storage>", root `/`, its space from the
  storage's info. A phone that is not ready is one zone "<phone>" with its `ZoneState`. Two phones of one name get
  "(2)".
- **The storages may come late.** When a session just opened has none, the phone is given 500 ms, ended by the first
  storage that comes, before it is called `Locked`: after a plug `StoreAdded` came 1 to 11 ms after `OpenSession`. The
  wait is injected, so no test waits it out.
- **Not ready to ready.** A storage event reads the storages again, in the same session. Choosing File transfer made the
  phone leave USB, and allowing the access too (seen twice, by the user's account): then its zone goes, and its storages
  come when it is back, as for a replug. Both ways are built. Nobody is told an error, and an open under way ends in the
  words the zone had, not as "gone".
- **The screen is not looked at.** A phone is `Locked` only when it was asked for its storages and gave none; a refusal
  of one question never takes the storages of a ready phone away, and a session goes on with the screen locked. Should a
  phone take its storages away when its screen locks (the first did not), that is found by 05/03 and asked to the user.
- **Opening a zone that is not ready** tries once: the answer is its refusal, or `Answered` when the storages came.
- **The space** is read again after each act that wrote and when the root is listed.

**Paths and handles** (`tree.rs`). Per storage, a folder's handle holds its children: name, handle, kind, size, date.
A folder is filled when listed; events drop what they name, and since they come late and out of order they are never
trusted for a check: every `look` before an act asks `GetObjectHandles` of the folder again and the info of the item
itself. A path not walked yet is walked from the root. The trees belong to one session and go with it, so no handle of
an earlier one is ever looked up, though the zones stay the same. The parent `0xFFFF_FFFF` is the root for handles and
sends, `0` for moves; `0` is never asked as a parent of handles (it means the whole storage).

**Four rules of every act that changes a phone** (from the review of the writing probe):

1. An object is deleted without being listed first only when both what we know of it and the phone's answer right before
   say that it is a file. A folder is listed; when the two disagree, nothing is sent (`Changed`).
2. A handle list whose count and bytes disagree is `Malformed`, never empty (`datasets::object_handles`, the one
   reader). Emptiness is judged by every number in it, also one that can be no handle.
3. The storage, the parent and the handle answered to `SendObjectInfo` are checked before `SendObject`: the ones asked
   for, and a handle not listed before.
4. The folder written or moved into is looked at right before, in the same turn: the same handle, name, parent, a
   folder.

**The names of a folder are read again before a write.** That no name there is the target's by the phone's rule is all
that protects another case of it: the phone replaces it in silence. The tree as it was before a run is never trusted for
this. The first look into a folder in a run reads **every** name there from the phone: the property list of the names,
one request (not at the root, as it answers there for all storages, nor without the ability), else one info per handle;
no handle is asked twice within one reading. A new reading asks every one again: when the session is another (a new
epoch), when the handle list is no longer the one of the last reading and our own acts since, or when an event named the
folder or anything in it; on a phone that nobody hears (its events failed, or it does not offer `0x4007`) at every
question about the folder an act lands in, so before each act. An event that comes while the names are read has what it
named asked again, until none comes; after 8 rounds nothing is sent (`Changed`). Else between two acts the handle list
alone is asked. What remains: a program on the phone that renames a file, its handle staying, between two acts or while
a question is open, its event late: that file can be replaced by ours. Whether a phone keeps the handle then is not
measured. The safety page says it.

**Two entries of one file.** A program that sent, renamed or moved onto another case of a name leaves two entries for
one file. Our own acts never do, by the check above. Found so, both are listed, as the phone says, and an exact name in
`look` finds its own entry. What is done to one is most likely done to the others, so each `ZoneItem` carries the
others' names (`one_file_with`), and one rule holds everywhere:

- **It is never replaced**, nor renamed to make room: such an answer, also one for all, skips the item with the line
  `core.report.skipped.one-file`, before the first act: nothing is deleted, renamed or sent. Keep both stays. The same
  for an item with a twin, another one of exactly its name (`core.report.skipped.twin`): with the one gone the other
  would stand in the way of the new one.
- **Deleted or moved alone**, an other, or a twin, not among the items that are done: the question has the note
  `core.question.one-file`. A true file system holds two entries of exactly one name only as one file. **Moved or
  renamed alone**, the report has the line `core.report.one-file-taken`: with the move's confirmation off nobody saw the
  note, and the setting is respected.

- **Two entries of one folder** make one file two paths (`Camera/x`, `camera/x`). So two sides of one zone are compared
  by their whole paths under the zone's rule of names, besides the ids (`ZoneFiles::same_place`): the same folder and a
  folder into itself are refused however they are written.

**A folder that does not stand alone gets nothing** (the controller's rulings, 04/06 and 04/10). Where another entry
beside a folder may be the same folder, a name that only the other one lists looks free, and the phone replaces it in
silence.

- **Nothing is written into a folder that has a double, or lies under one**, by any operation and route: refused before
  the question (`stands_apart`, `core.operation.refused.doubled-folder`), and asked once more after the last answer,
  before the first act (`folder_again`). Items may leave such a folder. One limit: a double of a source's own folder
  that comes while the name of a new folder is asked may leave that folder empty; no file is at risk.
- **Nothing is merged into one**, nor into a folder listed under a number: the incoming folder is left out with its
  line.
- **An emptied folder with a double is kept** (`core.report.kept.one-folder`): what is listed in the other alone would
  go.
- **An item listed under a name that is not its own** is never replaced, put aside nor deleted first.

**A name in doubt is shut** (`zones/shut.rs`): both names of a rename or a move that was sent and not proved are taken
by nothing for the rest of the run, with all below them, by `path_key`.

What the phone then says of the other entry is not known: one that answers no more is `NotFound`; one it still lists is
shown again, and keeps its folder from being deleted.

**What is read before something goes.** An entry can be listed, with its size and date, when its file is gone, and the
phone may call a rename or a move done that changed its list alone. So no info proves a file. A file's first bytes are
read (64 KiB, or all of it), and an empty file is asked for a byte:

- the source, before anything at its target is deleted, renamed or moved away, and before every move within the phone,
  also onto a free name; a copy has read it whole by then, or keeps that reader;
- the old one that is renamed to make room, before and after, before anything takes its name;
- the new one in its place, before the old one is removed, before a moved source is removed, and before the folder of a
  merge within the phone is;
- every item renamed, or moved within the phone, also onto a free name, before it is called done: the next act, the
  user's too, takes the list at its word.

Where the bytes are not the ones they were, nothing is removed, no name is given away, the item is not counted, and no
Retry is offered. So an entry without its file, or a rename that only the list knows, does not cost the last copy of a
file, but for two cases the protocol leaves open: an entry without its file that says 0 bytes and whose read is called
done looks like an empty file, and can replace another as one; and on a phone that cannot rename, a program there that
deletes the source between that read and the move or the copy within the phone, when the old one was deleted to make
room. The safety page says both.

**Names** (`names.rs`):

| The phone's name                                    | What the panel lists                                                                                             |
| --------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| one plain name                                      | itself                                                                                                           |
| two objects of one name in a folder (MTP allows it) | the lower handle keeps the name, the others are numbered as Keep both numbers, and a number stays with its handle for the session; each path leads to its own handle |
| empty, `.`, `..`, with `/` or NUL                   | `Object <handle>`: a phone never names a path on the Mac                                                         |
| not valid UTF-16                                    | with `U+FFFD`; every act goes by the handle                                                                      |

Two names are equal on a phone (`same_name`, the one rule) when they are the same after this: the characters that are
not seen (Unicode's `Default_Ignorable_Code_Point`: joiners, variation selectors, the soft hyphen) are dropped, then the
name is composed, lower-cased, composed, upper-cased, lower-cased and composed. That folds `ẞ`, `ß` and `ss` into one,
and a letter with its accents in any form and case. Shared storage ignores case, and Linux's case folding the characters
not seen; Android's own check does not, and a send or a rename onto another case of a name would empty or replace
the file there. A pair wrongly held for one only asks; a pair missed loses a file. On the first
phone's disk only plain case was measured. `DestinationLimits` of a phone: 254 UTF-8 bytes, the Windows
characters refused, case ignored.

**Dates** (`dates.rs`). Sent as UTC with `Z`. Read without a zone: the phone's local time, taken as this Mac's. After a
write the date comes back with the new object's info: equal within 2 s, or off by whole quarter-hours up to 14 h (the
phone is in another time zone), counts as kept; anything else sets `keeps_dates = Some(false)`, and each such file is a
`KeptPartly` line. **Every file is compared**, not the first alone, and `false` stays for the session: on a phone that
says the moment of writing, as the first one does, a file changed just now looks kept by chance. The first phone keeps
no date, so there the question of a second copy in a session says so, and the first copy's report does.

**The listing.** `GetObjectHandles`, then one `GetObjectInfo` per unknown handle, in pages of 64, the token looked at
between objects; for a folder that is not the root and has 200 unknown handles or more, the property lists of name,
size, format and date (one request each, depth 1), 4 to 5 times faster on the first phone's 1 000 entries. Each list
has one element more than there are handles, the folder's own entry (the last one there): it is dropped by its handle,
never by its place; a handle missing from one list is asked by its info. A folder's size is 0.

**The abilities**, from `GetDeviceInfo`, and what happens without each:

| Operation                               | Used for                | Without it                                                                              |
| --------------------------------------- | ----------------------- | --------------------------------------------------------------------------------------- |
| `SetObjectPropValue` on the file name   | rename, temporary names | `Placing::Direct`; a rename is refused before its question                              |
| `MoveObject`                            | a move within the phone | `copy_within`, checked, then the source removed                                         |
| `GetPartialObject64`                    | reading by blocks       | `GetObject` whole                                                                       |
| the edit group and `GetPartialObject64` | `copy_within`           | refused, saying to copy to the Mac first                                                |
| `GetObjectPropValue`                    | sizes over 4 GiB        | such a file is listed with the size unknown to us as 4 GiB, and a copy of it is refused |
| `SendObject`, `DeleteObject`            | every write             | the zone is read only (so is a storage that says so)                                    |

`FolderSource::capabilities` is derived from the same facts: `Rename` and `PartialWrites` (no half file stays under a
real name) with `Placing::Rename`, `KeepsDates` once seen, never `Trash`.

### The operations (`commander-operations`)

```rust
// crates/core/src/zone_operations.rs
pub struct ZonePlace { pub key: ZoneKey, pub kind: ZoneKind, pub name: String }
/// The zones an operation names, resolved by the engine under its lock when the operation is accepted.
pub struct ZonePlaces(BTreeMap<ZoneId, ZonePlace>);
impl ZonePlaces { /// `false` when there is no zone: nothing known is never taken for the Mac.
    pub fn all_on_disk(&self) -> bool; pub fn get(&self, zone: ZoneId) -> Option<&ZonePlace>; }
/// Runs the operations that touch a zone that is not on the disk.
pub trait ZoneOperations: Send + Sync {
    fn run(&self, operation: &Operation, places: &ZonePlaces, cancel: &CancelToken, progress: &mut dyn ProgressSink,
        questions: &dyn Questions) -> Result<OperationReport, OperationError>;
}
```

The engine alone chooses, in one function: `places.all_on_disk()` → `Ports.operations`, unchanged; else
`Ports.zone_operations`. A zone it cannot resolve refuses the run. No behaviour and no test of the disk changes: of its
port, guard, reach and executor only the visibility of ten things changes, to `pub(crate)`, so that `DiskFiles` uses
the same rules and not a copy of them: the modules `conflict`, `walk`, `temp_name` and `verify` of the executor,
`protection_of`, `clear_lock`, `restore_flags`, `transfer::case_of`, `verify::hash` and `reach::plain` (as built, the
module `conflict` stays private and `executor.rs` hands out its three functions instead).

`ZoneExecutor::new(reach: ZoneReach, zones: Arc<dyn Zones>, disk: DiskPorts)` gives each side a `ZoneFiles`: the zone's
own, or `DiskFiles` for a side on the disk. `DiskFiles` admits every path by the disk's `Reach` right before its act and
is built on what exists (`look`, `rename_new`, `swap`, `remove`, `protection_of`, `clear_lock`): an exclusive create,
a full sync before a file counts as written (a plain one only where the volume has no full one), the source's date set.

**The reach.**

```rust
// crates/operations/src/zone_reach.rs
pub struct ZoneReach { disk: Reach, zones: ZoneRule }
pub enum ZoneRule {
    /// No zone off the disk may be changed; reading it is allowed.
    ReadOnly,
    /// Only the zones the closure names: the tests' own phone.
    Only(Arc<dyn Fn(&ZoneKey) -> bool + Send + Sync>),
    #[cfg(not(debug_assertions))]
    All,
}
/// A zone and an item (or a new path) admitted for one act.
pub(crate) struct ZoneAdmitted;
```

| Mode    | The Mac's side                | The phone's side                                                   |
| ------- | ----------------------------- | ------------------------------------------------------------------ |
| release | `Reach::RealDisk`             | `All`                                                              |
| sandbox | strictly inside its `home`    | `ReadOnly` for a real phone, `Only` for the case runner's fake one |
| dry run | checked, logged, nothing done | checked as a plain path, logged by the zone's name, not asked      |

So a development build browses a real phone and copies from it into the sandbox's `home`, and can never change it.
`Host.usb` is `Usb::Real(bus)` or `Usb::Simulated(bus)`, and only `Simulated` gives `Only`; no variable or setting does.

**The deletion point.** `deletion.rs` stays the only file that removes or renames, with four functions more:
`remove_in_zone`, `rename_in_zone`, `move_in_zone`, `swap_in_zone`, each on `ZoneAdmitted`. `clippy.toml` bans
`commander_core::ZoneFiles::{remove, rename, move_to, swap}` everywhere else, and inside `commander-mtp` the three calls
that send `DeleteObject`, the file name and `MoveObject`; the allowlist of `scripts/check-crate-deps.ts` gives
`deletion.rs` eight, `crates/mtp/src/files.rs` three, the probe's `writing.rs` three and the tests' own way,
`crates/testing/src/zone_acts.rs`, four. The five requests that make an object or write into one are banned in the same
way (04/05, 04/10): `files/writing.rs` has two of them, `files/within.rs` three. Steps 04/01 and 04/02 prove each ban
with a call the lint must refuse; the script checks what a lint cannot see, a request that changes a phone
(`Op::changes`) handed to a turn outside `crates/mtp/src/acts.rs`.

**Planning and asking** (`zones/plan.rs`). As the disk's: the sources walked through `children`, names and sizes against
the limits, what is there by `look`, the case clashes, the space, then `transfer_question`. New notes: the destination
zone's name, since `/DCIM` alone says too little; and one on what is kept (not a line per file): from the Mac, that
only the name and the content are, with no word of the dates while nothing is known of them; once the zone was seen to
drop dates, that instead, whatever the source. A typed path belongs to the destination's zone.
Into itself and same folder are judged by the zone's `same_place`. Before the question the run is refused for: a
read-only zone, a rename the zone lacks, a copy within a device without `copy_within`, a delete to the Trash, a
destination that has a double or lies under one.

**A new file** (`zones/place.rs`), `R` for `Placing::Rename`, `D` for `Direct`:

1. `R`: written as `.<name>.ccpart-<run>-<n>`. `D`: under its real name.
2. Checked: the size read back from the zone (by the property over 4 GiB); with verify, both sides' BLAKE3, the copy
   read back over the cable (it may come from the phone's memory, which the docs say).
3. `R`: `look` for the name again, then the rename; a name taken meanwhile is asked as a conflict.
4. A failure or a cancel hands `Leftover` to the deletion point; what could not be removed is a report line.

**A replacement.** The old item is never touched before the new one is written and checked, where the zone allows it:

| Placing  | Steps                                                                                                                                                                                                                          |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `Swap`   | as the disk's today                                                                                                                                                                                                            |
| `Rename` | new written and checked under its temporary name → the old still the one answered about, its first bytes read → old renamed to `.<name>.ccold-<run>-<n>` and read there → new renamed to the name and read there → old removed. A refused second rename gives the old its name back |
| `Direct` | impossible: the name must be freed first. A question of its own asks (below); only its "Delete the old one" does it: the old removed, the new written, checked                                                                 |

`delete_first_question(&ConflictPair, zone, for_all)`: "“{name}” has to be deleted first"; its body is
`QuestionBody::Conflict`, so the window shows both items; answers Delete the old one (`Replace`, danger), Keep both,
Skip (the default), Cancel, with "for all". It comes after a Replace, never instead of the conflict's question, and is
in `ALWAYS_ASKED`: no setting skips it. "For all" in the conflict's question never answers this one; each has its own.
The source is not removed by a copy, so the message says where the only copy is if the cable is pulled then. On such a
zone Rename the existing is not offered (`RunPolicies::conflict_without`). Resume is never offered across zones:
appending loses the phone's date, and a prefix check would read the whole file twice.

**Moves and deletes.**

- Across devices: copy, check, the copy opened in its place and its first bytes compared, `look` at the source (same id,
  size, date), remove it. A copy on the Mac is synced to the disk first. A folder goes last, only when everything in it
  went and it is empty.
- Within a phone: `look` for the name in the target folder (Android would replace another case silently), then
  `move_to`; two folders merge item by item. An item listed under a name that is not its own on the phone (the second of
  two equal names) is given its listed name first, as `MoveObject` would land it under the other. Between two storages
  of one phone always copy, check, remove: `MoveObject` would do it unseen, without progress or check. `copy_within`
  makes an empty object and relays blocks through the Mac (`GetPartialObject64`, then `SendPartialObject`), with
  progress and a cancel; the copy's date is lost, and said.
- Delete: permanent only, with its usual question, and the note of two entries of one file ("Paths and handles"), which
  a move's question has too; the walked entries removed one by one, children first. **A folder's `DeleteObject` deletes
  everything in it**, so its children are asked right before and anything found keeps the folder
  (`core.report.kept.new-items`). Something an app on the phone adds in that instant is lost with it: the protocol has
  no "only if empty". Said in the deletion safety page.
- To the Trash: refused before any question, saying that Delete (permanent) is the way. No question turns one into the
  other.

**What can go wrong, and what is left:**

| When                                               | On the phone                                   | Said                                                        |
| -------------------------------------------------- | ---------------------------------------------- | ----------------------------------------------------------- |
| Cancel or failure while sending                    | nothing: the leftover removed                  | the item's line                                             |
| Unplugged while sending                            | perhaps the temporary file; no real name (`R`) | `core.report.left-unfinished`, naming it                    |
| Unplugged between the two renames of a replacement | both files whole, under their hidden names     | `core.report.kept.replaced` and `one-of-two`, naming both   |
| Unplugged while sending on a `Direct` phone        | perhaps a half file under the real name        | the same line, naming it                                    |
| Unplugged after the answer of a move's copy        | both the source and the copy                   | the item is not counted as moved                            |
| Unplugged while copying to the Mac                 | untouched                                      | the Mac's temporary file removed through the deletion point |
| An answer that never came (rename, delete)         | unknown                                        | a rename: `core.report.one-of-two`; a delete: `unknown`     |
| The handle means something else after a replug     | untouched                                      | `core.report.skipped.changed`                               |
| The phone full, or the file too large for it       | nothing                                        | `no-space`, `too-large`; the run goes on                    |

A run whose zone went away ends `Failed` with the engine's `OPERATION_ZONE_GONE` and these lines. Nothing is cleaned up
by itself after a replug.

### The engine

- `Launch` carries the `ZonePlaces` of `operation.locations()`, taken in `request` under the lock; `run` chooses the
  port.
- `end`: `written_to` is matched with the panels in the destination's zone, `done` in the sources' zone; two zones on
  the disk count as one, as their paths do.
- `lists::load`: a zone on the disk through `ports.content`, another through `zone_head` of its `ZoneFiles`. While a
  list off the disk is read the panel's status says so. A result that comes while the panel is listed anew waits for the
  end of that: applied when the folder is the same, else said in the notice line. A read that panics says "unreadable".
- User commands: refused `CommandError::NotOnDisk` (`not-on-disk`) when the active panel's zone is not on the disk, or
  when the command uses `OtherFolder` or `OtherCursorPath` and the other panel's is not. Nothing is started. A program
  never gets a phone's path, in an argument or in a variable: the variable of the other panel's folder is left unset
  when that panel is off the disk.
- Only a panel that **shows** a zone that went away goes home. A pending open of one runs on and ends as a failed open
  in its source's words (`Gone` if it listed all the same), and the panel keeps its folder; else a phone that answers
  would throw the panel home.
- A walk (sizes, counts, the breakdown) ends when its source is lost, not its folder alone: each further folder would be
  a new try to open the phone. An open breakdown ends with its zone.
- The end of a run, or of a program, never drops the folder the user is opening; the folder shown is listed again only
  if that open fails. The end of a program lists no panel off the disk.
- `Ports` gains `zone_operations`; the tests' fixtures pass `NoZoneOperations` (it refuses every run).

### What each feature does on a phone

| Feature                          | On a phone zone                                                                                                           |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| Browsing, sorting, masks         | as on the disk. By date: the phone's dates as local time; by size: sizes over 4 GiB are right                             |
| Folder sizes, counts, breakdown  | work through `FolderSource`, one listing per folder, slower; cancellable; between folders other work gets its turn        |
| Compare the panels               | by name, size and date as listed; a phone that drops dates, or is in another time zone, differs by date: said in the docs |
| Copy, move, with verify          | both ways and between two phones; Resume not offered                                                                      |
| New folder, new file             | yes; a new file is an empty object                                                                                        |
| Rename, copy under a new name    | a rename when the phone can; a copy by `copy_within`                                                                      |
| Move to a new folder             | yes, by `move_to` or `copy_within`                                                                                        |
| Trash                            | refused; permanent delete is the separate choice                                                                          |
| Save and load a selection        | the list is written by `ZoneExecutor` (`WriteText`) and read by `zone_head`; its paths are the phone's                    |
| User commands                    | refused: a program would take the path for one of the Mac's                                                               |
| Free space                       | the storage's, read again after each write                                                                                |
| Locks, permissions, tags, owners | a phone has none; the question's note says they are not kept                                                              |
| Links on the Mac                 | refused with `core.report.refused.link`: a phone has none, and the target is never copied instead                         |
| The viewer (plan 013)            | reads through `ZoneFiles::open`                                                                                           |

### The IPC and the UI

- `ZoneView` gains `notice: Text | null` and `parts: ZoneParts | null`; the bindings are generated again.
- `useZoneTabs`: `ZoneTabModel` gains `notice: null | string`. Both kits mark a zone with a notice by an exclamation
  mark beside its name, a glyph of our own in a semantic colour, never by colour alone. The notice shows on hover and on
  keyboard focus, and is the tab's accessible description. Opening such a zone sends `open_zone`; the panel keeps its
  folder and the notice line says the refusal, as for any open that fails. No logic in the UI. The kits gain an icon for
  a phone, until now drawn as a volume.

### Privacy

- **The serial number** stays in memory. `ZoneKey` is `phone:<16 hex digits>:<storage>`, the digits from
  `blake3::derive_key` over the vendor and the serial (not the product, which a phone changes with its USB mode): plans
  that store a panel's folder (010, 011) store that, and it finds the phone again. It is a fingerprint, not a secret:
  whoever has the phone can compute it. Two phones with one key (a maker that repeats serials, also on two models) get
  `#2` for the session. **A phone without a serial number of its own** (none, or only its hub's) gets a key for this
  plug alone, of a random number of the run and the plug: no stored folder and no kept panel can open on another phone
  by it. `UsbPhone`'s `Debug` prints `[serial]`; no error, event, view, log or golden holds one (a canary test, as for
  secrets).
- The dry run's log names a phone by its shown name, and its paths, as the Mac's.
- The recorded fixtures have names, serials and dates replaced before they are committed, checked by hand.
- USB is not the network; [privacy](../../restrictions/privacy.md) gains "Phones": what is read at a plug, what is kept.

### Dictionary keys

| Key                                      | English                                                                                                                                                    |
| ---------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `core.source.locked`                     | Unlock the phone and allow access to its files, or choose File transfer in its USB notification.                                                                                         |
| `core.source.charging`                   | The phone is only charging. Choose File transfer in its USB notification.                                                                                  |
| `core.source.busy`                       | Another program is using the phone. Close Image Capture or Photos, then open this place again.                                                                                                                        |
| `core.source.silent`                     | The phone stopped answering. Unplug it and plug it in again.                                                                                               |
| `core.source.answered`                   | The phone answers now. Choose its storage above.                                                                                                           |
| `core.panel.list.reading`                | Reading the list...                                                                                                                                        |
| `core.panel.list.not-applied`            | The list was not used: its panel does not show the same folder any more.                                                                                   |
| `core.error.not-on-disk`                 | A program cannot open files on {zone}. Copy them to the Mac first.                                                                                         |
| `core.operation.refused.development`     | A development build does not change {zone}; nothing was done.                                                                                              |
| `core.operation.stopped`                 | Stopped: {path} may not be changed any more.                                                                                                               |
| `core.operation.refused.no-trash`        | {zone} has no Trash; nothing was done. Delete permanently is a separate command.                                                                           |
| `core.operation.refused.no-rename`       | {zone} cannot rename; nothing was done.                                                                                                                    |
| `core.operation.refused.no-copy-within`  | {zone} cannot copy within itself; nothing was done. Copy to the Mac first.                                                                                 |
| `core.operation.refused.doubled-folder` | “{name}” and “{other}” may be one folder on {zone}, so nothing is written there: a file that only “{other}” lists could be replaced unseen. Rename or join them on the phone itself first. |
| `core.operation.refused.read-only-zone`  | {zone} is read only; nothing was done.                                                                                                                     |
| `core.question.transfer.zone`            | To {zone}.                                                                                                                                                 |
| `core.question.transfer.only-content`    | {zone} keeps the name and the content, not tags, permissions or other marks.                                                                               |
| `core.question.transfer.no-dates`        | {zone} keeps the name and the content of files, not their dates or other marks.                                                                            |
| `core.question.transfer.keep-both-no-dates` | {zone} cannot rename: an item that you keep beside another is copied there, without its date. |
| `core.question.one-file-more`            | “{name}” and “{other}” may be one file on {zone}: moving one may take both. So it is with {count} more items. (one: item) |
| `core.question.one-file`                 | “{name}” and “{other}” may be one file on {zone}: deleting or moving one may take both.                                                                    |
| `core.operation.rename-not-sure`         | It could not be checked whether “{name}” was renamed.                                                                                                      |
| `core.outcome.rename.done-nothing`       | Nothing was renamed.                                                                                                                                       |
| `core.report.failed.list-not-sure`       | It is not certain that the list “{name}” was saved: what is on {zone} changed while it was written.                                                        |
| `core.report.one-file-taken`             | “{name}” may have been one file with “{other}” on {zone}: look at “{other}” there.                                                                         |
| `core.report.skipped.twin`               | “{name}” was not replaced: {zone} has another item of exactly that name, listed as “{other}”.                                                              |
| `core.report.skipped.not-its-name`       | “{name}” was not replaced: it is only listed so, and has another name on {zone}.                                                                           |
| `core.report.skipped.not-its-name-folder`| Nothing was put into “{name}”: it is only listed so, and has another name on {zone}.                                                                       |
| `core.report.skipped.one-folder`         | “{name}” was left as it is: on {zone} it may be one folder with “{other}”. |
| `core.report.kept.one-folder`            | “{name}” was kept: on {zone} it may be one folder with “{other}”. |
| `core.report.kept.source-stopped`        | “{name}” was copied, and the original was kept: the move ended before it was to go. |
| `core.report.kept.new-items`             | “{name}” was kept: it is not empty. Something may have been added to it after you confirmed. (changed, the disk's too) |
| `core.report.kept.source-not-removed`    | “{name}” was copied, but the original was kept: {why}. |
| `core.report.kept.folder-not-removed`    | “{name}” was kept: {why}. |
| `core.report.why.permission-denied`      | permission denied |
| `core.report.why.unsupported`            | {zone} cannot remove it |
| `core.report.why.silent`                 | {zone} stopped answering |
| `core.report.why.gone`                   | the phone or the server went away |
| `core.report.why.failed`                 | the removal failed ({kind}) |
| `core.report.why.not-settled`            | it is not certain that the copy is on the disk for good |
| `core.outcome.copy-as.done-nothing`      | Nothing was copied. |
| `core.outcome.copy-as.done-partly`       | The copy under a new name is not complete. |
| `core.report.not-looked-again`           | “{name}” on {zone} could not be listed again after the delete. Look whether the items are gone. |
| `core.report.skipped.one-file`           | “{name}” was not replaced: on {zone} it may be one file with “{other}”.                                                                                    |
| `core.question.delete-first.title`       | “{name}” has to be deleted first                                                                                                                           |
| `core.question.delete-first.message`     | {zone} cannot rename, so the old “{name}” is deleted before the new one is written. If the copy stops, the only copy left is the one you are copying from. |
| `core.answer.delete-first.label`, `.key` | Delete the old one, D                                                                                                                                      |
| `core.report.failed.still-listed`        | “{name}” was not written: {zone} still lists the old one after its delete.                                                                                 |
| `core.report.deleted-first`              | The old “{name}” was deleted and the new one was not written.                                                                                              |
| `core.report.deleted-first.unknown`      | The old “{name}” was deleted, and it is not known whether the new one was written.                                                                         |
| `core.report.failed.gone`                | “{name}” was not finished: the phone or the server went away.                                                                                              |
| `core.report.failed.silent`              | “{name}” was not finished: {zone} stopped answering.                                                                                                       |
| `core.report.failed.too-large`           | “{name}” is larger than {zone} takes.                                                                                                                      |
| `core.report.failed.unsupported`         | “{name}”: {zone} cannot do that.                                                                                                                           |
| `core.report.left-unfinished`            | A part of “{name}” may be left on {zone} as “{left}”.                                                                                                      |
| `core.report.left-replacing`             | “{name}” was not replaced on {zone}: the old one is “{old}”, the new one “{new}”.                                                                          |
| `core.report.one-of-two`                 | “{name}” may be on {zone} as “{one}” or as “{other}”: look at both there.                                                                                  |
| `core.report.unknown`                    | {zone} did not say whether “{name}” was done. Look at it again.                                                                                            |
| `core.report.refused.link`               | “{name}” is a link, which {zone} cannot keep.                                                                                                              |
| `core.report.failed.left-unlocked`       | “{name}” was not replaced, but its lock was taken off and could not be set back.                                                                           |
| `core.report.kept.renamed`               | “{name}” was renamed to make room and is now at {kept}; the copy did not take its place.                                                                   |

The other errors use the report's and the limits' keys that exist. The refusal to the user about a read-only disk stays.

### Test doubles and fixtures

- **`FakeUsbBus` and `FakePhone`** (`commander-testing`) speak the wire, not our client's types: a small encoder of its
  own, so a mistake in ours is not repeated in the double. `FakePhone::new(name)`, `.with_storage(name, free, total,
  nodes)`, `.without(Ability)`, `.dropping_dates()`, `.in_time_zone(minutes)`, `.ignoring_case()` (it empties or
  replaces another case as the first phone did, the old handle still listed), `.with_second_entry(path, name)`,
  `.like_the_first()` (all that the first phone was seen to do), `.showing_storages_late()`, `.leaving_as_failed()`,
  `.with_twin(path)`, `.with_raw_name(path, name)`, `.splitting_headers()`, `.locked()`, `.charging()`. The bus: `plug`,
  `unplug`, `unlock`, `allow_access` (it leaves and comes back with its storages, one of the two ways), `hold` (busy),
  `replug`. Every plug after the first, however the phone left, moves its handles on by one, so an old handle means
  another file.
- **Failures on cue**: `fail(Fault)` with `UnplugAfter { operation, bytes }`, `Silent { operation }`, `Refuse {
  operation, code }`, `Malformed { operation }`, `TrailingBytes { operation }`, `PutsElsewhere { .. }`, `Ends {
  operation, bytes }`, `KeepsPartial`, `NoCancel`. `calls()` lists the operations with their handles, so a test asserts
  the order: no `DeleteObject` of the old item before the new one's size was read.
- **`MemoryZoneFiles`**: a `ZoneFiles` in memory, its reading half from 03/01, for the executor's tests, with each
  `Placing`, `failing(act, ZoneError)` and `adding_before(path, node)` (an app on the phone, between the check and the
  act). Plan 028 reuses it.
- **`fixtures/mtp/*.hex`**: containers and datasets as text with a comment each: written from the specification, and
  from plan 01's phones once cleaned.
- **Fuzzing without a new dependency**: proptest, already there. Any bytes, and every fixture with bytes flipped, cut,
  repeated or its counts raised, go through every decoder and through `Session` on a scripted link: no panic, no memory
  beyond the bytes given and 1 MiB, always an end. Encode then decode gives the same for generated values. An ignored
  test runs 10 million cases by hand before the plan is done.
- **Parity**: the conflict, cancel, full-disk and verify tests of the disk's executor run as a table on `ZoneExecutor`
  with `DiskFiles` on both sides: same files, same lines.

### The sandbox cases

`fixtures/sandboxes/android.toml` (feature `android`, a core feature). A case may hold phones, and five steps are new:

```toml
[[case.phone]]
name = "My phone"
without = ["rename"]                   # abilities
fail = { unplug = { on = "send", after = 4096 } }
[[case.phone.storage]]
name = "Internal"
free = 1_000_000
files = [{ path = "DCIM/a.jpg", size = 3 }, { path = "DCIM/a.jpg", size = 5 }]

[[case.step]]
do = "open-zone"                       # panel, zone; also `unplug`, `plug`, `unlock`, `allow-access` (phone)
panel = "right"
zone = "My phone — Internal"

[case.expect]                          # `phone` beside `after`: size, text, folder or absent, as for a file
phone = [{ zone = "My phone — Internal", path = "DCIM/a.jpg", size = 3 }]
```

A negative case leaves the phone unchanged too. `Case.phone` composes `Usb::Simulated`. Negatives first: locked;
charging; busy; to the Trash refused; a delete cancelled; a program refused; a link refused; a name the phone refuses;
unplugged while listing; unplugged while sending (no real name, the line); a full storage; a conflict skipped; a
conflict in another case; one of two entries of one file not replaced, and its delete said and cancelled; a replacement
on a phone without rename, skipped, then accepted; a date not kept; an item changed after a replug; a malformed answer.
Then: browse both storages; two equal names each copied to the Mac; copy both ways; between two phones; move both ways;
move and rename on the phone; new folder; move to a new folder; permanent delete of a tree; save and load a list; sizes
and the breakdown. `npm run dev:sandbox -- android` shows the user's real phones, read only.

### Docs changed by the plan

[Architecture](../../architecture/README.md) (the crate, the zones, the second executor, the IPC), [deletion
safety](../../restrictions/deletion-safety.md) (phones: no Trash, the folder's instant, replacing without rename, the
development rule), [privacy](../../restrictions/privacy.md), [dependencies](../../dependencies.md),
[testing](../../testing.md), [signing](../../deferred/signing-and-notarization.md), the known issue [case
clash](../../known-issues/core-case-clash-without-normalisation.md) (what holds on a phone), and the sentence of plan
[028](../028-servers/00-design.md) on the reach.

### Plans

| #   | Plan                     | Steps | After | What                                                                      |
| --- | ------------------------ | ----- | ----- | ------------------------------------------------------------------------- |
| 01  | `01-on-the-phones`       | 3     | —     | the containers and the USB link, the reading probe, the writing probe     |
| 02  | `02-the-client`          | 4     | 01/01 | the datasets and their fuzzing, the fake phone, the session, hot plug     |
| 03  | `03-phones-as-zones`     | 3     | 02    | the engine by zone, states and the joined zones, the listing              |
| 04  | `04-files-between-zones` | 10    | 03    | the reach, the disk's side, copy, replace, delete, move                   |
| 05  | `05-cases-and-docs`      | 3     | all   | `android.toml`, the docs, both phones by hand                             |

Twenty-three steps in this order, the large ones in parts with a commit each; each builds and passes (one more, 03/04,
is closed). A step that changes the IPC does all of it (core, engine, app, bindings, UI, the mock, the goldens). 01/02
and 01/03 wait for the user's phones; the rest goes on without them.

1. **`01-on-the-phones`**
   1. *The containers and the link*: the crate with its guard rows and dependencies, `codes`, `codec`, `container`,
      `DeviceInfo`, `StorageInfo`, `ObjectInfo`, the USB ports, `NusbBus` (list, claim, transfers; no hot plug).
   2. *The reading probe*: who holds the interface, the abilities, the states, listing both ways, reading speed; the
      table of "Measured first" filled for the first phone, the second in 05/03. `Turn`, its limits and its recovery are
      born here and extended by 02/03.
   3. *The writing probe*: dates, rename, move, edit, two cases of a name, cancel, unplug, writing with the screen
      locked, the speed of a big file both ways; the
      assumptions above corrected, the fixtures recorded, and the user asked before step 02/01 when a decision no longer
      holds.
2. **`02-the-client`**
   1. *The datasets*: property values and lists, writing an `ObjectInfo`, names, dates, their two functions in
      `commander-macos`, the fixtures, the fuzzing.
   2. *The fake phone*: `FakeUsbBus`, `FakePhone`, its faults, its own tests against the fixtures.
   3. *The session*: turns, limits, cancel and recovery, over 4 GiB, epochs, events.
   4. *Phones come and go*: the hot plug, `PhoneZones` with its threads, states, keys and names.
3. **`03-phones-as-zones`**
   1. *The engine by zone*, on fake zones: `ZoneFiles` and its types, `ZonePlaces`, `ZoneOperations` (refusing every run
      until 04/04), the choice of the port, `end`, lists, user commands. First, so that no phone is ever seen by an
      engine that would take its paths for the Mac's.
   2. *States and the joined zones*: the refusal of each `ZoneState` (made by 02/04), `SourceError`'s new variants,
      `JoinedZones`, `Host.usb`, the composition, the bindings, the tab's notice in both kits. From here a phone is
      seen.
   3. *The listing*: `tree`, `PhoneFolders`, equal names, both strategies, the space. From here a phone is browsed.
   4. *Release the phone*: closed (decision 12); its place in the list says why.
4. **`04-files-between-zones`**
   1. *The reach and the deletion point*: `ZoneReach`, the deletion point's four functions, the bans and their proof,
      the writes of `MemoryZoneFiles`.
   2. *The files of a phone*: `PhoneFiles` reading and its three guarded acts, their bans; a list on a phone loads from
      here.
   3. *The Mac's side*: `DiskFiles`, the parity table.
   4. *Copy from a phone*: plan, question, notes, write to the Mac, verify; the dry run. The first useful build.
   5. *Writing on a phone*: `write_new`, `make_folder`, what a stopped send leaves and when it may go, dates; the core's
      delete-first question and the words.
   6. *Replace by two renames*: what is read before something goes, the old one put aside, leftovers. A phone as the
      destination is still refused.
   7. *Copy to a phone*: the phone that cannot rename, the notes, the whole order by wire.
   8. *Delete, new, rename*: permanent delete, the Trash refused, new folder and file, rename, `WriteText`.
   9. *Moves across devices*: the route, the copy read in its place, the source removed last.
   10. *Moves and copies within*: within a phone, between its storages, under a new name, to a new folder.
5. **`05-cases-and-docs`**
   1. *The cases*: `[case.phone]`, the steps, `android.toml`, its goldens, the UI's play and e2e.
   2. *The docs* listed above.
   3. *Both phones by hand*, on a release build: every operation with copies of files made for it, an unplug while
      copying, the speeds, the long fuzzing; the conclusions, `npm run pre-push`, the user's look.

## Open questions

1. **The second phone**: its Android version, when the user plugs it in; the first one is at hand since 2026-12-12 (its
   model is kept out of the repository). Nothing before step 05/03 waits for the second.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Our own MTP client over `nusb`**, not an LGPL library and not ADB; ADB is a later idea.
2. **USB only** in this plan; Wi-Fi is a later idea under the network rule.
3. **No special view for photos**: thumbnails come with the view modes of plan 025.
4. **iPhones later** by the same seam, as an idea of their own.
5. **The app never stops macOS's photo service by itself**; if measured to be needed, only by the user's explicit
   "Release the phone". Measured on 2026-12-12: not needed; decision 12 drops the button, the rest stands.

The user's answers of 2026-12-12:

6. **The design is approved**, with the agent's calls below.
7. **The phone's session opens when it is plugged in**, so its storages are seen at once; no other program can use the
   phone's files while the app runs (call 7).
8. **A replacement on a phone that cannot rename asks a question of its own**, Skip by default, which no setting skips
   (call 10).
9. **Writing to a real phone needs a release build**; a development build only reads it (call 18).

The user's answers of 2026-12-12, after the first phone was read (translated and put into the plan's words):

10. **Reading and writing must also work while the phone's screen is locked.** Nothing in the app ends a session or an
    operation because the screen locked, and a phone that answers is never shown as locked. What the runs showed: with
    the screen locked after the access was allowed, listing and reading worked in full (33 to 38 MB/s on a 4 MB file;
    that the screen was locked is the user's word, the phone does not say it). Writing too, with the screen locked
    before the start: 1 GiB sent at 40.7 MB/s, every other act done. A screen that locks in the middle of a send was not
    tried; 05/03 does that, on both phones.
11. **A connected phone that gives no storage shows an exclamation mark beside its tab**, and the message, what to do on
    the phone, on hover "or something like it" (the user). Built in 03/02 for every state with a notice.
12. **No "Release the phone" button**: step 03/04 is closed with everything only it needed. The service holds the phone
    only while a program such as Image Capture is open and lets go within 1 s of its closing, so a busy phone's words
    say to close Image Capture or Photos. Decision 5 stands: nothing is done by itself.

## Agent's calls (confirmed)

The user approved them with the design on 2026-12-12; a call added later is marked "to check".

1. A crate of its own, `commander-mtp`, rather than a part of `commander-system`, so the protocol is tested apart.
2. One zone per storage, named "<phone> — <storage>", rather than one zone per phone with storages as folders.
3. A cancelled send deletes the partial object on the phone, through the deletion point, and the report says so.
4. A move on the phone without the move operation is a copy then a delete after the size is read back.
5. The speed bar is set from the first measurement, not before: set on 2026-12-12, "Measured first".

Of the implementation (2026-12-12):

6. **A second executor for everything that touches a phone**, behind a port of its own, rather than making the disk's
   executor generic: some planning logic exists twice, and in return nothing that works on the disk changes. A parity
   table keeps the two alike.
7. **The phone's session opens when it is plugged in**, to know its storages as zones. While the app runs, no other
   program can use a phone in File transfer mode; cameras and phones in photo mode are never touched.
8. **The zone's key holds a fingerprint of the serial number**, not the number.
9. **Access not allowed and charging only share one notice**: the first phone showed both the same way, without a
   storage. The state `Charging`, the debugging interface alone, was not seen; it stays for a phone that shows that.
10. **A replacement keeps the old item until the new one is checked**, by two renames; a phone that cannot rename asks a
    question of its own, Skip by default, always asked.
11. **Resume is not offered to or from a phone**: an appended file loses its date there.
12. **A send is one transaction**, the only way a phone can keep the date (the first one keeps none), and holds that
    phone until it ends; reads go by blocks.
13. **A copy within a phone goes through the Mac** in blocks, with progress and a cancel, rather than by the phone's own
    copy, which shows neither; it loses the date and says so.
14. **Names are compared on a phone with case, accents' form and letters such as `ß` folded, and without the characters
    that are not seen**; a false match only asks.
15. **Two objects of one name are numbered in the list**; a name that is no name is listed as `Object <handle>`.
16. **User commands are refused on a phone**; a Mac link is not copied there.
17. **A phone's dates are read as this Mac's local time**, as it gives no time zone.
18. **The writing probe and the run by hand use a release build**: no development build writes to a real phone.
19. **"Release the phone" asks the service to end**: not built (decision 12).
20. **A folder on a phone is deleted only when found empty right before**; what an app adds in that instant is lost,
    as the protocol has no safer delete.

## Agent's calls (to check)

Made when the plan was split into steps (2026-12-12), each folded into the text above or into its step:

21. **The zone's key is made of the vendor and the serial number**, not the product, which a phone changes with its USB
    mode. Two models of one maker with one serial number are told apart only by `#2`, for the session.
22. **Only a refusal that says that nothing began means "not done"** for an act on a phone; anything else, a refusal
    without that too, is unknown, and is said so.
23. **After a new session nothing is looked for or deleted by name**: what a stopped send may have left is named in the
    report and left for the user.
24. **A phone that does not come back from a cancel is opened once more by itself**, under a new epoch; no other retry.
25. **An open whose zone goes away keeps the panel**, for a volume too; only a panel that shows a gone zone goes home.
26. **A program is not told the other panel's folder when that is off the disk**, even if its command never names it.
27. **An operation with no known zone never goes to the disk's port.**
28. **Nine things of the disk's executor and reach become visible to the crate**, and nothing else of them changes.
29. **The delete-first question looks like a conflict**, comes after the Replace and has a "for all" of its own.
30. **The number of an equal name stays with its file for the session.** Moved within the phone, such a file takes the
    name it is listed under, as the phone would otherwise give it the other's.
31. **A changed file is a changed item**: on the Mac a file's `ItemId` holds its status-change time, so one touched
    between the question and its act is skipped.
32. **A saved list never replaces a file on a phone that cannot rename**: its text is only in memory, so Keep both and
    Skip alone are offered.
33. **Keep both in a move within a phone** numbers the source in its own folder first, then moves it.
34. **The verify reads a phone's file twice over the cable**, as the disk's reads both sides.
35. **A storage's space may be stored by the thread that listed its root**; all else in the list is `commander-phones`'.
36. **The tests read a phone's dates as UTC** (`Host.phone_rules`), so no golden depends on the Mac's time zone.
37. **A case file has a fourth step, `plug`**, as a replug in one step would race the bus's thread. A fifth,
    `allow-access`, is one act on purpose: what is waited for is only its end, the storages listed.
38. **A failed release is said on the notice line**: not built (decision 12).

After the first phone was read (2026-12-12, step 01/02):

39. **A phone without storages gets 500 ms before it is called locked**, so a tab never flashes by that state at a plug.
    The wait is injected (`HostRules::wait_event`); no test waits by the wall clock (the controller's ruling).
40. **An error of the link asks the bus's list what it means**: a phone no longer listed is gone, not silent.
    Seen when the phone left by itself; a pulled cable may say `Failed` or `Gone`, and both are accepted.
41. **An open under way of a phone that leaves USB, perhaps to come back with its access allowed, ends in the words the
    zone had**, not as "gone": the user is doing what those words asked.
42. **The property lists are built on 219 entries**, not the 1 000 the question named: no folder that large was at hand.
    The threshold stays 200 unknown handles; 01/03 measured 1 000 since: 4 to 5 times faster.
43. **The notice is a small bubble of the kit's own**, as the system's tooltip does not come on keyboard focus.

After the first phone was written to (2026-12-12, step 01/03):

44. **Reads go by blocks of 4 MiB**, not whole files, though whole is a fifth faster: a cancel stays quick and the
    phone's turn is shared (the controller's ruling).
45. **The date of every file sent is compared**, not the first one's alone: it costs no request.
46. **Two entries that may be one file**: neither is ever replaced, and the question of a delete or a move of one alone
    says it, also for two of exactly one name; the delete and the move stay possible. The words are the user's to see.
47. **The speed bar is 80 % of what the probe reached** over the same kind of link, less for what the app asks besides.
48. **The names of a folder are read from the phone at the first look of each run**, never taken from what the panel
    listed (the controller's ruling): one request a folder, about a tenth of a second for 1 000 entries.
49. **A file is read before something goes for it** (to check): the first 64 KiB of a source before its target is
    touched, of an old one before and after it is renamed, of the new one before the old one or a moved source is
    removed. Each item copied to a phone that renames, moved within a phone or renamed is read once more in its new
    place, a source moved across once, an old one replaced twice: 64 KiB each.
50. **Two sides of one zone are compared by their whole paths under its rule of names** (to check), besides the ids: two
    entries of one folder are refused as the same folder.
51. **What we announced on a phone is deleted only when the folder's names, read again right before, hold no other entry
    of that name** (to check); else it is left and named, a hidden name too: it may stand for an old file.

Made while the operations were built (2026-12-13, sub-plan 04), all to check:

52. **Nothing is written into a folder that has a double or lies under one**, and nothing is merged into one; an emptied
    one is kept. Nothing can be put there until it is put right on the phone.
53. **A name in doubt is shut for the rest of the run**: after a rename or a move that was not proved no later item
    takes either name, so it is not copied, and that is said.
54. **An item found under another path than the panel showed is skipped** by a rename, a move and a delete, as the
    question named another one. A copy that changes nothing goes on.
55. **A delete is checked by one look at the end**, for all items: one that the phone lists on is not counted.
56. **Once a phone took no file after its old one was deleted**, no answer "for all" to that question holds any more.
57. **The first bytes are read back on a phone that cannot rename too**, before a file counts as copied.
58. **A silent phone is said after up to about 20 s**, not 5, as it is brought back once first; the other phones wait
    behind it.
59. **A destination that cannot be looked at after the answer refuses the whole run**: nothing is copied, and it is
    said.
