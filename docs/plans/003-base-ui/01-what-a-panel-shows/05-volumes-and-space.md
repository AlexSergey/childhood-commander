# 003/01/05 — Volumes and their space

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** system, engine, testing, app, docs

`LocalZones` replaces `StartupDiskZones`: the startup disk and every mounted volume, each with its free and total
space read through a `VolumeProbe`; the engine keeps the space fresh after each listing and sends `ZonesChanged` only
when a zone's view changed. Watching mounts is step 06. The design: [`../00-design.md`](../00-design.md), "The system"
("The zones"), "The engine" ("The free space stays fresh"), "The app", "Dependencies"; agent's calls 5 and 6 of the
design.

## Consumes

Plan 002: `StartupDiskZones`, `Zones`, `ZoneInfo`, `Space`, `ZoneTable::refresh`, the zones' watcher
(`zones_changed`), `listing::finish`, `compose::engine`, `FakeZones`.

## Files

- `crates/system/src/startup_disk.rs` → `crates/system/src/local_zones.rs` (`git mv`) — `LocalZones`: the startup
  disk as today plus the volumes; its `watch` keeps the watcher and never calls it until step 06.
- `crates/system/src/probe.rs` — `VolumeProbe`, `SystemProbe`.
- `crates/system/src/lib.rs` — exports `LocalZones`, `VolumeProbe`, `SystemProbe` (`StartupDiskZones` gone); the
  crate's doc line names the volumes.
- `Cargo.toml` — `[workspace.dependencies]` `rustix = { version = "=1.1.6", features = ["fs"] }`;
  `crates/system/Cargo.toml` — `rustix = { workspace = true }`; `Cargo.lock`.
- `crates/engine/src/engine.rs` — the watcher's body becomes `refresh_zones`, called by the watcher and by
  `listing::finish` after the panel is stored; `crates/engine/src/listing.rs` — the call: `finish` takes
  `&Arc<Inner>` (a gone zone starts listings), releases the state lock, refreshes the zones (`Zones::list` is read
  outside the state lock, as the watcher does) and only then sends the events, so the ready `PanelChanged` and any
  `ZonesChanged` go out in one batch, the zones after the panel.
- `crates/engine/src/zones.rs` — `ZoneTable::refresh` also reports whether a view changed.
- `crates/testing/src/fake_zones.rs` — `set_space`.
- `app/tauri/src/compose.rs` — `LocalZones::new(paths.volumes, paths.startup_root, Arc::new(SystemProbe))`.
- `docs/dependencies.md`, `docs/architecture/README.md`, `docs/known-issues/system-free-space-purgeable.md`,
  `docs/known-issues/README.md` — see Docs.

## Produces

`VolumeProbe`, `SystemProbe`, `LocalZones::new` as the design spells them, plus:

```rust
// crate-private, engine.rs
/// Reads `Zones::list`, refreshes the table, moves panels on a gone zone home (as the watcher did); queues
/// `ZonesChanged` and `PanelChanged` for the panels on a zone whose space changed only when a `ZoneView` differs.
pub(crate) fn refresh_zones(inner: &Arc<Inner>);
// crate-private, zones.rs
pub(crate) struct Refreshed { pub(crate) gone: Vec<ZoneId>, pub(crate) changed: bool }
pub(crate) fn refresh(&mut self, zones: Vec<ZoneInfo>, ids: &mut IdCounter) -> Result<Refreshed, CommandError>;
// commander-testing
impl FakeZones { pub fn set_space(&self, key: &ZoneKey, space: Option<Space>); }   // never calls the watcher
```

- A volume: an entry of the volumes folder that is a folder by `symlink_metadata` (not a link), whose name does not
  start with `.`, and whose `probe.device` is `Some` and differs from the volumes folder's. Key and root its path,
  kind `Volume`, name its folder's name, space `probe.space(path)`. The startup disk's space is
  `probe.space(startup_root)`. `source` answers `LocalFolderSource` for the startup disk's key and each listed volume's.
- `SystemProbe::space`: `free = f_bavail × f_bsize`, `total = f_blocks × f_bsize`, with `checked_mul`; an overflow or a
  failed `statfs` is `None`.

## Tests

All on a temporary volumes folder (`FixtureTree`) and a `FakeProbe` (a map of path → device and path → space, in the
test module); no test reads `/Volumes` or `/`.

- Negative (system): `a_link_to_the_root_is_not_a_volume`, `a_dot_folder_is_not_a_volume`,
  `a_folder_on_the_same_device_is_not_a_volume`, `a_file_is_not_a_volume`, `a_folder_without_a_device_is_not_a_volume`,
  `the_space_is_none_when_the_probe_says_none`, `a_key_no_longer_listed_has_no_source`,
  `the_system_probe_has_no_device_for_a_missing_path`.
- Negative (engine): `a_listing_with_unchanged_zones_sends_no_zones_changed` (no `ZonesChanged` before the barrier
  that follows the ready listing).
- Positive (system): `a_folder_on_another_device_is_a_volume` (kind, name, root, space from the probe),
  `the_startup_disk_comes_first_with_its_space`, `the_system_probe_reads_a_temporary_folder` (device `Some`, space
  `Some` with `free <= total`).
- Positive (engine): `a_changed_space_is_sent_after_the_next_listing` (`set_space`, then `open_entry`: one
  `ZonesChanged` with the new space, and the panel's `space` too).

## Checks

- `cargo nextest run -p commander-system -p commander-engine -p commander-testing -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo deny check`

## Docs

- `docs/dependencies.md` — `rustix` 1.1.6, `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`, used by system.
- `docs/architecture/README.md` — `LocalZones` replaces `StartupDiskZones` in the crate table and "Zones".
- `docs/known-issues/system-free-space-purgeable.md` (+ a row in its README) — the free space is what `statfs` gives an
  ordinary user; it may be less than the available space macOS shows, which counts purgeable space (agent's call 6).

## Notes from the implementation

- `refresh_zones` always sends the queued events, also when nothing changed, so `finish` hands its ready panel to it
  instead of sending; the panels on a zone whose space changed get a `PanelChanged` after the `ZonesChanged` (the ready
  one before it still carries the old space). The watcher no longer sends `ZonesChanged` when the list is unchanged.
- `State::panel_space` holds the rule "a panel's space is its zone's", used by `panel_view` and `refresh_zones`.
- `a_changed_space_is_sent_after_the_next_listing` lives in the engine's unit tests: it waits for the workers to be idle
  before `set_space`, so the first listings' refreshes cannot read the new space early. `FakeZones::set_space` has its
  own unit test; `ZoneTable::refresh` gained `the_same_zones_are_no_change` and `a_changed_space_is_a_change`.
- The startup disk's old unit test `the_startup_disk_is_the_only_zone` gave way to the volume tests.

## Commit

`feat(system): the mounted volumes and their free space`
