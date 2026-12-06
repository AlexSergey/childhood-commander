# 003/05/02 — Browsing end to end in the core

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** e2e

The Rust side of browsing without a window: the engine on the real `LocalFolderSource` and the real `LocalZones` (a
temporary volumes folder and a fake probe) over a fixture tree; going down, up, to an ancestor, paging a window over
1 000 entries, and a folder the system does not let the user read. The events are compared with golden files. The
design: [`../00-design.md`](../00-design.md), "Implementation" ("The engine", "The system"); review focus 2 of
[`../readme.md`](../readme.md).

## Consumes

Step 01/01: `Entry`, `EntryView`; step 01/02: `RowWindow`, `CursorAt`, `show_rows`, `MAX_WINDOW`; step 01/03:
`open_parent`, `open_ancestor`, the parent row; step 01/04: `Event::OpenFailed`; step 01/05: `LocalZones`,
`VolumeProbe`; plan 002: `FixtureTree`, the golden-file pattern, `support::engine`.

## Files

Each file of `crates/e2e/tests/` is its own crate and `support/` is also compiled into `settings.rs` and `demo.rs`, so
anything there that one of them does not use is dead code under `-D warnings`: what only `browse.rs` uses lives with
it, and the shared writer is a module of its own, declared by the two tests that use it.

- `crates/e2e/tests/browse/probe.rs` (new, `mod probe;` of `browse.rs`) — `Probe`: a `VolumeProbe` that gives device
  `2` for `Volumes/USB` and below and device `1` for every other path (the disk and the volumes folder itself), and
  a fixed `Space` (free 59 870 000 000 bytes of 494 380 000 000, as `ByteSize`); never asks the system.
- `crates/e2e/tests/lines/mod.rs` (new, `mod lines;` of `demo.rs` and `browse.rs`) — the event writer moved out of
  `demo.rs` (`event_line`), so both tests write one line per event the same way; a `PanelChanged` as
  `panel folder total rows=<first>..<end> [<first name> .. <last name>] cursor=<name>@<index> listing`, paths
  relative to the fixture root, entries by name, never by id.
- `crates/e2e/tests/demo.rs` — uses `lines`; `support::engine` kept for the demo and the settings test.
- `fixtures/golden/demo-peek.txt`, `demo-peek-file.txt` — rewritten with the shared writer's line
  (`UPDATE_GOLDEN=1`), the diff read: only the `panel-changed` lines change.
- `crates/e2e/tests/browse.rs` (new) — `browse_engine(disk: &Path, home: &Path, volumes: &Path, data: &Path) ->
  Engine`: `LocalZones::new(volumes, disk, Arc::new(Probe))`, no module, the real settings file. The tree: `disk/Users/me/{Documents/report.txt, Photos/a.jpg, big/file-0000.txt
  … file-0999.txt, locked/inside.txt, notes.txt}`, `Volumes/Disk` a link to `disk` (made with
  `std::os::unix::fs::symlink`), `Volumes/USB/readme.txt`; both panels start in `disk/Users/me`.
- `fixtures/golden/browse-down-up.txt`, `browse-ancestor.txt`, `browse-window.txt`, `browse-open-failed.txt` —
  written by `UPDATE_GOLDEN=1 npm run test:e2e:core`, read before commit.

## Produces

The e2e proof of browsing on the Rust side. `locked/` gets mode `000` through a guard declared after the tree, whose
`Drop` puts back `0o755`, so the tree is always removable. When `read_dir(locked)` still succeeds (running as root),
the test prints `skipped: root reads a folder of mode 000` and returns.

## Tests

- Negative: `an_unreadable_folder_keeps_the_panel_and_says_why` (golden `browse-open-failed.txt`: one `open-failed`
  with `core.source.permission-denied`, the panel's folder, rows and cursor as before; then `move_cursor` still works),
  `going_up_at_the_zone_root_sends_nothing`, `an_ancestor_at_the_current_depth_sends_nothing` (both: no event before
  the barrier), `show_rows_past_the_end_is_clamped` (`show_rows(Left, 5_000, 1_000)`: `rows.first` 1 000 and
  `rows.first + rows.entries.len() <= 1 001`; the window's count is clamped to 256).
- Positive: `down_and_up_put_the_cursor_on_the_folder_left` (golden `browse-down-up.txt`: into `Photos`, `..` first,
  back up, the cursor on `Photos`), `an_ancestor_opens_with_the_cursor_on_the_folder_left` (`open_ancestor(Left, 1)`
  from `Users/me/Photos`, golden `browse-ancestor.txt`), `paging_moves_the_window_with_the_cursor` (in `big`:
  `total` 1 001, the window 64 rows, `PageDown` twice moves the cursor 63 rows each, golden `browse-window.txt`),
  `the_panel_event_carries_the_window_not_the_listing` (`rows.entries.len()` 64 of 1 001; its JSON length is printed
  for step 03, seen with `cargo nextest run -p commander-e2e --test browse --no-capture`), `the_zones_list_the_disk_and_the_usb_volume` (names `Disk`, `USB`, the probe's space).
- Every wait is `recv_timeout(GUARD)` on the subscribed channel; no `thread::sleep`, no path outside the fixture tree.

## Checks

- `npm run test:e2e:core` (and once more with `UPDATE_GOLDEN=1`, the diff read)
- `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check:crate-deps`, `npm run check:machete`

## Docs

None (step 03 writes `docs/testing.md`).

## Commit

`test(e2e): browsing real folders end to end in the core, against golden files`

## Notes from the implementation

- `browse.rs` declares the probe with `#[path = "browse/probe.rs"]`: a nested `mod` of a test crate's root file looks
  in `tests/`, not in `tests/browse/`.
- The shared writer's `PanelChanged` line also keeps `selected` and `status`, and the writer gained an `open-failed`
  line; the demo goldens changed only in their `panel-changed` lines.
- `commander-e2e` got `serde_json` as a dev-dependency (the printed JSON length of a `PanelChanged`: 8 605 bytes for
  64 rows of 1 001); `docs/dependencies.md` lists it.
- The mode-000 test ran for real (not skipped) here; after `OpenFailed` the panel's listing is `Ready` as before and
  `move_cursor` moves the cursor.
