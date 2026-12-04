# 002/01/08 — The dictionary type

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core

A dictionary is a flat JSON object of text keys to strings with `{name}` placeholders and plural forms; this step
parses and checks one. The core's own file and the checks over every crate's files come in plan 04. The design:
[`../00-design.md`](../00-design.md), "Localization"; agent's call 4 of the design (all plural forms from the start).

## Consumes

Step 01: `TextKey`.

## Files

- `crates/core/Cargo.toml` — normal dependency `serde_json` (`.workspace = true`; already a dev-dependency, it moves).
- `crates/core/src/dictionary.rs` — `Dictionary`, `DictionaryError`, `PLURAL_FORMS`.
- `crates/core/src/lib.rs` — `mod` and `pub use`.

## Produces

```rust
/// The CLDR plural categories a key may end with: `key.one`, `key.few`, … ; `key.other` is required with any of them.
pub const PLURAL_FORMS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// Text keys to strings, sorted; `#[serde(transparent)]`, `Record<string, string>` in TypeScript.
pub struct Dictionary { entries: BTreeMap<String, String> }
impl Dictionary {
    /// Parses a flat JSON object of strings; every key must be a valid `TextKey` (or one plus a plural form) inside
    /// `namespace`; a key with plural forms must have `.other`.
    pub fn parse(namespace: &str, json: &str) -> Result<Self, DictionaryError>;
    pub fn get(&self, key: &str) -> Option<&str>;
    /// The text keys it holds, plural forms folded into their base key.
    pub fn text_keys(&self) -> BTreeSet<String>;
    /// Whether `key` is there, as itself or as plural forms.
    pub fn has(&self, key: &TextKey) -> bool;
    /// Adds another dictionary; refuses a key already present.
    pub fn merge(&mut self, other: Dictionary) -> Result<(), DictionaryError>;
    /// Fills every key missing here from `english` (a translation falls back key by key).
    pub fn fill_from(&mut self, english: &Dictionary);
    /// The `{name}` placeholders of a string.
    pub fn placeholders(value: &str) -> BTreeSet<String>;
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DictionaryError {
    Json { message: String },
    NotFlat { key: String },
    InvalidKey { key: String },
    OutsideNamespace { key: String },
    Duplicate { key: String },
    MissingOther { key: String },
}
```

## Tests

- Negative: `refuses_json_that_is_not_an_object`, `refuses_a_nested_object` (`NotFlat`),
  `refuses_a_key_outside_the_namespace`, `refuses_an_invalid_key`, `refuses_plural_forms_without_other`,
  `merge_refuses_a_duplicate_key`, `an_unclosed_brace_is_not_a_placeholder`.
- Positive: `parses_a_flat_dictionary`, `folds_plural_forms_into_their_key`, `has_finds_a_plural_key`,
  `fill_from_keeps_translated_keys_and_adds_missing_ones`, `finds_every_placeholder`.

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check:machete`

## Docs

- [`../../../dependencies.md`](../../../dependencies.md): `serde_json` moves to "Shipped with the app" (used by core;
  the tests of core).

## Commit

`feat(core): the dictionary type`

## Notes from the implementation

- The plural rule: a key whose last segment is a plural form and that has at least four segments is a form of its base
  (`a.b.other` stays a plain key). Placeholders are read by a small state machine, since string slicing is denied.
- Duplicate keys inside one JSON file are last-wins (the JSON parser's behaviour); `Duplicate` is raised only by a
  merge. Cleanup 9a added `DictionaryError::PluralConflict` for a key given both plain and with plural forms.
