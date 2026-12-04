# 002/01/05 — Settings types and the settings port

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core

The typed vocabulary of settings and the port the store implements. The schema that resolves stored values against
the descriptors comes in step 03/03; the file in 03/02; the engine's use in 03/04. The design:
[`../00-design.md`](../00-design.md), "Settings and the app's own data".

## Consumes

Step 01: `ModuleId`, `TextKey`.

## Files

- `crates/core/src/settings.rs` — the items below.
- `crates/core/src/lib.rs` — `mod` and `pub use`.

## Produces

```rust
/// `<module>.<name>[.<more>]`, kebab-case segments (`core.ui.theme`, `demo.show-hidden`).
pub struct SettingKey(String);                     // new(&str) -> Result<Self, SettingError>; module() -> &str
                                                   // (not a ModuleId: `core` is reserved there); as_str()
pub enum SettingKind { Toggle, Choice { options: Vec<String> } }
/// Untagged: `boolean | string` in TypeScript.
pub enum SettingValue { Toggle(bool), Text(String) }

/// A setting a module (or the core) declares. Its label is the text `<key>.label`, a choice's option
/// `<key>.option.<value>`.
pub struct SettingDescriptor { key: SettingKey, kind: SettingKind, default: SettingValue }
impl SettingDescriptor {
    /// Refuses a default that does not fit the kind, an empty choice, an option that is not kebab-case.
    pub fn new(key: SettingKey, kind: SettingKind, default: SettingValue) -> Result<Self, SettingError>;
    pub fn key(&self) -> &SettingKey;
    pub fn kind(&self) -> &SettingKind;
    pub fn default(&self) -> &SettingValue;
    pub fn label_key(&self) -> TextKey;
    /// Checks a value against the kind: `WrongType` or `NotAnOption`.
    pub fn check(&self, value: &SettingValue) -> Result<(), SettingProblem>;
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SettingError { BadKey { key: String }, DefaultDoesNotFit { key: String }, EmptyChoice { key: String },
                        BadOption { key: String, option: String } }
/// Why a value was not taken; crosses the IPC (tagged `kind`), its text is `core.setting.problem.<code>`
/// (`code()`, `text()`). `Clone, Debug, PartialEq, Eq`: `CommandError` (step 07) derives them over it.
pub enum SettingProblem { UnknownKey { key: String }, WrongType { key: String },
                          NotAnOption { key: String, value: String } }

/// What the store keeps: raw values by key, sorted; unknown keys are kept, so a newer module's setting survives.
#[derive(Default)]
pub struct StoredSettings { pub values: BTreeMap<String, SettingValue> }

/// The resolved values a module sees in its `ModuleContext`.
pub struct ModuleSettings { values: BTreeMap<String, SettingValue> }
impl ModuleSettings {
    pub fn new(values: BTreeMap<String, SettingValue>) -> Self;
    pub fn toggle(&self, key: &str) -> Option<bool>;
    pub fn text(&self, key: &str) -> Option<&str>;
}

/// The settings file; implemented by `commander-store`, faked in memory by `commander-testing`.
pub trait SettingsStore: Send + Sync {
    fn load(&self) -> Result<StoredSettings, StoreError>;
    fn save(&self, settings: &StoredSettings) -> Result<(), StoreError>;
}
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum StoreError { Broken, NewerVersion { found: u32 }, Io { kind: std::io::ErrorKind } }

/// The two core settings of plan 002.
pub const THEME_SETTING: &str = "core.ui.theme";     // a choice of themes; "modern" now
pub const LOCALE_SETTING: &str = "core.ui.locale";   // "system" or a shipped locale
pub const DEFAULT_THEME: &str = "modern";
pub const SYSTEM_LOCALE: &str = "system";
```

## Tests

- Negative: `rejects_a_setting_key_without_a_name`, `rejects_a_default_that_does_not_fit_the_kind`,
  `rejects_an_empty_choice`, `check_refuses_a_text_for_a_toggle`, `check_refuses_a_value_outside_the_choice`.
- Positive: `derives_the_label_key`, `setting_value_serializes_untagged`, `stored_settings_keep_keys_sorted`,
  `module_settings_answer_by_type` (`toggle` of a text is `None`).
- A test `SettingsStore` in `#[cfg(test)]` proves the trait is object safe.

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None.

## Commit

`feat(core): settings types and the settings store port`

## Notes from the implementation

- `SettingProblem::text()` returns a `TextKey`. The label key first fell back to an invented key on a broken invariant;
  cleanup 9a removed the fallback (`TextKey::derived`, checked in debug builds) and made `SettingDescriptor::new` refuse
  duplicate options (`SettingError::DuplicateOption`).
- Descriptors, stored and module settings do not cross the IPC, so they carry no serde or TS derives.
