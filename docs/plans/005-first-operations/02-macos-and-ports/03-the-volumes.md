# 005/02/03 — The volumes and the destination's limits

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** core, system, operations, testing,
app, e2e, docs

What the executor needs to know about a volume before it writes there, behind the core's `Volumes` port: its device
(two paths with one device make a move a rename), its file system's name, whether it is read only, clones or has a
Trash, its free space and the names and sizes it accepts. The limits are a pure check of the core
(`DestinationLimits`): the characters a Windows-named file system refuses (FAT, exFAT, NTFS, a third-party driver
included), a name too long in that file system's units, two names that differ only in case on a case-insensitive
volume, a file over FAT32's 4 GiB. `LocalVolumes` (`commander-system`) reads them from the system once per call;
`FakeVolumes` answers any facts a test names. The sandbox's Trash reads the volume's `trash`, so a sandbox can stand in
for a volume without one. The app's `Host` carries the volumes; plan 03 composes them.

The design: [`../00-design.md`](../00-design.md), "Implementation" ("The executor's ports" (`Volumes`, `VolumeFacts`,
`DestinationLimits`, `LimitProblem`), the `SandboxTrash` line, the `volume.rs`, `local_volumes.rs`, `trash.rs` and
testing tests, "Dictionary keys" for `core.report.refused.*`, the `Host` line of "The app and the UI"); agent's calls 7
and 19; [this plan's](./readme.md) calls 4, 9 and 10; review focus 4 and 5.

## Consumes

02/01: `commander_macos::path_limits`, `PathLimits`. 02/02: `SandboxTrash`, `TrashError::Unavailable`. Plan 002:
`ByteSize`, `Text`, `TextArg`, the catalog. Plan 004: `Host`, `compose`, `test_host`; the e2e runner's `Host`.

## Files

- `crates/core/src/volume.rs` (new) — the port, the facts, the limits and their problems.
- `crates/core/src/lib.rs` — `mod volume;`, exports `CaseRule`, `CharacterRule`, `DestinationLimits`, `LimitProblem`,
  `NameUnits`, `VolumeError`, `VolumeFacts`, `Volumes`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `core.report.refused.*`.
- `crates/system/Cargo.toml` — `commander-macos = { path = "../macos" }`.
- `crates/system/src/local_volumes.rs` (new), `crates/system/src/lib.rs` — `LocalVolumes`.
- `crates/operations/src/trash.rs` — `SandboxTrash::new(root, volumes)` and its `Unavailable`.
- `crates/testing/src/fake_volumes.rs` (new), `crates/testing/src/lib.rs` — `FakeVolumes`, `apfs_volume`.
- `app/tauri/src/compose.rs` — `Host.volumes`; `Host::system()` gives `LocalVolumes`; `test_host` too.
- `crates/e2e/tests/sandboxes/run.rs` — its `Host` takes `LocalVolumes` (plan 04 makes it `FakeVolumes` per case).
- `docs/architecture/README.md` — the `commander-system` row (`LocalVolumes`), the core's ports, the composition's
  `Host { probe, clock, volumes }`.
- `docs/testing.md` — `FakeVolumes` and `apfs_volume` in the `commander-testing` list.

## Produces

```rust
// commander-core, volume.rs — as the design spells them
pub trait Volumes: Send + Sync { fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError>; }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VolumeFacts { pub device: u64, pub file_system: String, pub read_only: bool, pub clones: bool,
                         pub trash: bool, pub free: Option<ByteSize>, pub limits: DestinationLimits }
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VolumeError { #[error("the volume could not be read")] Unreadable }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestinationLimits { pub name_max: u32, pub name_units: NameUnits, pub case: CaseRule,
                               pub characters: CharacterRule, pub max_file_size: Option<ByteSize> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum NameUnits { Utf8Bytes, Utf16Units }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum CaseRule { Sensitive, Insensitive }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum CharacterRule { Unix, Windows }
impl DestinationLimits {
    pub fn of(file_system: &str, name_max: Option<u32>, case_sensitive: Option<bool>, file_size_bits: Option<u32>)
        -> DestinationLimits;
    pub fn check_name(&self, name: &str) -> Result<(), LimitProblem>;
    pub fn check_size(&self, size: ByteSize) -> Result<(), LimitProblem>;
    pub fn case_clashes<'a>(&self, names: &[&'a str]) -> Vec<(&'a str, &'a str)>;
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LimitProblem { InvalidCharacter { character: char }, NameTooLong { max: u32 }, CaseClash { with: String },
                        TooLarge { max: ByteSize } }
impl LimitProblem { pub fn text(&self, name: &str) -> Text; }

// commander-system
#[derive(Clone, Copy, Debug, Default)] pub struct LocalVolumes;
impl Volumes for LocalVolumes { … }

// commander-operations
impl SandboxTrash { pub fn new(root: SandboxRoot, volumes: Arc<dyn Volumes>) -> SandboxTrash; }

// commander-testing
#[derive(Debug, Default)] pub struct FakeVolumes { … }
impl FakeVolumes {
    pub fn new() -> FakeVolumes;
    /// Every path under `prefix` (by components) has `facts`; the longest prefix wins.
    #[must_use] pub fn with(self, prefix: &Path, facts: VolumeFacts) -> FakeVolumes;
}
impl Volumes for FakeVolumes { … }   // `Unreadable` outside every prefix
/// An ordinary APFS folder: `apfs`, writable, clones, has a Trash, 1 TiB free, `DestinationLimits::of("apfs", Some(255),
/// Some(false), Some(56))` — 56 bits, what APFS reports (as built).
pub fn apfs_volume(device: u64) -> VolumeFacts;
```

- **`DestinationLimits::of`**: `msdos`, `exfat` and any name containing `ntfs` (case ignored) are `Windows` and
  `Utf16Units`; every other name `Unix` and `Utf8Bytes`. `name_max` missing → 255; `case_sensitive` missing →
  `Insensitive` (the safe default); `file_size_bits` `Some(bits)` with `bits < 64` → `max_file_size` `2^bits − 1`
  (32 → 4 GiB − 1), else `None`. Only what the volume reports is used: a FAT32 driver reporting 33 bits gets
  8 GiB − 1, nothing is special-cased.
- **`check_name`**, in order: a refused character (`Unix`: `/` and NUL; `Windows`: also `\ : * ? " < > |` and every
  control character below U+0020) → `InvalidCharacter` with the first one; `Windows` and a trailing `.` or space →
  `InvalidCharacter` with it; the length in `name_units` over `name_max` → `NameTooLong { max }`. Reserved Windows
  device names (`CON`, `NUL`, …) are accepted: the macOS drivers map them.
- **`check_size`**: over `max_file_size` → `TooLarge { max }`.
- **`case_clashes`**: `Sensitive` → none; `Insensitive` → each name whose `to_lowercase` equals an earlier one's,
  paired with that earlier name, in input order.
- **`LocalVolumes::facts`**: opens `path` (`O_RDONLY | O_DIRECTORY | O_NOFOLLOW`); `fstat` → `device`; `fstatfs` →
  `file_system` (`f_fstypename`), `read_only` (`MNT_RDONLY`), `free` (`f_bavail × f_bsize`, an overflow is `None`),
  `trash` (`MNT_LOCAL` and not `MNT_RDONLY`), `clones` (`file_system == "apfs"`); `commander_macos::path_limits` →
  `DestinationLimits::of`. Any failure is `Unreadable`.
- **`SandboxTrash`**: before its checks, `volumes.facts(item's parent)`; `trash == false` → `Unavailable { detail:
  "the sandbox's volume has no Trash" }`, nothing moved; `Unreadable` → `Failed { kind: "unreadable-volume" }`.
- **Dictionary** (`en.json`, the catalog): `core.report.refused.invalid-character` "“{name}” cannot be written there:
  that disk does not take “{character}”.", `core.report.refused.name-too-long` "“{name}” is too long for that disk
  ({max} at most).", `core.report.refused.case-clash` "“{name}” and “{with}” would be one name on that disk.",
  `core.report.refused.too-large` "“{name}” is larger than that disk takes ({max} at most)." (`character` and `with`
  as `TextArg::Text`, `max` as a count or a size).

## Tests

- core `volume.rs`, negative: `fat_refuses_a_colon` (`a:b.txt` on `msdos`), `ntfs_refuses_a_trailing_dot`,
  `ntfs_refuses_a_question_mark` (`CON?`), `a_long_name_counts_utf16_units_on_exfat` (128 × `𝄞`: 256 units over 255,
  512 UTF-8 bytes), `a_case_clash_is_found_case_insensitive` (`Photo`, `photo` → one pair), `fat32_refuses_4_gib`
  (4 GiB on 32 bits; 4 GiB − 1 accepted), `a_control_character_is_refused_on_windows_names`; positive:
  `apfs_takes_any_name_but_a_slash` (`a:b?.txt` accepted, `a/b` refused), `a_driver_named_ntfs_takes_windows_rules`
  (`fusefs_ntfs`, `ufsd_NTFS`), `unknown_values_take_the_safe_defaults`, `a_case_sensitive_volume_has_no_clash`,
  `each_problem_has_its_text`, `a_reserved_windows_name_is_accepted` (`CON` and `nul.txt` on `ntfs`).
- system `local_volumes.rs`, negative: `a_missing_path_is_unreadable`, `a_file_is_not_a_volume_folder`; positive:
  `a_temporary_folder_is_apfs_and_clones` (`apfs`, writable, `clones`, `trash`, `Utf8Bytes`, 255),
  `the_device_is_the_probes` (equal to `SystemProbe::device`).
- operations `trash.rs`, negative: `a_volume_without_a_trash_is_unavailable` (`FakeVolumes` with `trash: false` for the
  sandbox's root: `Unavailable`, the item in place); the existing tests take `apfs_volume`.
- testing `fake_volumes.rs`, negative: `a_path_outside_every_prefix_is_unreadable`,
  `a_sibling_with_a_common_prefix_is_outside` (`/a/bc` is not under `/a/b`); positive: `the_longest_prefix_wins`.
- app `compose/tests.rs`: the existing tests take `test_host()` with `LocalVolumes`; no count changes.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-operations -p commander-testing -p
  commander-app -p commander-e2e`
- `cargo check -p commander-operations --release`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps` (the new edge `commander-system → commander-macos` is in the table), `npm run
  check:machete`

## Docs

As listed under Files.

## Commit

`feat(core): the volumes port, the destination's limits, LocalVolumes and FakeVolumes`
