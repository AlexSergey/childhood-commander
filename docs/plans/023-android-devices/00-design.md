# 023 — Android phones as folders: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, engine, mtp, operations, macos,
testing, sandbox, e2e, app, ui, deny, scripts, docs

**Updated:** 2026-12-12 — the "Implementation" written from the code and the protocol's sources, not approved yet; the
design corrected where they say otherwise (charging only, the zone's key, what an ability gives, the threads).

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
   [013](../013-viewer/readme.md)) and the themes need no change.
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

- **Found by events, never by polling**: `nusb`'s hot-plug watch; an MTP interface is the still-image class or a
  vendor interface named "MTP". The zones change on plug, unplug and the device's own events (storage added or
  removed, which Android sends when the phone is unlocked).
- **States shown on the zone's tab, in the core's words**: locked or charging only (both show an MTP interface without
  a storage, so one notice says both: unlock, choose File transfer), charging with the debugging interface alone, busy
  (another program holds the interface), no longer answering.
- **macOS's photo import service** may claim the phone first. The app never stops a system service on its own: a busy
  phone is reported with the reason, and the first plan measures on the user's phones whether this happens on the
  current macOS. If it does, the zone offers an explicit "Release the phone" the user presses (it asks that service,
  a process of the user's own, to let go; macOS starts it again when needed), never done automatically.

### The client

- One session per phone, one transaction at a time on the caller's worker thread, every transaction with a time limit; a
  phone that stops answering ends the session, its zone saying so.
- **The device's abilities** (`GetDeviceInfo`'s supported operations) become the zone's facts: rename (setting
  the object's file name) and with it temporary names, moves, reads by blocks (the 64-bit partial get, for the viewer
  too), copies within the phone (the partial send); dates only when the phone keeps the date it was sent, which is
  checked after the first write, not assumed.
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
- The executor is local through and through (device and inode, `rustix`, clones, the swap). It stays as it is, its tests
  too; a second executor, generic over `ZoneFiles`, takes every operation with a side that is not the disk.
- `Capability::PartialWrites` in the code means "leaves no half-written file behind a failed write", and nothing reads
  the capabilities yet. The code's meaning is kept; partial reads and edits are facts of the zone, not a capability.
- Four places read a listed path as the Mac's whatever its zone: loading a selection list, user commands, saving a
  list, and the engine's end of an operation. Plan 03 and plan 04 close them.

### Measured first

Plan 01 needs the user's phones. Each answer and what it changes:

| Question                                                      | Assumed until measured                                     | If not so                                                                                                   |
| ------------------------------------------------------------- | ---------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| Does macOS's photo service hold the interface at plug-in?     | it may (`ptpcamerad`, a program of the user's, matches it) | never held: step 03/04 is dropped, "busy" stays as a state                                                  |
| Does ending that service free the phone, without rights?      | yes, until it is asked for again                           | step 03/04 is dropped; the notice says how to free the phone by hand (decision 5 stands: nothing automatic) |
| Is the interface class 6/1/1 (or vendor) with the text "MTP"? | yes                                                        | the rule of "Finding a phone" is widened by what is seen, never to every still-image device                 |
| What do locked and "charging only" look like?                 | the same: an MTP interface without storages                | the notices are split                                                                                       |
| Abilities: rename, move, 64-bit reads, edits, property list   | all (Android 10 and later)                                 | the fallbacks of "The abilities"                                                                            |
| Listing: the property list or one info per object?            | one info per object                                        | the property list where it is at least twice as fast on 1 000 entries                                       |
| Are dates kept?                                               | yes from Android 10, no on 8                               | the report's line "copied without the modification date"                                                    |
| Does the cancel request bring the phone back?                 | yes, within 5 s                                            | a cancel ends the session and opens a new one                                                               |
| MB/s both ways: one 2 GB file, 1 000 files of 100 kB          | no number promised                                         | block size and queue depth of the link are tuned once, the bar is set from the result                       |
| `PHOTO.JPG` sent beside `photo.jpg`                           | would empty the old one                                    | the check before a write stays either way                                                                   |

**Without the phones** everything but steps 01/02, 01/03 and 05/03 is built and tested on the assumptions above, which
the fake phone can switch off one by one. The plan is not done, and no build that writes to a phone is given to anyone,
before 01/03 has run on both phones.

The probe (`crates/mtp/src/probe.rs`) is two `#[ignore]`d tests, run by hand and never by a hook, as the measurements of
plan 007 are. The reading one changes nothing and prints no serial number and no file name. The writing one is compiled
only in a release profile (a development build never writes outside a sandbox) and asks for a folder the user made on
the phone for it; it makes one new folder inside, works only in that, and removes only the objects it made, by their
handles; it gets a row of its own in the deletion point's allowlist when step 04/01 bans those calls.

### Where the code lives

| Crate                          | What                                                                                                                                                                                                 |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `commander-core`               | `zone_files.rs` (`ZoneFiles` and its types), `joined_zones.rs`, `usb.rs` (the USB ports), `zone_operations.rs`, `photo_service.rs`, `ZoneState`, texts, the delete-first question                    |
| `commander-mtp` (`crates/mtp`) | `codes`, `codec`, `container`, `datasets` (pure); `session`; `tree` (paths and handles); `names`, `dates`; `folders` (`FolderSource`); `files` (`ZoneFiles`); `zones` (`PhoneZones`); `usb` (`nusb`) |
| `commander-operations`         | `zone_reach.rs`; `zones/` (`ZoneExecutor`: `plan`, `place`, `copy`, `delete`, `make`, `transfer`, `disk_files`); four functions more in `deletion.rs`                                                |
| `commander-engine`             | the places of an operation, the choice of its port, lists and user commands by zone, `release_phone`                                                                                                 |
| `commander-macos`              | in `ffi`: `local_time_to_utc`; `composed` (`NSString`'s canonical composition); `MacPhotoService` (step 03/04 only)                                                                                  |
| `commander-testing`            | `FakePhone`, `FakeUsbBus`, `MemoryZoneFiles`                                                                                                                                                         |
| `commander-sandbox`, e2e       | `[case.phone]`, three steps, `android.toml`                                                                                                                                                          |
| `commander-app`, `app/ui`      | `Host.usb`, the composition; the zone tab's notice and "Release the phone"                                                                                                                           |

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
    /// A phone that shows no storage: locked, or its USB mode is not File transfer. The two look the same.
    Locked,
    /// A phone that shows only its debugging interface.
    Charging,
    /// Another program holds the phone.
    Busy,
    /// It stopped answering.
    Silent,
}
impl ZoneState { pub fn refusal(self) -> Option<SourceError>; }          // None for Ready
impl ZoneKind { /// The startup disk and the volumes: paths of the Mac's file system.
    pub fn is_on_disk(self) -> bool; }
pub struct ZoneInfo { /* as today, then: */ pub state: ZoneState }
pub struct ZoneView { /* as today, then: */ pub notice: Option<Text>, /// A busy phone; with step 03/04.
    pub releasable: bool }

pub trait Zones: Send + Sync {
    // list, source, watch as today, then, both with a default so no adapter of the disk changes:
    /// The files of `zone` for the operations; `None` for a zone on the disk and for one that is gone.
    fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> { None }
    /// Asks whoever holds `zone` to let go, on the user's command only.
    fn release(&self, zone: &ZoneKey) -> Result<(), ReleaseError> { Err(ReleaseError::NotHeld) }
}
pub enum ReleaseError { NotHeld, StillHeld }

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
    pub protected: Option<Why> }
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
/// What a failed write left behind; the deletion point removes it, never the adapter.
pub enum Leftover { Nothing, Item(ZoneItem), /// The zone went away before it could be asked.
    Unknown }
pub struct WriteFailure { pub error: ZoneError, pub left: Leftover }

pub trait ZoneFiles: Send + Sync {
    fn facts(&self) -> Result<ZoneFacts, ZoneError>;
    /// The item at `path`, asked of the zone now, by the zone's own rule of equal names.
    fn look(&self, path: &Path, cancel: &CancelToken) -> Result<Option<ZoneItem>, ZoneError>;
    fn children(&self, folder: &ZoneItem, cancel: &CancelToken) -> Result<Vec<ZoneItem>, ZoneError>;
    /// The bytes of `item` from its start; a failure inside `read` is an `io::Error` holding the `ZoneError`.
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

`ZoneError`: `Cancelled`, `Gone`, `Silent`, `Busy`, `Locked`, `NotFound`, `Changed`, `Exists`, `NotEmpty`, `NoSpace`,
`TooLarge`, `PermissionDenied`, `Unsupported`, `Failed { kind: String }`; `text(&self, name, zone) -> Text` gives the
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
    /// The phones plugged in now.
    fn phones(&self) -> Vec<UsbPhone>;
    /// Calls `changed` on every plug and unplug; never by polling. Started before the first `phones`.
    fn watch(&self, changed: Box<dyn Fn() + Send + Sync>);
    /// Claims the interface; never takes it from its holder (`Busy`).
    fn open(&self, phone: UsbId) -> Result<(Box<dyn UsbLink>, Box<dyn UsbEvents>), UsbError>;
}
pub trait UsbLink: Send {
    fn packet(&self) -> usize;
    /// One transfer; an empty one is a zero-length packet. Only the last of a phase may be short.
    fn send(&mut self, bytes: &[u8], limit: Duration) -> Result<(), UsbError>;
    /// Up to `into.len()` bytes (a multiple of the packet), fewer when a short packet came.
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
else is not a phone to us: it is never opened and never shown.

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
}
impl Turn<'_> {
    fn ask(&mut self, operation: Op, params: &[u32]) -> Result<[u32; 5], MtpError>;
    fn read(&mut self, operation: Op, params: &[u32], data: &mut dyn FnMut(&[u8]) -> Flow) -> Result<(), MtpError>;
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
- **Reading** goes by `GetPartialObject64` in blocks of 1 MiB, each a transaction of its own: a cancel stops between two
  blocks, and the other panel's listing gets its turn. Without it, `GetObject` in one transaction.
- **Writing** goes by `SendObjectInfo` and one `SendObject`: the only way that keeps the date. Other work on that phone
  waits for its end. A cancel, or a source that ends early, sends the class's cancel request, waits for the status to
  be ready (5 s), then looks what is left; a phone that does not come back gets a new session.
- **Epochs.** Each opened session has a number never used again in the run; `ItemId` is `<epoch>:<handle>`. After a
  replug, an unlock or a reset every older item is `Changed`, so a handle that now means another file is never acted on.

**Time limits.**

| What                                                  | Limit                 | Then                                                                     |
| ----------------------------------------------------- | --------------------- | ------------------------------------------------------------------------ |
| Claiming, opening a session, device and storage info  | 5 s                   | `Silent`                                                                 |
| A small question (info, one property)                 | 10 s                  | `Silent`                                                                 |
| The first byte of a folder's handles or property list | 60 s                  | `Silent`; the token is looked at every 250 ms, so a cancel is quick      |
| One block of data, either way                         | 15 s                  | `Silent`                                                                 |
| The answer after a send, a delete, a move, a rename   | 60 s                  | `Silent`, the result unknown: looked up after a reconnect, never assumed |
| Waiting for a turn                                    | none, but the token's | `Cancelled`                                                              |

`Silent` closes the session. Nothing retries by itself: the user's next open of the zone tries again.

**Threads and locks.** `commander-phones` (one) takes the bus's changes, opens sessions, and reads storages; it is the
only thread that changes the list. `commander-phone-events` (one per phone) waits on the interrupt pipe, 1 s at a time
so it can end. Transactions run on the caller's thread (the engine's listing, sizing and operation workers), never on
the UI's. Three locks, never two at once but in this order: the session's turn, the tree, the list. `Zones::list` and
`source` take only the list's lock and never wait for a phone; the engine's watcher is called with no lock held.
Dropping `PhoneZones` stops both kinds of thread, closing the sessions. A copy between two phones reads the one inside
the other's turn: safe while one operation runs at a time; plan [027](../027-background-copy/00-design.md), which runs
three, must refuse a second copy between the same two phones.

### Phones as zones

```rust
// crates/mtp/src/zones.rs
pub struct PhoneZones;      // implements Zones
impl PhoneZones { pub fn new(bus: Arc<dyn UsbBus>, host: HostRules, photos: Option<Arc<dyn PhotoService>>) -> Self; }
/// What the crate needs of the Mac, injected: no `unsafe` and no clock here.
pub struct HostRules {
    /// A name in its composed form (NFC).
    pub composed: fn(&str) -> String,
    /// Local time of this Mac as a moment; `None` when there is no such time.
    pub utc_of: fn(LocalTime) -> Option<Timestamp>,
}
```

- **What is read unasked.** On a plug the session is opened and the phone's name, its abilities and its storages' names
  and sizes are read, as for a mounted disk. No folder and no file is read before the user opens the zone.
- **The zones.** A ready phone is one zone per storage, named "<phone> — <storage>", root `/`, its space from the
  storage's info. A phone that is not ready is one zone "<phone>" with its `ZoneState`. Two phones of one name get
  "(2)".
- **Not ready to ready.** A storage event, or a replug (Android changes its USB mode by one), reads the storages again.
  Opening a zone that is not ready tries once: the answer is its refusal, or `Answered` when the storages came.
- **The space** is read again after each act that wrote and when the root is listed.

**Paths and handles** (`tree.rs`). Per storage, a folder's handle holds its children: name, handle, kind, size, date. A
folder is filled when listed; events drop what they name, and since they come late and out of order they are never
trusted for a check: every `look` before an act asks `GetObjectHandles` of the folder again, the info of each handle not
known and the info of the item itself. A path not walked yet is walked from the root. The parent `0xFFFF_FFFF` is the
root for handles and sends, `0` for moves; `0` is never asked as a parent of handles (it means the whole storage).

**Names** (`names.rs`):

| The phone's name                                    | What the panel lists                                                                                             |
| --------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| one plain name                                      | itself                                                                                                           |
| two objects of one name in a folder (MTP allows it) | the lower handle keeps the name, the others are numbered as Keep both numbers; each path leads to its own handle |
| empty, `.`, `..`, with `/` or NUL                   | `Object <handle>`: a phone never names a path on the Mac                                                         |
| not valid UTF-16                                    | with `U+FFFD`; every act goes by the handle                                                                      |

Two names are equal on a phone when `composed`, then upper-cased, then lower-cased they are the same: shared storage
ignores case, Android's own check does not, and a send or a rename onto another case of a name would empty or replace
the file there. `DestinationLimits` of a phone: 254 UTF-8 bytes, the Windows characters refused, case ignored.

**Dates** (`dates.rs`). Sent as UTC with `Z`. Read without a zone: the phone's local time, taken as this Mac's. After
the session's first write the date is read back: equal within 2 s, or off by whole quarter-hours up to 14 h (the phone
is in another time zone), counts as kept; anything else sets `keeps_dates = Some(false)`, and each such file is a
`KeptPartly` line.

**The listing.** `GetObjectHandles`, then one `GetObjectInfo` per unknown handle, in pages of 64, the token looked at
between objects; for a folder that is not the root and has 200 unknown handles or more, the property lists of name,
size, format and date (one request each, depth 1) when plan 01 found them twice as fast. The folder's own entry is
dropped; a handle missing from one list is asked by its info. A folder's size is 0.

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
impl ZonePlaces { pub fn all_on_disk(&self) -> bool; pub fn get(&self, zone: ZoneId) -> Option<&ZonePlace>; }
/// Runs the operations that touch a zone that is not on the disk.
pub trait ZoneOperations: Send + Sync {
    fn run(&self, operation: &Operation, places: &ZonePlaces, cancel: &CancelToken, progress: &mut dyn ProgressSink,
        questions: &dyn Questions) -> Result<OperationReport, OperationError>;
}
```

The engine alone chooses, in one function: `places.all_on_disk()` → `Ports.operations`, unchanged; else
`Ports.zone_operations`. A zone it cannot resolve refuses the run. The disk's port, guard, reach, executor and their
tests do not change by a line.

`ZoneExecutor::new(reach: ZoneReach, zones: Arc<dyn Zones>, disk: DiskPorts)` gives each side a `ZoneFiles`: the zone's
own, or `DiskFiles` for a side on the disk. `DiskFiles` admits every path by the disk's `Reach` right before its act and
is built on what exists (`look`, `rename_new`, `swap`, `remove`, `protection_of`, `clear_lock`): an exclusive create,
`sync_all` before a file counts as written, the source's date set.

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
`deletion.rs` eight, `crates/mtp/src/files.rs` three and the probe its own. Step 04/01 proves each ban with a call the
lint must refuse (a lint that cannot see a private path is replaced by a check in the script).

**Planning and asking** (`zones/plan.rs`). As the disk's: the sources walked through `children`, names and sizes against
the limits, what is there by `look`, the case clashes, the space, then `transfer_question`. New notes: the destination
zone's name, since `/DCIM` alone says too little; from the Mac, that only the name, the content and the date are kept
(one note, not a line per file); and "does not keep dates" once known. A typed path belongs to the destination's zone.
Into itself and same folder are judged by zone and `ItemId`. Before the question the run is refused for: a read-only
zone, a rename the zone lacks, a copy within a device without `copy_within`, a delete to the Trash.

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
| `Rename` | new written and checked under its temporary name → the old still the one answered about → old renamed to `.<name>.ccold-<run>-<n>` → new renamed to the name → old removed. A failed second rename gives the old its name back |
| `Direct` | impossible: the name must be freed first. A question of its own asks (below); only its "Delete the old one" does it: the old removed, the new written, checked                                                                 |

`delete_first_question(name, zone, more)`: "“{name}” has to be deleted first"; answers Delete the old one (`Replace`,
danger), Keep both, Skip (the default), Cancel, with "for all". It is in `ALWAYS_ASKED`: no setting skips it. The source
is not removed by a copy, so the message says where the only copy is if the cable is pulled then. On such a zone Rename
the existing is not offered (`RunPolicies::conflict_without`). Resume is never offered across zones: appending loses the
phone's date, and a prefix check would read the whole file twice.

**Moves and deletes.**

- Across devices: copy, check, `look` at the source (same id, size, date), remove it. A copy on the Mac is synced to the
  disk first. A folder goes last, only when everything in it went and it is empty.
- Within a phone: `look` for the name in the target folder (Android would replace another case silently), then
  `move_to`; two folders merge item by item. Between two storages of one phone always copy, check, remove: `MoveObject`
  would do it unseen, without progress or check. `copy_within` makes an empty object and relays blocks through the Mac
  (`GetPartialObject64`, then `SendPartialObject`), with progress and a cancel; the copy's date is lost, and said.
- Delete: permanent only, with its usual question; the walked entries removed one by one, children first. **A folder's
  `DeleteObject` deletes everything in it**, so its children are asked right before and anything found keeps the folder
  (`core.report.kept.new-items`). Something an app on the phone adds in that instant is lost with it: the protocol has
  no "only if empty". Said in the deletion safety page.
- To the Trash: refused before any question, saying that Delete (permanent) is the way. No question turns one into the
  other.

**What can go wrong, and what is left:**

| When                                               | On the phone                                   | Said                                                        |
| -------------------------------------------------- | ---------------------------------------------- | ----------------------------------------------------------- |
| Cancel or failure while sending                    | nothing: the leftover removed                  | the item's line                                             |
| Unplugged while sending                            | perhaps the temporary file; no real name (`R`) | `core.report.left-unfinished`, naming it                    |
| Unplugged between the two renames of a replacement | both files whole, under their hidden names     | `core.report.left-replacing`, naming both                   |
| Unplugged while sending on a `Direct` phone        | perhaps a half file under the real name        | the same line, naming it                                    |
| Unplugged after the answer of a move's copy        | both the source and the copy                   | the item is not counted as moved                            |
| Unplugged while copying to the Mac                 | untouched                                      | the Mac's temporary file removed through the deletion point |
| An answer that never came (rename, delete)         | unknown                                        | `core.report.unknown`: look at the item again               |
| The handle means something else after a replug     | untouched                                      | `core.report.skipped.changed`                               |
| The phone full, or the file too large for it       | nothing                                        | `no-space`, `too-large`; the run goes on                    |

A run whose zone went away ends `Failed` with the engine's `OPERATION_ZONE_GONE` and these lines. Nothing is cleaned up
by itself after a replug.

### The engine

- `Launch` carries the `ZonePlaces` of `operation.locations()`, taken in `request` under the lock; `run` chooses the
  port.
- `end`: `written_to` is matched with the panels in the destination's zone, `done` in the sources' zone; two zones on
  the disk count as one, as their paths do.
- `lists::load`: a zone on the disk through `ports.content`, another through `zone_head` of its `ZoneFiles`.
- User commands: refused `CommandError::NotOnDisk` (`not-on-disk`) when the active panel's zone is not on the disk, or
  when the command uses `OtherFolder` or `OtherCursorPath` and the other panel's is not. Nothing is started.
- `Engine::release_phone(zone)` (step 03/04): on a worker; `UnknownZone`; its failure is the notice
  `core.zone.still-held`.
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

- `ZoneView` gains `notice: Text | null`; the bindings are generated again.
- Only with step 03/04: `ZoneView.releasable: boolean` (a busy phone) and one command more, `release_phone { zone }`,
  the thirty-ninth; refusals `unknown-zone`, `not-held`.
- `useZoneTabs`: `ZoneTabModel` gains `notice: null | string` and `release: null | (() => void)`. Both kits draw a zone
  with a notice muted, the notice as its description (said by a screen reader, not by colour alone), and the button
  "Release the phone" when there is one. Opening such a zone sends `open_zone`; the panel keeps its folder and the
  notice line says the refusal, as for any open that fails. No logic in the UI.

### Releasing the phone (step 03/04, only if measured)

`trait PhotoService { fn let_go(&self) -> Result<(), ReleaseError>; }`, by `MacPhotoService` in `commander-macos`: it
finds the processes whose program is exactly `/usr/libexec/ptpcamerad` and whose user is this one, asks them to end
(`SIGTERM`, never a kill, no program started), and `PhoneZones` claims the interface again for at most 2 s. Only the
user's press of "Release the phone" runs it, once per press: never at a plug, never repeated, nothing switched off for
good. macOS starts the service again when a program asks for a camera. A development build has it too: it changes no
file.

### Privacy

- **The serial number** stays in memory. `ZoneKey` is `phone:<16 hex digits>:<storage>`, the digits from
  `blake3::derive_key` over the vendor, the product and the serial: plans that store a panel's folder (010, 011) store
  that, and it finds the phone again. It is a fingerprint, not a secret: whoever has the phone can compute it. Two
  phones with one key (a maker that repeats serials) get `#2` for the session. `UsbPhone`'s `Debug` prints `[serial]`;
  no error, event, view, log or golden holds one (a canary test, as for secrets).
- The dry run's log names a phone by its shown name, and its paths, as the Mac's.
- The recorded fixtures have names, serials and dates replaced before they are committed, checked by hand.
- USB is not the network; [privacy](../../restrictions/privacy.md) gains "Phones": what is read at a plug, what is kept.

### Dictionary keys

| Key                                      | English                                                                                                                                                    |
| ---------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `core.source.locked`                     | Unlock the phone and choose File transfer in its USB notification.                                                                                         |
| `core.source.charging`                   | The phone is only charging. Choose File transfer in its USB notification.                                                                                  |
| `core.source.busy`                       | Another program is using the phone.                                                                                                                        |
| `core.source.silent`                     | The phone stopped answering. Unplug it and plug it in again.                                                                                               |
| `core.source.answered`                   | The phone answers now. Choose its storage above.                                                                                                           |
| `core.zone.release`                      | Release the phone                                                                                                                                          |
| `core.zone.still-held`                   | The phone is still in use. Close the programs that show its photos and try again.                                                                          |
| `core.error.not-on-disk`                 | A program cannot open files on {zone}. Copy them to the Mac first.                                                                                         |
| `core.error.not-held`                    | Nothing holds the phone.                                                                                                                                   |
| `core.operation.refused.development`     | A development build does not change {zone}; nothing was done.                                                                                              |
| `core.operation.refused.no-trash`        | {zone} has no Trash; nothing was done. Delete permanently is a separate command.                                                                           |
| `core.operation.refused.no-rename`       | {zone} cannot rename; nothing was done.                                                                                                                    |
| `core.operation.refused.no-copy-within`  | {zone} cannot copy within itself; nothing was done. Copy to the Mac first.                                                                                 |
| `core.operation.refused.read-only-zone`  | {zone} is read only; nothing was done.                                                                                                                     |
| `core.question.transfer.zone`            | To {zone}.                                                                                                                                                 |
| `core.question.transfer.only-content`    | {zone} keeps the name, the content and the date, not tags, permissions or other marks.                                                                     |
| `core.question.transfer.no-dates`        | {zone} does not keep the dates of files.                                                                                                                   |
| `core.question.delete-first.title`       | “{name}” has to be deleted first                                                                                                                           |
| `core.question.delete-first.message`     | {zone} cannot rename, so the old “{name}” is deleted before the new one is written. If the copy stops, the only copy left is the one you are copying from. |
| `core.answer.delete-first.label`, `.key` | Delete the old one, D                                                                                                                                      |
| `core.report.failed.gone`                | “{name}” was not finished: the phone or the server went away.                                                                                              |
| `core.report.failed.silent`              | “{name}” was not finished: {zone} stopped answering.                                                                                                       |
| `core.report.failed.too-large`           | “{name}” is larger than {zone} takes.                                                                                                                      |
| `core.report.failed.unsupported`         | “{name}”: {zone} cannot do that.                                                                                                                           |
| `core.report.left-unfinished`            | A part of “{name}” may be left on {zone} as “{left}”.                                                                                                      |
| `core.report.left-replacing`             | “{name}” was being replaced when {zone} went away: the old one is “{old}”, the new one “{new}”.                                                            |
| `core.report.unknown`                    | {zone} did not say whether “{name}” was done. Look at it again.                                                                                            |
| `core.report.refused.link`               | “{name}” is a link, which {zone} cannot keep.                                                                                                              |

The other errors use the report's and the limits' keys that exist. The refusal to the user about a read-only disk stays.

### Test doubles and fixtures

- **`FakeUsbBus` and `FakePhone`** (`commander-testing`) speak the wire, not our client's types: a small encoder of its
  own, so a mistake in ours is not repeated in the double. `FakePhone::new(name)`, `.with_storage(name, free, total,
  nodes)`, `.without(Ability)`, `.dropping_dates()`, `.in_time_zone(minutes)`, `.ignoring_case()` (it empties or
  replaces another case as Android does), `.with_twin(path)`, `.with_raw_name(path, name)`, `.splitting_headers()`,
  `.locked()`. The bus: `plug`, `unplug`, `unlock`, `hold` (busy), `replug` (every handle moves on by one, so an old
  handle means another file).
- **Failures on cue**: `fail(Fault)` with `UnplugAfter { operation, bytes }`, `Silent { operation }`, `Refuse {
  operation, code }`, `Malformed { operation }`, `Ends { operation, bytes }`, `KeepsPartial`, `NoCancel`. `calls()`
  lists the operations with their handles, so a test asserts the order: no `DeleteObject` of the old item before the new
  one's size was read.
- **`MemoryZoneFiles`**: a `ZoneFiles` in memory for the executor's tests, with each `Placing`, `failing(act,
  ZoneError)` and `adding_before(path, node)` (an app on the phone, between the check and the act). Plan 028 reuses it.
- **`fixtures/mtp/*.hex`**: containers and datasets as text with a comment each: written from the specification, and
  from plan 01's phones once cleaned.
- **Fuzzing without a new dependency**: proptest, already there. Any bytes, and every fixture with bytes flipped, cut,
  repeated or its counts raised, go through every decoder and through `Session` on a scripted link: no panic, no memory
  beyond the bytes given and 1 MiB, always an end. Encode then decode gives the same for generated values. An ignored
  test runs 10 million cases by hand before the plan is done.
- **Parity**: the conflict, cancel, full-disk and verify tests of the disk's executor run as a table on `ZoneExecutor`
  with `DiskFiles` on both sides: same files, same lines.

### The sandbox cases

`fixtures/sandboxes/android.toml` (feature `android`, a core feature). A case may hold phones, and three steps are new:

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
do = "open-zone"                       # panel, zone; also `unplug` and `unlock` (phone)
panel = "right"
zone = "My phone — Internal"

[case.expect]                          # `phone` beside `after`: size, text, folder or absent, as for a file
phone = [{ zone = "My phone — Internal", path = "DCIM/a.jpg", size = 3 }]
```

A negative case leaves the phone unchanged too. `Case.phone` composes `Usb::Simulated`. Negatives first: locked;
charging; busy; to the Trash refused; a delete cancelled; a program refused; a link refused; a name the phone refuses;
unplugged while listing; unplugged while sending (no real name, the line); a full storage; a conflict skipped; a
conflict in another case; a replacement on a phone without rename, skipped, then accepted; a date not kept; an item
changed after a replug; a malformed answer. Then: browse both storages; two equal names each copied to the Mac; copy
both ways; between two phones; move both ways; move and rename on the phone; new folder; move to a new folder; permanent
delete of a tree; save and load a list; sizes and the breakdown. `npm run dev:sandbox -- android` shows the user's real
phones, read only.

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
| 03  | `03-phones-as-zones`     | 4     | 02    | the engine by zone, states and the joined zones, the listing, the release |
| 04  | `04-files-between-zones` | 6     | 03    | the reach, the disk's side, copy, replace, delete, move                   |
| 05  | `05-cases-and-docs`      | 3     | all   | `android.toml`, the docs, both phones by hand                             |

Twenty steps, one commit each, in this order; each builds and passes. A step that changes the IPC does all of it (core,
engine, app, bindings, UI, the mock, the goldens). 01/02 and 01/03 wait for the user's phones; the rest goes on without
them.

1. **`01-on-the-phones`**
   1. *The containers and the link*: the crate with its guard rows and dependencies, `codes`, `codec`, `container`,
      `DeviceInfo`, `StorageInfo`, `ObjectInfo`, the USB ports, `NusbBus` (list, claim, transfers; no hot plug).
   2. *The reading probe*: who holds the interface, the abilities, the states, listing both ways, reading speed; the
      table of "Measured first" filled for both phones.
   3. *The writing probe*: dates, rename, move, edit, two cases of a name, cancel, unplug, sending speed; the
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
      until 04/03), the choice of the port, `end`, lists, user commands. First, so that no phone is ever seen by an
      engine that would take its paths for the Mac's.
   2. *States and the joined zones*: `ZoneState`, `SourceError`'s new variants, `JoinedZones`, `Host.usb`, the
      composition, the bindings, the tab's notice in both kits. From here a phone is seen.
   3. *The listing*: `tree`, `PhoneFolders`, equal names, both strategies, the space. From here a phone is browsed.
   4. *Release the phone*: only if measured; else its place in the list is closed with the reason.
4. **`04-files-between-zones`**
   1. *The reach and the deletion point*: `ZoneReach`, the deletion point's four functions, the bans and their proof,
      `MemoryZoneFiles`, `PhoneFiles` reading (a list on a phone loads from here).
   2. *The Mac's side*: `DiskFiles`, the parity table.
   3. *Copy from a phone*: plan, question, notes, write to the Mac, verify; the dry run. The first useful build.
   4. *Copy to a phone*: `write_new`, placing, replacing, the delete-first question, leftovers, dates.
   5. *Delete, new, rename*: permanent delete, the Trash refused, new folder and file, rename, `WriteText`.
   6. *Moves and copies within*: across devices, within a phone, between its storages, under a new name, to a new
      folder.
5. **`05-cases-and-docs`**
   1. *The cases*: `[case.phone]`, the steps, `android.toml`, its goldens, the UI's play and e2e.
   2. *The docs* listed above.
   3. *Both phones by hand*, on a release build: every operation with copies of files made for it, an unplug while
      copying, the speeds, the long fuzzing; the conclusions, `npm run pre-push`, the user's look.

## Open questions

1. **The two phones**: their models and Android versions, for the run by hand and to know whether macOS's photo import
   service claims them (only the user has these facts).

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Our own MTP client over `nusb`**, not an LGPL library and not ADB; ADB is a later idea.
2. **USB only** in this plan; Wi-Fi is a later idea under the network rule.
3. **No special view for photos**: thumbnails come with the view modes of plan 025.
4. **iPhones later** by the same seam, as an idea of their own.
5. **The app never stops macOS's photo service by itself**; if measured to be needed, only by the user's explicit
   "Release the phone".

## Agent's calls (to check)

1. A crate of its own, `commander-mtp`, rather than a part of `commander-system`, so the protocol is tested apart.
2. One zone per storage, named "<phone> — <storage>", rather than one zone per phone with storages as folders.
3. A cancelled send deletes the partial object on the phone, through the deletion point, and the report says so.
4. A move on the phone without the move operation is a copy then a delete after the size is read back.
5. The speed bar is set from the first measurement, not before.

Of the implementation (2026-12-12):

6. **A second executor for everything that touches a phone**, behind a port of its own, rather than making the disk's
   executor generic: some planning logic exists twice, and in return nothing that works on the disk changes. A parity
   table keeps the two alike.
7. **The phone's session opens when it is plugged in**, to know its storages as zones. While the app runs, no other
   program can use a phone in File transfer mode; cameras and phones in photo mode are never touched.
8. **The zone's key holds a fingerprint of the serial number**, not the number.
9. **Locked and charging only share one notice**: the phone shows both the same way.
10. **A replacement keeps the old item until the new one is checked**, by two renames; a phone that cannot rename asks a
    question of its own, Skip by default, always asked.
11. **Resume is not offered to or from a phone**: an appended file loses its date there.
12. **A send is one transaction**, which keeps the date and holds that phone until it ends; reads go by blocks.
13. **A copy within a phone goes through the Mac** in blocks, with progress and a cancel, rather than by the phone's own
    copy, which shows neither; it loses the date and says so.
14. **Names are compared on a phone with case, accents' form and letters such as `ß` folded**; a false match only asks.
15. **Two objects of one name are numbered in the list**; a name that is no name is listed as `Object <handle>`.
16. **User commands are refused on a phone**; a Mac link is not copied there.
17. **A phone's dates are read as this Mac's local time**, as it gives no time zone.
18. **The writing probe and the run by hand use a release build**: no development build writes to a real phone.
19. **"Release the phone" asks the service to end**, only if plan 01 shows that it helps; else it is not built.
20. **A folder on a phone is deleted only when found empty right before**; what an app adds in that instant is lost,
    as the protocol has no safer delete.
