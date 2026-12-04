# 002/01/01 — Ids, sizes, texts and locales

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core

The identity types every later step uses, the byte size and the timestamp, the `Text` the core sends instead of prose,
and the locale. The design: [`../00-design.md`](../00-design.md), "The panels' model lives in the core", "A module",
"Localization".

## Consumes

Plan 001's `commander-core` (`AppInfo`, `Entry`, `EntryKind`, `sort_for_panel`).

## Files

- `crates/core/Cargo.toml` — normal dependencies `serde`, `thiserror`, `ts-rs` (all `.workspace = true`; `thiserror`
  is already in `[workspace.dependencies]`, `=2.0.21`).
- `crates/core/src/ids.rs` — the ids below and `IdError`.
- `crates/core/src/size.rs` — `ByteSize`, `Timestamp`.
- `crates/core/src/text.rs` — `TextKey`, `TextKeyError`, `Text`, `TextArg`.
- `crates/core/src/locale.rs` — `Locale`, `LocaleError`, `shipped_locales()`.
- `crates/core/src/entry.rs` — `EntryKind` derives `Serialize`, `Deserialize`, `TS` (kebab-case tags); nothing else
  changes.
- `crates/core/src/lib.rs` — `mod` and `pub use` of each new item.

## Conventions (hold for every step of plan 002)

- Every type that crosses the IPC derives `Serialize` (and `Deserialize` when the UI sends it) and `ts_rs::TS`, with no
  `#[ts(export)]`: the app's bindings test collects them (step 09).
- Structs: `#[serde(rename_all = "camelCase")]`; enums: `#[serde(rename_all = "kebab-case")]`; an enum with data is
  internally tagged (`tag = "kind"`) unless the step says otherwise.
- A `u64` that crosses the IPC is exported as `number` (`#[ts(type = "number")]`): sizes and seconds stay far below
  2^53.
- A type with an invariant keeps its fields private behind a checked constructor and getters; a plain record has public
  fields.

## Produces

```rust
/// One of the two panels.
pub enum PanelId { Left, Right }                    // Copy, Eq, Hash, Ord; PanelId::other(self) -> PanelId

/// Session-scoped numbers assigned by the engine; `#[serde(transparent)]`, `number` in TypeScript.
pub struct EntryId(u32);                           // listing-scoped: never reused within a session
pub struct ZoneId(u32);
pub struct ViewId(u32);                            // a module view shown to the user
pub struct OperationId(u32);
// each: `new(u32)`, `get() -> u32`, Copy, Eq, Hash, Ord, Debug

/// A module's id: kebab-case ASCII (`demo`, `file-operations`); `core` is reserved for the core's own namespace.
pub struct ModuleId(String);                       // new(&str) -> Result<Self, IdError>; as_str()
/// An action: `<module>.<name>`, the name kebab-case (`demo.peek`). Serde `try_from = "String"`.
pub struct ActionId { module: ModuleId, name: String }
impl ActionId {
    pub fn new(module: &ModuleId, name: &str) -> Result<Self, IdError>;
    pub fn parse(text: &str) -> Result<Self, IdError>;
    pub fn module(&self) -> &ModuleId;
    pub fn name(&self) -> &str;
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum IdError { Empty, NotKebabCase { id: String }, Reserved { id: String }, NoNamespace { id: String } }

/// A size in bytes; `number` in TypeScript.
pub struct ByteSize(u64);                          // new, get, checked_add
/// Whole seconds since the Unix epoch, as the `Clock` port gives them.
pub struct Timestamp(u64);                         // from_secs, secs

/// A text key `<namespace>.<group>.<name>[.<more>]`: at least three dot-separated kebab-case segments.
pub struct TextKey(String);                        // new(&str) -> Result<Self, TextKeyError>; namespace(); as_str()
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TextKeyError { TooShort { key: String }, BadSegment { key: String } }

/// What the core says instead of prose: a key and its typed arguments, in key order.
pub struct Text { key: TextKey, args: BTreeMap<String, TextArg> }
impl Text {
    pub fn new(key: TextKey) -> Self;
    pub fn with(self, name: &str, arg: TextArg) -> Self;   // builder; a second arg of one name replaces the first
    pub fn key(&self) -> &TextKey;
    pub fn args(&self) -> &BTreeMap<String, TextArg>;
}
/// Adjacently tagged (`{ "kind": "count", "value": 3 }`), a discriminated union in TypeScript.
pub enum TextArg { Count(u64), Size(ByteSize), Date(Timestamp), Path(String), Text(String) }

/// A BCP 47 language tag of the simple form `ll` or `ll-RR` (`en`, `ru`, `pt-BR`). Serde `try_from = "String"`.
pub struct Locale(String);                         // parse(&str) -> Result<Self, LocaleError>; english(); language()
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LocaleError { Malformed { tag: String } }
/// The languages the app ships a dictionary for: English only (plan 04 keeps this list and the files in step).
pub fn shipped_locales() -> Vec<Locale>;
```

## Tests

In each file's `#[cfg(test)] mod tests { mod negative {…} mod positive {…} }`:

- Negative: `rejects_a_module_id_that_is_not_kebab_case`, `rejects_the_reserved_module_id_core`,
  `rejects_an_action_without_a_namespace`, `rejects_a_text_key_with_two_segments`,
  `rejects_a_text_key_with_an_empty_or_upper_case_segment`, `rejects_a_malformed_locale` (`EN`, `en_US`, `e`, `""`),
  `refuses_a_byte_size_sum_that_overflows`, `deserializing_a_bad_action_id_fails`.
- Positive: `parses_an_action_id_into_module_and_name`, `the_other_panel_of_left_is_right`,
  `serializes_text_args_adjacently_tagged_in_key_order`, `a_second_arg_of_one_name_replaces_the_first`,
  `serializes_ids_and_sizes_as_numbers`, `parses_a_locale_with_a_region`, `english_is_shipped`,
  `entry_kind_serializes_as_kebab_case`.

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:machete` (every new dependency is used)

## Docs

- [`../../../dependencies.md`](../../../dependencies.md): `thiserror` moves from "Build and checks only" to "Shipped
  with the app" (used by core, testing); `ts-rs` "used by" unchanged.

## Commit

`feat(core): ids, sizes, texts and locales`

## Notes from the implementation

- Clippy asked for `#[must_use]` on `PanelId::other` and `Text::with`; `Locale::language` splits on `-` instead of
  slicing the string (string slicing is denied).
- The four session ids share one small local macro. `ModuleId` is serialized only: the UI never sends one.
- The ids, sizes and keys that serialize through `transparent` or `try_from` carry an explicit `#[ts(type = ...)]`;
  cleanup 3a added a test of each TypeScript shape and silenced the ts-rs serde warnings with its `no-serde-warnings`
  feature, since the shapes were already right.
