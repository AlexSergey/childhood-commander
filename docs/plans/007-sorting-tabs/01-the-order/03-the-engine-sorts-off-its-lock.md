# 007/01/03 — The engine sorts off its lock

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** engine, docs

Each panel keeps its own order, and no sort runs under the engine's lock: a listing is sorted by its own worker, and
`Engine::sort_by` sorts the rows on a worker and puts them in place under the lock. A newer sort or listing overtakes an
older one. Nothing calls `sort_by` yet (02/01 does) and nothing is stored (01/04 does). The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The engine", "What relies on the order"); agent's call 10.

## Consumes

01/02: `Order`, `RowKeys`, `arranged`, `Sort::pressed`. The engine as built: `Panel` (`panels.rs`), `prepare_listing`,
`spawn_listing`, `finish` (`listing.rs`), `State` (`state.rs`), `Workers::spawn`, `Inner::send_events`,
`SizeView::sort_bytes`.

## Files

- `crates/engine/src/sorting.rs` (new) — `SortJob`, `prepare_sort`, `finish_sort`, `run_sorts`, `spawn_sorts`,
  `sort_by`.
- `crates/engine/src/panels.rs` — `SortedListing`; the new fields and methods; `listed` takes a `SortedListing`; `view`
  sends `order.sort`; `target` takes the selected entries from the rows. If the new tests make the file unwieldy, they
  go to `panels/sort_tests.rs`.
- `crates/engine/src/listing.rs` — `finish` sorts before it locks; `prepare_listing` carries the order.
- `crates/engine/src/state.rs` — `next_sort: u64`.
- `crates/engine/src/engine.rs` — `Engine::sort_by`; `crates/engine/src/lib.rs` — `mod sorting;`.
- `crates/engine/src/{menus,selection}.rs` — their tests' `listed(entries, ..)` becomes
  `listed(SortedListing::new(entries, Order::default()), ..)`, as in `panels.rs`.
- `crates/engine/tests/it/sorting.rs` (new), `crates/engine/tests/it/main.rs` — `mod sorting;`.

## Produces

Exactly the design's "The engine" block but `toggle_folders_first` and `ask_folders_first` (01/04). How each works:

- `prepare_sort`: draws `state.next_sort` (then adds one), stores it in the panel's `sorting`; the job takes `asked`, a
  clone of `keys` and, when the key is `Size`, each folder's `sort_bytes` by place (`id - first_entry`).
- `finish_sort`: `false` unless `panel.sorting == Some(job.number)`; else clears `sorting`, calls `arrange`, queues the
  panel, `true`.
- `arrange`: splits off the parent row, puts the others in order with `arranged` (place = `id - first_entry`), puts the
  parent row back first, sets `order`. When the cursor's index changed, `keep_cursor_in_window`; else the window stays.
  The status is not touched.
- `run_sorts`: per job: `RowKeys::order` with no lock held, `lock_lenient`, `finish_sort`, unlock, `send_events`.
- `spawn_sorts`: a worker named `commander-sorting`; the jobs in an `Arc`, so that when no thread starts they run on
  the caller's. No job: no worker.
- `sort_by`: locks; `Ok(())` after shutdown, nothing asked; `ask_sort(key)`; `prepare_sort`; unlocks; `spawn_sorts`.
- `listed`: as today without the sort; the ids are given in the sorted order, so they are consecutive from
  `first_entry`; sets `order` and `keys`, clears `sorting`. On an error the panel stays as it was.
- `failed`: also drops `keys`, `first_entry` and `sorting`, and sets `order` to `asked` (there are no rows to sort).
- `spawn_listing`: inside its `catch_unwind`, after the read: `asked` under a short lock, then
  `SortedListing::new(entries, asked)` unlocked; `finish` takes `Result<SortedListing, SourceError>`.
- `listing::finish`: locks; a cancelled token returns; while `asked` differs from the listing's order: unlock,
  `reordered`, lock, check the token again.
- `prepare_listing`: both branches that replace the panel end with `.with_order(asked)` of the panel replaced.
- `Panel::target`: `selected` is the rows filtered by the selection, in the order shown.

## Tests

`crates/engine/src/sorting.rs` (on a `State` built as `selection.rs`'s tests do), negative:

- `an_overtaken_sort_changes_nothing` (two jobs prepared, the first finished last: `false`, no event, the rows by the
  second)
- `a_sort_of_rows_listed_again_changes_nothing`
- `a_sort_of_a_panel_moved_home_changes_nothing` (the panel replaced by `Panel::loading`)
- `a_key_pressed_while_a_sort_runs_wins_over_it` (Size, then Name, the jobs finished in either order: by name)

Positive: `two_quick_presses_reverse_the_key_asked` (Size pressed twice before any job ends: ascending),
`a_finished_sort_queues_the_panel_once`, `a_partial_size_counts_in_the_size_sort`,
`a_second_sort_after_an_arrange_finds_every_row` (sorted by size, then by name, the parent row present: no row lost,
none twice).

`crates/engine/src/panels.rs`, negative:

- `the_parent_row_stays_first_in_every_order`
- `a_window_away_from_the_cursor_stays_when_its_index_does`
- `arranging_an_empty_panel_changes_only_its_order`
- `a_failed_panel_takes_the_order_asked`

Positive: `the_cursor_and_the_selection_stay_on_their_entries`, `the_window_follows_the_cursor_to_its_new_row`,
`the_target_lists_the_selection_in_the_order_shown`, `a_sweep_after_a_sort_takes_the_rows_shown`,
`#[ignore = "a measurement, run by hand in release"] measures_the_lock_of_a_100_000_row_sort` (the time of `arrange`,
and first, on the old code, of `listed`; printed).

`crates/engine/tests/it/sorting.rs`, negative:

- `after_shutdown_nothing_is_sorted`
- `sorting_one_panel_leaves_the_other` (barrier, then the right panel's view is as it was)
- `a_failed_open_keeps_the_rows_sorted`

Positive:

- `a_key_sorts_the_panel_and_the_same_key_reverses_it`
- `another_folder_opens_in_the_panels_order`
- `a_sort_asked_while_a_folder_is_read_orders_its_listing` (a held source)
- `a_refresh_after_a_run_keeps_the_order` (a user command's run, `engine_running`: both panels are listed again)
- `a_panel_whose_zone_is_gone_keeps_its_order_at_home`
- `comparing_panels_of_two_orders_selects_by_name`

A test waits for the `PanelChanged` whose `view.sort` is the one it asked, never for a time.

## Pre-flight

- **Places never go stale**: a place is `id - first_entry`, the entry's place when it was listed, and `keys` keeps that
  order for ever; `arrange` moves rows, never keys. Rows listed again get new ids, new keys and `sorting: None`, so a
  job of the old rows is refused before its places are read. `..` has the id before `first_entry` and is split off
  first.
- **Lock order**: a sort takes the state lock only, for a moment, twice. No lock is held while it compares.
- **A sort that panics** would leave `sorting` set. That blocks nothing: the number is only compared, the next press
  draws a new one and a new listing clears it. The comparison is total and indexes nothing unchecked, so no
  `catch_unwind` is added for it; the listing's first sort is inside the one its worker already has, as a panic there
  would leave the panel `Loading`.
- **Shutdown**: a sort that runs is joined as every worker; after `shutdown` a press asks and starts nothing.

## Checks

- `cargo nextest run -p commander-engine`
- `cargo nextest run -p commander-engine --release --run-ignored only --no-capture measures_the_lock` (by hand, twice)
- `npm run test:e2e:core` (no golden changes)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md`, "The panels": the order asked and the order shown, the worker `commander-sorting`, what
runs under the lock, overtaken sorts, the window after a sort, the target in the order shown.

## Commit

`feat(engine): each panel sorted by its own order, off the lock`
