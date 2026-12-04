# 002/04/02 — The dictionary in the engine

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine

The merged dictionary the UI asks for: the core's, then every module's, for a locale, each key falling back to
English. A module's texts and translations are checked by one pure function in the core, which the registry calls
when the module registers and the module harness (step 06/01) calls in tests, so the two can never disagree. The
design: [`../00-design.md`](../00-design.md), "Localization".

## Consumes

Step 01: `core_dictionary`, `check_translation`, `TranslationProblem`, `shipped_locales`; plan 01: `Locales`,
`ModuleDescriptor::required_keys`, `Dictionary`, `DictionaryError`, `Locale`, `CommandError::UnknownLocale`; plan 02:
`Registry` (step 02/02 checks the English dictionary and the required keys inside `register`), `Engine`.

## Files

- `crates/core/src/module.rs` (or `crates/core/src/module/texts.rs` if the file grows) — `TextProblem` and
  `ModuleDescriptor::check_texts`: parse the English dictionary in the module's namespace, every required key present,
  every translation parsed in the namespace and passing `check_translation`, every translation's locale shipped.
- `crates/engine/src/registry.rs` — `Registry::new()` keeps the core's English dictionary in front (so a module key can
  never shadow one: `core` is reserved) and is now fallible; a crate-private `Registry::with_shipped(shipped)` that
  `new()` calls with `shipped_locales()` (the seam for tests with a fixture translation); `register` replaces its own
  dictionary checks of step 02/02 with `descriptor.check_texts(&self.shipped)` and keeps the parsed dictionaries.
- `crates/engine/src/dictionary.rs` — `merged(locale, core, modules) -> Dictionary`.
- `crates/engine/src/engine.rs` — `dictionary`, over the registry's shipped list.
- Every caller of `Registry::new()` now handles its `Result` (`Default` goes): `crates/engine/src/testing.rs`,
  `crates/engine/tests/support/mod.rs`, and the unit tests that build a registry. (`app/tauri/src/compose.rs` does not
  exist yet; step 06/04 writes it against the fallible `new`.)

## Produces

```rust
/// What may be wrong with a module's texts. `Debug, Clone, PartialEq, Eq` (`TranslationProblem` derives the same,
/// step 01).
pub enum TextProblem {
    Dictionary { locale: Locale, error: DictionaryError },     // does not parse in the module's namespace
    MissingText { key: String },                               // a required key missing in English
    Translation { locale: Locale, problem: TranslationProblem },
    UnshippedLocale { locale: Locale },
}
impl ModuleDescriptor {
    /// Every problem, in a stable order; empty when the texts are complete.
    pub fn check_texts(&self, shipped: &[Locale]) -> Vec<TextProblem>;
}

impl Registry {
    /// Starts with the core's English dictionary: now fallible, so `Default` goes.
    pub fn new() -> Result<Self, RegistryError>;
    pub(crate) fn with_shipped(shipped: Vec<Locale>) -> Result<Self, RegistryError>;
}
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RegistryError {
    DuplicateModule { id: String },
    KeyTaken { module: String, key: String },
    CoreDictionary(DictionaryError),
    Texts { module: String, problems: Vec<TextProblem> },        // replaces step 02/02's Dictionary and MissingText
}

impl Engine {
    /// `UnknownLocale` for a tag that does not parse or is not shipped; otherwise core + modules for the locale,
    /// every key missing in it filled from English.
    pub fn dictionary(&self, locale: &str) -> Result<Dictionary, CommandError>;
}
```

## Tests

- Negative (core, `module.rs`): `check_texts_reports_a_dictionary_outside_the_namespace`,
  `check_texts_reports_a_missing_action_name`, `check_texts_reports_a_translation_with_an_unknown_key`,
  `check_texts_reports_an_unshipped_locale`.
- Negative (engine): `an_unknown_locale_is_refused`, `a_malformed_locale_is_refused`,
  `refuses_a_module_whose_texts_have_problems` (the problems listed in the error).
- Positive (core): `complete_texts_have_no_problems`.
- Positive (engine, unit tests in `registry.rs` / `dictionary.rs` using `Registry::with_shipped`):
  `the_english_dictionary_holds_core_and_module_keys`, `a_missing_translated_key_falls_back_to_english` (a test module
  with a fixture translation, `ru` added to the shipped list), `core_keys_come_first_and_stay_unchanged`.

## Checks

- `cargo nextest run -p commander-core`, `cargo nextest run -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None.

## Commit

`feat(engine): the merged dictionary per locale, module texts checked in the core`

## Notes from the implementation

- `ModuleDescriptor::check_texts` lives in the new `crates/core/src/module_texts.rs`; the registry calls it, and the
  harness of step 06/01 too. `merged` takes the parts of one locale; the caller picks them.
- `Registry::new` returns a `Result` (it parses the core's English dictionary). A shipped locale other than `en` is
  tested through `merged` and the `with_shipped` seam only.
