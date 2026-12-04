# 002/03/02 — Versioned files and the settings file

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** store

Every file of the app carries its `format` and `version`; older files are migrated forward, a newer one is never
overwritten. `settings.json` is the first such file and the store's implementation of the `SettingsStore` port. The
design: [`../00-design.md`](../00-design.md), "Settings and the app's own data".

## Consumes

Step 01: `DataFolder`, `write_atomic`, `read_file`; plan 01: `SettingsStore`, `StoredSettings`, `SettingValue`,
`StoreError`.

## Files

- `crates/store/src/versioned.rs` — `read_versioned`, `write_versioned`, `Versioned` (crate-private).
- `crates/store/src/migrate.rs` — `migrate(body, from, to, steps)` (crate-private); the settings chain, empty at
  version 1.
- `crates/store/src/settings_file.rs` — `FileSettingsStore`.
- `crates/store/src/lib.rs` — `pub use FileSettingsStore`.

## Produces

```rust
/// `{ "format": <format>, "version": <n>, …body }`, pretty JSON, `format` and `version` first, a final newline.
pub(crate) fn write_versioned(format: &str, version: u32, body: serde_json::Map<String, Value>) -> Vec<u8>;
pub(crate) enum Versioned { Current(Map<String, Value>), Older { version: u32, body: Map<String, Value> } }
/// Another format, version 0, a missing or non-numeric version → `Broken`; a version above `current` →
/// `NewerVersion { found }`.
pub(crate) fn read_versioned(bytes: &[u8], format: &str, current: u32) -> Result<Versioned, StoreError>;
/// `steps[i]` takes version `i + 1` to `i + 2`; a chain that does not reach `to` is `Broken`.
pub(crate) fn migrate(body: Map<String, Value>, from: u32, to: u32,
                      steps: &[fn(Map<String, Value>) -> Result<Map<String, Value>, StoreError>])
    -> Result<Map<String, Value>, StoreError>;

/// `settings.json`: format `settings`, version 1, body `{ "values": { <key>: <value>, … } }` in sorted key order.
pub struct FileSettingsStore { .. }
impl FileSettingsStore { pub fn new(folder: DataFolder) -> Self; }
impl SettingsStore for FileSettingsStore { .. }
```

- `load`: a missing file → empty `StoredSettings`; a broken file → `Broken`, the file untouched; a newer file →
  `NewerVersion`; an older file migrated in memory (replaced only by the next `save`). `load` never writes.
- `save`: reads the file first; a newer version or a read error refuses and never writes; a broken file is renamed to
  `settings.broken.json` (replacing an older one) before the new file is written; then `write_atomic`.

## Tests

- Negative: `never_overwrites_a_file_from_a_newer_version`, `a_broken_file_is_an_error_and_stays_untouched`,
  `another_format_is_broken`, `version_zero_is_broken`, `keeps_the_broken_file_aside_before_the_first_save`,
  `a_failing_migration_leaves_the_old_file`, `a_chain_that_does_not_reach_the_version_is_broken`.
- Positive: `a_missing_file_gives_empty_settings`, `round_trips_settings`, `writes_keys_in_sorted_order`,
  `migrates_an_old_version_step_by_step` (a two-step chain defined in the test), `load_never_writes`,
  `the_settings_chain_matches_the_current_version`.

## Checks

- `cargo nextest run -p commander-store`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None (the data files are described in plan 07).

## Commit

`feat(store): versioned files and the settings file`

## Notes from the implementation

- The review found that one bad value made the whole file broken, and a save then replaced it: a loss of the user's
  data. Ruled and fixed: values are decoded one by one and a value of the wrong type is skipped; a save over a file that
  failed to decode, or held a skipped value, first keeps it aside as `settings.broken.json`; errors are propagated,
  never swallowed.
- `write_versioned` takes the map by reference and writes `format` and `version` first through its own `Serialize`.
