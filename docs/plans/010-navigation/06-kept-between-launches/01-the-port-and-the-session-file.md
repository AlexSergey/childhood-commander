# 010/06/01 — The port and the session file

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, store, testing, e2e,
app

Where the navigation is kept: the core's types of a kept folder, a kept panel and a kept session, the port
`NavigationStore`, its file `session.json` in the data folder, its double in memory, and the port in the engine's
`Ports` and in the app's composition. Nothing reads or writes the session yet: 06/02 does. The design:
[`../00-design.md`](../00-design.md), "Kept between launches" (`kept.rs`), "The store" (`session.json`, `kept_json.rs`),
"Test doubles and fixtures" (`MemoryNavigation`), "Risks" (`Ports` gains a field); agent's calls 6 and 19.

**After this step** the store reads and writes `session.json` and every engine is built with a navigation port; the app
behaves as before.

## Consumes

- 02/01: `History<T>` (`crates/core/src/history.rs`), `HISTORY_DEPTH`, `History::{back_list, forward_list}`.
- 02/03: `RECENT_FOLDERS`.
- As built: `ZoneKey` (`crates/core/src/zone.rs`), `PanelId`, `StoreError` (`crates/core/src/settings/mod.rs`),
  `RecentStore` and `FileRecentStore` (the model of a port and its file: `crates/core/src/recent.rs`,
  `crates/store/src/recent_file.rs`), `read_file`, `write_atomic` (`crates/store/src/atomic.rs`), `read_versioned`,
  `write_versioned`, `Versioned` (`crates/store/src/versioned.rs`), `DataFolder`, `keep_aside` and `BROKEN_FILE`
  (`crates/store/src/settings_file.rs`), `DELETION_POINT_ALLOWLIST` (`scripts/check-crate-deps.ts`), `MemoryRecent` and
  `locked` (`crates/testing/src/{memory_recent,lock}.rs`), `Ports` (`crates/engine/src/engine.rs`).

## Files

- `crates/core/src/kept.rs` (new), `crates/core/src/history.rs` (`History::from_lists`), `crates/core/src/lib.rs`.
- `crates/store/src/session_file.rs` (new), `crates/store/src/kept_json.rs` (new), `crates/store/src/aside.rs` (new:
  `keep_aside` moved out of `settings_file.rs`, with the first free name), `crates/store/src/settings_file.rs`,
  `crates/store/src/lib.rs` (and its crate doc: "the session (`session.json`)").
- `scripts/check-crate-deps.ts` and `scripts/check-crate-deps.test.ts`: the allowlist's row
  `crates/store/src/settings_file.rs` (1) becomes `crates/store/src/aside.rs` (1); the count of renames is unchanged.
- `docs/restrictions/deletion-safety.md`: the line naming the data folder's renames names `aside.rs`.
- `crates/testing/src/memory_navigation.rs` (new), `crates/testing/src/lib.rs`.
- `crates/engine/src/engine.rs` (`Ports.navigation`), `crates/engine/src/testing.rs` (`ports_over`, `Setup.navigation`),
  `crates/engine/tests/it/support/mod.rs` (`ports_over`, `Setup.navigation`, `engine_with_navigation`).
- Every other `Ports {` literal of the engine (struct-update literals need nothing):
  `crates/e2e/tests/it/support/mod.rs` (two), `crates/e2e/tests/it/{menu,menu_changes,browse}.rs`.
- `app/tauri/src/compose.rs` (`navigation: Arc::new(FileNavigationStore::new(…))`, its doc comment).

## Produces

```rust
// crates/core/src/kept.rs
//! What the navigation keeps between launches, and where it is kept.

/// A folder as it is kept: the zone's stable key, the volume's UUID when it has one, the path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFolder { pub zone: ZoneKey, pub volume: Option<String>, pub path: PathBuf }

/// One panel as it is kept: its folder (`None`: the home folder), its back and forward, its mask.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptPanel { pub folder: Option<KeptFolder>, pub history: History<KeptFolder>, pub mask: Option<String> }

/// Both panels, the active one and the recent folders (newest first, at most `RECENT_FOLDERS`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSession { pub left: KeptPanel, pub right: KeptPanel, pub active: PanelId, pub recent: Vec<KeptFolder> }

impl Default for KeptSession { /* both panels default, `active: PanelId::Left`, no recent folder */ }

impl KeptSession {
    /// The panel `panel` as kept.
    pub fn panel(&self, panel: PanelId) -> &KeptPanel;
}

/// Where the navigation is kept; `commander-store` keeps it in a file, `commander-testing` in memory. A missing file
/// is the default; `NewerVersion` is never written over. 07/02 adds the favourites' two methods.
pub trait NavigationStore: Send + Sync {
    /// The session; a missing file is the default session.
    fn load_session(&self) -> Result<KeptSession, StoreError>;
    /// Writes the session; a file of a newer version is never written over (`NewerVersion`), a broken one is kept
    /// aside first.
    fn save_session(&self, session: &KeptSession) -> Result<(), StoreError>;
}

// crates/core/src/history.rs (02/01's `History`, extended)
impl<T: Clone + PartialEq> History<T> {
    /// A history read back: `back` and `forward` as `back_list` and `forward_list` give them (newest last), each cut to
    /// its newest `HISTORY_DEPTH`.
    pub fn from_lists(back: Vec<T>, forward: Vec<T>) -> Self;
}

// crates/store/src/session_file.rs
/// The file's name in the data folder.
pub const SESSION_FILE: &str = "session.json";
/// `session.json` (format `session`, version 1), written atomically. 07/02 adds `favourites.json` to the same store.
#[derive(Debug, Clone)]
pub struct FileNavigationStore { folder: DataFolder }
impl FileNavigationStore { pub fn new(folder: DataFolder) -> Self; }
impl NavigationStore for FileNavigationStore { /* load_session, save_session */ }

// crates/store/src/kept_json.rs
/// `{ "zone": "/Volumes/STICK", "volume": "1F2E…", "path": "/Volumes/STICK/Photos" }`; `volume` only when known.
/// `None` for a path that is not valid UTF-8.
pub(crate) fn kept_to_json(folder: &KeptFolder) -> Option<Value>;
/// `Err(Broken)` for anything but an object with a string `zone`, a string `path` and, when present, a string or
/// `null` `volume`; other keys are ignored.
pub(crate) fn kept_from_json(value: Value) -> Result<KeptFolder, StoreError>;

// crates/store/src/aside.rs — the one place the store moves a broken file of its own aside (ruling C3)
/// Renames `name` in `folder` to `aside`, over an older `aside` (the settings' way, unchanged). The data folder only,
/// never a user file; the one `fs::rename` of the allowlist's row.
pub(crate) fn keep_aside(folder: &DataFolder, name: &str, aside: &str) -> Result<(), StoreError>;
/// The first of `<stem>.broken.json`, `<stem>.broken-2.json` … `<stem>.broken-9.json` that is not in `folder`
/// (looked at without following a link); `None` when all nine are there.
pub(crate) fn free_aside(folder: &DataFolder, stem: &str) -> Option<String>;

// crates/testing/src/memory_navigation.rs
/// The core's `NavigationStore` for tests: starts from a session, keeps each save, may fail every save or answer an
/// error at the load.
#[derive(Debug, Default)]
pub struct MemoryNavigation { /* start, load error, save failure, sessions saved */ }
impl MemoryNavigation {
    /// The default session; every save taken.
    pub fn new() -> Self;
    /// `load_session` answers `session` until the first save.
    pub fn with_session(session: KeptSession) -> Self;
    /// `load_session` answers `error` (`Broken`, `NewerVersion`) until the first save.
    pub fn answering(error: StoreError) -> Self;
    /// Every `save_session` fails with `error` and keeps nothing.
    pub fn failing(error: StoreError) -> Self;
    /// Every session saved, in order.
    pub fn sessions(&self) -> Vec<KeptSession>;
}

// crates/engine/src/engine.rs, Ports
    /// The session and (07/02) the favourites, kept between launches.
    pub navigation: Arc<dyn NavigationStore>,
```

**`session.json`**, verbatim from the design; the keys of a panel always written, an empty list as `[]`, a missing
folder or mask as `null`:

```json
{ "format": "session", "version": 1, "active": "left",
  "panels": {
    "left": { "folder": { "zone": "/", "path": "/Users/me/Documents" }, "mask": "*.md",
              "back": [ { "zone": "/Volumes/STICK", "volume": "1F2E…", "path": "/Volumes/STICK/Photos" } ],
              "forward": [] },
    "right": { "folder": null, "mask": null, "back": [], "forward": [] } },
  "recent": [ { "zone": "/", "path": "/Users/me" } ] }
```

- **Written**: `write_versioned(FORMAT, 1, body)` then `write_atomic`, as `recent.json`. `back` and `forward` in the
  order of `back_list` and `forward_list` (oldest first, newest last); `recent` newest first. A kept folder whose path
  is not valid UTF-8 is left out: a `folder` becomes `null`, a list loses the item.
- **Read**: a missing file → `KeptSession::default()`. `read_versioned` → `Broken` or `NewerVersion` as it says.
  `active` other than `"left"` or `"right"`, `panels` without both panels, a panel without its four keys, a list that
  is not an array, a kept folder that `kept_from_json` refuses → `Broken` (the whole file: it is replaced by the next
  save). `from_lists` cuts a list longer than `HISTORY_DEPTH`; `recent` is cut to `RECENT_FOLDERS`.
- **Save**: a file that `read_versioned` finds newer → `NewerVersion`, nothing written. A broken file is never written
  over (ruling C3): it is kept aside first, at `free_aside(folder, "session")` by `keep_aside`; none free →
  `Io { kind: AlreadyExists }`, nothing written. Then `write_versioned` and `write_atomic`.
- **The settings file** keeps its behaviour (`settings.broken.json`, over an older one), now through `aside.rs`.
- `KeptFolder.volume` is carried as it is given; nothing fills it before 07/01.

**The tests' helpers.** `crates/engine/src/testing.rs`: `ports_over` gives `navigation:
Arc::new(MemoryNavigation::new())`; `Setup` gains `navigation: Arc<MemoryNavigation>` where it is built from it.
`crates/engine/tests/it/support/mod.rs`: the same field in `ports_over` and `Setup`, and

```rust
/// `engine_on` without a module, an empty settings store and `navigation` as the kept session.
pub(crate) fn engine_with_navigation(tree: &[Node<'_>], navigation: MemoryNavigation) -> Setup;
```

(the route of `engine_with_recent`: the `Runs` tuple, or a field beside it, carries the port; the other helpers pass
`MemoryNavigation::new()`). 06/02 is its first user; the helper is added here so that 06/02 changes no helper.

## Tests

`crates/store/src/session_file.rs`, `mod negative`:

- `a_newer_file_is_never_written_over` (load `NewerVersion { found: 2 }`, save refused, the bytes unchanged)
- `a_broken_file_is_refused_broken` (not JSON; another format; `active` `"middle"`; a panel without `back`; a kept
  folder without `path`; a `volume` that is a number) — the design's `a_broken_file_is_the_default`, worded as the
  store answers: the engine takes the default (06/02)
- `a_broken_file_is_kept_aside_before_the_next_save` (then a second broken file beside the first, at
  `session.broken-2.json`; nine taken: `Io(AlreadyExists)`, the file unchanged)
- `a_path_not_utf8_is_left_out` (a folder `null`, a list item dropped; `OsStr::from_bytes(b"/x/\xff")`)
- `a_missing_file_is_the_default_session`

`mod positive`:

- `the_session_round_trips` (both panels, history both ways, masks, a `volume`, `active: right`, recent)
- `the_file_is_the_documented_json` (the exact text of a small session, as `recent_file.rs` checks its own)
- `other_keys_are_ignored`
- `a_list_longer_than_the_limits_is_cut` (`HISTORY_DEPTH + 1` back, `RECENT_FOLDERS + 1` recent)

`crates/store/src/kept_json.rs`: negative `a_kept_folder_without_a_zone_or_a_path_is_broken`; positive
`a_volume_is_written_only_when_known`.

`crates/core/src/history.rs` (02/01's tests, extended): negative `from_lists_keeps_the_newest_64_of_each`; positive
`from_lists_reads_back_what_the_lists_give`.

`crates/testing/src/memory_navigation.rs`: negative `a_failing_store_keeps_nothing`,
`an_answering_store_answers_its_error`; positive `load_answers_the_start_then_the_last_save`.

`crates/store/src/aside.rs`: negative `no_free_name_past_nine`, `a_link_at_a_name_is_not_free`; positive
`the_first_free_name_is_given`. `crates/store/src/settings_file.rs`: its tests stay as they are and pass.

## Checks

- `cargo nextest run -p commander-core -p commander-store -p commander-testing -p commander-engine -p commander-app`
- `npm run check:crate-deps`, `npm run test:scripts` (the allowlist's row moved)
- `npm run test:e2e:core` (every golden unchanged: nothing is read or written yet)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`,
  `npm run check:crate-deps`

## Docs

- `docs/architecture/README.md`: the row of `commander-store` names `FileNavigationStore` (`session.json`); the list of
  the data folder's files gains `session.json` with its form (the paragraph beside `recent.json`'s). The rest of the
  plan's architecture is 08/02's.
- `docs/restrictions/deletion-safety.md`: the data folder's renames are `aside.rs` and `atomic.rs`.
- The paragraph of `Ports` in `docs/architecture/README.md` (`recent` … `MemoryRecent` in the tests) gains `navigation`
  (`NavigationStore`: `FileNavigationStore` of `commander-store`, `MemoryNavigation` in the tests).

## Commit

`feat(store): the navigation's port and its session file`

## Pre-flight

- A broken `session.json` is kept aside before the next save, never written over (ruling C3, which changes the
  design's "replaced by the next save"); `aside.rs` is born here and 07/02 uses it for `favourites.json` as it is.
- `aside.rs` holds the one `#[expect(clippy::disallowed_methods, …)]` that `settings_file.rs` held: the allowlist's
  count stays 1, under the new path.
- The engine's `Ports` literals are those listed (the others of the tree are `commander-operations`' own `Ports` or
  struct updates, which need nothing): `crates/engine/src/testing.rs`, `crates/engine/tests/it/support/mod.rs`,
  `crates/e2e/tests/it/support/mod.rs` (two), `crates/e2e/tests/it/{menu,menu_changes,browse}.rs`,
  `app/tauri/src/compose.rs`; `crates/engine/tests/it/journal.rs` is a struct update.
- Nothing reads or writes the session yet: `Ports` is the engine's public API, so its new field is no dead code.
