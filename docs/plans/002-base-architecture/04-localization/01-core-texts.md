# 002/04/01 — The core's texts

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine

The core's English dictionary, the catalog of every key the core and the engine can emit, and the checks between the
two; the check a translation file must pass. The design: [`../00-design.md`](../00-design.md), "Localization"
("Checks").

## Consumes

Plan 01: `Dictionary`, `TextKey`, `CommandError::CODES`, `SourceError`, `SettingProblem`, `Locale`,
`shipped_locales`; step 03/03: `core_settings`; the literal keys plans 02 and 03 wrote in the engine
(`core.panel.loading`, `core.panel.summary`, `core.panel.zone-gone`, `core.module.failed`,
`core.operation.unavailable`, `core.operation.zone-gone`).

## Files

- `crates/core/locales/en.json` — every core key, flat, sorted; plural forms where a count is shown
  (`core.panel.summary.one` / `.other`).
- `crates/core/src/texts.rs` — the catalog: one `pub const` per fixed key (`PANEL_LOADING`, `PANEL_SUMMARY`, …),
  `core_keys() -> Vec<TextKey>` (the constants plus `core.error.<code>` for every code of `CommandError::CODES` except
  the two that delegate their text — `source` and `setting` (step 01/07): `core.error.source` and `core.error.setting`
  are never emitted — plus the keys from the `SourceError`
  codes, the `SettingProblem` codes, the zone kinds (`core.zone.kind.<kind>`), and every core setting's label and
  options), `core_dictionary(locale)` (`include_str!` of the shipped files),
  `check_translation(english, translation) -> Vec<TranslationProblem>`.
- `crates/core/src/locale.rs` — `shipped_locales()` is the list of the core's locale files (still English only).
- `crates/engine/src/*.rs` — the literal keys replaced by the catalog's constants.
- The core's own literal keys replaced by the catalog too: `crates/core/src/source.rs` (`core.source.*`),
  `crates/core/src/operation.rs` (`core.operation.unavailable`), `crates/core/src/error.rs` (`core.error.*`),
  `crates/core/src/settings.rs` (`core.setting.problem.*`).
- `crates/core/src/lib.rs` — `pub use`.

## Produces

```rust
pub const PANEL_LOADING: &str = "core.panel.loading";      // … one per fixed key
pub fn core_keys() -> Vec<TextKey>;
pub fn core_dictionary(locale: &Locale) -> Result<Option<Dictionary>, DictionaryError>;   // None: not shipped
/// What a translation may not do: hold a key English does not have, or change a key's placeholders.
/// `Debug, Clone, PartialEq, Eq`: the engine's `RegistryError` derives them over it (step 04/02).
pub enum TranslationProblem { UnknownKey { key: String }, Placeholders { key: String } }
pub fn check_translation(english: &Dictionary, translation: &Dictionary) -> Vec<TranslationProblem>;
```

## Tests

- Negative: `every_key_the_core_emits_is_in_english`, `english_has_no_key_the_core_never_emits`,
  `every_error_code_has_its_text` (the delegating `source` and `setting` through their own lists),
  `every_source_error_has_its_text`, `every_core_setting_has_its_label_and_options`,
  `a_translation_with_an_unknown_key_is_refused`, `a_translation_that_changes_placeholders_is_refused`,
  `every_shipped_translation_passes_the_check` (none yet; the test runs over the list).
- Positive: `the_english_dictionary_parses_in_the_core_namespace`, `a_translation_missing_keys_is_allowed` (it falls
  back to English), `a_translation_may_use_other_plural_forms` (`.few` in Russian while English has `.one`/`.other`).

## Checks

- `cargo nextest run -p commander-core`, `cargo nextest run -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check:typos`

## Docs

None (plan 07 describes the dictionaries).

## Commit

`feat(core): the core's English dictionary and its key checks`

## Notes from the implementation

- The review asked that only catalog keys can be emitted: the keys are a typed `CoreKey` with a private field, declared
  once by a `catalog!` macro that also lists them; `core_text` takes only a `CoreKey`. A test ties the `core.error.*`
  keys to the error codes.
- The engine's interim key helper and its `expect` were removed. The `core.ui.*` and `core.zone.kind.*` keys have no
  emitter yet (the UI draws the zone's name).
