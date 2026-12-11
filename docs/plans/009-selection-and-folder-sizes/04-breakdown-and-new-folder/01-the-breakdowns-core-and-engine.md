# 009/04/01 — The breakdown's core and engine

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, app, ui, docs

Where the space goes, without a screen yet: the core's request and view (`breakdown.rs`, pure: the order, the shares,
the 500-line cut), `CommandError::UnknownLine`, `Snapshot.breakdown` and `Event::BreakdownChanged`; the engine's
`Breakdown` with its levels, one worker `commander-breakdown` that lists the folder and walks each child folder with
02's `walk`, publishing through 02's `Throttle`, and `Engine::breakdown`. The snapshot and the events carry the view, so
this step also regenerates the bindings, gives the UI's reducer `breakdown-changed` and the fixtures `breakdown: null`
(the IPC command itself is 04/02's). The design: [`../00-design.md`](../00-design.md), "Implementation" ("The core":
`breakdown.rs`, `command.rs`, `event.rs`, `error.rs`; "The engine": Breakdown; "Dictionary keys"); decisions 9, 15
and 17; agent's call 16.

## Consumes

- 01/01: `KeyCommand::ShowBreakdown` (declared, not run by anything yet).
- 02/01: `SizeView::{Bytes, Unknown, Counting, Counted}`, `SizeView::sort_bytes`, `Clock::millis`, `SizeView` listed in
  the bindings.
- 02/02: `walk(source: &dyn FolderSource, top: &Path, cancel: &CancelToken, tally: &mut Tally, seen: &mut dyn
  FnMut(&Tally)) -> Result<(), Cancelled>` (`crates/engine/src/walk.rs`), `Tally { files, folders, links, bytes,
  unreadable }` (`walk` does not add `top` itself), `Cancelled`, the `Throttle` of `crates/engine/src/sizes.rs`
  (`Throttle::new(now)`, `due(&mut self, now) -> bool`: due once `PUBLISH_EVERY` = 100 ms have passed since its
  creation or its last due publish), the test helper `engine_with_source(source: FakeFolderSource) -> Setup`
  (`crates/engine/tests/support/mod.rs`) and the fake's `with_link_to_folder(link, target)` (a link whose size is
  `target`'s length, listing it would list `target`).
- The engine as built: `Inner { ports, state, workers, .. }`, `Inner::send_events`, `State::queue`,
  `Panel::{cursor_entry, folder_of}`, `ZoneTable::info(zone).key`, `Zones::source(&ZoneKey) -> Option<Arc<dyn
  FolderSource>>`, `Workers::spawn`, `Engine::{snapshot, shutdown}` and `snapshot_of` (`crates/engine/src/engine.rs`).

## Files

- `crates/core/src/breakdown.rs` (new) — the types and `breakdown_view` below, their tests.
- `crates/core/src/lib.rs` — `mod breakdown;` and `pub use breakdown::{BREAKDOWN_LINES, BreakdownItem,
  BreakdownLine, BreakdownOthers, BreakdownRequest, BreakdownView, LevelState, breakdown_view};`.
- `crates/core/src/command.rs` — `Snapshot.breakdown: Option<BreakdownView>` (last field); the test literal at
  `command.rs` gains `breakdown: None`.
- `crates/core/src/event.rs` — `Event::BreakdownChanged`, after `QuestionClosed`; its test.
- `crates/core/src/error.rs` — `CommandError::UnknownLine { line: u32 }`, code `unknown-line` (last in `CODES`),
  `text()`, `every_error()`.
- `crates/core/src/texts.rs` — catalog `BREAKDOWN_TITLE`, `BREAKDOWN_OTHERS`, `ERROR_UNKNOWN_LINE`.
- `crates/core/locales/en.json` — the four keys below.
- `crates/engine/src/breakdown.rs` (new) — `Breakdown`, `Level`, `LineState`, `request`, the worker; unit tests.
- `crates/engine/src/state.rs` — `State.breakdown: Option<Breakdown>` (`None` in `State::new`).
- `crates/engine/src/engine.rs` — `Engine::breakdown`; `snapshot_of` fills `breakdown`; `shutdown` cancels the
  breakdown's token.
- `crates/engine/src/lib.rs` — `mod breakdown;`.
- `crates/engine/tests/breakdown.rs` (new) — the integration tests below.
- `app/tauri/tests/bindings.rs` — `listed::<BreakdownLine>`, `listed::<BreakdownOthers>`, `listed::<BreakdownView>`,
  after `SizeView` and before `Snapshot`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated, never edited.
- `app/ui/src/state/reduce.ts` — `case 'breakdown-changed'`; `app/ui/src/state/reduce.test.ts` — its tests.
- `app/ui/src/test/fixtures.ts` — the snapshot gains `breakdown: null`; `breakdownView` (below);
  `events.breakdownChanged`.
- `app/ui/e2e/fixtures/browse.ts`, `app/ui/e2e/fixtures/demo.ts` and any other `Snapshot` literal `tsc` lists
  (`app/ui/e2e/fixtures/screens.ts`, the specs, `app/ui/src/test/`) — `breakdown: null`.

## Produces

```rust
// crates/core/src/breakdown.rs (new)
/// The most lines a breakdown shows; the lines past it are summed in `others`.
pub const BREAKDOWN_LINES: usize = 500;

/// What `breakdown` does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BreakdownRequest {
    /// Opens the breakdown of the cursor's folder in `panel` (`NotAFolder` for anything else).
    Show { panel: PanelId },
    /// Goes into the folder of line `line`: `NotAFolder` for a file's or a link's line, `UnknownLine` for a line not
    /// shown (or no breakdown open).
    Into { line: u32 },
    /// Back to the folder it came from; at the first folder, or with none open, nothing.
    Back,
    /// Closes it; its walk is cancelled. With none open, nothing.
    Close,
}
// {"kind":"show","panel":"left"}, {"kind":"into","line":3}, {"kind":"back"}, {"kind":"close"}

/// The open breakdown as the UI draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownView {
    pub panel: PanelId,
    /// `core.breakdown.title` with `name`: the last segment.
    pub title: Text,
    /// The folder's names from the one it was opened on (`segments[0]`) down to the one shown.
    pub segments: Vec<String>,
    /// The whole: `Counting` until every line is counted, then `Counted`.
    pub total: SizeView,
    /// The largest first; a line still counting after every counted one; ties by name. At most `BREAKDOWN_LINES`.
    pub lines: Vec<BreakdownLine>,
    /// The lines past the 500th, summed.
    pub others: Option<BreakdownOthers>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownLine {
    /// The line's id within this folder's breakdown: its index in the listing as the engine keeps it.
    pub line: u32,
    pub name: String,
    pub kind: EntryKind,
    pub size: SizeView,
    /// Its share of the counted whole so far, in per mille.
    pub share: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownOthers {
    pub count: u32,
    pub bytes: ByteSize,
    pub share: u16,
    /// `core.breakdown.others` with `count` (plural).
    pub text: Text,
}

/// One child of the folder a breakdown shows, as the engine keeps it; its line id is its index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreakdownItem { pub name: String, pub kind: EntryKind, pub size: SizeView }

/// How far the folder a breakdown shows was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelState {
    /// Its listing has not come in yet.
    Listing,
    /// Listed: its items are known.
    Listed,
    /// It could not be listed.
    Unreadable,
}

/// Pure: the view of the folder `segments` names, whose children are `items` (ids their indexes).
pub fn breakdown_view(panel: PanelId, segments: Vec<String>, items: &[BreakdownItem], state: LevelState)
    -> BreakdownView;
```

`breakdown_view`:

- `whole` = the sum (saturating) of `item.size.sort_bytes()` over every item (`Bytes`, and `Counted`, partial too).
- `total`: `Listing` → `Counting`; `Unreadable` → `Counted { bytes: 0, partial: true }`; `Listed` → `Counting` while
  an item is `Counting`, else `Counted { bytes: whole, partial: any item is Counted { partial: true } }`.
- With `Listing` or `Unreadable` the lines are empty and `others` is `None`.
- The items, with `line` = their index (`u32::try_from`, saturating), are sorted stably by: a size without
  `sort_bytes()` last, then `sort_bytes()` descending, then `name` ascending (byte order). The first
  `BREAKDOWN_LINES` are the lines; the rest, when any, is `others` (`count`, the sum of their `sort_bytes()`, its
  share, `core_text(BREAKDOWN_OTHERS).with("count", Count(count))`).
- A share is `0` when `whole` is 0, else `min(1000, (bytes × 1000 + whole / 2) / whole)` computed in `u128`.
- `title` = `core_text(BREAKDOWN_TITLE).with("name", Text(segments.last() or ""))`.

```rust
// crates/core/src/command.rs
pub struct Snapshot { /* … as today, then: */
    /// The breakdown open now, if any.
    pub breakdown: Option<BreakdownView>,
}

// crates/core/src/event.rs, after QuestionClosed
/// The breakdown opened, changed or closed (`None`).
#[serde(rename_all = "camelCase")]
BreakdownChanged { breakdown: Option<BreakdownView> },   // {"type":"breakdown-changed","breakdown":null}

// crates/core/src/error.rs
/// The breakdown shows no such line.
#[error("unknown line {line}")]
UnknownLine { line: u32 },   // code "unknown-line"; text core_text(ERROR_UNKNOWN_LINE).with("line", Count(line))

// crates/core/src/texts.rs (catalog)
/// The breakdown's title; argument `name`, the folder shown.
BREAKDOWN_TITLE = "core.breakdown.title";
/// The breakdown's line of the lines past the 500th (plural on `count`).
BREAKDOWN_OTHERS = "core.breakdown.others";
/// `CommandError::UnknownLine`.
ERROR_UNKNOWN_LINE = "core.error.unknown-line";
```

`crates/core/locales/en.json`: `"core.breakdown.title": "Where the space goes in “{name}”"`,
`"core.breakdown.others.one": "{count} smaller item"`, `"core.breakdown.others.other": "{count} smaller items"`,
`"core.error.unknown-line": "This line is gone."`.

```rust
// crates/engine/src/breakdown.rs (new)
/// The breakdown open now: the panel it was opened from, its zone, its folders from the first down, and the token of
/// the one walk running for the last of them.
#[derive(Debug)]
pub(crate) struct Breakdown { panel: PanelId, zone: ZoneKey, levels: Vec<Level>, cancel: CancelToken }
#[derive(Debug)]
struct Level { folder: PathBuf, segment: String, lines: Vec<LineState>, state: LevelState }
#[derive(Debug)]
struct LineState { item: BreakdownItem, exact: OsString }
impl Breakdown {
    /// The view of the last level (`breakdown_view`).
    pub(crate) fn view(&self) -> BreakdownView;
    /// Cancels the running walk.
    pub(crate) fn cancel(&self);
}
impl Level {
    /// Listed (or unreadable) and no line `Counting`: nothing left to walk.
    fn done(&self) -> bool;
}
/// Runs a `BreakdownRequest`; see below.
pub(crate) fn request(inner: &Arc<Inner>, request: BreakdownRequest) -> Result<(), CommandError>;

// crates/engine/src/state.rs
pub(crate) breakdown: Option<Breakdown>,

// crates/engine/src/engine.rs
impl Engine {
    /// Opens, enters, leaves or closes the breakdown; returns at once, the walk reports through
    /// `BreakdownChanged`. `NotAFolder` for a `Show` whose cursor is not a folder or an `Into` a file's line,
    /// `UnknownLine` for an `Into` a line not shown.
    pub fn breakdown(&self, request: BreakdownRequest) -> Result<(), CommandError> {
        breakdown::request(&self.inner, request)
    }
}
```

`request` (under the lock, then `inner.send_events()` after it is released, then the worker spawned):

- After shutdown: `Ok(())`, nothing.
- `Show { panel }`: the panel's `cursor_entry()` (none → `NotAFolder`), `folder_of(id)?` (a file, a link, the parent
  row → `NotAFolder`), the zone's key (`UnknownZone` if gone). A breakdown already open is cancelled and replaced:
  `Breakdown { panel, zone, levels: [Level { folder, segment: the entry's name, lines: [], state: Listing }],
  cancel: new token }`; `BreakdownChanged` with its view queued; a walk spawned for the level.
- `Into { line }`: none open → `UnknownLine`; the line not among the last level's view's `lines` → `UnknownLine`; a
  line whose kind is not `Folder` → `NotAFolder`. Else the walk is cancelled, a new token taken, a level
  `{ folder: last.folder.join(exact), segment: name, lines: [], state: Listing }` pushed, its view queued, a walk
  spawned.
- `Back`: none open or one level → `Ok(())`, no event. Else the walk is cancelled, a new token taken, the last level
  popped, the view of the one under it queued; when that level is not `done()` a walk is spawned for it (its listing
  kept, only its `Counting` lines walked).
- `Close`: none open → `Ok(())`, no event. Else cancelled, `state.breakdown = None`, `BreakdownChanged { breakdown:
  None }` queued.
- A spawn that fails returns `Internal` (only after shutdown, when nothing waits on it).

The walk (one thread `commander-breakdown` per spawn, its body inside `catch_unwind(AssertUnwindSafe(..))`; every
store is under the lock and only while its token is not cancelled, so a cancelled walk changes nothing):

1. When the level is `Listing`: `source.list(folder, cancel, &mut Vec<Entry>)` (no source for the zone: unreadable).
   Cancelled → it ends. An error → the level `Unreadable`, its view queued, the end. Listed → one `LineState` per entry
   in listing order (hidden ones too): `File` and `Link` `Bytes { bytes: entry.size }`, `Folder` `Counting`; `exact`
   the entry's `exact` or its name; the level `Listed`; its view queued only when a line is `Counting` (else the end
   below publishes it).
2. Each `Counting` line in order: a fresh `Tally`, `walk(&*source, &folder.join(exact), &cancel, &mut tally, &mut
   |_| {})`; `Err(Cancelled)` → it ends. Else the line becomes `Counted { bytes: tally.bytes, partial:
   tally.unreadable > 0 }`; its view is queued when `throttle.due(inner.ports.clock.millis())` (one `Throttle` per
   walk, `Throttle::new(inner.ports.clock.millis())` at its start).
3. The end: the view queued always.
4. A panic in the walk: every line still `Counting` becomes `Counted { bytes: 0, partial: true }` and the view is
   queued, so the breakdown never stays counting.

`snapshot_of`: `breakdown: state.breakdown.as_ref().map(Breakdown::view)`. `shutdown`: `if let Some(open) =
&state.breakdown { open.cancel() }` with the listings' cancels.

```ts
// app/ui/src/state/reduce.ts
case 'breakdown-changed':
  return withSnapshot(state, (snapshot) => ({ ...snapshot, breakdown: action.breakdown }));

// app/ui/src/test/fixtures.ts
/** The breakdown of `docs`: two lines, a folder counted and a file. */
export const breakdownView: BreakdownView = { … panel 'left', segments ['docs'], total counted 1000, lines
  [{ line: 1, name: 'inner', kind: 'folder', size: { kind: 'counted', bytes: 600, partial: false }, share: 600 },
   { line: 0, name: 'big.bin', kind: 'file', size: { kind: 'bytes', bytes: 400 }, share: 400 }], others: null,
  title: text('core.breakdown.title', { name: { kind: 'text', value: 'docs' } }) };
// events.breakdownChanged: { breakdown: breakdownView, type: 'breakdown-changed' }
```

## Tests

- `crates/core/src/breakdown.rs`, negative: `a_folder_being_listed_has_no_lines_and_counts`,
  `an_unreadable_folder_is_empty_zero_and_partial`, `shares_of_an_empty_whole_are_zero` (three files of 0 bytes →
  every share 0, total `Counted { 0, false }`), `a_counting_line_keeps_the_total_counting_and_comes_last`. Positive:
  `lines_are_largest_first_and_ties_go_by_name` (`b` 5, `a` 5, `c` 9 → `c`, `a`, `b`; ids kept),
  `shares_are_per_mille_of_the_counted_whole_rounded` (1, 1, 1 of 3 → 333 each; 2 of 3 → 667),
  `a_partial_line_makes_the_total_partial`, `past_five_hundred_lines_the_rest_is_one_others_line` (502 files of
  1 byte → 500 lines, `others` count 2, bytes 2, share 4, text `core.breakdown.others` with `count` 2),
  `the_title_names_the_last_segment`, `requests_are_tagged_on_the_wire` (the four JSON forms above, both ways for
  `Show` and `Into`), `the_view_is_camel_case_on_the_wire`.
- `crates/core/src/event.rs`, positive `breakdown_changed_is_tagged` (`{"type":"breakdown-changed","breakdown":null}`).
- `crates/core/src/error.rs` and `texts.rs`: the existing tests cover `unknown-line` once `every_error` lists it.
- `crates/engine/src/breakdown.rs` (unit): negative `a_level_with_a_counting_line_is_not_done`,
  `a_listing_level_is_not_done`; positive `an_unreadable_level_is_done`, `the_view_is_the_last_levels`.
- `crates/engine/tests/breakdown.rs` — `TREE` under `home`: `a.txt` 10, `docs/big.bin` 592, `docs/small.txt` 100,
  `docs/inner/c.txt` 300, `far/far.bin` 5000, the folder `docs/locked` holding `x.bin` 50; the source
  `FakeFolderSource::new(&root(), TREE).with_link_to_folder("home/docs/link", "home/far").with_denied(&["home/docs/
  locked"])` (the link's own size is 8, the length of `home/far`) on `engine_with_source`, both panels at `home`, the
  clock still (`FakeClock::at(0)`). Helpers: `cursor_on(name)`,
  `next_breakdown()` (the next `BreakdownChanged`), `settled_breakdown()` (the next whose total is `Counted`).
  Negative: `show_on_a_file_is_refused_not_a_folder` (cursor `a.txt`), `show_on_the_parent_row_is_refused_not_a_folder`
  (each: `Err(NotAFolder)`, then `assert_no_event_before_the_barrier`), `into_without_a_breakdown_is_refused_unknown_line`,
  `into_a_line_not_shown_is_refused_unknown_line` (`line: 99`), `into_a_files_line_is_refused_not_a_folder`,
  `back_and_close_without_a_breakdown_do_nothing`, `back_at_the_first_folder_does_nothing` (both: `Ok`, no event
  before the barrier), `a_link_to_a_folder_is_a_line_of_its_own_size_never_followed` (the `link` line `Bytes { 8 }`
  of kind `Link`; the total never holds the 5000), `an_unreadable_folder_is_counted_partial` (the `locked` line
  `Counted { 0, partial: true }`, the total partial), `a_folder_that_cannot_be_listed_shows_no_lines_and_is_partial`
  (cursor on `docs`, `Into` `locked` → its settled view has no line and total `Counted { 0, partial: true }`),
  `close_cancels_the_walk_and_nothing_follows_it` (`Show` on `docs`, at once `Close` → `BreakdownChanged { None }`,
  then no `BreakdownChanged` before the barrier; the snapshot's `breakdown` is `None`).
  Positive: `show_lists_the_folder_largest_first_with_shares` (cursor `docs` → the settled view: segments `["docs"]`,
  lines `big.bin` 592/592, `inner` `Counted { 300, false }`/300, `small.txt` 100/100, `link` 8/8, `locked`
  `Counted { 0, true }`/0, in that order; total `Counted { 1000, partial: true }`; title `core.breakdown.title` name `docs`),
  `with_the_clock_still_a_level_sends_its_start_its_listing_and_its_end` (exactly three `BreakdownChanged` before the
  barrier: no lines and `Counting`; the lines with `inner` and `locked` `Counting`; the settled view),
  `into_walks_the_lines_folder` (`Into` the `inner` line → segments `["docs", "inner"]`, one line `c.txt` 300 share
  1000, total `Counted { 300, false }`), `back_shows_the_kept_level_without_walking_again` (after `Into` settled,
  `Back` → one `BreakdownChanged` equal to the first settled view, then nothing before the barrier),
  `a_new_show_replaces_the_open_breakdown` (open on `docs`, cursor `docs` again in the right panel → the view's panel
  is `right`), `the_snapshot_carries_the_open_breakdown`, `shutdown_ends_a_running_walk` (`Show` on `docs`, at
  once `shutdown()`: it returns within its limit and a `breakdown` request after it is `Ok` and sends nothing).
- `app/tauri/tests/bindings.rs`: the existing two tests, with the file regenerated.
- `app/ui/src/state/reduce.test.ts`, negative `a breakdown-changed before the snapshot is ignored`; positive `a
  breakdown-changed sets the snapshot's breakdown, and null closes it`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read (the three new types,
  `Snapshot.breakdown`, the event), then `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (no golden changes: no case opens a breakdown)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/state src/test` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`

## Docs

`docs/architecture/README.md`: "The panels" — the breakdown is a view of its own over a panel, one at a time, walked
by the engine through the zone's `FolderSource` (links counted as themselves), at most 500 lines and the rest summed;
"Events and commands" — `BreakdownChanged`, `Snapshot.breakdown`, the refusal `unknown-line`.

## Commit

`feat(engine): where the space goes, walked and published by the engine`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- Ruling C6 is in the design already: `BreakdownView.title`, `BreakdownOthers.text`, the pure `breakdown_view` with
  `BreakdownItem` and `LevelState`, the engine's `Level` with its `LevelState` (agent's call 27); this commit does not
  change the design.
- `walk`, `Throttle`, `PUBLISH_EVERY`, `Tally`, `engine_with_source` and `FakeFolderSource::with_link_to_folder` are
  02/02's, used unchanged (R1).
- The walk runs inside `catch_unwind`, behind one token per walk (cancelled by `Into`, `Back`, `Close`, a new `Show`
  and shutdown); it never follows a link and deletes nothing; the tests hold the clock still (`FakeClock::at(0)`), no
  sleep.
- The wire changes here (the snapshot, the event, three new types): the bindings, the reducer and every TS snapshot
  literal in this commit; no sandbox golden holds the snapshot, so none changes.
