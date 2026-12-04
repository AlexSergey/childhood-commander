# 002/03/04 — Settings, theme and locale in the engine

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** engine, testing

The engine loads the settings through the port at start, gives each module its values, changes a setting on the
user's command and says so through events; the theme and the language are two of them, and the locale follows the
system unless the setting overrides it. The design: [`../00-design.md`](../00-design.md), "Settings and the app's own
data", "Localization" ("The locale"); decisions 2 and 4.

## Consumes

Step 03: `SettingsSchema`, `ResolvedSettings`, `core_settings`; plan 01: `SettingsStore`, `StoreError`,
`SettingsFile`, `SettingsView`, `SettingUpdate`, `Snapshot`, `Event::{SettingChanged, LocaleChanged, ThemeChanged}`,
`Locale`, `shipped_locales`; plan 02: `Engine`, `Ports`, `Registry`.

## Files

- `crates/testing/src/memory_settings.rs` — `MemorySettingsStore`: `new()`, `with(StoredSettings)`,
  `failing_load(StoreError)`, `failing_save(StoreError)`, `saved() -> Vec<StoredSettings>`.
- `crates/engine/src/settings.rs` — the engine's settings: the schema, the resolved values, the file's state.
- `crates/engine/src/locale.rs` — `resolve_locale(setting, system_languages, shipped) -> Locale`.
- `crates/engine/src/engine.rs` — `Ports` gains `settings: Arc<dyn SettingsStore>`; the new commands; modules get
  their `ModuleSettings` from the resolved values; the snapshot carries the resolved locale and theme.
- `crates/engine/src/registry.rs` — `Registry::settings()`: every module's descriptors, for the schema.
- `crates/engine/src/testing.rs` (`#[cfg(test)]`, unit tests) and `crates/engine/tests/support/mod.rs` (integration
  tests) — `engine_on` takes a `MemorySettingsStore` in both (the two helpers change together).

## Produces

```rust
pub struct Ports { pub zones: …, pub clock: …, pub operations: …, pub settings: Arc<dyn SettingsStore> }

impl Engine {
    /// The UI's first call: takes the system's languages (`navigator.languages`), resolves the locale, returns the
    /// snapshot. A later call replaces the languages and publishes `LocaleChanged` when the locale changes.
    pub fn hello(&self, system_languages: &[String]) -> Result<Snapshot, CommandError>;
    pub fn settings(&self) -> Result<SettingsView, CommandError>;
    /// `Setting(problem)` for a value the schema refuses; `SettingsReadOnly` when the file is newer or unreadable;
    /// saves, then publishes `SettingChanged`, and `ThemeChanged` or `LocaleChanged` when the theme or the resolved
    /// locale changed. A failed save keeps the old value and is `Internal`.
    pub fn update_setting(&self, update: SettingUpdate) -> Result<(), CommandError>;
}

/// `system`: the first system language whose language subtag (`ru` of `ru-RU`) is shipped, else English; any other
/// value: that locale when shipped, else English.
pub(crate) fn resolve_locale(setting: &str, system_languages: &[String], shipped: &[Locale]) -> Locale;
```

At start: `load` → `Ok` → `Loaded` (a missing file loads as empty settings); `Broken` → defaults, writable,
`Broken`; `NewerVersion` → defaults, read-only, `NewerVersion`; `Io` → defaults, read-only, `Unreadable`. Problems of
single values are in `SettingsView`.

## Tests

- Negative: `a_wrong_type_is_refused_and_nothing_is_saved`, `a_value_outside_the_choice_is_refused`,
  `an_unknown_setting_is_refused`, `a_newer_settings_file_makes_settings_read_only`,
  `an_unreadable_settings_file_makes_settings_read_only`, `a_broken_file_gives_defaults_and_stays_writable`,
  `a_failed_save_keeps_the_old_value`, `an_unshipped_locale_setting_falls_back_to_english`,
  `system_languages_without_a_shipped_one_give_english`.
- Positive: `stored_values_are_applied_at_start`, `updating_the_theme_publishes_setting_and_theme_changed`,
  `updating_the_locale_publishes_locale_changed_only_when_it_changes`, `system_follows_the_first_shipped_language`,
  `hello_returns_the_snapshot_with_locale_and_theme`, `a_module_sees_its_own_settings`.

## Checks

- `cargo nextest run -p commander-engine`, `cargo nextest run -p commander-testing`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

- [`../../../testing.md`](../../../testing.md), "Where things live": `MemorySettingsStore`.

## Commit

`feat(engine): settings, the theme and the locale`

## Notes from the implementation

- Setting updates are serialized by their own lock, never the state's: check, compute the file, save through the port,
  then apply under the state lock. Saves reach the store in the order they were accepted, and a failed save changes
  nothing.
- `MemorySettingsStore` was added to `commander-testing`. With only `en` and `modern` shipped, `LocaleChanged` and
  `ThemeChanged` are tested on the settings state with a wider shipped list, not through the engine.
