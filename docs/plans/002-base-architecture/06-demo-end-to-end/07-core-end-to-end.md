# 002/06/07 — The core end to end

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** e2e

The Rust side of the whole path without a window: the engine with the demo module, the real local folder source on a
fixture tree, the real settings file in a temporary data folder; the demo action run by command, its events compared
with a golden file. Settings survive a restart; a newer settings file is never overwritten. The design:
[`../00-design.md`](../00-design.md), "Events and commands", "Settings and the app's own data"; the acceptance of plan
002.

## Consumes

Plan 02: `Engine`, `Registry`, `Ports`, `EngineConfig`; plan 03: `DataFolder`, `FileSettingsStore`; steps 02–03:
`DemoModule`, `LocalFolderSource`; plan 02/01: `FakeZones`, `FakeClock`, `RecordingOperations`, `startup_disk`;
plan 001: `FixtureTree`, the golden-file pattern (`UPDATE_GOLDEN=1`).

## Files

- `crates/e2e/Cargo.toml` — dev-dependencies `commander-core`, `commander-engine`, `commander-store`,
  `commander-system`, `commander-module-demo` (paths).
- `crates/e2e/tests/demo.rs` — the flow: a `FixtureTree` home (`photos/a.jpg`, `photos/b.jpg`, `notes.txt`), zones
  `FakeZones` with a startup disk over a `LocalFolderSource` rooted at the fixture, the engine started there. **The
  test first waits until both panels are `Ready`** (the two start listings run on two threads sharing one id
  counter, so their order and ids depend on scheduling) **and records only from the user's first command on**: move
  the cursor to `photos`, `run_action("demo.peek", Left)`, wait for `module-shows`, `close_view`, wait for
  `view-closed`. The events are written one per line (`event_line(&Event, &names) -> String`: the type, then the
  fields in a stable order; **an entry by its name**, looked up in the last `PanelView`, never by its `EntryId`; paths
  relative to the fixture root; `ViewId`s as they are, one per run) and compared with the golden file.
- `crates/e2e/tests/settings.rs` — the locale set to `en` (the default is `system`), the engine dropped, a new engine on
  the same data folder sees it; a settings file with `version: 99` makes settings read-only and stays byte for byte.
- `fixtures/golden/demo-peek.txt`, `fixtures/golden/demo-peek-file.txt` — written by
  `UPDATE_GOLDEN=1 npm run test:e2e:core`, read before commit.

## Produces

The e2e proof of the acceptance's first point on the Rust side.

## Tests

- Negative: `peek_on_a_file_shows_not_a_folder` (golden `demo-peek-file.txt`),
  `a_newer_settings_file_is_never_overwritten`, `a_stale_entry_after_a_new_listing_is_refused`.
- Positive: `peek_shows_the_folder_entries` (golden `demo-peek.txt`), `settings_survive_a_restart`,
  `closing_the_view_publishes_view_closed`.

## Checks

- `npm run test:e2e:core`
- `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check:crate-deps`, `npm run check:machete`

## Docs

- [`../../../testing.md`](../../../testing.md), "Where things live": `crates/e2e/tests/demo.rs` and `settings.rs`,
  their golden files.

## Commit

`test(e2e): the demo action end to end in the core, against golden files`

## Notes from the implementation

- The tests wait until both panels are ready, then send an `activate_panel` as a barrier, so no listing event is still
  in flight when recording starts. The review fixed an ambiguous wait that could match the root listing.
- The test files carry `#![cfg(test)]`, so their helpers may use `unwrap`.
