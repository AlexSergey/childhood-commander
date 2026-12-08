# 002/06/03 — The system adapters

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** system

The new crate `commander-system` with the first safe adapters the app needs to show a real folder: the clock, the
local disk as a read-only `FolderSource`, and the startup disk as the one zone. No `unsafe`, no new dependency. Plan
003 extends it (volumes, free space, the system's volume events, dates). The design:
[`../00-design.md`](../00-design.md), "Zones", "Ports"; agent's calls 1 and 2 of this plan.

## Consumes

Plan 01: `Clock`, `Timestamp`, `FolderSource`, `Capabilities`, `Capability`, `ListingSink`, `SourceError`,
`CancelToken`, `Entry`, `EntryKind`, `Zones`, `ZoneInfo`, `ZoneKey`, `ZoneKind`, `ZonesWatcher`; plan 001's
`FixtureTree` (dev).

## Files

- `crates/system/Cargo.toml` — `commander-system`, description "Safe adapters of the system: folders, volumes, the
  clock."; workspace fields; `[lints] workspace = true`; dependency `commander-core`; dev-dependency
  `commander-testing`.
- `crates/system/src/lib.rs` — `#![forbid(unsafe_code)]`, `pub use`.
- `crates/system/src/clock.rs` — `SystemClock`.
- `crates/system/src/local_source.rs` — `LocalFolderSource`.
- `crates/system/src/startup_disk.rs` — `StartupDiskZones`.
- **Debug**: the workspace lints `missing_debug_implementations` under `-D warnings`; a public type holding a trait
  object gets a hand-written `Debug` (`f.debug_struct(..).finish_non_exhaustive()`), never an `#[allow]`. Here:
  `StartupDiskZones` (it keeps a `ZonesWatcher`).

## Produces

```rust
/// The wall clock, in whole seconds; the only place the crate reads it.
pub struct SystemClock;                            // implements Clock

/// The local disk, read only. Lists with `read_dir` and `symlink_metadata`: a link is `EntryKind::Link` with size 0,
/// never followed; entries go to the sink in pages of 256, the cancel checked between pages. Capabilities: rename,
/// partial writes, keeps dates, Trash.
pub struct LocalFolderSource;                      // implements FolderSource
/// `NotFound`, `NotAFolder`, `PermissionDenied`, else `Failed`.
fn source_error(error: &std::io::Error) -> SourceError;

/// The startup disk as the only zone: key `/`, kind `StartupDisk`, root `/`, no space yet; its name is the entry of
/// `volumes` that is a link to `/` (`/Volumes/Macintosh HD`), else `/`.
pub struct StartupDiskZones { .. }
impl StartupDiskZones { pub fn new(volumes: PathBuf, root: PathBuf) -> Self; }   // the app passes `/Volumes`, `/`
impl Zones for StartupDiskZones { /* source(): a LocalFolderSource; watch(): keeps the watcher, never calls it */ }
```

A name that is not valid UTF-8 is listed with `to_string_lossy` (the display name); the path the engine keeps is the
real `OsString` joined from the folder (plan 003 decides how such names are shown).

## Tests

On `FixtureTree`s (never the real disk; the volumes folder of `StartupDiskZones` is a fixture with a link):

- Negative: `listing_a_missing_folder_is_not_found`, `listing_a_file_is_not_a_folder`,
  `an_unreadable_folder_is_permission_denied` (mode `000` on a fixture folder, restored after),
  `a_link_is_listed_as_a_link_and_not_followed` (a link to a folder outside the tree),
  `a_cancelled_listing_stops_between_pages`, `without_a_link_to_the_root_the_startup_disk_is_named_by_its_path`.
- Positive: `lists_files_folders_and_their_sizes`, `lists_a_big_folder_in_pages`,
  `names_the_startup_disk_from_its_volumes_link`, `the_startup_disk_is_the_only_zone`,
  `the_system_clock_is_after_a_fixed_past_time` (compares with a constant timestamp of 2026-01-01). This test reads the
  wall clock on purpose: it is the adapter's own test, the one accepted exception to "no wall clock in tests";
  written in the step's notes.

## Checks

- `cargo nextest run -p commander-system`
- `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check:crate-deps`

## Docs

- [`../../../architecture/README.md`](../../../architecture/README.md), "Crates": `commander-system` is "built"
  (clock, local folders, the startup disk).

## Commit

`feat(system): the clock, the local folder source and the startup disk zone`

## Notes from the implementation

- The review found that one unreadable entry ended the whole listing as not found: an entry whose metadata cannot be
  read is now left out, and only a folder-level failure ends the listing. `DirEntry::metadata` does not follow links.
- Cancel is checked before the listing starts and between pages of 256. Fifos and sockets list as files.
- Known issue: a name that is not valid UTF-8 is listed with a lossy name and gets a wrong path
  ([`system-non-utf8-names.md`](../../../known-issues/fixed/system-non-utf8-names.md)), due before plan 005.
