# 002/06/04 — The composition root and the event channel

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** app

The shell builds the engine from the real adapters once, at start, and forwards its events to the UI through one
channel; the first three commands the UI needs to draw: `subscribe`, `hello`, `get_dictionary`. The shell passes
input through and decides nothing. The design: [`../00-design.md`](../00-design.md), "Events and commands";
[`architecture/README.md`](../../../architecture/README.md), "IPC"; agent's calls 3, 5, 7 and 8 of this plan.

## Consumes

Plan 02: `Engine`, `Registry`, `Ports`, `EngineConfig`; plan 03: `DataFolder`, `FileSettingsStore`, `Engine::hello`;
plan 04/02: `Engine::dictionary`; step 02: `DemoModule`; step 03: `SystemClock`, `StartupDiskZones`; plan 01:
`Operations`, `OperationError`, `Event`, `Snapshot`, `Dictionary`, `Refusal`.

## Files

- `app/tauri/Cargo.toml` — dependencies `commander-engine`, `commander-store`, `commander-system`,
  `commander-module-demo` (paths); dev-dependency `commander-testing`; `tauri` as a dev-dependency too, with the same
  `=2.12.5` pin and the `test` feature, for a mocked app in tests.
- `app/tauri/src/adapters.rs` — `NoOperations`: implements `Operations`, answers `Unavailable`.
- `app/tauri/src/compose.rs` — `engine(data_folder, home) -> Result<Engine, ComposeError>`: the registry (the demo
  module under `#[cfg(debug_assertions)]`), the ports (`StartupDiskZones::new("/Volumes", "/")`, `SystemClock`,
  `FileSettingsStore`, `NoOperations`).
- `app/tauri/src/events.rs` — `EventForwarder` (hand-written `Debug`, `missing_debug_implementations` is linted): one
  thread `commander-events` reading the engine's receiver and sending to the current `Channel<Event>`;
  `replace(channel)`; a refused send drops the channel.
- `app/tauri/src/commands.rs` — `subscribe(channel)`, `hello(languages)`, `get_dictionary(locale)`; `app_info`
  stays.
- `app/tauri/src/lib.rs` — `open_data_folder(path: PathBuf) -> Result<DataFolder, ComposeError>` (wraps
  `DataFolder::open`, testable without Tauri); the `setup` hook: the data folder from Tauri's `app_data_dir()` through
  `open_data_folder` (a failure stops the app with the error), the home folder looked up once with Tauri's `home_dir()`
  under `#[expect(clippy::disallowed_methods, reason = "the one lookup of the home folder (deletion-safety.md)")]`, the
  engine and the forwarder managed as state; `ExitRequested` shuts the engine down.
- `app/tauri/build.rs`, `app/tauri/capabilities/default.json` — the four commands (`app_info`, `subscribe`, `hello`,
  `get_dictionary`) listed and granted, nothing else.
- `docs/hacks/README.md` — "No file operations until plan 005" (`NoOperations`) and "The demo module is linked into
  release builds" (registered in debug builds only).

## Produces

```rust
#[tauri::command(async)] pub(crate) fn subscribe(forwarder: State<'_, EventForwarder>, channel: Channel<Event>);
#[tauri::command(async)] pub(crate) fn hello(engine: State<'_, Engine>, languages: Vec<String>)
    -> Result<Snapshot, Refusal>;
#[tauri::command(async)] pub(crate) fn get_dictionary(engine: State<'_, Engine>, locale: String)
    -> Result<Dictionary, Refusal>;
pub(crate) fn engine(data_folder: DataFolder, home: PathBuf) -> Result<Engine, ComposeError>;
```

`#![expect(clippy::needless_pass_by_value, reason = "Tauri passes state and inputs by value")]` on `commands.rs` if
Clippy asks, recorded in the hacks.

## Tests

`app/tauri/src/*.rs` `mod tests` and `app/tauri/tests/`, with a temporary data folder and a fixture home:

- Negative: `get_dictionary_for_an_unknown_locale_is_refused`, `a_data_folder_that_is_a_file_is_refused` (through
  `open_data_folder`: a `DataFolder` that is a file cannot even be built, so `engine(..)` is never reached),
  `no_operations_answers_unavailable`, `a_refused_send_drops_the_channel`.
- Positive: `hello_answers_the_snapshot_of_the_home_folder` (the fixture home listed in both panels),
  `the_dictionary_has_core_and_demo_keys` (debug), `subscribe_forwards_engine_events`,
  `a_new_subscribe_replaces_the_channel`.

## Checks

- `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check:crate-deps`, `npm run check:deny`
- `npm run dev` starts the app (by hand; the agent cannot see a window: written in the step's notes as not checked)

## Docs

- [`../../../hacks/README.md`](../../../hacks/README.md): the two entries above.

## Commit

`feat(app): compose the engine and forward its events`

## Notes from the implementation

- The review found a test reading the real `/Volumes`: the system paths are injected (`Paths { data_folder, home,
  volumes, startup_root }`, built once by `Paths::macos`), and every test passes fixtures.
- The event forwarder sends outside its lock and clears a refused channel only if no newer one replaced it. The setup
  itself is not unit-tested (it needs a window).
