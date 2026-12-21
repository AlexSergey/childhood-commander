# 010/06/02 — Where they were left

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, docs

The panels open where they were left (decision 7): at the start each panel lists its kept folder, or its nearest
parent that is there, or the home folder; its back and forward, its mask, the active panel and the recent folders come
back. A worker `commander-session` writes the session after every landing, the latest state only, and once more at the
shutdown. The setting `core.panels.keep-history` (on by default) keeps or drops the history between launches, and Clear
history empties the file too. The design: [`../00-design.md`](../00-design.md), "Kept between launches", "The engine"
(the new arrivals' `Restored`, State, Kept, The start), "Settings", "Safety and privacy", "Risks" (writing after every
landing); decisions 6 and 7; agent's calls 16, 17 and 19.

**After this step** the app reopens where it was closed, on this Mac only.

## Consumes

- 06/01: `KeptFolder`, `KeptPanel`, `KeptSession`, `KeptSession::panel`, `NavigationStore::{load_session,
  save_session}`, `History::from_lists`, `Ports.navigation`, `MemoryNavigation::{new, with_session, answering, failing,
  sessions}`, `engine_with_navigation`, `Setup.navigation`.
- 02/01: `History<Location>`, `State.navigation.history`, `history::arrived` writing history from `end_listing` (for
  the user's arrivals only); `Panel::abandon() -> Option<Pending>`; `crates/engine/src/navigation.rs` and its folder
  `navigation/`.
- 01/02: `Panel::arrive() -> Option<Arrived>` and `filters::arrived` (a restored panel has no quick text to clear).
- 02/03: `State.navigation.recent`, `Engine::clear_history` (memory), `KeyCommand::ClearHistory`.
- 01/01, 01/02: `Panel::{filter, set_filter, with_filter}` and `PanelFilter.mask: Option<(String, NamePattern)>`: the
  mask is the panel's own (ruling C8); there is no `State.navigation.filters`.
- As built: `ZoneTable` (`crates/engine/src/zones.rs`), `Arrival`, `prepare`, `end_listing`, `finish`
  (`crates/engine/src/listing.rs`), `Panel::loading`, `Panel::listed` (`crates/engine/src/panels.rs`),
  `Engine::{start, shutdown, update_setting}`, `Limits.shutdown`, `zone_worker::start` (the model of a thread of its
  own), `SettingsState::is_on`, `panels_toggle` (`crates/core/src/settings/core_settings.rs`),
  `FOLDERS_FIRST_SETTING` (the model of a setting's key).

## Files

- `crates/engine/src/navigation.rs` (the modules `kept` and `saver`), `crates/engine/src/navigation/kept.rs` (new),
  `crates/engine/src/navigation/saver.rs` (new).
- `crates/engine/src/engine.rs` (`Inner.session`, `Engine.session_worker`, the start, the shutdown, `update_setting`),
  `crates/engine/src/listing.rs` (`Arrival::Restored`, the walk up, the landing told to the saver),
  `crates/engine/src/panels.rs` (`Panel.restoring`), `crates/engine/src/zones.rs` (`ZoneTable::find`), the file of
  02/03's `clear_history` (the session written).
- `crates/core/src/settings/mod.rs` (`KEEP_HISTORY_SETTING`), `crates/core/src/settings/core_settings.rs` (the toggle
  and its test's list), `crates/core/locales/en.json`.
- `crates/engine/tests/it/kept.rs` (new), `crates/engine/tests/it/main.rs`.
- Goldens and fixtures that list the core settings, if any changes (`UPDATE_GOLDEN=1 npm run test:e2e:core`; the UI's
  settings fixture in `app/ui/src/test/fixtures.ts` when it lists them); the settings screen's screenshot, which
  gains the toggle (`npm run test:e2e:update --workspace app/ui`, the image looked at).
- `docs/restrictions/privacy.md`.

## Produces

```rust
// crates/core/src/settings/mod.rs
/// Whether back, forward and the recent folders are kept between launches (`Panels`, on by default).
pub const KEEP_HISTORY_SETTING: &str = "core.panels.keep-history";

// crates/engine/src/zones.rs
impl ZoneTable {
    /// The zone listed under `key`, with its id.
    pub(crate) fn find(&self, key: &ZoneKey) -> Option<(ZoneId, &ZoneInfo)>;
}

// crates/engine/src/navigation/kept.rs
/// `location` as it is kept: its zone's key, its volume's UUID (`None` until 07/01), its path; `None` when its zone is
/// not listed.
pub(crate) fn kept_of(zones: &ZoneTable, location: &Location) -> Option<KeptFolder>;
/// The kept folder in this session: the zone listed under its key, mounted (a root that is not empty), whose root is
/// above the path when the zone is on the disk; `None` otherwise. 07/01 adds the UUID.
pub(crate) fn location_of(zones: &ZoneTable, kept: &KeptFolder) -> Option<Location>;
/// What `state` keeps: each panel's folder (the one it shows), mask (`Panel::filter().mask`), and with
/// `core.panels.keep-history` on its back
/// and forward and the recent folders; off, those are empty. A location `kept_of` cannot keep is left out.
pub(crate) fn session_of(state: &State) -> KeptSession;
/// The session of now handed to the saver; nothing after shutdown.
pub(crate) fn remember(inner: &Inner);

// crates/engine/src/navigation/saver.rs
/// The latest session to write, the one written last, and whether the saver is closed.
pub(crate) struct SessionSaver { /* Arc<(Mutex<Slot>, Condvar)> */ }
impl SessionSaver {
    /// Replaces the session waiting to be written; returns at once, never writes.
    pub(crate) fn put(&self, session: KeptSession);
    /// The session waiting is written, then the thread ends; nothing put after it is written.
    pub(crate) fn close(&self);
}
/// Starts `commander-session` over `store`: waits for a session, writes it unless it equals the one written last,
/// again; a failed write is silent and forgets nothing (the next session is written whole). Its end is told on the
/// receiver, which the shutdown waits on at most `Limits.shutdown`.
pub(crate) fn start(store: Arc<dyn NavigationStore>) -> io::Result<(SessionSaver, Receiver<()>, JoinHandle<()>)>;

// crates/engine/src/listing.rs
pub(crate) enum Arrival { /* …, */
    /// The start lists a panel's kept folder: a folder that is not there (`NotFound`, `NotAFolder`) tries its parent,
    /// up to the zone's root, then the home folder. Not the user's: no history.
    Restored,
}

// crates/engine/src/panels.rs, Panel
    /// Listed by `Arrival::Restored` and not listed yet: a failure walks up. `listed` clears it.
    restoring: bool,
```

**The start** (`Engine::start`, before the first listings; the zone table is the one read there):

1. `ports.navigation.load_session()`; any error is the default session (a broken file is written over by the next
   save, a newer one never: `NewerVersion` again at every save, silent).
2. Each panel's location: `session.panel(panel).folder` through `location_of`, else the home folder on the startup
   disk. `Panel::loading(location, root)` with `restoring` set, the order loaded as today, and its listing spawned on
   its own zone's key (today both are spawned on the startup disk's key).
3. With `core.panels.keep-history` on: each panel's history `History::from_lists` of its kept back and forward through
   `location_of` (a folder not found now is dropped), and the recent folders the same way. Off: none.
4. Each panel's mask: `NamePattern::parse` of the kept text into its `PanelFilter.mask`, the panel made
   `.with_filter(..)` (the start's `show_hidden` kept); a text that does not parse is dropped.
5. `state.panels.set_active(session.active)`.

**The walk up** (`end_listing`, a listing that failed on a panel that is not ready): while `restoring` and the error is
`NotFound` or `NotAFolder`, the next listing is prepared with `Arrival::Restored` on the parent, while the path is not
the zone's root; at the root, the home folder on the startup disk, unless it is the home folder that failed. Any other
error, and a failed home folder, fail as today (the panel shows why). `prepare_listing` makes such a panel anew as
`Opened` does, `restoring` set. The walk never reads the disk under the lock: each try is a listing of its own.

**Writing** (`navigation/saver.rs`, `kept.rs`):

- `remember(inner)` takes the lock, builds `session_of` and puts it before it releases the lock (as built: `put` only
  replaces the session waiting, no write, and the saver never takes the engine's lock, so the order is the engine's
  lock, then the slot's; put after the release, two listings' ends could put out of order and leave an older session
  the last written). It is called by `finish` (`listing.rs`) once a listing settled, by `clear_history`, and after the
  lock of any path that saved `core.panels.keep-history` through `settings::save_many` (`update_setting`, the settings
  screen; turned off, the file loses the history at once). Nothing is written under the lock.
- `Engine::shutdown` builds and puts the last session under its lock before it sets `shut_down`, then (the lock
  released) closes the saver, waits for the receiver within the same `Limits.shutdown` as its threads, and joins the
  thread when it ended. A write that hangs is left to the process's end, as a look at the zones is.
- `session_of` keeps the folder a panel shows (`location()`), never the one it is going to.

| Key | Default | Section | English (label / description) |
| --- | --- | --- | --- |
| `core.panels.keep-history` | on | Panels, shown toggle | Keep the history between launches / Remembers back, forward and the recent folders on this Mac when the app quits. |

## Tests

`crates/engine/src/navigation/kept.rs`, negative: `a_folder_of_a_zone_not_listed_is_not_found`,
`a_folder_outside_its_disk_zones_root_is_not_found`, `a_zone_not_mounted_finds_nothing`; positive:
`kept_of_then_location_of_is_the_folder`.

`crates/engine/src/navigation/saver.rs` (its own blocking store double over `commander_testing::Gate`), negative:
`a_session_equal_to_the_last_written_is_not_written_again`, `a_failed_write_is_silent_and_the_next_is_tried`,
`nothing_put_after_close_is_written`; positive: `the_latest_session_alone_is_written` (the first write held, three put
meanwhile, the last one written next), `close_writes_the_one_waiting`.

`crates/engine/tests/it/kept.rs`, every engine on `engine_with_navigation`; the saved sessions read after
`engine.shutdown()`. Negative:

- `a_kept_folder_gone_opens_its_nearest_parent` (`home/a/b/c` kept, `home/a` there: the panel lists `home/a`)
- `a_kept_zone_gone_opens_home` (a folder of `/Volumes/STICK`, no such zone listed)
- `a_kept_file_opens_its_folder` (`NotAFolder`)
- `a_broken_or_newer_session_opens_home` (`MemoryNavigation::answering(Broken)`, `answering(NewerVersion { found: 2 })`)
- `a_mask_that_does_not_parse_is_dropped`
- `nothing_of_history_is_kept_with_keep_history_off` (a few opens, the toggle off: the last session has empty lists,
  the folders and masks kept)
- `clear_history_empties_memory_and_file`
- `a_failed_save_is_silent` (`MemoryNavigation::failing(Io)`: opens and the shutdown go on)

Positive:

- `the_panels_open_where_they_were_left` (both folders, `active: right`)
- `history_and_recent_come_back` (back goes to the kept folder)
- `a_landing_is_kept` (an open, then the shutdown: the last session names it)

`crates/core/src/settings/core_settings.rs`: the list of the core's keys gains `core.panels.keep-history`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-app`
- `npm run test:e2e:core` (goldens unchanged but where they list the core settings; each case starts in a fresh data
  folder, so no session is found)
- `npx vitest run app/ui/src/logic/use-settings.test.tsx` when the UI's fixture lists the settings
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- **Measured** (rule 3), written in this plan's conclusions: a release build of a throw-away test in the worktree's
  `NO_COMMIT/` (never committed, never in CI's set), 1 000 opens in turn of two folders on a temporary tree with the
  saver on `FileNavigationStore`, before and after this step: the time of the opens and the number of writes. The app
  is never started for it; what needs the real app falls to the controller at 08/03 (ruling C12).

## Docs

- `docs/restrictions/privacy.md`, "Local data only": `session.json` holds the panels' folders, their masks and, unless
  "Keep the history between launches" is off, back, forward and the recent folders, on this Mac only; Clear history
  empties them in memory and in the file.
- `docs/architecture/README.md`: the thread `commander-session` beside the other threads of the engine. The rest is
  08/02's.

## Commit

`feat(engine): the panels open where they were left`

## Pre-flight

- `Arrival::Restored` is neither `is_users` nor `is_in_place`; `history::arrived` writes no history and no recent
  folder for it (02/01's and 02/03's match name the arrivals that write them).
- The walk up keeps its failure in the panel (`restoring`) because the start's listing is not a pending open of the
  user's; it reads no disk under the lock.
- `commander-session`'s body is inside `catch_unwind(AssertUnwindSafe(..))`; its waits are the condvar and, at the
  shutdown, the receiver with `Limits.shutdown`. No path goes to the debug journal (ruling C6).
- A broken `session.json` is kept aside by the store at the first save (06/01, ruling C3); the engine says nothing of
  it.
- The home folder of the walk is `state.home()`; with no startup disk listed the panel fails as today.
- A kept history whose zone is not listed at the start (a stick not plugged in) is dropped from memory, so the next
  write drops it from the file too (gap 06-3).
