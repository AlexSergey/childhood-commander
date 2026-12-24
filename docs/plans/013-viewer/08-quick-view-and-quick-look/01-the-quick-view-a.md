# 013/08/01a — The quick view, part A: the engine

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, app, ui, e2e, docs

The engine keeps a second session that shows what the active panel's cursor is on and follows it once it rests for 80
ms. The design: [`../00-design.md`](../00-design.md), "Behaviour", "The view", "The engine"; decision 2; agent's calls
11 and 14.

**After this step** `ToggleQuickView` turns it on and off and `QuickViewChanged` tells the window; nothing in the window
asks for it yet and nothing draws it (part B).

## Consumes

- 01/01: `ContentSource::facts` (never through a link), `FileFacts::{kind, in_the_cloud, stamp}`.
- 01/03: `ViewerRequest`, `ViewerView`, `ViewerBody`, `ViewerId` and its counter, `Session`, `begin` and `spawn`,
  `Held` whose end tells the engine that a thread is back, `Viewers { full }`, `viewer::zones_changed`, `HUNG_VIEWERS`,
  `CommandError::{NothingToView, ViewerBusy, UnknownViewer}`, `FakeContent::{put, reads, held}`.
- 02/01: `Engine::serve`, a session's token. 03/02: `Show`; 05: `SortTable`, `Fold`;
  07/02: `Engine::page_navigates`, `true` for the exact address of the page shown.
- As built: `Inner::send_events`, which every change of the state goes through and which calls `check_availability`
  under the lock (`crates/engine/src/engine.rs`); `Panel::cursor_entry`, `Panels::active`;
  `ZoneTable::{closed, is_ready}`; `sizes::{cancel_sizing, end_sizings, cancel_sizings}` (the last says already whether
  it cancelled something); `Workers::spawn`; `NavigationState.picker`; `Gate`.

## Files

- `crates/core/src/{viewer/request.rs,command.rs,event.rs,texts.rs}`, `crates/core/locales/en.json`.
- `crates/engine/src/viewer.rs`, `viewer/quick.rs`, `viewer/quick/tests.rs` (new), `viewer/{session,worker,channel}.rs`;
  `engine.rs`, `state.rs`, `sizes.rs`, `testing.rs`; `crates/engine/tests/it/quick_view.rs` (new), `main.rs`.
- `crates/e2e/tests/it/lines/mod.rs`.
- `app/tauri/src/view_channel.rs` with its tests: `hear`.
- `app/ui/src/ipc/bindings.generated.ts` (written by its test), `state/{core-state,reduce}.ts`, `test/fixtures.ts`,
  their tests; `app/ui/e2e/core-mock.ts`.
- Docs, below.

## Produces

### The core

```rust
// viewer/request.rs, ViewerRequest
    ToggleQuickView,

// command.rs, Snapshot
    /// The quick view, drawn over the panel other than its `panel`; `None` while it is off.
    pub quick_view: Option<ViewerView>,

// event.rs
    /// The quick view was turned on, changed or was turned off (`None`): the whole view.
    #[serde(rename_all = "camelCase")]
    QuickViewChanged { quick_view: Option<ViewerView> },
```

On the wire: `{"kind":"toggle-quick-view"}`, `{"type":"quick-view-changed","quickView":null}`.

| Key                            | English                                                            |
| ------------------------------ | ------------------------------------------------------------------ |
| `core.viewer.note.quick-link`  | A link is not followed here. Press F3 to see what it points to.    |
| `core.viewer.note.quick-cloud` | The file is not on this Mac yet. Press F3 to download and show it. |
| `core.viewer.note.quick-phone` | Press F3 to read this file from the phone.                         |

### The engine: `viewer/quick.rs`

```rust
/// The rest of the cursor before its file is read.
pub(crate) const QUICK_REST: Duration = Duration::from_millis(80);
/// The largest file of a phone the quick view reads.
pub(crate) const QUICK_PHONE_LIMIT: u64 = 8 * 1024 * 1024;

/// The quick view while it is on.
#[derive(Debug)]
pub(crate) struct Quick {
    /// The panel whose cursor it follows: the active one, always.
    panel: PanelId,
    /// What the cursor was on at the last look; `None`: nothing that can be shown.
    wanted: Option<Subject>,
    /// What `shown` was made for.
    made_for: Option<Subject>,
    shown: QuickShown,
    wakes: QuickWakes,
}

#[derive(Debug)]
enum QuickShown {
    /// No file is read: nothing under the cursor, or too many held threads. The view says which.
    Nothing(ViewerView),
    File(Session),
}

/// What tells one entry from another across listings: an `EntryId` is new after every listing.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Subject {
    location: Location,
    kind: EntryKind,
    /// A file's; `None` for a folder, whose size comes and goes with a sizing.
    size: Option<u64>,
    modified: Option<Timestamp>,
}

/// Wakes the follower. A clone is the same follower.
#[derive(Clone, Debug)]
pub(crate) struct QuickWakes(Arc<Wakes>);
impl QuickWakes {
    /// The cursor moved: the rest begins again. Returns at once; may be called under the lock of the state.
    fn wake(&self);
    /// Ends the follower, also one that waits for the rest.
    pub(crate) fn close(&self);
    /// Waits for a wake, then until none came for the rest; `false` once closed.
    fn rested(&self, rest: &Rest) -> bool;
}

/// How long the cursor must stay: the time, or in a test a gate the test opens.
#[derive(Clone, Debug)]
pub(crate) enum Rest { For(Duration), #[cfg(test)] Until(Arc<Gate>) }

/// `ViewerRequest::ToggleQuickView`.
pub(crate) fn toggle(inner: &Arc<Inner>) -> Result<(), CommandError>;
/// Under the lock, before the events of a change are sent: looks where the cursor is now.
pub(crate) fn look(state: &mut State);
/// Under the lock: turns it off when it is on; whether it was.
pub(crate) fn end(state: &mut State) -> bool;
```

`Viewers` gains `quick: Option<Quick>`. `Inner` gains `quick_rest: Rest` (`Rest::For(QUICK_REST)` in `Engine::new`).

**One place looks at the cursor.** `Inner::send_events` calls `quick::look` right before `check_availability`, under the
lock it already holds. So a cursor moved by a key, a click, a filter, a sort, a listing, an operation's end, a zone that
went or an agent is seen without a call in any of them, and no later change can forget it. `look` does no IO:

1. The quick view is off: nothing.
2. The active panel is no longer `panel`, or a picker is open on the covered panel: `end`. The keyboard's place is never
   under the cover.
3. The subject under the cursor is not `wanted`: `wanted` becomes it, and `wakes.wake()`.

**The subject** is that of `cursor_entry` in the panel's rows. It is `None` without a cursor, on the parent row, in a
panel without rows, and while the panel's zone is leaving or is not ready (`ZoneTable::closed`, `is_ready`).

**The follower**, one thread `commander-quick-view` while the quick view is on, holding no lock while it waits. Each
time `rested` says yes it takes the lock and: ends when the quick view in the state is not its own; does nothing when
`wanted` is `made_for` (the cursor went away and came back); else it cancels the session shown, sets `made_for`, and
puts in `shown`:

| `wanted`                                           | `shown`                                                                                                                                                                                       |
| -------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `None`                                             | `Nothing`: `name` empty, no mode, `mode` `Info`, `Failed { reason: core.error.nothing-to-view }`                                                                                              |
| `Some`, fewer than `HUNG_VIEWERS` threads are held | a `Session` of a new `ViewerId`, `Opening`, its worker started once the lock is released                                                                                                      |
| `Some`, `HUNG_VIEWERS` are held                    | `Nothing`: `Failed { reason: core.error.viewer-busy }` with the entry's name; the next move tries again, and so does the end of a held thread (it wakes the follower with `made_for` emptied) |

**The latest cursor move wins**, at each of the three places where an old one could come back:

- moves within the rest start one read, that of the last;
- the follower reads `wanted` under the lock after the rest, never what it was woken for;
- a worker publishes only while its session is the one in `shown`, as 01/03 has it for the full viewer. An answer of a
  file the cursor left is dropped, however late it comes.

**While a folder's open is pending** the panel keeps its old rows and cursor (`Panel::begin`), and so does the quick
view:

- it goes on showing the entry of the rows shown, and follows a cursor moved over them;
- nothing of the folder being opened is read, named or guessed, and a listing that is slow shows no empty quick view;
- the listing that arrives sets the rows and the cursor in one hold of the lock, so `look` sees the new cursor and never
  the old one in the new folder. The rest begins then;
- an open that fails or is abandoned leaves rows and cursor, so nothing is read again;
- a folder listed again after an operation (`Arrival::Refreshed`) gives new ids to the same entries: the `Subject` is
  the same, and nothing is read again. A file whose size or date changed is read again.

**What a session of the quick view does otherwise** (`Session` gains `quick: bool`):

- The first act of its worker is `facts` of the entry's own path. A link: `Info`, its facts with "Points to", the note
  `quick-link`; `resolve` is not called. `in_the_cloud`: `Info`, `quick-cloud`; no read, no thumbnail. A phone's file
  above `QUICK_PHONE_LIMIT`: `Info`, `quick-phone`. In each `modes` is `[Info]`.
- By its id it takes `SetMode`, `Reload`, `Show`, `SetEncoding`, `SortTable` and `Fold`: what a mouse can ask. Any other
  request with it is `UnknownViewer`. `browse` is `None`, `can_go_back` false. `Close` closes the full viewer alone.
- `Engine::serve` knows both sessions, each by its own token, and `page_navigates` is `true` for the exact address of
  either one's page, or the quick view's page could not load. Any other address from the quick view's page, the number
  of a link too, is refused and followed by nobody: F3 shows the file where its links work.
- `Engine::is_token_alive` knows both sessions, and `view_channel::hear` of the shell looks at `QuickViewChanged` as at
  `ViewerChanged`: what waits on the channel for the quick view's old token is let go (02/01).

**It ends** by `toggle`; by `look` (a switch of the panels, whoever makes it); by `Engine::cancel_sizing(panel)` when
the panel is `panel` and nothing was being sized or counted, so Escape stops a sizing first and the quick view the next
time (`end_sizings` tells whether it cancelled something); and by `shutdown`. `end` cancels the session, closes the
wakes, and queues `QuickViewChanged { quick_view: None }`. It waits for no thread.

**`toggle`** takes the panel active now, does the first look and publishes before it returns: the first file has no rest
to wait for. It is accepted without a file under the cursor and after `shutdown` does nothing. Under an open full viewer
both stand side by side; each file has its own `ViewerId`.

**A zone that goes** (`viewer::zones_changed`) cancels the quick session on it and puts `Nothing`; the panel goes home
and `look` follows it. An eject waits for its reader as for any other. One that macOS refuses makes the zone ready
again, and `look` reads the entry anew.

### The window's state

`reduce.ts` sets `snapshot.quickView` on `quick-view-changed`; the mock answers `toggle-quick-view` with `null` and its
snapshot has `quickView: null`. `event_line` gives `quick-view-changed name=<name> mode=<mode> body=<kind> notes=[…]`,
or `off`, as `viewer-changed` (01/03): never the body itself.

## Tests

`crates/engine/src/viewer/quick/tests.rs` (over `FakeContent`, the rest a `Gate`), negative:

- `a_cursor_that_moves_through_fifty_files_reads_one`
- `an_answer_of_a_file_the_cursor_left_is_dropped` (the first read held; the cursor moves; the gate opens; no event
  holds the first file's name after the second's)
- `a_cursor_that_went_and_came_back_reads_nothing`
- `while_an_open_is_pending_the_old_entry_stays_and_nothing_of_the_new_folder_is_read`
- `an_open_that_fails_reads_nothing_again`
- `a_folder_listed_again_reads_nothing_again`
- `a_link_is_not_followed` (`resolve` never called), `a_file_in_the_cloud_is_not_read`,
  `a_large_file_of_a_phone_is_not_read`
- `the_parent_row_and_an_empty_panel_show_nothing_to_view`
- `a_disk_that_does_not_answer_leaves_the_cursor_and_the_toggle_free`
- `four_held_threads_are_said_and_the_next_move_tries_again`, `a_held_thread_that_ends_shows_the_file_waited_for`
- `a_request_of_the_full_viewer_is_refused_with_the_quick_views_id` (each of them)
- `only_the_exact_address_of_its_page_may_be_gone_to`, `a_link_of_its_page_asks_nothing` (`l/0` of its own token)
- `the_token_of_the_file_left_is_not_alive`, and in `app/tauri`
  `a_change_of_the_quick_view_lets_go_of_what_ended`
- `a_leaving_zone_is_not_read`, `an_eject_does_not_wait_for_the_quick_view`
- `shutdown_ends_the_follower_while_it_waits`

Positive: `it_follows_the_cursor`, `a_listing_that_arrives_shows_its_first_cursor`, `a_changed_file_is_read_again`,
`a_filter_that_moves_the_cursor_is_followed`, `a_phones_small_file_is_shown`, `both_viewers_have_their_own_ids`.

`crates/engine/tests/it/quick_view.rs`, negative: `the_covered_panel_is_exactly_as_it_was` (`PanelView` equal before and
after turning on, twenty moves and each way to end), `escape_ends_a_sizing_first`,
`a_list_opened_on_the_covered_panel_ends_it`. Positive: `a_switch_of_the_panels_ends_it`, `it_ends_by_a_second_toggle`,
`a_copy_goes_to_the_folder_below_it` (the question names it).

`crates/core`: `toggle_quick_view_is_tagged`, `quick_view_changed_is_tagged` (null too). UI: `reduce.test.ts`, negative
(a `quick-view-changed` with null), positive (one that is kept).

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then without the variable;
  `npm run test:e2e:core` (no golden changes)
- `npx vitest run` on the changed tests; `npm run lint:ts`, `npm run lint:code`, `npm run knip`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`,
  `npm run check:crate-deps`

## Docs

- `docs/architecture/README.md`: the quick view in the part of the viewer (`look` in `send_events`, the follower, what a
  pending open does), the row of `commander-quick-view` in the threads' table, the event, `Snapshot.quickView`.

## Pre-flight

- `look` runs under the lock in every `send_events`: no IO, no allocation when the subject is the same, no second hold
  of the lock.
- The latest move wins at three places, each with its test; the rest is a gate in tests, never the clock.
- The quick view reads no link's target, no file in the cloud, no large file of a phone, and never counts a folder on a
  network volume (01/03 part B's rule).
- The enum is `QuickShown`: `Shown` is 01/03's struct of the file.
- The follower's body is in `catch_unwind`: a panic turns the quick view off.
- Both sessions count in `HUNG_VIEWERS`; `Held`'s end wakes the follower.

## Commit

`feat(engine): the quick view follows the cursor`

## Notes from the implementation

- **Too many held threads are said after a second**, not at once (`VIEWER_PATIENCE`, 1 s, since the final review that of
  the full viewer too). The threads of the files a
  fast cursor left count too, and on a disk that answers they are back long before; the file waits at `Opening`
  meanwhile, and the first thread that comes back has it tried again. `QuickShown` has a case of its own for it,
  `Waits`.
- The rest and the patience are fields of `Limits` (`Inner.limits`), which tests inject already, in place of a field
  `Inner.quick_rest`.
- The follower looks at the cursor once more before it shows anything: a zone may have begun to leave since the last
  events were sent. What that look changes has a rest of its own.
- A folder that is in the cloud alone is not walked either: it is `quick-cloud` as a file is.
- A phone's file that is larger than its row says is `quick-phone` too: the limit is asked of the phone again before
  its bytes are.
- A link of its page is no click (07/02 part B hands one to the worker): the page of either viewer is gone to, and
  only the full viewer's page has clicks (`links::navigate`).
- A copy's question is asked by the operations and not by the engine, so `a_copy_goes_to_the_folder_below_it` looks at
  the copy that the engine hands them.
