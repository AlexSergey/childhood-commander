# 003/01/02 — The row window

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, app, ui

A `PanelChanged` carries only the rows the UI shows — a window of at most 256 rows — with the count of all rows, the
cursor's entry and index and the count of the selection; the UI asks for other rows with `show_rows`. `PageUp` and
`PageDown` join the cursor's moves. 100 000 entries cost one listing, not 100 000 rows per event. The design:
[`../00-design.md`](../00-design.md), "The core" (`panel.rs`), "The engine" ("The row window"); agent's call 7 of the
design; review focus 3.

## Consumes

Step 01: `EntryView.selected`. Plan 002: `Panel`, `State::queue_panel`, `prepare_listing`, `Engine::change_panel`,
the commands' pattern in `commands.rs`, `usePanel`, `useKeymap`.

## Files

- `crates/core/src/panel.rs` — `RowWindow`, `CursorAt`, `PanelView.total`, `rows`, `cursor: Option<CursorAt>`,
  `selected: u32` (`entries` gone); `CursorMove::PageUp`, `PageDown`.
- `crates/core/src/keymap.rs` — `PageUp`, `PageDown` → `MoveCursor`; the length test becomes 9.
- `crates/core/src/lib.rs` — exports `RowWindow`, `CursorAt`.
- `crates/engine/src/panels.rs` — `Window`, kept per panel; `move_cursor` handles the pages and shifts the window;
  `show_rows`; `view` cuts the rows.
- `crates/engine/src/listing.rs` — `prepare_listing` carries the window's `count` into the new panel.
- `crates/engine/src/engine.rs` — `Engine::show_rows`; `MAX_WINDOW`.
- `crates/engine/src/lib.rs` — exports `MAX_WINDOW`.
- `crates/engine/tests/browsing.rs`, `crates/engine/src/{actions,operations}.rs` (tests), `crates/e2e/tests/demo.rs`,
  `app/tauri/src/commands.rs` (tests) — read rows from `view.rows.entries`, the cursor from `cursor.entry`.
- `fixtures/golden/demo-peek.txt` — `demo.rs` writes `selected=<count>` now that the view carries a count; rewritten
  with `UPDATE_GOLDEN=1 npm run test:e2e:core` and the diff read before commit.
- `app/tauri/src/commands.rs` — `show_rows(panel, first, count)`; `app/tauri/src/lib.rs` — the handler;
  `app/tauri/build.rs` — `COMMANDS`; `app/tauri/capabilities/default.json` — `allow-show-rows`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated; `ipc/commands.ts` — `showRows: 'show_rows'`;
  `ipc/index.ts` — `showRows` (+ test).
- `app/ui/src/logic/models.ts`, `use-panel.ts` (+ test) — `PanelModel.total`, `rowAt`, `cursorIndex`, `showRows`
  (`entries` gone); `use-keymap.ts` (+ test) — the cursor is `cursor.entry`.
- `app/ui/src/themes/modern/panel.tsx`, `app/ui/src/test/plain-kit/index.tsx` (+ `modern.test.tsx`,
  `kit-swap.test.tsx`) — draw the rows `rowAt` gives, in index order; nothing else (plan 03 builds the virtual list).
- `app/ui/src/test/fixtures.ts`, `app/ui/src/state/reduce.test.ts`, `app/ui/e2e/fixtures/demo.ts`,
  `app/ui/e2e/core-mock.ts` — fixture `PanelView`s in the new shape; the e2e mock answers `show_rows` by default
  (resolved, no event) unless a spec gives its own answer, so a kit that asks for rows (plan 03) never meets an
  unanswered command.

## Produces

```rust
// commander-engine
pub const MAX_WINDOW: u32 = 256;
impl Engine { pub fn show_rows(&self, panel: PanelId, first: u32, count: u32) -> Result<(), CommandError>; }
// crate-private, panels.rs
pub(crate) struct Window { pub(crate) first: u32, pub(crate) count: u32 }   // Default: 0, 64
impl Panel {
    pub(crate) fn window(&self) -> Window;
    /// count clamped to 1..=MAX_WINDOW, first to 0..=total - 1 (0 when empty)
    pub(crate) fn show_rows(&mut self, first: u32, count: u32);
}
```

```ts
export const showRows = (panel: PanelId, first: number, count: number): Promise<void>;
// PanelModel: total, cursorIndex, rowAt, showRows as the design spells them; `entries` is gone
```

- After a cursor move: `index < first` → `first = index`; `index >= first + count` → `first = index + 1 - count`;
  the count never changes. `PageUp`/`PageDown` move by `max(count - 1, 1)`, clamped to the first and last row.
- `show_rows` sets the window and publishes the panel; it never moves the cursor.
- A new listing keeps the window's count and puts `first` at the cursor's row (0 after an open).

## Tests

- Negative (engine, panels): `page_down_on_the_last_row_stays`, `page_up_on_the_first_row_stays`,
  `show_rows_beyond_the_total_clamps_to_the_last_row`, `show_rows_clamps_the_count_to_max_window` (count 10 000 →
  256), `show_rows_with_count_zero_shows_one_row`, `an_empty_panel_has_no_cursor_and_no_rows`.
- Negative (engine, browsing, 100 000 entries in a `FakeFolderSource`):
  `a_panel_changed_never_carries_more_than_256_rows` (after the listing and after `show_rows(0, 100_000)`),
  `holding_page_down_to_the_end_stops_on_the_last_row` (cursor index 99 999, no error).
- Negative (UI): `rowAt outside the window is null`, `a panel without a cursor has a null cursor index`.
- Positive (engine): `holding_next_past_the_window_shifts_it` (64 × `Next` from row 0: `first` 1, count 64, the cursor
  at index 64 inside), `page_down_moves_by_the_window_less_one`, `show_rows_publishes_the_rows_asked_for`,
  `the_cursor_index_matches_its_row`, `selected_counts_the_selection`, `a_new_listing_keeps_the_window_size`.
- Positive (core): `page_up_and_page_down_are_bound`, `panel_view_serializes_rows_and_cursor_camel_case`.
- Positive (app): `show_rows_publishes_the_panel`; `tests/config.rs` passes with the new command everywhere.
- Positive (UI): `rowAt maps the window's rows by their index`, `showRows sends the command`, `the keymap opens the
  entry at the cursor`, the kits `draw the rows of the window`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-e2e`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `npx vitest run` (in `app/ui`: the change reaches ipc, logic, both kits), `npm run lint:ts`, `npm run lint:code`,
  `npm run test:e2e:ui`

## Docs

`docs/architecture/README.md`, "The panels": a `PanelView` carries a window of the rows, the total and the cursor's
index; the command list gains `show_rows`.

## Notes from the implementation

- The kits draw `rowAt(0..total)` and skip a `null`: it is a loop over the total until plan 03 builds the virtual list.
- `a_new_listing_keeps_the_window_size` and `show_rows_publishes_the_rows_asked_for` are engine tests in
  `browsing.rs` (a 300-file folder); the window rules are unit tests in `panels.rs`.
- `bindings.generated.ts` was prettier-formatted by step 01; it is raw `ts-rs` output again (the bindings test
  compares it byte for byte).
- The e2e demo fixture takes the extension as a literal argument instead of splitting the name.

## Commit

`feat(engine): a panel sends only the rows the UI shows`
