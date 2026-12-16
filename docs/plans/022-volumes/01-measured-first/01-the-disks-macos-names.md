# 022/01/01 — The disks macOS names

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, macos, docs

The port `Disks` in the core with the rule of the kinds, and `MacDisks` in `commander-macos`: the mount table at once,
the descriptions and the notices of DiskArbitration a moment later, one list in memory that never waits for a disk.
Nothing is mounted, unmounted or ejected: `act` answers `Unsupported` until 05/01. The reading probe prints what this
Mac says. The design: [`../00-design.md`](../00-design.md), "The core: disks", "The Mac's disks", "Measured first",
"Dependencies".

## Consumes

Nothing of the plan. As built: `CancelToken` (`crates/core/src/cancel.rs`); `ffi::file_url`
(`crates/macos/src/ffi.rs`); the exports of `crates/macos/src/lib.rs`; `[workspace.dependencies]` (`Cargo.toml`); the
words-only lines of the phones' probe (`crates/mtp/src/probe/report.rs`) as the pattern of the report.

## Files

- `crates/core/src/disks.rs` (new) — the types below, unit tests; `crates/core/src/lib.rs` — `mod disks;`, the exports.
- `crates/macos/src/ffi.rs` — `mod disks;`, `volume_name`; `crates/macos/src/ffi/disks.rs` (new) — the mount table, the
  session and its run loop. Still inside the module `ffi`, the only one with `unsafe`.
- `crates/macos/src/disks.rs` (new) — `MacDisks`, its thread, its watcher; `crates/macos/src/disks/table.rs` (new) — the
  pure rules (what is listed, the epochs, the devices); `crates/macos/src/disks/probe.rs` (new, `#[cfg(test)]`).
- `crates/macos/src/lib.rs` — `mod disks;`, `pub use disks::MacDisks;`, the first lines' list of calls.
- `crates/macos/Cargo.toml`, `Cargo.toml`, `Cargo.lock` — below; the crate's `description`.
- `fixtures/disks/*.toml` (new) — the descriptions seen, one file a disk: `startup.toml`, `image.toml`.
- `docs/dependencies.md`, `docs/testing.md`, `docs/architecture/README.md`, `docs/restrictions/privacy.md`,
  `docs/plans/022-volumes/00-design.md` ("Measured first").

**Dependencies**, exact, in `[workspace.dependencies]`, `default-features = false` each, direct ones of
`commander-macos` alone:

| Crate | Version | Features |
| --- | --- | --- |
| `objc2-disk-arbitration` | `=0.3.2` | `DADisk`, `DADissenter`, `DASession`, `libc` |
| `objc2-core-foundation` | `=0.3.2` | `std`, `CFArray`, `CFDictionary`, `CFNumber`, `CFRunLoop`, `CFString`, `CFURL`, `block2` |
| `block2` | `=0.6.2` | — |

`toml` joins the crate's dev-dependencies for the fixtures. A feature the compiler shows to be unneeded is left out, one
it asks for is added, both named in the notes; another **crate** is not: stop and report it. `objc2-foundation`'s
feature `block2` comes with 05/01.

## Produces

### The core

**Born here, whole**: `VolumeKind`, `ZoneAct`, `DiskDescription` with `kind`, `DiskId`, `DiskInfo`, `DisksWatcher`,
`Disks`, `DiskError`.

**Not here**, of the design's block: `DiskError::text` and the keys `core.disk.*` (05/01); `Serialize`, `TS` and the
`kebab-case` of `VolumeKind`, and `VolumeInfo`, `VolumeView`, `core.volume.*` (02/02); the same derives of `ZoneAct`
and the commands (05/02); `ZoneInfo.epoch` and the names of two volumes of one label (02/01); `ZoneState`'s new states
(03/03, 05/04); `Zones::look_again` (03/02) and `Zones::act` (05/02). `FakeDisks` is 02/01's.

```rust
// crates/core/src/disks.rs
/// What a volume is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeKind { Internal, External, Removable, Network, DiskImage }        // docs as in the design
/// What can be done to a zone as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneAct { Eject, Unmount, Mount }

/// What the system says of a disk; `None` where it says nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiskDescription { pub label: Option<String>, pub network: bool, pub removable: Option<bool>,
    pub ejectable: Option<bool>, pub internal: Option<bool>, pub protocol: Option<String>, pub model: Option<String> }
impl DiskDescription {
    /// Pure: the first rule that holds. Network; a disk image (protocol `Virtual Interface` or model `Disk Image`);
    /// removable (removable, ejectable, or protocol `Secure Digital`); internal; else external.
    pub fn kind(&self) -> VolumeKind;
}

/// The system's short name of a volume (`disk4s1`), or a network volume's mount point. In memory only.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DiskId(String);
impl DiskId { pub fn new(id: impl Into<String>) -> Self; pub fn as_str(&self) -> &str; }
/// The short name; `[disk]` for a mount point (it starts with `/`).
impl fmt::Debug for DiskId {}

/// One volume, mounted or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskInfo { pub id: DiskId, pub device: String, pub label: String, pub kind: VolumeKind,
    pub root: Option<PathBuf>, pub epoch: u64, pub read_only: bool, pub startup: bool }

pub type DisksWatcher = Box<dyn Fn() + Send + Sync>;
pub trait Disks: Send + Sync {
    fn list(&self) -> Vec<DiskInfo>;
    fn watch(&self, watcher: DisksWatcher);
    fn act(&self, disk: &DiskId, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError>;
}
/// Why an act on a disk did not happen.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DiskError { InUse { program: Option<String> }, Refused { detail: String }, NoAnswer, Cancelled, Gone,
    Unsupported, Development }                                   // each with its `#[error]`, none with the detail
```

### The system's calls

```rust
// crates/macos/src/ffi.rs
/// The name of the volume at `root`, from its URL. Asked of the startup disk alone: another disk could make it wait.
pub(crate) fn volume_name(root: &Path) -> Option<String>;

// crates/macos/src/ffi/disks.rs
/// One line of the mount table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mount { pub(crate) root: PathBuf,
    /// The short name, of a source `/dev/<name>` alone; `None` for any other source, which may name a user.
    pub(crate) disk: Option<String>,
    pub(crate) file_system: String, pub(crate) device: i32, pub(crate) flags: u32 }
/// `getfsstat` with `MNT_NOWAIT`: what the kernel keeps, so no volume is waited for. Asked again with more room
/// when the table filled the buffer.
pub(crate) fn mounts() -> io::Result<Vec<Mount>>;

/// A disk as DiskArbitration describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Described { pub(crate) id: String, /// The short name of its whole disk.
    pub(crate) whole: Option<String>, pub(crate) description: DiskDescription, pub(crate) path: Option<PathBuf>,
    pub(crate) mountable: bool, /// The partition's type, as the system writes it.
    pub(crate) content: Option<String>, pub(crate) file_system: Option<String> }
pub(crate) enum Notice { /// It came, or its name or its path changed.
    There(Described), Left { id: String } }
/// Ends the loop of `hear_disks` from another thread, also when it has not begun: the stop is queued on the loop
/// (`CFRunLoopPerformBlock`, then `CFRunLoopWakeUp`), never lost as a bare `CFRunLoopStop` before the start would be.
pub(crate) struct LoopStop(/* the retained loop */);
impl LoopStop { pub(crate) fn stop(&self); }
/// Opens a session on the calling thread's run loop, hands its `LoopStop` to `started`, and calls `hear` on this thread
/// for every disk there is and every later notice, until it is stopped. Registers appeared, disappeared, and changed
/// for the name and the path. The callbacks are unregistered and the session unscheduled before it returns, so `hear`
/// is never called after that.
pub(crate) fn hear_disks(started: impl FnOnce(LoopStop), hear: &mut dyn FnMut(Notice)) -> io::Result<()>;
```

- One `unsafe` operation a block, each with its `// SAFETY:`. `LoopStop` is `Send` by an `unsafe impl` there: the three
  calls it makes may come from any thread. The callbacks' context is the pointer to `hear`, alive as long as the loop.
- `device` is read from `f_fsid` by a cast, as `libc` keeps that field private. No volume is asked for it.
- A value of another type than expected is "nothing said", never a failure.
- **The source of a network mount is dropped where it is read**: it holds a user name.

### What is listed

```rust
// crates/macos/src/disks/table.rs
/// What is known of the disks: the mounts, the descriptions, the list made of both.
pub(crate) struct Table { /* mounts, described by id, epochs by root and by id, the next epoch, list */ }
impl Table {
    /// The list of the mounts alone, kinds by their flags. `None` when no mount is the startup disk (`MNT_ROOTFS`).
    pub(crate) fn of(mounts: Vec<Mount>, startup_name: Option<String>) -> Option<Table>;
    /// Keeps what a notice says; the list changes with the next `look`.
    pub(crate) fn hear(&mut self, notice: Notice);
    /// The list made anew; whether it differs from the one before. Mounts without a startup disk change nothing.
    pub(crate) fn look(&mut self, mounts: Vec<Mount>) -> bool;
    pub(crate) fn list(&self) -> &[DiskInfo];
}
```

- **A mount and its description** are joined by the path, else by the short name: what a file system of the user space
  writes as its source is not sure to be `/dev/…`.
- **Mounted**: the startup disk; then, by path, every mount without `MNT_DONTBROWSE` and `MNT_SNAPSHOT` whose last
  part starts with no dot, wherever it is. **Not mounted**, after them, by id: described, mountable, without a path, its
  device not internal (`internal` is not `Some(true)`), not an EFI partition (`content` `EFI` or
  `C12A7328-F81F-11D2-BA4B-00A0C93EC93B`), and not an `apfs` volume named `Preboot`, `Recovery`, `VM` or `Update`.
- `id`: the description's, else the mount's short name, else the mount point. `device`: the whole disk's, else `id`.
  `label`: the description's, else the startup's name or the last part of the mount point, else the short name.
- `kind`: the description's; without one `Network` when the mount lacks `MNT_LOCAL`, else `Internal`, which offers no
  act. `network` is taken from the mount's flag too.
- `read_only` is `MNT_RDONLY`, **never for the startup disk**.
- `epoch`: a mount keeps its number while its root, its `device` and the join to its disk stay. It gets the next one,
  never used before, when it is new, when `device` differs, or when since the last look its disk left or was described
  at another path. A first description changes nothing, nor does another name. One not mounted has a number by its id.

```rust
// crates/macos/src/disks.rs
/// The Mac's disks: the mount table, kept true by DiskArbitration on a thread of its own.
pub struct MacDisks { /* the table and the watcher, each behind its lock; the stop and the end of the thread */ }
impl MacDisks {
    /// Reads the mount table and starts the thread `commander-disks`; does not wait for it. An error: the table cannot
    /// be read, it has no startup disk, or no thread starts. `deaf` is called once, on that thread, when the session
    /// cannot be opened: the list stays as it is then, without acts and notices.
    pub fn new(deaf: impl FnOnce(io::Error) + Send + 'static) -> io::Result<MacDisks>;
    /// Stops the thread and waits for its end, at most `limit`; a second call does nothing.
    pub fn close(&self, limit: Duration);
}
impl Disks for MacDisks { /* `act`: `Err(DiskError::Unsupported)` until 05/01 */ }
impl Drop for MacDisks { /* the stop, without waiting */ }
```

- After each notice the thread reads the mounts again, changes the list under the lock for a moment, lets go of it, and
  calls the watcher when the list differs. The watcher is called with no lock held and may call `list`. No polling.
- A mount table that cannot be read later leaves the list as it was. A session that cannot be opened calls `deaf` and
  ends the thread: the list stays the mount table's, its volumes without acts. Nothing is printed here; the app tells it
  (02/01).
- What `hear` does runs inside `catch_unwind`, so a notice that panics ends alone and nothing unwinds into the system's
  loop.

### The reading probe

`disks::probe::reads_the_disks`, `#[ignore = "reads this Mac's disks; run by hand"]`, stops with how to run it unless
`COMMANDER_DISKS_PROBE` is `now` or `watch`. It builds a `MacDisks` and prints, for each mount and each disk not
mounted, one line of fixed words: its number in the run; `kind`; `protocol` as one of `apple-fabric`, `pci-express`,
`nvme`, `sata`, `usb`, `thunderbolt`, `secure-digital`, `virtual-interface`, `none`, else `another`; `image-model`,
`removable`, `ejectable`, `internal`, `network`, `mountable`, `mounted`, `read-only`, `startup`, `hidden`, each
`yes`, `no` or `unsaid`; the file system as one of `apfs`, `hfs`, `msdos`, `exfat`, `ntfs`, `smbfs`, `webdav`, else
`another`; `joined-by` `path`, `name` or `nothing`; and the number of the first line with the same whole disk. Then
`told-at-start`: how many disks the session told by itself. `watch` prints the same again at each change of the list and
ends after four or after 60 s without one (it waits on a channel).

**Runs of this step**: `now` once; `watch` once, during which the runner attaches one small image made for it in the
scratchpad, `hdiutil attach -nobrowse -mountpoint <a folder of its own>`, and detaches it. A hidden mount changes no
list, so for this run the probe hears the notices itself and prints `heard there` and `heard left`. No other disk is
touched. A session that cannot be opened is the line `deaf`. The answers go to the design's table: the description of an
internal disk; that every disk is told at the start; how FAT is joined; that the image is heard to come and go. **In the
repository and in the report only these words and yes or no**, never how many disks the user has.

The fixtures hold the fields of `DiskDescription` as the probe's words say them, the label written `DISK`, the model
left out but for `Disk Image`, and `kind`, the one expected. 06/03 adds those of real disks.

## Tests

- `crates/core/src/disks.rs`, negative: `a_disk_the_system_says_nothing_of_is_external`,
  `a_mount_point_is_not_in_the_debug_text_of_an_id`. Positive: `a_network_volume_is_network_whatever_else_is_said`,
  `an_image_is_known_by_its_protocol_or_its_model`, `a_card_in_the_macs_own_reader_is_removable`,
  `a_removable_or_ejectable_disk_is_removable`, `another_disk_inside_the_mac_is_internal`.
- `crates/macos/src/disks/table.rs`, negative: `mounts_without_a_startup_disk_are_refused`,
  `a_hidden_mount_a_snapshot_and_a_dot_name_are_not_listed`, `an_efi_partition_and_the_systems_volumes_are_not_listed`,
  `a_partition_of_an_internal_disk_that_is_not_mounted_is_not_listed`, `the_startup_disk_is_never_read_only`,
  `a_volume_without_a_description_is_internal_or_network`, `a_table_without_a_startup_disk_changes_nothing`,
  `a_first_description_keeps_the_epoch`, `another_name_keeps_the_epoch`. Positive:
  `the_startup_disk_comes_first_then_the_mounts_by_path`, `a_volume_mounted_elsewhere_is_listed`,
  `a_mountable_partition_is_listed_without_a_root`, `the_volumes_of_one_disk_have_one_device`,
  `a_mount_is_joined_by_its_path_before_its_name`, `another_device_at_one_path_has_another_epoch`,
  `a_disk_that_left_between_two_looks_has_another_epoch`, `no_epoch_is_used_twice`,
  `the_same_mounts_again_are_no_change`.
- `crates/macos/src/disks.rs`, on a thread that hears from a channel in place of the session (`MacDisks::hearing`, under
  `#[cfg(test)]`, given the mounts and the notices), negative: `an_act_is_unsupported`,
  `a_notice_that_changes_nothing_calls_no_watcher` (a barrier: the next notice that does),
  `a_second_close_does_nothing`, `a_session_that_cannot_open_is_told_once_and_the_list_stays`,
  `a_notice_that_panics_ends_alone`. Positive: `the_watcher_is_called_after_a_change_and_may_read_the_list`,
  `a_later_watcher_replaces_the_first`, `close_ends_the_thread`.
- `crates/macos/src/ffi/disks.rs`, negative: `the_source_of_a_network_mount_is_not_kept` (the pure reading of a source).
- `crates/macos/src/disks/probe.rs`, negative: `without_its_word_the_probe_reads_nothing`,
  `an_unknown_protocol_is_another`. Positive: `every_recorded_description_has_its_kind` (`fixtures/disks/*.toml`),
  `reads_the_disks` (ignored).

No test a hook runs calls `MacDisks::new`, `mounts` or `hear_disks`.

## Checks

- `cargo nextest run -p commander-core disks`, `cargo nextest run -p commander-macos`
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `taplo fmt --check`
- `npm run check:crate-deps`, `npm run check:deny`, `npm run check:machete`, `npm run check:typos`
- By hand, once each: `COMMANDER_DISKS_PROBE=now cargo nextest run -p commander-macos --run-ignored only --no-capture
  -E 'test(=disks::probe::reads_the_disks)'`, and the same with `watch`
- `git diff --cached` read once: no label, server, maker or model of a disk

## Docs

- `docs/dependencies.md`: the three crates, their licences and who uses them; `block2` and `objc2-core-foundation` move
  to the direct ones; the number of packages; the date.
- `docs/architecture/README.md`, "Crates": the core's `Disks`, `MacDisks` in `commander-macos`, "not composed yet".
- `docs/restrictions/privacy.md`, a new "Disks": what is read unasked (name, kind, mount), the source of a network
  mount never kept, what the probe prints, the test that holds it.
- `docs/testing.md`, "Measurements": the reading probe, its two words, the command; the list of what no hook starts;
  "`fixtures/disks/`".
- The design's "Measured first": the rows answered leave the second table.

## Commit

`feat(macos): the disks macOS names`

The step is one task. It may land as two commits: A the core (`feat(core): the port of the disks`), B everything else.

## Pre-flight

- The image of the `watch` run is allowed: one small, hidden, at a folder of the runner's own, detached by name after
  it.
- `MacDisks::new` takes `deaf`: the design has a session that cannot be opened told on stderr, and only the app prints.
- `FakeDisks`, `SpaceProbe` and `ZoneInfo.epoch` are 02/01's. Here nothing outside `commander-core` and
  `commander-macos` changes.

## Notes from the implementation

- **What the probe answered** is in the design, "Measured first". One answer is not what this step assumed: a mount out
  of sight does change the list for a moment. The system tells of a volume before it mounts it and after it unmounted
  it, mountable and without a path, so it is listed as not mounted in between. No rule was made for it here:
  `LocalZones` shows no such volume before 05/04, which needs the ruling.
- `watch` prints the line of the disk it heard after `heard there`, so the image's own answers are seen.
- **Features**: `DADissenter` and `libc` of `objc2-disk-arbitration` are left out, as nothing uses them yet; 05/01 adds
  them. None was added.
- `deaf` is called too when the session's loop ends without being asked to: the list would grow old in silence.
- `close` takes the watcher away before it stops the thread, as the phones' does.
- A disk with neither a short name nor a path is heard as `Left` with an empty id: a share that was unmounted says no
  more, and the mounts still have to be looked at. What was said of a volume known by its path alone goes with its
  mount.
- Of two mounts at one path only the later is listed: it covers the other.
- A first description may have another id than the mount's short name (the startup disk's is a snapshot of its volume);
  it keeps the epoch all the same.
- Tests beyond the list: the stop queued before the loop runs, a close before the thread can be stopped, a share that
  went, two mounts at one path, a hidden mount that is not "not mounted", a line of the probe without any text of a
  disk.
- `.config/nextest.toml`: the probe is not ended after two minutes, as `watch` waits for a person.
- A panic on the thread: in a notice it ends with the notice, in the callback itself, before the system's frames; anywhere
  else in the session it goes to `deaf`, as a session that cannot be opened does.
