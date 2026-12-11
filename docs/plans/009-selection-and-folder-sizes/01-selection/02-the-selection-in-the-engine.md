# 009/01/02 — The selection in the engine

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** engine, docs

The engine applies every `SelectRequest` under its lock and publishes the panel before the command returns; Space
(`ToggleByKey`) moves the cursor on as `core.panels.space-advances` says (the sizing joins it in 02/02); an accepted
operation keeps its panel's selected names with the folder they were in, and `Restore` selects them again there.
`toggle_select` stays as it is until 01/04 switches the IPC to `select`. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The engine": Selection, Restore's kept names); decisions 1,
8; agent's calls 1, 2, 4.

## Consumes

01/01: `SelectRequest`, `SPACE_ADVANCES_SETTING`. The engine as built: `Panel` (`crates/engine/src/panels.rs`:
`entries`, `cursor`, `selected`, `toggle_select`, `move_cursor`, `names_of`, `refresh_status`, `cursor_entry`,
`location`), `Engine::change_panel` and `send_events` (`engine.rs`), `State` (`panels`, `settings`, `queue_panel`),
`SettingsState::value` (`settings.rs`), `operations::request` (`operations.rs`, after its refusal check), the
operations tests' helpers (`requesting`, `delete_selection`, `select_a`, `left_listed_again`, `engine_with_ports`).

## Files

- `crates/engine/src/selection.rs` (new) — `Kept`, `select`, `keep` and their unit tests.
- `crates/engine/src/panels.rs` — `Panel::select`, `Panel::selected_names` and their tests.
- `crates/engine/src/state.rs` — `State.kept`, set empty in `State::new`; the doc comment of `State` names it.
- `crates/engine/src/operations.rs` — `request` calls `selection::keep(state, panel, kind)` once the operation is
  accepted (after the refusal check, before `OperationStarted` is queued); the Restore tests below.
- `crates/engine/src/engine.rs` — `Engine::select`.
- `crates/engine/src/lib.rs` — `mod selection;`.
- `crates/engine/tests/selection.rs` (new) — the integration tests below, on `support::engine_on` and
  `support::engine_with_settings`.
- `docs/architecture/README.md` — "The panels" (below).

## Produces

```rust
// crates/engine/src/selection.rs (new)
//! The selection's requests applied under the lock, and the names Restore brings back.

/// A panel's selected names kept when an operation it requested was accepted, with the folder they were in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) folder: Location,
    pub(crate) names: Vec<OsString>,
}

/// Under the lock: changes `panel`'s selection as `request` says and queues the panel. `ToggleByKey` then moves the
/// cursor to the next row when `core.panels.space-advances` is on. `UnknownEntry` for a stale entry, nothing queued.
pub(crate) fn select(state: &mut State, panel: PanelId, request: &SelectRequest) -> Result<(), CommandError>;

/// Under the lock: keeps `panel`'s selected names with the folder it shows, when something is selected and `kind`
/// acts on the selected items (`KEEPING`); an empty selection, or another kind, keeps the names kept earlier.
pub(crate) fn keep(state: &mut State, panel: PanelId, kind: OperationKind);
/// The kinds that act on the selected items, so Restore may bring them back (ruling C5): a copy, a move, a trash, a
/// permanent delete. 04/03 adds `MoveToNewFolder`; a rename, a copy under a new name, a new folder or file and a saved
/// list (03/04) keep nothing.
const KEEPING: &[OperationKind] =
    &[OperationKind::Copy, OperationKind::Move, OperationKind::Trash, OperationKind::DeletePermanently];

// crates/engine/src/state.rs
pub(crate) struct State { /* … */
    /// The names each panel had selected when its last operation was accepted; `Restore` selects them again.
    pub(crate) kept: BTreeMap<PanelId, Kept>,
}

// crates/engine/src/panels.rs
impl Panel {
    /// Applies `request` to the selection (the parent row never selected), then refreshes the status. `ToggleByKey`
    /// toggles as `Toggle` does (the engine moves the cursor); `Restore` adds the listed entries named in `kept`.
    pub(crate) fn select(&mut self, request: &SelectRequest, kept: &[OsString]) -> Result<(), CommandError>;
    /// The names of the selected entries, in listing order.
    pub(crate) fn selected_names(&self) -> Vec<OsString>;
}

// crates/engine/src/engine.rs
impl Engine {
    /// Changes `panel`'s selection and publishes the panel (`ToggleByKey` may also move the cursor). `UnknownEntry`
    /// for a stale entry.
    pub fn select(&self, panel: PanelId, request: SelectRequest) -> Result<(), CommandError>;
}
```

- `selection::select`: `kept` is `state.kept.get(&panel)` when its `folder` is the panel's `location()`, its names,
  else `&[]`; `state.panels.get_mut(panel).select(request, kept)?`; for `ToggleByKey`, when
  `state.settings.value(SPACE_ADVANCES_SETTING)` is `Some(SettingValue::Toggle(false))` nothing more, else (on, or no
  toggle stored) `move_cursor(&CursorMove::Next)`; then `queue_panel(panel)`. `Engine::select` locks, calls it, drops
  the lock and sends the events (as `change_panel`), so the `PanelChanged` is out before it returns.
- `Panel::select`, by request; every one ends with `refresh_status()` (`core.panel.summary`, which also clears the
  zone-gone status as any command does):
  - `Toggle { entry }`, `ToggleByKey { entry }`: `toggle_select(entry)` (the parent row ignored; `UnknownEntry` for a
    stale id).
  - `Sweep { to }`: nothing without a cursor. Else `from` is the cursor's position; `move_cursor(to)?`; `landed` its
    position after. The rows are `from..landed` when `landed > from`, `landed + 1..=from` when `landed < from`, and
    `[from]` when the cursor did not move; the state is the opposite of the `from` row's (`!selected.contains`); every
    row of the range but the parent row takes it.
  - `All`: every row but the parent row selected. `None`: the selection cleared. `Invert`: every row but the parent
    row flipped.
  - `SameExtension`: when the cursor's row is a `File` with `extension: Some(ext)`, every `File` row whose extension
    equals `ext` with both lower-cased (`to_lowercase`) is added; else nothing.
  - `Restore`: every row (not the parent) whose name (`path.file_name()`) is in `kept` is added.
- `keep`: does nothing when `kind` is not in `KEEPING` or the panel's selection is empty; else
  `state.kept.insert(panel, Kept { folder: location().clone(), names: selected_names() })`.
- `operations::request` keeps only for an accepted operation (a refused one, busy or not listed, keeps nothing).

## Tests

- `crates/engine/src/panels.rs` (on `pictures()`: `..`, the folder `old.txt`, `a.jpg`, `b.jpg`, `c.txt`; a new helper
  `extensions()` below the root: `..`, `a.jpg`, `B.JPG`, the folder `c.jpg`, `README`), negative:
  `select_all_and_invert_never_take_the_parent_row`, `a_stale_toggle_is_refused`
  (`Toggle` of an unknown id → `UnknownEntry`, the selection unchanged), `same_extension_on_a_folder_selects_nothing`,
  `same_extension_of_a_file_without_one_selects_nothing` (`README`), `a_sweep_without_a_cursor_selects_nothing`.
  Positive: `select_all_takes_every_row_but_the_parent`, `none_clears_the_selection`, `invert_flips_files_and_folders`,
  `same_extension_adds_the_files_of_the_cursors_extension_case_ignored` (`a.jpg`, `B.JPG` and not the folder `c.jpg`),
  `a_sweep_down_marks_the_row_it_leaves`, `a_sweep_up_marks_the_row_it_leaves`,
  `a_page_sweep_gives_every_row_it_leaves_the_first_rows_opposite_state` (window of 3: `PageDown` from row 1 marks rows
  1 and 2, row 3 not), `a_sweep_on_the_last_row_toggles_it`, `restore_adds_the_kept_names_still_listed` (a kept name
  that is gone is skipped), `every_request_refreshes_the_summary`.
- `crates/engine/src/selection.rs`, negative: `a_stale_entry_queues_nothing`; positive:
  `keep_stores_the_selected_names_with_the_folder`, `keep_with_nothing_selected_keeps_the_earlier_names`.
- `crates/engine/tests/selection.rs` (`TREE`: `home/a.jpg`, `home/b.jpg`, `home/C.JPG`, `home/d.txt`, `home/docs/`;
  both panels at `home`, below the root, so `..` is listed), negative:
  `a_stale_entry_is_refused_and_publishes_nothing` (an id of `home` used after `docs` is listed → `UnknownEntry`, no
  event before the barrier), `space_on_the_parent_row_selects_nothing_and_moves_on`,
  `space_stays_when_its_setting_is_off` (`core.panels.space-advances` set `false` through `update_setting` → the cursor
  stays on the toggled row). Positive: `space_toggles_and_moves_to_the_next_row` (cursor on `a.jpg` → `a.jpg`
  selected, cursor on `b.jpg`, status `core.panel.summary(count=5, selected=1)`), `toggle_keeps_the_cursor`,
  `all_none_and_invert_publish_the_panel_before_they_return` (each `PanelChanged` arrives before the barrier:
  `selected` 5, 0, 5), `same_extension_ignores_the_case` (cursor `a.jpg` → `a.jpg`, `b.jpg`, `C.JPG`),
  `shift_down_then_shift_up_marks_the_rows_left`.
- `crates/engine/src/operations.rs` (its `TREE`, `requesting`, `delete_selection`, `select_a`), negative:
  `a_refused_operation_keeps_no_names` (an operation refused as not listed → `Restore` afterwards selects nothing),
  `restore_in_another_folder_selects_nothing` (kept at `home`, `docs` opened, `Restore` → 0 selected),
  `a_new_folder_keeps_no_names` (`a.txt` selected, `make-folder` requested and run → `Restore` after a `None`
  selects nothing). Positive:
  `restore_selects_again_what_a_done_run_cleared` (`a.txt` selected, `delete_selection` run, `RecordingOperations`
  answers `Ok` → listed again with nothing selected; `select(Left, Restore)` → `a.txt` selected again),
  `an_empty_selection_keeps_the_earlier_names` (a second run on the cursor alone, then `Restore` → `a.txt`).

## Checks

- `cargo nextest run -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md`, "The panels", a paragraph after the window's: the selection is the engine's
(`Panel.selected`, ids of the listing); `select` applies a `SelectRequest` under the lock and publishes the panel
before it returns: a toggle (Space also moves the cursor on, `core.panels.space-advances`), Shift with an arrow (the
rows the cursor leaves take the state the first did not have), all, none, invert, the same extension (files only, case
ignored) and Restore; the parent row is never selected; an accepted operation keeps its panel's selected names with
the folder (`State.kept`) and Restore selects again those still listed, only in that folder.

## Commit

`feat(engine): the selection's requests and Restore`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- `keep` takes the operation's kind (ruling C5): only the kinds acting on the selected items keep names, so a saved
  list (03/04, 03/05) never overwrites what Restore brings back, and `Requester` is not needed here (it comes with the
  save, 03/05, ruling C11). `operations::request` keeps its signature `(state, action, panel, operation)` in this step.
- `Panel::select`, `Panel::selected_names` and every later `Panel` helper (`set_size`, `acted_on`, `say`,
  `listed_rows`, `select_only`) stay in `panels.rs`, where the fields are; `selection.rs` holds the lock-level
  functions only. 02/02 makes `selection::select` return the sizing to start for `ToggleByKey`.
