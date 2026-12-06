# 003/01/06 — Watching mounts

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** system, engine, app, docs

A volume mounted or ejected shows up at once: `LocalZones::watch` starts one `notify` watcher (FSEvents, not
recursive) on the volumes folder and calls the engine's watcher on any event, never by polling. A watcher that cannot
start leaves the zones listed without live updates. The design: [`../00-design.md`](../00-design.md), "The system"
("Watching"), "Dependencies"; agent's call 5 of the design; review focus 1.

## Consumes

Step 05: `LocalZones`, `refresh_zones`; plan 002: `Zones::watch`, `ZonesWatcher`, `FakeZones::remove`, the engine
tests' `next_event` and `GUARD`.

## Files

- `Cargo.toml` — `[workspace.dependencies]` `notify = { version = "=<latest 8.x>", default-features = false,
  features = ["macos_fsevent"] }`; `crates/system/Cargo.toml` — `notify = { workspace = true }`; `Cargo.lock`.
- `crates/system/src/local_zones.rs` — `watch` starts the watcher and keeps it for the life of `LocalZones`; `live`.
- `crates/system/tests/watching.rs` — the integration test on a temporary folder.
- `crates/engine/tests/browsing.rs` — the ejected-volume test of review focus 1.
- `app/tauri/src/compose.rs` — keeps an `Arc<LocalZones>`, and after `Engine::new` writes one line to stderr when
  `live()` is false (`#[expect(clippy::print_stderr, reason = "...")]`).
- `deny.toml` — only if a crate of `notify`'s tree has a licence outside the allowlist; such a licence stops the step
  and is asked about first.
- `docs/dependencies.md` — see Docs.

## Produces

```rust
impl LocalZones {
    /// Whether the volumes folder is watched: false before `watch`, or when the watcher could not start.
    pub fn live(&self) -> bool;
}
```

- `watch` keeps the engine's watcher, then starts `notify::RecommendedWatcher` on the volumes folder
  (`RecursiveMode::NonRecursive`); every `Ok` event calls the engine's watcher, an `Err` event is ignored. The
  `notify` watcher is stored in a `Mutex<Option<RecommendedWatcher>>` and dropped with `LocalZones`.
- `cargo deny check` runs on the new tree before it is committed; its result goes to the step's notes.

## Tests

- Negative (system): `a_missing_volumes_folder_lists_the_zones_but_is_not_live` (a path under a `FixtureTree` that
  does not exist: `live()` false, `list()` still has the startup disk), `the_watcher_is_not_called_before_a_change`
  (the volumes folder is a canonicalized `FixtureTree` root built before `LocalZones::new`; `recv_timeout` of
  500 ms returns `Timeout`, no sleep: the system crate has no barrier, so this one absence is checked by a timeout).
- Negative (engine, review focus 1): `an_ejected_volume_moves_its_panel_home_and_leaves_the_other`
  (left on the stick, right at home; `FakeZones::remove`: the left panel lists the startup disk's home with status
  `core.panel.zone-gone`, the right panel's view is unchanged and no `PanelChanged` of it comes before the barrier after the
  left panel's ready listing, the
  `ZonesChanged` no longer holds the stick).
- Positive (system, `crates/system/tests/watching.rs`): `creating_a_folder_in_the_volumes_folder_calls_the_watcher`
  (a canonicalized `FixtureTree` root as the volumes folder, the watcher sends on a channel, `create_dir` of a
  subfolder, `recv_timeout(Duration::from_secs(10))` is `Ok`; `live()` true).

## Checks

- `cargo deny check` (before the dependency is taken, and again in the commit)
- `cargo nextest run -p commander-system -p commander-engine -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

- `docs/dependencies.md` — `notify` with its exact version, `CC0-1.0`, used by system, features `macos_fsevent` only;
  the tree's package count updated.
- `docs/architecture/README.md`, "Zones" — the volumes come and go from the system's file events on the volumes
  folder.

## Notes from the implementation

- `notify` 8.2.2 (the latest 8.x) adds 7 packages to the tree (469 in all): `notify`, `notify-types`,
  `objc2-core-services`, and for other platforms `inotify`, `inotify-sys`, `kqueue`, `kqueue-sys`. `cargo deny check`
  before and after: advisories, bans, licences and sources ok, no new duplicate; `deny.toml` unchanged.
- The engine's watcher is kept by the `notify` watcher's event handler, not in a field of its own: `LocalZones` holds
  only the `Mutex<Option<RecommendedWatcher>>`, which `live` reads.
- `an_ejected_volume_moves_its_panel_home_and_leaves_the_other` passed at once: step 05 already moves a panel home and
  publishes the zones; the test pins it down. It reads every event up to the left panel's ready listing and fails on
  any `PanelChanged` of the right panel, then checks the barrier.
- The system tests run on `SystemProbe` over a temporary folder; their helpers live in a `#[cfg(test)]` module, as the
  engine's do.

## Commit

`feat(system): learn of mounted and ejected volumes from file events`
