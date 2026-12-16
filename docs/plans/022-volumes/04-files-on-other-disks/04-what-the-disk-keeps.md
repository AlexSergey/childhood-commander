# 022/04/04 — What the disk keeps

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, macos, system, operations,
testing, docs

FAT and exFAT keep no permissions and no owner, FAT a date to the even second, and both keep the marks of `x` in a file
`._x`. A loss that the disk makes for every file is said once, and a date it rounded is no loss. `._x` goes with its
`x`, and one that lies alone is the user's: it is never lost. The design: [`../00-design.md`](../00-design.md), "Files
on other disks", 3; decision 10.

**After this step** a copy to a stick has one line about what the stick does not keep, a folder with `._` files is
deleted whole, and no operation loses a `._x` that lies alone.

**It lands as two commits, each a task of its own**: part A, what is kept; part B, the `._` files. "Files" and "Tests"
say which is whose; the key `kept-partly-disk` is A's, the other two are B's, and so is `VolumeFacts.sidecars` read for
the first time (it is made in A).

## Consumes

- 04/02: `rename_new`'s way round, `RenameError`, `Plain::fat()`. 04/03: `swap`, `left_aside`.
- 01/02: the rows on the dates, the permissions, the flags, the two capabilities and `._x` hold.
- As built: `path_limits`, `VolumeFacts`, `LocalVolumes`, `Kept`, `report_kept`, `walk`, `select.rs`, `Run::line`.

## Files

- Part A: `crates/macos/src/{volume,ffi}.rs`; `crates/core/src/{volume,disk}.rs`; `crates/system/src/local_volumes.rs`;
  `crates/testing/src/{fake_volumes,lib}.rs`; `crates/operations/src/executor.rs`, `executor/{copy,test_run}.rs`,
  `zones/place.rs`, `disk_copier.rs` (its tests).
- Part B: `crates/operations/src/sidecar.rs` (new), `deletion.rs`, `deletion/by_name.rs`, `executor/{copy,delete,make,
  plan,transfer,walk,write}.rs`, `executor/copy/{file,old}.rs`, `executor/plan/select.rs`, `zones/{copy,disk_files,make,
  plan}.rs`, `zones/plan/select.rs`, `trash.rs`; `crates/core/src/zone_files.rs`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json`. Docs, below.

## Produces

```rust
// crates/core/src/volume.rs
/// What a volume keeps of a file beside its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeKeeps { /// Permissions, the owner and the ACL.
    pub permissions: bool, /// The seconds a date is rounded down to.
    pub date_step: u8 }
impl VolumeKeeps { /// All of it, to the second.
    pub const ALL: VolumeKeeps; }
pub struct VolumeFacts { /* as today, then: */ pub keeps: VolumeKeeps,
    /// The marks of `x` lie in a file `._x` beside it.
    pub sidecars: bool }

// crates/macos/src/volume.rs, PathLimits gains; `None`: the volume does not say
    pub permissions: Option<bool>,
    pub extended_attributes: Option<bool>,
// crates/macos/src/ffi.rs
/// The capabilities of the volume of `fd` (`fgetattrlist`, `ATTR_VOL_CAPABILITIES`), each with whether it is said.
pub(crate) fn volume_capabilities(fd: BorrowedFd<'_>) -> io::Result<VolumeCapabilities>;

// crates/core/src/disk.rs
pub enum Kept { All, Partly { lost: Vec<Metadata>, /// The disk keeps none of it, of no file.
    by_disk: bool } }
impl Kept {
    pub fn of(source: &MetadataFacts, copy: &MetadataFacts, owner_settable: bool, keeps: &VolumeKeeps) -> Kept;
    /// `core.report.kept-partly`; `None` when `lost` is empty, whatever the disk does not keep.
    pub fn text(&self, name: &str) -> Option<Text>; }

// crates/testing/src/fake_volumes.rs
/// FAT32 and exFAT as they were measured: no clone, no Trash, no permissions, `._` files; FAT dates to two seconds.
pub fn fat_volume(device: u64) -> VolumeFacts;
pub fn exfat_volume(device: u64) -> VolumeFacts;

// crates/operations/src/sidecar.rs
/// Why a name is not made on a volume with `._` files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Clash { /// `._x` lies alone: the system would remove it once `x` is made.
    Lone { sidecar: OsString }, /// The name is `._x`, and `x` is there: it would turn into its marks.
    Of { of: OsString } }
impl Clash { pub(crate) fn text(&self, name: &str) -> Text; }
/// `x` for `._x`; `None` for any other name, for `._` and `._.`, and for `._._x`.
pub(crate) fn owner_of(name: &OsStr) -> Option<&OsStr>;
/// What `name` would meet in the opened folder, looked at now; never through a link. A look that fails is an error.
pub(crate) fn clash(folder: BorrowedFd<'_>, name: &OsStr) -> io::Result<Option<Clash>>;
/// Whether the file at `path` holds the marks of another one: it starts with the bytes `00 05 16 07`.
pub(crate) fn holds_marks(path: &Path) -> bool;
/// The names of one folder without each `._x` whose `x` is among them (case ignored, `fold_name`) and that
/// `holds_marks`.
pub(crate) fn without_sidecars(folder: &Path, names: Vec<OsString>) -> Vec<OsString>;

// crates/operations/src/executor/walk.rs
/// As today; `sidecars`: the names of each folder by `without_sidecars`.
pub(crate) fn walk(root: &Path, sidecars: bool, cancel: &CancelToken) -> Result<Vec<Found>, WalkError>;

// deletion.rs, RenameError; crates/core/src/zone_files.rs, ZoneError
    /// Nothing was renamed, for a `._` file.
    #[error("a file of marks is in the way")]
    Sidecar(Clash),                                     // RenameError
    LoneSidecar { sidecar: String }, SidecarOf { of: String }, // ZoneError
```

| Key | Arguments | English |
| --- | --- | --- |
| `core.report.kept-partly-disk` (`REPORT_KEPT_PARTLY_DISK`) | — | That disk does not keep permissions, owners and marks. |
| `core.report.failed.lone-sidecar` (`REPORT_FAILED_LONE_SIDECAR`) | `name`, `sidecar` | “{name}” was not made: macOS would remove “{sidecar}”, which is there alone. |
| `core.report.skipped.sidecar` (`REPORT_SKIPPED_SIDECAR`) | `name`, `of` | “{name}” was left out: that disk would take it for the marks of “{of}”. |

**Part A.**

- `LocalVolumes`: `keeps.permissions` is false only when the volume says `VOL_CAP_FMT_NO_PERMISSIONS`; `sidecars` is
  true unless it says that it has `VOL_CAP_INT_EXTENDED_ATTR`; `date_step` is 2 for `msdos`, else 1. A volume that
  does not say: permissions kept, `._` files (fails closed, by the final review; it was "no `._` files" when this step
  was built).
- `Kept::of`: a date is kept when it is no later than the source's and earlier by less than `date_step` seconds. With
  `permissions: false` a loss of `Permissions`, `Owner`, `Acl` or `Flags` sets `by_disk` and is not in `lost`. Every
  other loss is in `lost`, per file, as today.
- `report_kept` takes the facts of the plan: the first `by_disk` of a run is one line `kept-partly-disk`
  (`LineKind::KeptPartly`, `Run.has_said_the_disk`), then none. A folder counts as a file does.

**Part B. What is left out.** On a volume with `sidecars`, `._x` beside its `x` when it `holds_marks`: the system
copies, moves and removes it with `x`. **A `._x` that holds no marks is a file of the user's that only looks like one**:
the system removes it with `x` all the same, so it stays an item of its own, copied before `x` goes (`.` comes first in
byte order).

| Where | How |
| --- | --- |
| `walk` (`executor/walk.rs`) | takes `sidecars: bool`, the facts of the volume of the item's folder; each folder's names by `without_sidecars` |
| the items of a copy, a move, a delete, also to the Trash | an item `._x` that `holds_marks` is left out when `x` is an item too |
| `merge` (`transfer.rs`) | its names by `without_sidecars`: else `._x` would be moved first, lie alone, and be lost when `x` comes |
| `plan::walk`, `judged` (`zones/plan.rs`) | the same on a side that is the disk; `children` itself still lists them, as the names that are taken |

**Before a name is made** on a volume with `sidecars`: something at the name → as today. Else `clash`. The folder is the
one opened for the act, so the look and the act are of one folder. They are two calls: a `._x` that another program
makes in between is lost.

| What makes the name | On a clash |
| --- | --- |
| `rename_new`'s way round (before its steps 4 and 5) | `RenameError::Sidecar`; its callers leave the item out: `Lone` a `Failed` line, `Of` a `Skipped` one, no question. In a Replace it stops the rename it meets, and 04/03's table holds |
| `rename` (`transfer.rs`) | the name is asked again, with the text under the field |
| `make_new_folder` (`copy.rs`) | the folder is left out with all in it, with that line |
| `create` (`make.rs`) | the name is asked again, with the text under the field |
| `place` (`write.rs`) | the run fails with the text |
| `DiskFiles::{create, make_folder, rename}` | `ZoneError::LoneSidecar` (`Fail`) or `SidecarOf` (`Skip`), never tried again; the name question of a new folder or file is asked again |

- **`._x` written to such a volume** from another one: a plan leaves it out when `x` lands in the same folder or is
  there (`without_sidecars_of_others`, `select.rs` of both executors). It is in the question's `refused`, its line is
  `Skipped`, and a move keeps its source. One that lands alone is copied; an `x` that comes later meets it and is left
  out. `x` in a folder the plan did not see is met by `clash`.
- A temporary name (`.x.ccpart-…`) and a name aside are ours: their `._` files are not looked for.
- A copy from such a volume to a phone gives no `._x` file any more: a phone keeps no marks.

## Tests

Part A. `crates/core/src/disk.rs`, negative: `a_date_off_by_the_step_is_lost`, `a_date_later_than_the_source_is_lost`,
`a_loss_of_permissions_is_the_files_where_the_disk_keeps_them`,
`a_lost_tag_is_said_also_where_the_disk_keeps_no_permissions`. Positive: `a_date_within_the_step_is_kept`,
`what_the_disk_never_keeps_is_the_disks`. `crates/macos/src/volume.rs`, positive:
`a_temporary_folder_keeps_permissions_and_attributes`. `crates/system/src/local_volumes.rs`, positive:
`a_temporary_folder_keeps_everything_to_the_second`, and the mapping as a pure function, negative:
`a_volume_that_does_not_say_is_taken_as_today`. `executor/other_disks.rs`, positive:
`what_the_disk_does_not_keep_is_said_once_a_run`.

Part B. `crates/operations/src/sidecar.rs`, negative: `a_name_that_is_only_dots_has_no_owner`,
`a_sidecar_of_a_sidecar_has_no_owner`, `a_file_without_marks_is_kept_in_the_list`,
`a_sidecar_without_its_file_is_kept_in_the_list`, `a_folder_that_cannot_be_looked_at_is_an_error`. Positive:
`a_sidecar_with_its_file_is_left_out`, `the_case_of_the_name_is_ignored`.

`executor/other_disks.rs`, on `fat_volume` over `Plain::fat()`, negative:

- `nothing_is_made_beside_a_lone_sidecar` (a copied file, an empty one, a link, a folder; a move; a rename; a new
  folder; a new file; a saved list; Keep both; Rename the existing): `x` is not made, `._x` is whole, each has its line
  or its question
- `a_lone_sidecar_that_comes_before_the_second_rename_is_not_lost`
- `a_sidecar_is_not_written_beside_its_file` (it is there; it comes in the same run; on a move its source stays)
- `a_file_that_only_looks_like_a_sidecar_is_moved_itself`
- `a_lone_sidecar_is_copied_and_deleted_as_a_file`
- `the_same_names_on_apfs_are_plain_files`

Positive: `a_folder_with_sidecars_is_deleted_whole`, `a_merge_moves_no_sidecar_alone`,
`an_item_and_its_sidecar_are_one_item`.

`crates/operations/src/zones/disk_files/tests.rs`, negative: `nothing_is_made_beside_a_lone_sidecar_for_a_phone`.
`zones/tests.rs`, positive: `a_phone_gets_no_sidecars`.

## Checks

- `cargo nextest run -p commander-core -p commander-macos -p commander-system -p commander-testing
  -p commander-operations -p commander-mtp`, `npm run test:e2e:core` (every golden unchanged)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo clippy --release -p commander-operations
  --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run check:crate-deps`

## Docs

- `docs/restrictions/deletion-safety.md`, "Overwrite is asked, never assumed": a `._x` that lies alone, and the instant
  that is left; a `._x` without marks is copied and moved as a file, but the system removes it with its `x` when the
  user deletes or moves `x` alone, as with any program.
- `docs/known-issues/operations-lone-sidecar-is-lost-on-fat-and-exfat.md` → `fixed/`, with its row.
- `docs/testing.md`: `fat_volume`, `exfat_volume`. `docs/architecture/README.md`, `commander-macos`: the capabilities.

## Commit

Part A: `feat(operations): what a disk does not keep is said once`. Part B:
`fix(operations): a lone sidecar is never lost`.

## Pre-flight

- On a temporary folder the system removes no `._x` by itself, so each test holds that `x` was **not made**, not only
  that `._x` is there. What the system does is 01/02's and 06/03's.
- The clash is looked for inside `rename_new`'s way round, so a Replace by three renames meets it too: its table holds
  (04/03), nothing is removed.
- `Kept::Partly` gains a field: every place that builds one changes in part A: `zones/place.rs`, and
  the tests `crates/operations/tests/it/{copy,zones/copy,zones/copy_within,zones/to_phone}.rs` and
  `crates/e2e/tests/it/phones/copy_to.rs`.
