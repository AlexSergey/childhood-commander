# 007/02/03 — The cases

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** sandbox, e2e, docs

The feature in the sandbox, negatives first, run on the real composition, and the sort across a restart on the real
settings file. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The sandbox cases"); rule 6.

## Consumes

02/01: the five commands and their keys. The steps `command`, `key` and `setting`; `CoreCall`, `core_call`, `End`,
`settled_by` (`crates/e2e/tests/it/sandboxes/run.rs`); `event_line` (`lines/mod.rs`); `support::engine`.

## Files

- `fixtures/sandboxes/sorting.toml` (new), `fixtures/sandboxes/golden/sorting.{txt,json}` (new, written by the test).
- `crates/e2e/tests/it/sandboxes.rs` — `sorting` in `TESTED` and `CORE_FEATURES`; `the_sorting_cases_hold`.
- `crates/e2e/tests/it/sandboxes/run.rs` — `CoreCall::{SortBy, ToggleFoldersFirst}`, `End::Sorted`, the order line.
- `crates/e2e/tests/it/lines/mod.rs` — the sort in a `panel-changed` line when it is not the default.
- `crates/e2e/tests/it/sorting.rs` (new) and its `mod` in `main.rs`.

## Produces

- `End::Sorted { panel }`: the next `PanelChanged` of `panel`. `SortBy` waits for its own panel. `ToggleFoldersFirst`
  and an accepted `setting` step of `core.panels.folders-first` wait for the right panel, the last of the two sorted.
- **The order line**, after the step's events: `    order left .., docs, a.txt` (the names of the panel's rows, from the
  snapshot): for the panel of a `SortBy`; for both, left first, of the folders' setting; for the panel of a sizing or a
  count when its sort is not the default, so no golden of another feature changes.
- `event_line`: ` sort=size-descending` (`Sort::stored`) after `selected=`, only when the sort is not the default.
- The UI replays none of these cases (`command` and `setting` are core-only steps): `sorting.spec.ts` is the flow on
  screen. The case of the keys starts with a `setting` step for that reason.

The cases, each in its own folder of `home` opened first; files have `size`, `age` or `text` as needed:

| Kind     | Name                                                     | Steps after `open`                                                                                    |
| -------- | -------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| negative | the parent row stays first whatever the order            | `sort-by-name`, `sort-by-size`, `sort-by-size`                                                        |
| negative | folders stay before files when the order is turned round | `sort-by-name`                                                                                        |
| negative | a folder not sized stays after the sized ones both ways  | cursor on one folder, `size-selected-folders`, `sort-by-size` twice                                   |
| negative | a file without an extension stays last both ways         | `sort-by-extension` twice                                                                             |
| negative | the cursor and the selection stay on their entries       | `select` two, `cursor`, `sort-by-size`                                                                |
| negative | sorting one panel leaves the other                       | the same folder in both; `sort-by-modified` left; `cursor` right                                      |
| positive | numbers sort by value, case and accents ignored          | `sort-by-name` twice, back to the default, on `File 10`, `file 2`, `file 02`, `éclair`, `Eden`, `zoo` |
| positive | by extension, then by name                               | `sort-by-extension`                                                                                   |
| positive | by size, the largest first, then the smallest            | `sort-by-size` twice                                                                                  |
| positive | by date, the newest first, then the oldest               | `sort-by-modified` twice                                                                              |
| positive | a folder sized while sorted by size takes its place      | `sort-by-size`, `size-all-folders`                                                                    |
| positive | folders and files together, then apart                   | `setting core.panels.folders-first false`, then `toggle-folders-first`                                |
| positive | another folder opens in the panel's order                | `sort-by-size`, `open` a folder inside                                                                |
| positive | the keys of both layouts sort                            | `setting hotkeys.preset mac`, key ⌃⌥⌘6; `setting hotkeys.preset classic`, key ⌃⌥⌘6                    |

## Tests

- `crates/e2e/tests/it/sandboxes.rs`: `the_sorting_cases_hold`; `every_case_file_has_its_test` lists eight features.
- `crates/e2e/tests/it/sorting.rs`, negative `a_damaged_stored_sort_starts_by_name` (`settings.json` written with
  `"core.panels.left-sort": "kind-up"`; the file still holds it after another setting is saved). Positive
  `each_panels_sort_survives_a_restart` (left by size, right by name descending, a second engine on the same data
  folder), `folders_mixed_survive_a_restart`.

## Pre-flight

- **Every end is used**: the folders' setting is changed once by a `setting` step and once by the command, so both ways
  to `End::Sorted` run.
- **The dates are fixed**: the generator gives every file and folder of a case the sandbox's "now" less its `age`, so
  the date cases give an `age` to each entry whose place matters, folders too.
- **A sizing's end is one `panel-changed`**: the clock is a fake, so the throttle never publishes between, and
  `End::Settled` is met by the sorted panel.
- **The negative cases change nothing on disk**: the remembered sort is written to the data folder, which the runner
  leaves out of the tree it compares.

## Checks

- `cargo nextest run -p commander-sandbox`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`; **read `sorting.txt` line by line against the table**; no other golden may
  change; then `npm run test:e2e:core`
- `npm run test:e2e:ui` (the new cases reported skipped)
- `npm run sandbox -- sorting` once: `EXPECTED.md` reads well
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/testing.md`: `sorting.toml` among the case files, `End::Sorted`, the order line, the sort in a `panel-changed`
line, `crates/e2e/tests/it/sorting.rs`.

## Commit

`test(e2e): the sorting cases, and the sort across a restart`
