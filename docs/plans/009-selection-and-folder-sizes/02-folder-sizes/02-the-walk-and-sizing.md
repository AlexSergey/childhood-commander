# 009/02/02 — The walk and sizing

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, testing, e2e, docs

The engine learns to size folders. A walk lists a folder and everything below it through the zone's `FolderSource`
with an explicit stack: a folder is walked, a link counted as itself and never followed, a folder that cannot be read
counted as unreadable while the walk goes on. A sizing marks its folders `counting`, walks them one after another on a
worker thread of its own, stores each folder's `counted` size while its token holds and the panel still lists the row,
and publishes the panel at most every 100 ms (`Clock::millis`) and always at its end. A re-read or another folder,
`cancel_sizing` and shutdown cancel it; a cancelled folder is `unknown` again. Space on a folder of unknown size starts
one when `core.panels.space-sizes-folder` is on. With a selection the status line says its size, or "at least" its
size while a selected folder's size is not whole. `Engine::size_folders` and `Engine::cancel_sizing` exist from here;
02/04 brings them to the app. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The core":
`Tally`; "The engine": the walk, sizing, the status line; "Dictionary keys"), "Plans" 02/02; decisions 1, 7, 11, 12,
15; agent's calls 6, 7, 9; this plan's calls 2, 3, 4, 5.

## Consumes

01/01: `SizeScope` (`crates/core/src/selection.rs`), the setting `core.panels.space-sizes-folder`
(`SPACE_SIZES_FOLDER_SETTING`, `crates/core/src/settings/mod.rs`). 01/02: `SelectRequest::ToggleByKey`,
`Engine::select` (`crates/engine/src/engine.rs`) and `selection::select` (`crates/engine/src/selection.rs`, the
settings read under the lock), `Panel`'s selection as 01/02 leaves it. 01/05: `Ports.recent` (every new builder
gives it). 02/01: `SizeView`, `Clock::millis`, `FakeClock::advance_millis`. The engine as built:
`State` (`listings`, `shut_down`, `queue_panel`), `Inner` (`ports.zones`, `ports.clock`, `workers`, `send_events`,
`state.lock_lenient`), `prepare_listing` (`crates/engine/src/listing.rs`), `Engine::shutdown`, `Workers::spawn`,
`CancelToken`, `FolderSource::list`, `ListingSink`, `Entry::os_name`, `ZoneKey`, `state.zones.info(zone)`.
`FakeFolderSource` (`crates/testing/src/fake_source.rs`: `with_links`, `with_denied`, `held`, `Gate`).

## Files

- `crates/core/src/selection.rs` — `Tally`, `Tally::add`, their tests; `crates/core/src/lib.rs` — `Tally` joins
  `pub use selection::{…}`.
- `crates/core/src/texts.rs` — `PANEL_SUMMARY_SIZED`, `PANEL_SUMMARY_AT_LEAST`, each with its doc line;
  `crates/core/locales/en.json` — their English, in key order.
- `crates/engine/src/walk.rs` (new) — `Cancelled`, `walk`, its tests.
- `crates/engine/src/sizes.rs` (new) — `PUBLISH_EVERY`, `Throttle`, `Sizing`, `prepare_sizing`, `spawn_sizing`,
  `cancel_sizings`, `size_folders`, `cancel_sizing`, their unit tests.
- `crates/engine/src/lib.rs` — `mod sizes;`, `mod walk;`.
- `crates/engine/src/state.rs` — `State.sizings`.
- `crates/engine/src/panels.rs` — `Panel::{set_size, folder_to_size, folders_to_size, forget_counting}`;
  `refresh_status` says the selection's size; tests.
- `crates/engine/src/listing.rs` — `prepare_listing` calls `cancel_sizings` first.
- `crates/engine/src/engine.rs` — `Engine::size_folders`, `Engine::cancel_sizing`; `shutdown` cancels every sizing;
  `Engine::select` spawns the sizing `selection::select` returns for `ToggleByKey`.
- `crates/engine/src/selection.rs` — `select` returns `Result<Option<Sizing>, CommandError>` (the sizing to start once
  the lock is released).
- `crates/engine/src/testing.rs` — `engine_over_source(source: FakeFolderSource) -> Setup` (the builder takes the
  source instead of making it from the tree).
- `crates/engine/tests/support/mod.rs` — `engine_with_source(source: FakeFolderSource) -> Setup`.
- `crates/engine/tests/sizes.rs` (new) — the integration tests below.
- `crates/testing/src/fake_source.rs` — `with_link_to_folder`, `with_held`; their tests.
- `fixtures/sandboxes/golden/{commands,file-operations}.txt` — rewritten: only the status lines of panels holding a
  selection change (`core.panel.summary(…)` → `core.panel.summary.sized(…)` or `.at-least(…)`); and any other `.txt`
  golden whose status line holds a selection after 01's steps.

## Produces

```rust
// crates/core/src/selection.rs
/// What a walk found: files, folders and links below the top items (the top items counted too), their logical
/// bytes (a link counts as itself), and the folders that could not be read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally { pub files: u64, pub folders: u64, pub links: u64, pub bytes: ByteSize, pub unreadable: u64 }
impl Tally {
    /// Adds one listed entry (saturating): a file or a link adds one to its count and `size` to `bytes`; a folder adds
    /// one to `folders` and no bytes; the parent row nothing.
    pub fn add(&mut self, kind: EntryKind, size: u64);
}

// crates/engine/src/walk.rs
/// The walk was cancelled through its token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cancelled;
/// Lists `top` and every folder below it through `source`, with an explicit stack of folders (no recursion), adding
/// each listed entry to `tally` (`Tally::add`); `top` itself is not added (the caller counts its top items). A
/// `Folder` is walked, a `Link` counted as itself and never listed; a folder whose listing fails (any `SourceError`
/// but `Cancelled`) adds one to `unreadable` and the walk goes on. `seen` is called after each folder listed or
/// failed. The token is looked at before each folder; `Err(Cancelled)` once it is cancelled (or the source says
/// `Cancelled`).
pub(crate) fn walk(
    source: &dyn FolderSource,
    top: &Path,
    cancel: &CancelToken,
    tally: &mut Tally,
    seen: &mut dyn FnMut(&Tally),
) -> Result<(), Cancelled>;
// A private `ListingSink` adds each page's entries to the tally and pushes each folder's path
// (`folder.join(entry.os_name())`) on the stack.

// crates/engine/src/sizes.rs
/// How often a worker publishes, at most, in milliseconds of `Clock::millis` (decision 15).
pub(crate) const PUBLISH_EVERY: u64 = 100;
/// At most one publish every `PUBLISH_EVERY` milliseconds; plan 04's breakdown reuses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Throttle { last: u64 }
impl Throttle {
    /// A throttle whose last publish was at `now` (the command published when it started the work).
    pub(crate) fn new(now: u64) -> Self;
    /// Whether a publish is due at `now`: `PUBLISH_EVERY` or more since the last one; a due publish is counted as made.
    /// A clock that goes back is never due until it passes the last publish again.
    pub(crate) fn due(&mut self, now: u64) -> bool;
}
/// One sizing: the panel, its zone's source key, the folders (row id and path) in order, its token.
pub(crate) struct Sizing { panel: PanelId, key: ZoneKey, folders: Vec<(EntryId, PathBuf)>, cancel: CancelToken }
/// Under the lock: marks `folders` `Counting` (`Panel::set_size`), registers a token in `state.sizings[panel]` and
/// returns the sizing; `None` when `folders` is empty or the panel's zone is unknown. Queues nothing.
pub(crate) fn prepare_sizing(state: &mut State, panel: PanelId, folders: Vec<(EntryId, PathBuf)>) -> Option<Sizing>;
/// Starts the worker `commander-sizing`; when the thread cannot start, the folders go back to `Unknown` and the panel
/// is published.
pub(crate) fn spawn_sizing(inner: &Arc<Inner>, sizing: Sizing);
/// Under the lock: cancels every sizing and counting of `panel` (the tokens are taken out of `state.sizings`) and sets
/// its `Counting` rows `Unknown`; returns whether a token was cancelled or a row changed.
pub(crate) fn cancel_sizings(state: &mut State, panel: PanelId) -> bool;
/// `Engine::size_folders`.
pub(crate) fn size_folders(inner: &Arc<Inner>, panel: PanelId, which: SizeScope) -> Result<(), CommandError>;
/// `Engine::cancel_sizing`.
pub(crate) fn cancel_sizing(inner: &Arc<Inner>, panel: PanelId) -> Result<(), CommandError>;

// crates/engine/src/state.rs
pub(crate) struct State { /* … */
    /// The cancel tokens of each panel's running sizings and countings.
    pub(crate) sizings: BTreeMap<PanelId, Vec<CancelToken>>,
}

// crates/engine/src/panels.rs
impl Panel {
    /// Sets the size of the folder `entry`; `false` (nothing changed) for an id the panel does not list or a row that
    /// is not a folder. Refreshes the status line when `entry` is selected.
    pub(crate) fn set_size(&mut self, entry: EntryId, size: SizeView) -> bool;
    /// The folder `entry` with its path when its size is `Unknown`; `None` for anything else.
    pub(crate) fn folder_to_size(&self, entry: EntryId) -> Option<(EntryId, PathBuf)>;
    /// The folders `which` names whose size is `Unknown`, in listing order: `Selection` the selected folders, or the
    /// cursor's folder when nothing is selected; `All` every folder. Never the parent row.
    pub(crate) fn folders_to_size(&self, which: SizeScope) -> Vec<(EntryId, PathBuf)>;
    /// Sets every `Counting` row `Unknown`; whether one changed.
    pub(crate) fn forget_counting(&mut self) -> bool;
}

// crates/engine/src/engine.rs
impl Engine {
    /// Marks the folders `which` names `Counting` (those not counted yet), publishes, and sizes them on a worker.
    /// The panel is published even when no folder is left to size. After shutdown nothing starts.
    pub fn size_folders(&self, panel: PanelId, which: SizeScope) -> Result<(), CommandError>;
    /// Cancels every sizing and counting of `panel`; their folders not counted go back to `Unknown`. Publishes the
    /// panel only when something was cancelled.
    pub fn cancel_sizing(&self, panel: PanelId) -> Result<(), CommandError>;
}
```

- **`size_folders`**: locks; after shutdown returns `Ok(())`; `folders_to_size(which)`, `prepare_sizing`, then
  `queue_panel(panel)` always; unlocks, sends the events, then `spawn_sizing` when there is a sizing.
- **The worker** (`commander-sizing`, the body in `catch_unwind(AssertUnwindSafe(..))` as the listing's): takes the
  source by the key (`inner.ports.zones.source(&key)`; none: every folder `Unknown`, publish, end); `Throttle::new(
  clock.millis())`; for each folder, while the token holds: a fresh `Tally`, `walk(source, &path, &cancel, &mut tally,
  &mut |_| {})`; on `Ok`, under the lock and only while the token holds, `set_size(entry, Counted { bytes: tally.bytes,
  partial: tally.unreadable > 0 })` and, when `throttle.due(clock.millis())`, `queue_panel`; `Err(Cancelled)` ends the
  loop. At the end, under the lock: unless the token was cancelled, the panel is queued; the worker cancels its own
  token and `state.sizings[panel]` keeps only the tokens not cancelled; then the events are sent. A panic sets the
  worker's folders still `Counting` back to `Unknown` and publishes the panel (unless cancelled).
- **`Engine::select`** (`ToggleByKey { entry }`): `selection::select`, after `Panel::select` and the cursor's move,
  under the same lock, when `SPACE_SIZES_FOLDER_SETTING` is on (not `Toggle(false)`), the toggle selected `entry`
  (unselecting never sizes) and `folder_to_size(entry)` is `Some`, calls `prepare_sizing` with that one folder last
  (after every fallible step) and returns it; `Engine::select` spawns it (`spawn_sizing`) after the events
  are sent; the one `PanelChanged` carries the toggle, the cursor's move and `Counting`; the worker starts
  after the lock is released. A folder whose size is not `Unknown` is not sized again (agent's call 7).
- **`cancel_sizing`**: locks; `cancel_sizings(state, panel)`; when it returns `true`, the status is refreshed
  (`refresh_status`) and the panel queued; unlocks, sends.
- **`prepare_listing`** calls `cancel_sizings(state, panel)` before anything else (this plan's call 4); the rows the
  listing brings start `Unknown` (02/01's `listed`), so a re-read or another folder drops the sizes with the rows.
- **`shutdown`**: besides the listings, every token of `state.sizings` is taken and cancelled.
- **The status line** (`refresh_status`): with nothing selected `core.panel.summary` as today; else the sum (saturating)
  of the selected rows' sizes: a file's or a link's `Bytes`, a folder's `known()`; when every selected folder's size
  is known, `core.panel.summary.sized` (`count`, `selected`, `size`), else `core.panel.summary.at-least` with the same
  arguments (`size` is the sum of what is known). `count` and `selected` as today; `size` is `TextArg::Size`.
- **Fakes**: `FakeFolderSource::with_link_to_folder(link: &str, target: &str) -> Self` lists `link` (relative to the
  root) as `EntryKind::Link` whose size is `target`'s length in bytes (a link's own size, as `lstat` gives it), and
  listing the path `link` lists `target`'s children (what following it would find: a walk that follows it would count
  them); `FakeFolderSource::with_held(folder: &str) -> (Self, Arc<Gate>)` makes the listing of that one folder wait
  on the gate (or its cancel, then `SourceError::Cancelled`); every other folder lists at once.

Catalog (`texts.rs`) and English (`en.json`), plural on `count`:

| Constant                 | Key                          | English |
| ------------------------ | ---------------------------- | ------- |
| `PANEL_SUMMARY_SIZED`    | `core.panel.summary.sized.one` / `.other` | `{count} item, {selected} selected, {size}` / `{count} items, {selected} selected, {size}` |
| `PANEL_SUMMARY_AT_LEAST` | `core.panel.summary.at-least.one` / `.other` | `{count} item, {selected} selected, at least {size}` / `{count} items, {selected} selected, at least {size}` |

## Tests

- `crates/core/src/selection.rs`, negative: `the_parent_row_adds_nothing`, `a_tally_saturates` (`bytes` at
  `u64::MAX - 1` plus a file of 5 → `u64::MAX`). Positive: `files_links_and_folders_are_counted_apart` (a file of 3, a
  link of 9, a folder of 4096 → `files 1, links 1, folders 1, bytes 12`).
- `crates/engine/src/walk.rs` (on `FakeFolderSource` at `/fake`), negative:
  `a_link_to_a_folder_is_counted_as_itself_and_never_followed` (`top/a.txt` 10, `top/out` a link to the folder
  `other` holding `big.bin` 1000 → `files 1, links 1, bytes 10 + 5`, `folders 0`), `an_unreadable_folder_is_counted_and_
  the_walk_goes_on` (`top/locked` denied, `top/open/b.txt` 7 → `unreadable 1`, `bytes 7`, `folders 2`),
  `an_unreadable_top_counts_one_unreadable_folder`, `a_cancelled_token_stops_the_walk_before_its_next_folder` (`top/a/x.txt`, `top/b/y.txt`; the token
  cancelled in `seen` after `top` is listed → `Err(Cancelled)`, neither `a` nor `b` listed: `source.listings()` is 1). Positive: `counts_everything_below_the_top` (three levels, files in each → the sums), `seen_follows_each_folder`
  (the tallies `seen` was given, in order, grow), `the_top_itself_is_not_counted` (an empty top → `Tally::default()`).
- `crates/engine/src/sizes.rs`, negative: `the_throttle_is_not_due_within_100_ms` (`new(1000)`: `due(1099)` false),
  `a_clock_going_back_is_not_due` (`new(1000)`: `due(500)` false). Positive: `the_throttle_is_due_every_100_ms`
  (`due(1100)` true, then `due(1150)` false, `due(1200)` true), `shutdown_cancels_a_running_sizing`
  (`engine_over_source` on a tree holding `home/slow/d.txt`, `with_held("home/slow")`, `size_folders(Left, All)`, `shutdown()`, then
  `wait_idle(10 s)` is `true`: the held worker ended on its cancel).
- `crates/engine/src/panels.rs`, negative: `set_size_refuses_a_file_and_an_unknown_id`,
  `folders_to_size_never_takes_the_parent_row_or_a_sized_folder` (`..`, a `Counted` folder and a `Counting` one left
  out), `with_a_selected_folder_of_unknown_size_the_status_says_at_least` (`b.txt` 7 and `docs` selected →
  `core.panel.summary.at-least(count=3, selected=2, size=7B)`), `forget_counting_leaves_counted_rows`. Positive:
  `with_nothing_selected_the_status_is_the_plain_summary`, `the_status_says_the_selected_files_and_sized_folders`
  (`docs` set `Counted { 600, false }` after `b.txt` and `docs` are selected → `summary.sized(… size=607B)`),
  `folders_to_size_takes_the_selection_or_the_cursor` (`Selection` with nothing selected and the cursor on `docs` →
  `docs`; with `b.txt` selected → nothing; `All` → every `Unknown` folder). The existing tests that assert
  `core.panel.summary` with a selection (`the_next_cursor_move_brings_the_summary_back`, the toggle test as 01/02 left
  it) assert `summary.sized` (files only: `size` their bytes) or `summary.at-least` (a folder among them).
- `crates/testing/src/fake_source.rs`, positive `a_link_to_a_folder_lists_as_a_link_and_lists_its_target` (`docs`'s
  listing shows `out` as a `Link` of size 9 for the target `home/docs`; listing `out` gives the target's children),
  `a_held_folder_waits_and_the_others_do_not` (another folder lists at once; the held one returns `Cancelled` on its
  token's cancel and lists after `gate.open()`).
- `crates/engine/tests/sizes.rs` — `TREE`: `home/note.txt` 4, `home/docs/a.txt` 100, `home/docs/b.txt` 200,
  `home/docs/inner/c.txt` 300, `home/linked/z.txt` 10, `home/linked/out` (a link to the folder `home/docs`, own size 9),
  `home/locked/x.txt` 5, `home/locked/closed/y.txt` 7 (`home/locked/closed` denied), `home/slow/d.txt` 1; both panels at
  `home`; a helper `size_of(view, name) -> SizeView`. Negative:
  `the_parent_row_is_never_sized` (`size_folders(Left, All)` → `..` stays `Unknown`),
  `a_link_to_a_folder_is_counted_without_following_it` (`linked` → `Counted { 19, false }`),
  `an_unreadable_subfolder_gives_a_partial_size` (`locked` → `Counted { 5, true }`),
  `cancel_sizing_leaves_the_folder_unknown` (`with_held("home/slow")`; `size_folders` with the cursor on `slow` →
  `Counting`; `cancel_sizing(Left)` → a `PanelChanged` with `slow` `Unknown`; `gate.open()`; then
  `assert_no_event_before_the_barrier`, the snapshot still `Unknown`), `cancel_sizing_with_nothing_running_publishes_
  nothing` (barrier first), `opening_another_folder_cancels_the_sizing` (held `slow`; `open_entry(docs)`, its `Ready`
  listing; `gate.open()`; barrier: no event of the old listing), `space_does_not_size_when_its_setting_is_off`
  (`update_setting(core.panels.space-sizes-folder = false)`; `select(Left, ToggleByKey { docs })` → `docs` selected,
  `Unknown`; barrier), `a_counted_folder_is_not_sized_again` (`docs` sized; `size_folders(Left, Selection)` with the
  cursor on it → one `PanelChanged`, `docs` still `Counted { 600, false }`, barrier: nothing more),
  `nothing_starts_after_shutdown` (`shutdown()`, then `size_folders` → `Ok`, no event). Positive:
  `space_on_a_folder_selects_it_moves_on_and_sizes_it` (cursor on `docs`, `ToggleByKey` → one `PanelChanged`: `docs`
  selected and `Counting`, the cursor on the next row, status `summary.at-least(count=5, selected=1, size=0B)`; then a
  `PanelChanged` with `Counted { 600, false }` and `summary.sized(count=5, selected=1, size=600B)`),
  `size_all_folders_sizes_every_folder` (every folder `Counting` in the first `PanelChanged`; the last one: `docs` 600,
  `linked` 19, `locked` 5 partial, `slow` 1), `with_the_clock_standing_still_a_sizing_publishes_its_start_and_its_end`
  (the fake clock at 0: `size_folders(Left, All)` → exactly two `PanelChanged` before the barrier),
  `a_reread_drops_the_sizes` (`docs` sized; `open_entry(docs)` then `open_parent` → `docs` `Unknown` again).
- The catalog's tests (`texts.rs`) pass with the two new keys.

## Checks

- `cargo nextest run -p commander-core -p commander-testing -p commander-engine`
- `npm run test:e2e:core` (fails only on the status lines of the `.txt` goldens whose panels hold a selection),
  `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read (only `core.panel.summary(…)` lines with `selected` above 0
  became `summary.sized` or `summary.at-least`; no `.json` change but their `events`' same texts), `npm run
  test:e2e:core` again
- `npm run test:e2e:ui` (the sandbox replay reads the goldens' new status texts)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/architecture/README.md`, "The panels": a folder is sized only on the user's command; the walk (an explicit
  stack through the zone's `FolderSource`, a link counted as itself and never followed, an unreadable folder counted
  and the size `partial`, hard links counted each time they are listed, the logical size only); one worker per
  sizing, published at most every 100 ms by `Clock::millis` and at its end; cancelled by a re-read, another folder,
  `cancel_sizing` and shutdown; the status line's size with a selection.
- `docs/restrictions/deletion-safety.md`, "Never follow a link out": sizing and counting never follow a link (enforced
  in `crates/engine/src/walk.rs`, tested by `a_link_to_a_folder_is_counted_as_itself_and_never_followed`).

## Commit

`feat(engine): folder sizes walked on a worker, the status line's size`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- `Tally` is born here (ruling C11, R1): 01/01 does not make it. `Throttle`, `PUBLISH_EVERY` and `walk` are
  `pub(crate)` and 04/01 reuses them unchanged.
- The worker runs inside `catch_unwind(AssertUnwindSafe(..))`; every store is under the lock and only while its token
  holds; the walk never follows a link (`Link` counted as itself) and deletes nothing.
- No test sleeps: the throttle is driven by `FakeClock` (`advance_millis`), held folders by `Gate`; `wait_idle(10 s)`
  is a bound, not a sleep.
- Space on a folder starts a sizing from here, while the sandbox runner ends Space at `End::Nothing` until 02/04: no
  case of a case file presses Space on a folder before 05/01 (checked: no `key = "Space"` step in
  `fixtures/sandboxes/*.toml`; the `select` step sends `Toggle`, which never sizes).
- Every builder of `Ports` this step adds (`engine_over_source`, `engine_with_source`) gives `recent` (01/05); 03/03
  adds `content` to them.

## Notes from the implementation

- Space starts a sizing only when its toggle selected the folder; Space that unselects a folder never sizes it
  (controller's ruling of 2026-12-11, review of 02/02; tested by `space_that_unselects_a_folder_does_not_size_it`).
- The sizing is prepared last in `selection::select`, after the cursor's move, so an error never leaves a token and a
  `Counting` row behind.
- `folders_to_size` and `folder_to_size` give nothing while an open is pending: the new listing replaces the rows, so
  a sizing of the old ones would go on unseen (`nothing_is_sized_while_an_open_is_pending`).
- `prepare_listing` cancels the sizings once the zone is known: `UnknownZone` changes nothing, so what is published
  and the state agree.
- A partial folder's bytes stay out of the status line's sum (`SizeView::known`), as the design says (controller's
  ruling).
- The cancel tests call `shutdown()` (which joins the workers) before the barrier, so a late publish of a cancelled
  worker would be caught.
