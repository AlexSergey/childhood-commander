# 010/07/01 — A volume's identity

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, system, macos,
testing, docs

A volume is told by its UUID (decision 15). DiskArbitration's description of a volume holds it
(`kDADiskDescriptionVolumeUUIDKey`); `commander-macos` reads it with the other keys, `DiskInfo` and `VolumeInfo` carry
it, a kept folder keeps it, and a kept folder is found again by it first: on the same volume mounted elsewhere, and
never on another volume that took the same mount point. The design: [`../00-design.md`](../00-design.md), "What is
built and what changes" (plan 022), "Kept between launches" (the rule of the match), "The core" (`VolumeInfo.uuid`,
`DiskInfo.uuid`), "Risks" (the UUID); decision 15; agent's call 12.

**After this step** a panel kept on a stick opens on that stick wherever it is mounted, and on no other stick of the
same name.

## Consumes

- 06/01: `KeptFolder { zone, volume, path }` (`crates/core/src/kept.rs`), the store's `volume` key.
- 06/02: `kept_of`, `location_of` (`crates/engine/src/navigation/kept.rs`), `ZoneTable::find`.
- As built: `Described`, `described`, the macro `said!` (`crates/macos/src/ffi/disks.rs`), `Table::mounted_info` and
  the not-mounted list (`crates/macos/src/disks/table.rs`), `DiskInfo` (`crates/core/src/disks.rs`), `VolumeInfo`
  (`crates/core/src/zone.rs`), `LocalZones::list`, `not_mounted_zone` (`crates/system/src/local_zones.rs`),
  `FakeDisks`, `disk`, `startup_volume` (`crates/testing/src/fake_disks.rs`), `FakeZones`, `not_mounted`
  (`crates/testing/src/fake_zones.rs`).

## Files

- `Cargo.toml` (the workspace's `objc2-core-foundation` gains the feature `CFUUID`), `Cargo.lock` as cargo writes it,
  `docs/dependencies.md` (that row's features).
- `crates/macos/src/ffi/disks.rs` (`Described.uuid`, `uuid_of`, tests), `crates/macos/src/disks/table.rs`,
  `crates/macos/src/disks/table/tests.rs`, `crates/macos/src/disks/tests.rs`, `crates/macos/src/disks/acts.rs` (test
  literals).
- `crates/core/src/disks.rs` (`DiskInfo.uuid`), `crates/core/src/zone.rs` (`VolumeInfo.uuid`),
  `crates/core/src/kept.rs` (`KeptFolder::{same_volume, inner_path}`).
- `crates/system/src/local_zones.rs` (both `VolumeInfo`s, tests).
- `crates/testing/src/fake_disks.rs` (`disk`: `uuid: None`), `crates/testing/src/fake_zones.rs` (`not_mounted` keeps
  the UUID; its test literal).
- `crates/engine/src/zones.rs` (`ZoneTable::with_volume`, test literals), `crates/engine/src/navigation/kept.rs`.
- Every other full literal of `VolumeInfo` or `DiskInfo` gains `uuid: None`: `crates/engine/src/{zone_acts,operations,
  listing}.rs`, `crates/engine/tests/it/{context_menu,slow_volumes,zone_acts}.rs`,
  `crates/operations/src/guarded_disks/tests.rs` (by `disk`, nothing to change unless a full literal appears).

## Produces

```rust
// crates/core/src/disks.rs, DiskInfo
    /// The volume's UUID as macOS gives it (upper-case, with dashes); `None` for the startup disk and a volume that
    /// has none (some network volumes, a FAT stick without a serial) or whose description is not in yet.
    pub uuid: Option<String>,

// crates/core/src/zone.rs, VolumeInfo
    /// The volume's UUID, as `DiskInfo.uuid`; a not-mounted volume keeps it.
    pub uuid: Option<String>,

// crates/core/src/kept.rs
impl KeptFolder {
    /// Whether both are on one volume: the same UUID; or, either without one, the same key.
    pub fn same_volume(&self, other: &KeptFolder) -> bool;
    /// The path below the zone's root: `path` below the key read as a path (a disk zone's key is its mount point,
    /// `/` for the startup disk); `path` itself when the key is not above it (a phone's storage).
    pub fn inner_path(&self) -> &Path;
}

// crates/macos/src/ffi/disks.rs
pub(crate) struct Described { /* …, */
    /// The volume's UUID, upper-case with dashes; `None` when the description has none.
    pub(crate) uuid: Option<String>,
}
/// The UUID of a description's value: `None` for no value and for one that is not a `CFUUID`.
fn uuid_of(value: Option<&CFType>) -> Option<String>;
// in `described`: uuid: uuid_of(said.get(said!(kDADiskDescriptionVolumeUUIDKey)).as_deref()),

// crates/engine/src/zones.rs
impl ZoneTable {
    /// The zone whose volume has this UUID, with its id; the first in key order when two say the same.
    pub(crate) fn with_volume(&self, uuid: &str) -> Option<(ZoneId, &ZoneInfo)>;
}
```

- **`uuid_of`** is `value?.downcast_ref::<CFUUID>()`, then `CFUUID::new_string(None, Some(uuid))` and its text. Both
  calls are safe functions of the bindings: **no new `unsafe` block**. The only `unsafe` the read needs is the key
  constant's, through the existing `said!` macro, whose block and `// SAFETY:` comment are already there. macOS writes
  the string upper-case with dashes; it is kept as given.
- **`Table`** (`disks/table.rs`): a mounted volume's `DiskInfo.uuid` is its description's `uuid`, `None` for the
  startup disk (its key `/` is enough) and for a mount without a description; a not-mounted one's is its
  description's.
- **`LocalZones`**: both `VolumeInfo`s take `disk.uuid`; the startup disk has no `VolumeInfo`. A phone's zone has none.
- **The match** (`navigation/kept.rs`), replacing 06/02's key alone:
  - `kept_of` fills `volume` with the zone's `volume.uuid`.
  - `location_of`: a kept folder with a UUID is found on the zone `with_volume` names, its path moved to that zone's
    root (`root.join(kept.inner_path())`); with no zone of that UUID, on the zone of its key **only when that zone's
    UUID is not known** (`None`: not in yet, or none); a zone of its key with another UUID is not it. A kept folder
    without a UUID is found by its key alone. Then 06/02's rule holds: mounted, and on the disk its root above the
    path.
  - **Why an unknown UUID matches by key** (gap 07-2): `MacDisks` lists the mount table at once and the descriptions
    later, on its own thread, so at the start a stick has no UUID yet. Restoring a panel there is harmless; removing a
    favourite is not, and 07/05's look asks `same_volume` with both UUIDs known (or neither).

## Tests

`crates/macos/src/ffi/disks.rs`, negative: `a_volume_without_a_uuid_is_none` (no value; a `CFString` in its place);
positive: `a_volumes_uuid_is_read_upper_case_with_dashes` (a `CFUUID::from_string` of a known text).

`crates/macos/src/disks/table/tests.rs`, negative: `the_startup_disk_has_no_uuid`,
`a_mount_without_a_description_has_no_uuid`; positive: `a_mounted_volume_has_its_descriptions_uuid`,
`a_volume_not_mounted_keeps_its_uuid`.

`crates/system/src/local_zones.rs`, positive: `a_volumes_zone_carries_its_uuid` (mounted and not mounted).

`crates/core/src/kept.rs`, negative: `two_uuids_are_two_volumes_at_one_mount_point`,
`a_phones_path_is_its_own_inner_path`; positive: `one_uuid_is_one_volume_at_two_mount_points`,
`a_folder_without_a_uuid_is_on_the_volume_of_its_key`.

`crates/engine/src/navigation/kept.rs`, negative:
`a_kept_folder_of_another_volume_at_the_same_mount_point_is_not_found`,
`a_kept_folder_on_a_volume_not_mounted_is_not_found`; positive: `a_volume_mounted_elsewhere_is_found_by_its_uuid`,
`a_zone_whose_uuid_is_not_known_yet_is_found_by_its_key`, `kept_of_keeps_the_volumes_uuid`.

## Checks

- `cargo nextest run -p commander-macos -p commander-core -p commander-system -p commander-testing -p commander-engine
  -p commander-operations`
- `npm run test:e2e:core` (every golden unchanged: the UUID is never sent to the UI nor to an agent)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`,
  `npm run check:crate-deps` (no new `unsafe` and no new allowlisted call), `npm run check:deny`, `npm run check:locks`
- By the controller with the user at the Mac (never in a test, never by an implementer, which touches no real disk): a
  throw-away program in `NO_COMMIT/` prints `MacDisks::list()` with a stick plugged in; its `uuid` is the "Volume UUID"
  of `diskutil info` for that stick. The result goes in the plan's conclusions.

## Docs

- `docs/dependencies.md`: `objc2-core-foundation`'s features gain `CFUUID` (the volume's UUID).
- `docs/architecture/README.md`: `DiskInfo` and `VolumeInfo` carry the UUID; a kept folder is found by it first.
  The rest is 08/02's.

## Commit

`feat(macos): a volume is told by its UUID`

## Pre-flight

- The feature `CFUUID` of `objc2-core-foundation` is allowed (ruling C20); no new crate, no new version;
  `docs/dependencies.md`'s row says it in this commit.
- No new `unsafe` block: the key's constant goes through the existing `said!`, the downcast and the string are safe
  calls (`commander-macos`'s `ffi` alone reads DiskArbitration, ruling C5).
- A zone whose UUID is not known yet matches by its key for a restore, never for a removal (ruling C17; 07/05 asks
  `same_volume` with both known, or neither).
- Every `DiskInfo` and `VolumeInfo` literal gains `uuid: None`; the UUID is never sent to the UI or an agent, so no
  golden and no binding changes.
