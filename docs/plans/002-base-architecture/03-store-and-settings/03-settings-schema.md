# 002/03/03 — The settings schema

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core

The core's two settings and the schema that resolves stored values against every descriptor: a broken value falls
back to its default and is reported, never a crash. Pure code in the core. The design:
[`../00-design.md`](../00-design.md), "Settings and the app's own data".

## Consumes

Plan 01: `SettingKey`, `SettingKind`, `SettingValue`, `SettingDescriptor`, `SettingProblem`, `StoredSettings`,
`ModuleSettings`, `ModuleId`, `Locale`, `shipped_locales`, `THEME_SETTING`, `LOCALE_SETTING`, `DEFAULT_THEME`,
`SYSTEM_LOCALE`, `SettingView`.

## Files

- `crates/core/src/settings/schema.rs` — `SettingsSchema`, `ResolvedSettings`, `SchemaError`.
- `crates/core/src/settings/core_settings.rs` — `core_settings()`, `THEMES`.
- `crates/core/src/settings.rs` → `crates/core/src/settings/mod.rs` if the split needs it (one concern per file).
- `crates/core/src/lib.rs` — `pub use`.

## Produces

```rust
/// The shipped themes, in the order the settings screen lists them.
pub const THEMES: &[&str] = &["modern"];
/// `core.ui.theme` (a choice of `THEMES`, default `modern`) and `core.ui.locale` (`system` and every shipped locale,
/// default `system`).
pub fn core_settings() -> Vec<SettingDescriptor>;

pub struct SettingsSchema { .. }
impl SettingsSchema {
    /// The core's settings, then each module's; refuses a key declared twice.
    pub fn new(modules: &[&[SettingDescriptor]]) -> Result<Self, SchemaError>;
    pub fn descriptor(&self, key: &str) -> Option<&SettingDescriptor>;
    /// Every known key gets its stored value when it fits, its default otherwise (with a problem); unknown stored
    /// keys are kept for the next save.
    pub fn resolve(&self, stored: &StoredSettings) -> ResolvedSettings;
    /// Checks an update: `UnknownKey`, `WrongType`, `NotAnOption`.
    pub fn check(&self, key: &str, value: &SettingValue) -> Result<(), SettingProblem>;
}
pub struct ResolvedSettings { values: BTreeMap<String, SettingValue>, problems: BTreeMap<String, SettingProblem>,
                              unknown: BTreeMap<String, SettingValue> }
impl ResolvedSettings {
    pub fn value(&self, key: &str) -> Option<&SettingValue>;
    pub fn problem(&self, key: &str) -> Option<&SettingProblem>;
    pub fn set(&mut self, key: &str, value: SettingValue);                // after `check`
    pub fn for_module(&self, module: &ModuleId) -> ModuleSettings;      // the values under `<module>.`
    pub fn to_stored(&self) -> StoredSettings;                           // known and unknown values
    pub fn views(&self, schema: &SettingsSchema) -> Vec<SettingView>;    // in schema order
}
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SchemaError { Duplicate { key: String } }
```

## Tests

- Negative: `a_value_of_the_wrong_type_falls_back_and_is_reported`, `a_choice_outside_its_options_falls_back`,
  `refuses_a_key_declared_twice`, `check_refuses_an_unknown_key`, `an_unknown_stored_key_is_kept_not_applied`.
- Positive: `missing_values_take_their_defaults`, `the_theme_defaults_to_modern`, `the_locale_defaults_to_system`,
  `the_locale_choices_are_system_and_the_shipped_locales`, `module_settings_hold_only_their_namespace`,
  `to_stored_round_trips_known_and_unknown_values`.

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None.

## Commit

`feat(core): the settings schema with the theme and locale settings`

## Notes from the implementation

- `core_settings()` builds its descriptors without `unwrap` (a test checks it returns both keys).
- Found: a locale with a region (`pt-BR`) is not a kebab-case option, so the locale setting would refuse it; the option
  format must be settled before such a locale ships (idea [More languages](../../../ideas/more-languages.md)).
