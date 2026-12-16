# 022/02/01 — The list

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, engine, system, testing, e2e,
app, docs

`LocalZones` takes its volumes from `Disks`: labels for names, mounts anywhere, and an epoch by which the engine tells a
volume mounted anew from the one before it. The folder `/Volumes`, its watch, the crate `notify` and the startup root go
from the app and from the tests. The design: [`../00-design.md`](../00-design.md), "The core: disks" ("What is listed",
"Names", "Keys"), "The zones of the disk", "Test doubles and fixtures".

**After this step** a tab has the volume's label, and a volume mounted in another folder has a tab.

## Consumes

- 01/01: `Disks { list, watch, act }`, `DisksWatcher`, `DiskInfo { id, device, label, kind, root, epoch, read_only,
  startup }`, `DiskId`, `DiskError::Unsupported`, `VolumeKind`, `ZoneAct`; `MacDisks::new(deaf) ->
  io::Result<MacDisks>`, `MacDisks::close(&self, limit: Duration)`. What macOS hides (`MNT_DONTBROWSE`, snapshots, dot
  names) is left out by `MacDisks`: `DiskInfo` has no mark for it, and this step lists what it is given.
- As built: `Zones`, `ZoneInfo`, `JoinedZones`, `ZoneTable::refresh`, `LocalZones`, `VolumeProbe`, `compose`, `Places`.

## Files

- `crates/core/src/zone.rs` — `ZoneInfo.epoch`; `crates/core/src/disks.rs` — `SpaceProbe`; `lib.rs` exports it.
- `crates/system/src/local_zones.rs` (rewritten), `local_zones/names.rs` (new), `probe.rs` (`SystemSpace`), `lib.rs`,
  `local_volumes.rs` (its test of the device reads `MetadataExt::dev`), `Cargo.toml`;
  `crates/system/tests/watching.rs` — removed.
- `crates/engine/src/zones.rs` — the epoch in `refresh`.
- `crates/testing/src/fake_disks.rs`, `fake_space.rs` (new), `lib.rs`.
- `app/tauri/src/compose.rs`, `compose/tests.rs`, `commands.rs` (its tests' `Paths`), `lib.rs`.
- `crates/e2e/tests/it/probe.rs` — removed; `browse.rs`, `sandboxes/run.rs`, `phones/support.rs`, `main.rs`.
- `Cargo.toml`, `Cargo.lock` (by cargo) — `notify` goes.
- Every literal of `ZoneInfo` takes `epoch: 0`: `crates/core/src/{zone,joined_zones}.rs`,
  `crates/mtp/src/zones/list.rs`, `crates/testing/src/fake_zones.rs`, `crates/engine/src/{engine,operations,actions,
  zones,testing}.rs`, `crates/engine/tests/it/{breakdown,questions,browsing,sorting}.rs`,
  `crates/engine/tests/it/support/mod.rs`, `crates/operations/src/zones/tests.rs`,
  `crates/operations/tests/it/zones/support.rs`.

## Produces

```rust
// crates/core/src/zone.rs, in ZoneInfo
/// Another number at each mount of a volume: the same key with another epoch is another place. 0 for a phone's storage.
pub epoch: u64,

// crates/core/src/disks.rs
/// What the zones ask of the system about a volume: its space. In the core, as the tests' fakes know only the core.
pub trait SpaceProbe: Send + Sync {
    /// The free and total space of the volume mounted at `root`; `None` when it cannot be read. May wait for the disk.
    fn space(&self, root: &Path) -> Option<Space>;
}

// crates/system/src/probe.rs: in place of VolumeProbe and SystemProbe
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemSpace;                                  // SpaceProbe by statfs, the body of today's SystemProbe::space

// crates/system/src/local_zones.rs
pub struct LocalZones { disks: Arc<dyn Disks>, probe: Arc<dyn SpaceProbe> }
impl LocalZones { pub fn new(disks: Arc<dyn Disks>, probe: Arc<dyn SpaceProbe>) -> Self; }

// crates/system/src/local_zones/names.rs
/// The name of each of `disks`, in their order.
pub(super) fn names_of(disks: &[DiskInfo]) -> Vec<String>;

// crates/testing/src/fake_disks.rs
/// `Disks` in memory. An act answers `Unsupported` until the acts exist (plan 05).
#[derive(Default)]
pub struct FakeDisks { /* disks, the last epoch given, the watcher */ }
impl FakeDisks {
    pub fn new() -> Self;
    #[must_use] pub fn with(self, disk: DiskInfo) -> Self;        // the watcher is not called
    pub fn plug(&self, disk: DiskInfo);                           // a disk of one id is replaced; calls the watcher
    pub fn unplug(&self, id: &DiskId);                            // an unknown id changes and calls nothing
    pub fn remount(&self, id: &DiskId);                           // the same path, the next epoch; calls the watcher
}
/// An ordinary mounted volume: its id and device from `label`, epoch 1, writable, not the startup disk.
pub fn disk(root: &Path, label: &str, kind: VolumeKind) -> DiskInfo;
/// The disk the system starts from: internal, writable, epoch 1.
pub fn startup_volume(root: &Path, label: &str) -> DiskInfo;

// crates/testing/src/fake_space.rs
/// `SpaceProbe` by prefix: the longest one wins, a path under none has no space.
#[derive(Default)]
pub struct FakeSpace { /* … */ }
impl FakeSpace { pub fn new() -> Self; #[must_use] pub fn with(self, prefix: &Path, space: Space) -> Self; }

// app/tauri/src/compose.rs
/// The Mac's disks, and whether they are real.
pub enum HostDisks { Real(Arc<MacDisks>), Simulated(Arc<dyn Disks>) }   // Debug prints the variant alone, as Usb's
pub struct Host { pub disks: HostDisks, pub space: Arc<dyn SpaceProbe>, /* then as today, without `probe` */ }
impl Host { pub fn system() -> io::Result<Host>; }                      // MacDisks::new may fail
/// The session of the disks' notices could not be opened.
fn tell_disks_unheard(error: io::Error);                                // by `tell`, as `tell_no_log`
pub struct Paths { pub data_folder: DataFolder, pub home: PathBuf }     // `volumes`, `startup_root` go; Places the same
pub struct Composition { /* as today, then: */ pub disks: Option<Arc<MacDisks>> }  // the real ones, for the quit
pub(crate) fn shut_down(engine: &Engine, phones: &PhoneZones, disks: Option<&MacDisks>);
```

**`list`.** The startup disk first, then the other disks with a `root`, in the order `Disks` gives them. Startup: kind
`StartupDisk`. Another: `Volume`. Key and root are the mount point, `state` `Ready`, `epoch` the disk's. A disk whose
`root` is `None` is left out (05/04 lists it), so no path is ever looked for under an empty root.

**`source`.** `LocalFolderSource` when a listed disk has the key; from memory, no path is read.

**Names.** The label. Where several have one label, each of them shows the last part of its mount point; one without a
last part (`/`) keeps the label. Where these are equal too (an image in a folder of the home beside a stick in
`/Volumes`), each shows its whole mount point.

**The epoch in `ZoneTable::refresh`.** A key keeps its `ZoneId` only while its epoch is the same. Another epoch: the old
id is in `gone`, the new one comes from the counter, `changed` is true though the two views may read the same. So a
panel on it goes home, a run on it ends and no id is used again, by the code that exists. A counter that is used up
leaves the table as it was.

**The app.** `Host::system()` is called by `setup` alone; its error stops the start (`ComposeError::Disks`,
`#[error("the disks could not be read: {0}")]`). `setup` gets `MacDisks::new(tell_disks_unheard)`, which writes one line
by `tell`: "the disks are not heard: {error}; one plugged in or taken out shows up after the next start". At the quit
the disks are closed after the phones, with what is left of `QUIT`. The line on stderr about the folder that is not
watched goes with `LocalZones::live`; this one takes its place.

**The tests' disks.** `test_host(root: &Path)` and the hosts of `crates/e2e` have `HostDisks::Simulated` with one
`startup_volume` at the root their `startup_root` named. In the sandboxes' runner its label is the sandbox's path, as
the name is today, so no golden changes. `browse.rs` has the disk "Disk" and a volume "USB" on a `FakeDisks`, without
links in a `Volumes` folder. Every path has the space of today's `Probe::space()`, a constant that moves into
`support/mod.rs`.

## Concurrency: what the tests must prove

| Risk | Rule |
| --- | --- |
| lock order | `FakeDisks` and `LocalZones` call the watcher with no lock held; a watcher may call `list` |
| a change between the first `list` and `watch` is lost | `MacDisks` swaps its list before it calls the watcher, and the end of each start listing reads the zones again; 03/01 adds a wake right after `watch` |
| a stale result | the remount of a path between two looks is another epoch, whatever the two looks saw |
| a thread that never returns | no new thread here; `MacDisks::close` has the limit of the quit, and is called once |

## Tests

`crates/system/src/local_zones.rs`, negative: `a_disk_that_is_not_mounted_is_not_listed`,
`a_key_no_longer_listed_has_no_source`, `the_space_is_none_when_the_probe_says_none`,
`a_list_without_a_startup_disk_lists_the_volumes_alone`, `an_unplugged_disk_is_gone_from_the_next_list`. Positive:
`the_startup_disk_comes_first_whatever_the_order_of_the_disks`, `a_volume_mounted_in_a_folder_of_the_home_is_a_zone`,
`a_zone_has_the_epoch_of_its_disk`, `the_watcher_is_called_when_a_disk_comes`,
`a_watcher_may_read_the_zones_it_was_called_about`.

`crates/system/src/local_zones/names.rs`, negative: `two_of_one_label_show_their_mount_points`,
`the_startup_disk_keeps_its_label_beside_one_of_the_same`, `one_label_and_one_last_part_show_the_whole_path`.
Positive: `a_label_alone_is_the_name`.

`crates/system/src/probe.rs`: `a_missing_path_has_no_space`; `a_temporary_folder_has_a_space`.

`crates/engine/src/zones.rs`, negative: `a_key_with_another_epoch_is_a_gone_zone_and_a_new_one` (the id in `gone`,
another id in the table, `changed`), `a_refresh_that_runs_out_of_ids_at_a_new_epoch_leaves_the_table_as_it_was`.
Positive: `the_same_epoch_keeps_the_id`.

`crates/engine/tests/it/browsing.rs`, negative: `a_stick_mounted_anew_at_the_same_path_sends_its_panels_home`
(`FakeZones::add` with the same key and the next epoch). `crates/engine/src/operations.rs`, negative:
`a_stick_mounted_anew_ends_its_operation` (`OPERATION_ZONE_GONE`).

`crates/testing`, `fake_disks.rs`, negative: `unplugging_an_unknown_disk_calls_no_watcher`, `an_act_is_unsupported`;
positive: `a_remount_keeps_the_path_and_changes_the_epoch`, `a_watcher_may_list`. `fake_space.rs`:
`a_path_under_no_prefix_has_no_space`; `the_longest_prefix_wins`.

`app/tauri/src/compose/tests.rs`, negative: `without_a_startup_disk_the_app_does_not_start`; positive:
`a_simulated_volume_is_a_zone`, `the_simulated_disks_have_nothing_to_close`,
`disks_that_are_not_heard_are_one_line` (the words, written to a buffer). No test calls `Host::system`.

`crates/e2e/tests/it/browse.rs` keeps `the_zones_list_the_disk_and_the_usb_volume`.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-engine -p commander-testing -p commander-mtp
  -p commander-operations -p commander-app`
- `npm run test:e2e:core`, and `git diff --stat -- fixtures`: empty
- `npm run lint:rust`, `npm run check:crate-deps`, `npm run check:machete`, `npm run check:deny`
- `grep -rn "notify\b" Cargo.toml crates/*/Cargo.toml` and `grep -rn "/Volumes\"" app/tauri/src`: nothing

## Docs

- `docs/architecture/README.md`: "Zones" (the port `Disks`, no folder watched, names, the epoch), the rows of
  `commander-system`, `commander-testing` and `commander-app`, the table of the modes (no `/Volumes`, no `/`).
- `docs/dependencies.md`: the row of `notify` goes.
- `docs/hacks/README.md`: "A volumes folder not watched is told on stderr" is rewritten as "Disks that are not heard are
  told on stderr": the line of `tell_disks_unheard`, why (there is no log), and what a clean-up would hide.
- `docs/known-issues/system-folder-watches-answer-slowly.md`: `fixed` by this step, moved to `fixed/`, its row with it.
- `docs/testing.md`: `FakeDisks`, `FakeSpace`; no watch is tested any more.

## Commit

`feat(system): the volumes come from the system's disks, wherever they are mounted`

## Pre-flight

- `FakeDisks` is born here without acts (`Unsupported`); `refusing`, `held`, `acts` and `assert_kept` are 05/01's.
- `disk` makes the id and the device from the label: a test with two volumes of one label, or of one disk, sets the
  fields itself (`DiskInfo { id, device, ..disk(…) }`).
- `LocalZones::new` has two arguments here; 03/03 adds the limits. `SpaceProbe` lives in the core, as the fakes know
  only the core.
- `tell` is today's one print of the app; no second one is added.

## Notes from the implementation

- **The breakdown** kept its zone by the key, so it would have gone on over the volume mounted anew at the same path. It
  keeps the `ZoneId` now (`crates/engine/src/breakdown.rs`): with another epoch it ends partial, and a folder opened in
  it after that is unreadable. `ZoneTable::is_ready` takes the id.
- **Names** are compared among all that are shown, not among those of one label alone: `CARD` at `CARD 1` beside a
  volume that is called `CARD 1` would else be two tabs of one name. Both then show their whole mount points.
- The startup disk keeps its label in the last case too: `/` has no last part, and as a name it says nothing.
- `Places::macos` went with the two paths it named. The space of the end-to-end tests is a function, as
  `ByteSize::new` is not `const`.
- Tests beyond the list: the two names above, two volumes of one label as zones, a disk of one id that is replaced, the
  breakdown of a disk mounted anew.
