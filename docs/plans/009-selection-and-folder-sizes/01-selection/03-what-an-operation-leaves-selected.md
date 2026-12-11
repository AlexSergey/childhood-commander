# 009/01/03 — What an operation leaves selected

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, operations, engine, e2e, docs

After an operation the items it finished are unselected and the others stay selected (decision 8). The executor tells
which of the operation's own items it finished whole (`OperationReport.done`, never sent); the engine's end of a run
keeps, in each panel it lists again, the selected names still listed but those. A run that completed cleanly (`Done`
with no skipped, failed or refused line) still clears the selection, as today. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core": `operation.rs`; "The engine": What an operation
leaves selected; "The operations": `done`); decision 8; agent's call 5. This step takes the rule of the plan's agent's
call 3 ([`readme.md`](./readme.md)): the design's "a `Done` run clears the selection" would also clear an item the user
skipped.

## Consumes

01/02: `Kept`, `Restore` (the tests show that Restore brings back what the end left out). Plan 005: the executor's
counts of a top item: `copy::act` and its `count_top` (`crates/operations/src/executor/copy.rs`), `move_within` and
`rename` (`executor/transfer.rs`), `to_the_trash` and `remove_tree` (`executor/delete.rs`); `OperationReport`
(`crates/core/src/operation.rs`), `LineKind`. The engine: `Arrival::Refreshed { keep_selection }`
(`crates/engine/src/listing.rs`), `Panel::arrive` and `names_of` (`panels.rs`), `end` (`operations.rs`),
`programs.rs` (a user command's end lists both panels with `keep_selection: true`).

## Files

- `crates/core/src/operation.rs` — `OperationReport.done`; the test `a_report_never_sends_land_on` sets it too.
- `crates/operations/src/executor/copy.rs` — `act` keeps the current top item's source path with `top_done`
  (`top: Option<(bool, PathBuf)>` in place of `top_done: Option<bool>`, `not_whole` and `finish_all` taking it);
  `count_top` pushes the path into `run.report.done` when the item is whole, where it counts `items_done`.
- `crates/operations/src/executor/transfer.rs` — `move_within`: `Ok(true)` also pushes `act.source.path`; `rename`:
  `Ok(())` sets `run.report.done = vec![found.path.clone()]` with `items_done = 1`.
- `crates/operations/src/executor/delete.rs` — `to_the_trash`: a trashed item pushes `found.path`; `remove_tree`: the
  root removed pushes `entries[0].path` (covers the permanent delete and the no-Trash fallback).
- `crates/operations/tests/copy.rs`, `transfer.rs`, `delete.rs`, `rename.rs` — the tests below.
- `crates/engine/src/listing.rs` — `Keep`; `Arrival::Refreshed { keep: Keep }`.
- `crates/engine/src/panels.rs` — `arrive` with `Keep`; its tests.
- `crates/engine/src/operations.rs` — `end` chooses each panel's `Keep`; its doc comment; the tests below.
- `crates/engine/src/programs.rs` — `Arrival::Refreshed { keep: Keep::AllBut(Vec::new()) }` (a program keeps every
  selected name still listed, as today).
- `fixtures/sandboxes/golden/file-operations.txt` (and `.json`) — rewritten only if a case's run ended `Done` with a
  skipped, failed or refused line while something was selected in a panel listed again: its `selected=` and status
  now keep the items not finished. The diff is read before the commit.
- `docs/architecture/README.md` — "Modules and operations" (below).

## Produces

```rust
// crates/core/src/operation.rs
pub struct OperationReport { /* … as today, then: */
    /// The operation's own items finished whole (copied, moved, renamed, deleted), as their source paths; never sent.
    #[serde(skip)]
    #[ts(skip)]
    pub done: Vec<PathBuf>,
}

// crates/engine/src/listing.rs
/// What a folder listed again after a run keeps selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Keep {
    /// Nothing: the run completed cleanly.
    None,
    /// Every selected name still listed but these (the items the run finished).
    AllBut(Vec<OsString>),
}
pub(crate) enum Arrival { /* … */
    /// An operation's or a program's end lists the folder again: the cursor stays on its entry's name (unless the
    /// operation names one to land on); the selection as `keep` says.
    Refreshed { keep: Keep },
}
```

- `Panel::arrive`: `Refreshed { keep: Keep::AllBut(but) }` sets `reselect` to the selected names not in `but`;
  `Keep::None` leaves `reselect` empty (the listing selects nothing).
- `end`: `clean` is `matches!(outcome, Done { report } if report.lines.iter().all(|line| !matches!(line.kind,
  LineKind::Skipped | LineKind::Failed | LineKind::Refused)))`; for each panel listed again, its `Keep` is `Keep::None`
  when `clean`, else `Keep::AllBut(names)`, `names` being the file names of the report's `done` whose parent is the
  folder that panel shows (`path.parent() == Some(shown.path)`). A report's other lines (kept metadata, deleted
  permanently) do not make a run unclean. The report is read before the outcome is queued; a refused run, or one
  cancelled before it acted, lists nothing again (unchanged).
- The executor fills `done` exactly where it counts `items_done` for a top item: a copy's and a cross-volume move's
  whole top item (`count_top`), a move within a volume (`move_within`), a rename (`rename`), a trashed or removed item
  (`to_the_trash`, `remove_tree`); a made folder or file is no item of the operation's and is never in `done`. A copy
  under a new name counts through `copy::act` (`Acts::CopyAs`) like a copy.

## Tests

- `crates/core/src/operation.rs`, positive: `a_report_never_sends_land_on` also sets `done` and the JSON is unchanged.
- `crates/operations/tests/copy.rs`, negative: `an_item_skipped_is_not_done` (`a.txt` answered Skip on its conflict,
  `b.txt` copied → `done == [src/b.txt]`); positive: `the_report_names_the_items_copied_whole` (`a.txt`, `b.txt` and
  the folder `d` holding `x.txt` copied → `done` is the three top sources in plan order).
- `crates/operations/tests/transfer.rs`, positive: `a_move_within_a_volume_names_the_items_moved`; negative:
  `a_folder_with_a_skipped_child_is_not_done` (the case of `a_folder_source_is_kept_when_a_child_was_skipped`: the
  folder is not in `done`).
- `crates/operations/tests/rename.rs`, positive: `a_rename_names_its_item_done`.
- `crates/operations/tests/delete.rs`, positive: `the_trash_names_each_item_it_took`,
  `a_permanent_delete_names_each_root_removed`; negative: `an_item_the_trash_refused_is_not_done`.
- `crates/engine/src/panels.rs`, negative: `a_clean_refresh_selects_nothing` (`Keep::None`); positive:
  `a_refresh_keeps_the_selected_names_but_the_finished` (`Keep::AllBut([a.jpg])` with `a.jpg`, `b.jpg` selected →
  `b.jpg`).
- `crates/engine/src/operations.rs` (with `RecordingOperations::answering`), negative:
  `a_done_run_with_no_line_clears_the_selection` (the kept `a_done_run_clears_the_selection`, renamed). Positive:
  `a_done_run_unselects_what_it_finished` (`docs` and `a.txt` selected, the report `done == [home/a.txt]` with a
  skipped line → `docs` stays selected, `a.txt` does not),
  `a_done_run_with_a_skipped_item_keeps_it_selected` (`a.txt` selected, `done` empty, one skipped line → `a.txt` still
  selected after the listing), `a_run_cancelled_after_acting_keeps_the_selection_but_the_finished` (the kept
  `a_run_cancelled_after_acting_keeps_the_selection_by_name`, with `done` holding one of the two),
  `restore_brings_back_what_a_run_finished` (after the previous: `Restore` → both selected again).

## Checks

- `cargo nextest run -p commander-core -p commander-operations -p commander-engine`
- `npm run test:e2e:core`; when it fails, only on a file-operations case as said in "Files": `UPDATE_GOLDEN=1 npm run
  test:e2e:core`, the diff read (only `selected=` and the status of a panel listed after such a run), then
  `npm run test:e2e:core` again; `npm run test:e2e:ui` when a `.json` golden changed
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md`, "Modules and operations", the end of a run: "a completed run clears the selection and any
other keeps it by name" becomes: a run that completed with no skipped, failed or refused line clears the selection;
any other run that changed something keeps the selected names still listed but the items it finished (the report's
`done`: the operation's own items finished whole, never sent), so a skipped or failed item stays selected and Restore
brings back the rest.

## Commit

`feat(engine): an operation unselects only what it finished`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- The rule of this step is the controller's ruling C9 and is now the design's ("What an operation leaves selected");
  the design is not changed again in this commit.
- `Arrival::Refreshed`'s field is `keep: Keep` (was `keep_selection: bool`); 03/04 sets `Keep::AllBut(vec![])` for
  `WriteText` through this field (ruling C5), 04/03 needs nothing more (`done` is filled by `move_within` and
  `copy::act`).
- `done` holds only paths the operation finished; no file is removed here: only the executor's existing acts run,
  the single deletion point (`deletion.rs`) unchanged.
