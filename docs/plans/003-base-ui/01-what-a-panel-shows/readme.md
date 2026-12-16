# 003/01 — What a panel shows

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, system, testing,
store, app, ui, docs

What the core gives a panel before the window draws it: each entry's extension, date and hidden flag; only the rows
the UI shows (a window of at most 256 rows) with the count of all rows and the cursor's index; the `..` row and the
commands to go up; an open that fails without losing the panel; the mounted volumes with their free space, learned
from the system's file events; the divider's position as a setting the store keeps, the settings' texts resolved by
the core and the settings held by the UI state from the start. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core", "The engine", "The system", "The app", "The UI");
agent's calls 3, 5, 6, 7, 8, 9 and 12 of the design; review focus 1, 2 and 3 of [the global plan](../readme.md).

Depends on nothing of this global plan: it builds on what plan 002 left. Every step that changes an IPC type or
command changes the bindings, `ipc/`, `state/`, `logic/`, both kits and the e2e fixtures in its own commit, so the UI
keeps compiling with minimal kit changes; plan 03 draws the result.

## Steps

| #   | Step                                                                     | Status      | Consumes          |
| --- | ------------------------------------------------------------------------ | ----------- | ----------------- |
| 01  | [Entry data: extension, date, hidden](./01-entry-data.md)                | ✔️ done     | plan 002          |
| 02  | [The row window](./02-row-window.md)                                     | ✔️ done     | 01/01             |
| 03  | [Going up](./03-going-up.md)                                             | ✔️ done     | 01/02             |
| 04  | [An open that fails keeps the panel](./04-open-failure-keeps-the-panel.md) | ✔️ done     | 01/02, 01/03      |
| 05  | [Volumes and their space](./05-volumes-and-space.md)                     | ✔️ done     | 01/01             |
| 06  | [Watching mounts](./06-watching-mounts.md)                               | ✔️ done     | 01/05             |
| 07  | [The divider setting](./07-divider-setting.md)                           | ✔️ done     | plan 002          |

Steps 05–07 touch none of the files of 02–04 except `crates/engine/src/engine.rs` and `listing.rs` (05) and the bindings,
`app/ui/src/state/reduce.ts` and the UI's fixtures (07); they run after 04 in the order of the table.

## Agent's calls (to check)

1. **The fakes gain builders, not new `Node` variants**: `FakeFolderSource::with_modified`, `with_hidden` (01/01) and
   `with_denied` (01/04), like the existing `with_links`; `Node` stays the vocabulary shared with `FixtureTree`.
   `FakeZones::set_space` (01/05) changes a zone's space without calling the watcher, as a filling disk does.
2. **`PageUp` and `PageDown` move by `max(count - 1, 1)` rows**, so a window of one row still moves (01/02).
3. **`show_rows` never moves the cursor**: the window may leave the cursor (the user scrolled with the mouse); the
   next cursor move shifts the window back to it (01/02).
4. **A new listing keeps the window's size and starts it at the cursor's row** (0 for an open, the left folder's row
   going up) (01/02, 01/03).
5. **While a folder is read, the panel keeps showing the old folder**: its path, rows, cursor and window, with
   `listing: loading`; the new folder replaces it only when its listing is in. Commands on the old rows work while
   loading; a failed read only takes `loading` away (01/04).
6. **The zones are refreshed by one function**, the watcher's body, called by the watcher and after each finished
   listing; it sends `ZonesChanged` and the panels' space only when a `ZoneView` differs (01/05).
7. **A watcher that does not start is reported once on stderr by the app** (no log crate in the workspace):
   `LocalZones::live()` says whether it runs; `compose` writes one line when it does not, under
   `#[expect(clippy::print_stderr, reason = "...")]`, the one print outside tests (01/06).
8. **The hidden flag is read by a pure function of `st_flags`**, tested on its own and once on a temporary file
   marked with `/usr/bin/chflags hidden` (01/01).

## Conclusions

Built as designed in 7 steps, with one review fix (a pending open follows a zone's removal and clears its notice).

- **Built**: `Entry` with `modified` and `hidden` (a dot name or the `hidden` flag of `st_flags`), its view with the
  `extension` the core gives (`extension_of`); the row
  window (`RowWindow`, `CursorAt`, `show_rows`, `MAX_WINDOW` = 256, 64 rows at the start); the parent row and
  `open_parent` / `open_ancestor` with the cursor on the folder left; `OpenFailed` and a panel that keeps its folder
  while loading and after a failure; `LocalZones` with `VolumeProbe` / `SystemProbe` (`statfs` through `rustix`) and
  the `notify` watcher on `/Volumes`; `SettingValue::Number`, the hidden `core.ui.divider`, `SettingView` with its
  resolved texts, the settings in the UI state from the start.
- **Decided**: the agent's calls above were built as written. `refresh_zones` always sends the queued events, so a
  finished listing hands its ready panel to it (step 05's notes); the engine's watcher is kept by the `notify`
  handler, not a field of its own (step 06's notes).
- **Measured**: one `PanelChanged` of 64 rows is 8 605 bytes of JSON for a folder of 1 001 rows and 8 735 for one of
  100 001; listing 100 000 files takes 306 ms in the core ([the global plan](../readme.md), "Measures").
- **Left for later**: [a slow volume delaying every listing](../../../known-issues/fixed/engine-zones-list-delays-listings.md),
  [the volumes watcher holding the engine](../../../known-issues/fixed/system-watcher-holds-the-engine.md),
  [the free space without the purgeable space](../../../known-issues/fixed/system-free-space-purgeable.md); a watcher that
  does not start is told on stderr until the app has a log ([`../../../hacks/README.md`](../../../hacks/README.md)).
