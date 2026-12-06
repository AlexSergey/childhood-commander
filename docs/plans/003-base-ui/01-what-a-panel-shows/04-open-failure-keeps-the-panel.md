# 003/01/04 — An open that fails keeps the panel

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, testing, app, ui

A folder the app may not read leaves the panel where it was: the old listing stays on screen while the new one is
read, a failed read takes the panel back to it unchanged, and `OpenFailed` carries the source's text to the notice
line. Only a panel with no listing to go back to (the first listing, a zone that is gone) shows `Failed`. The design:
[`../00-design.md`](../00-design.md), "The core" (`event.rs`), "The engine" ("An open that fails keeps the panel"),
"The UI" (state); agent's call 9 of the design; review focus 2.

## Consumes

Step 02: `Window`; step 03: `Arrival` (kept on the loading panel until its listing is in;
this step moves it into `Pending`), `Panel::listed(.., land_on)`; plan 002: `prepare_listing`, `finish`,
`Panel::failed`, the state's `notice`.

## Files

- `crates/core/src/event.rs` — `Event::OpenFailed { panel, reason }` (`"open-failed"`).
- `crates/engine/src/panels.rs` — `Pending`; `Panel::begin`, `Panel::abandon`; `view` shows `loading` while pending.
- `crates/engine/src/listing.rs` — `prepare_listing` begins a pending open on a ready panel instead of replacing it;
  `finish` replaces the panel on success, abandons the pending open and queues `OpenFailed` on failure.
- `crates/engine/tests/browsing.rs` — `a_command_on_a_loading_panel_is_refused_as_an_unknown_entry` and
  `an_unreadable_folder_shows_the_source_text_and_keeps_the_panel` are rewritten for the new behaviour.
- `crates/testing/src/fake_source.rs` — `with_denied`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated.
- `app/ui/src/state/reduce.ts` (+ test) — `open-failed` sets `notice` to its reason.
- `app/ui/src/logic/models.ts`, `use-panel.ts` (+ test) — `PanelModel.failed` (`listing === 'failed'`).

## Produces

```rust
// crate-private, panels.rs
pub(crate) struct Pending { pub(crate) location: Location, pub(crate) root: PathBuf, pub(crate) arrival: Arrival }
impl Panel {
    /// On a `Ready` panel: keeps folder, rows, cursor, selection and window; the view says `Loading`.
    pub(crate) fn begin(&mut self, pending: Pending);
    /// The read failed: the panel is as it was before `begin`, `Ready` with its summary.
    pub(crate) fn abandon(&mut self);
}
// commander-testing
impl FakeFolderSource { pub fn with_denied(self, folders: &[&str]) -> Self; }   // listing one: PermissionDenied
```

- A panel whose listing is not `Ready` (the first listing, a failed one) and `Arrival::ZoneGone` replace the panel as
  today; a failed read then shows `Failed` with the source's text.
- While pending, the old rows keep their ids: cursor moves, the selection and `show_rows` act on them; a second open
  cancels the first and becomes the pending one.

## Tests

- Negative (engine): `an_unreadable_folder_keeps_the_panel_and_sends_open_failed` (`with_denied(&["home/locked"])`:
  `OpenFailed { panel: Left, reason: core.source.permission-denied }`; the next view equals the one before the open —
  folder `["home"]`, rows, cursor, window, `listing: ready`), `the_other_panel_is_untouched_by_an_open_failed`,
  `the_first_listing_that_fails_shows_failed` (the home denied at start: `Failed`, no `OpenFailed`),
  `a_cancelled_open_sends_no_open_failed`.
- Negative (UI): `an open-failed leaves the snapshot unchanged`.
- Positive (engine): `the_old_rows_stay_on_screen_while_loading` (a held source: the `Loading` view keeps the old
  folder and rows), `keys_still_work_after_an_open_failed` (`move_cursor(Next)` Ok, published),
  `a_command_on_the_old_rows_works_while_loading`, `a_folder_that_opens_replaces_the_old_listing`.
- Positive (UI): `open-failed sets the notice to its reason`, `a failed listing marks the panel failed`.

Every wait is `next_event` with the engine tests' `GUARD`; a slow source is a `Gate`, never a sleep.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-testing`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `npx vitest run src/state src/logic` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`

## Docs

`docs/architecture/README.md`, "The panels": an open that fails leaves the panel in its folder and sends
`OpenFailed`.

## Notes from the implementation

- `Panel::abandon` returns whether an open was pending; `finish` uses it to tell an open that keeps the panel from a
  first listing. `Panel::arrive` moves the panel to the pending folder when its listing is in; `is_ready` tells
  `prepare_listing` whether there is an old listing to keep. The `land_on` field stays for the replaced panel.
- While pending, the view keeps the old zone, folder and rows, so tests that waited for the new zone on a `Loading`
  view wait for `listing == Loading` instead; `a_source_that_panics_ends_the_listing_as_failed` is now
  `..._ends_the_open_as_failed` and expects `OpenFailed`.
- `a_command_on_a_loading_panel_is_refused_as_an_unknown_entry` runs on a panel with no listing (home denied at start,
  then a held open); the engine tests' `Setup` lost its unused `source` and gained `engine_denying`.
- The fake source's `with_denied` has its own unit test; `PanelModel.failed` is not drawn by a kit yet.

## Commit

`feat(engine): a folder that cannot be opened leaves the panel where it was`
