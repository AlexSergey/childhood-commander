# 021/01/01 — Structured settings

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, store, app, ui

A setting may now hold a list: `SettingKind::Structured { shape }`, always hidden, with its raw JSON value
(`SettingValue::Structured`) checked by a closed `Shape`. The store reads every value (none is skipped any more), the
schema falls back to the default on a value of the wrong shape as it does for any setting, and `update_setting`
refuses a structured key: only the commands of later steps (`edit_keymap`, 01/06; `edit_user_commands`, plan 04) write
one. The IPC types `SettingKind` and `SettingValue` change, so the bindings are regenerated. The design:
[`../00-design.md`](../00-design.md), "Implementation", "The core: settings, the descriptor, questions, the snapshot
and the events" (`settings/mod.rs`); decision 13; agent's call 1.

## Consumes

The settings as built by plan 008: `crates/core/src/settings/mod.rs` (`SettingKind`, `SettingValue` — untagged
`bool | string | u32` —, `SettingDescriptor::{new, hidden, check, shown}`, `SettingError`, `SettingProblem::WrongType`,
`ModuleSettings::{toggle, text}`), `settings/schema.rs` (`SettingsSchema::{resolve, check, descriptor}`,
`ResolvedSettings::views`), `crates/store/src/settings_file.rs` (`decode`, `Decoded { settings, skipped }`,
`save_with`, `keep_aside`), `crates/engine/src/settings.rs` (`update`).

## Files

- `crates/core/src/settings/mod.rs` — `SettingKind::Structured`, `Shape`, `Structured`, `SettingValue::Structured`,
  `Shape::check`, `SettingDescriptor::check` for the new pair, `ModuleSettings::structured`; tests.
- `crates/core/src/settings/schema.rs` — `views` gives a structured setting no options; `SettingsSchema::new`
  refuses a structured descriptor that is shown (`SchemaError::StructuredShown`); tests.
- `crates/core/src/lib.rs` — `pub use settings::{Shape, Structured}` beside the settings' exports.
- `crates/store/src/settings_file.rs` — `decode` returns `StoredSettings`; `Decoded` and its `skipped` go with the
  keep-aside of a skipped value (a broken file is still kept aside); tests.
- `crates/engine/src/settings.rs` — `update` refuses a structured key; tests.
- `app/tauri/tests/bindings.rs` — `listed::<Shape>` before `listed::<SettingKind>`, `listed::<Structured>` before
  `listed::<SettingValue>`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated, never edited.
- `app/ui/src/logic/use-settings.ts` — unchanged in behaviour: a row is only made for a toggle, a choice or a number;
  a structured setting is hidden, so no row is drawn (a test proves it).

## Produces

```rust
// crates/core/src/settings/mod.rs
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum SettingKind {
    Toggle,
    Choice { options: Vec<String> },
    Number { min: u32, max: u32 },
    /// A value of a closed shape; always hidden, edited by its own commands.
    Structured { shape: Shape },                          // {"kind":"structured","shape":"key-changes"}
}

/// The closed set of structured values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Shape { KeyChanges, UserCommands, Buttons, Trusted }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum SettingValue {
    Toggle(bool),
    Text(String),
    Number(u32),
    /// Any other JSON value; `Shape::check` checks it. Last, so the untagged decode tries the others first.
    Structured(Structured),
}

/// A structured value as stored: raw JSON, checked by its shape when it is resolved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "Array<unknown>")]
pub struct Structured(serde_json::Value);

impl Structured {
    /// Wraps a JSON value (the commands that write a structured setting build it with `serde_json::to_value`).
    pub fn new(value: serde_json::Value) -> Self;
    /// The raw value.
    pub fn value(&self) -> &serde_json::Value;
    /// The empty list: every shape's default.
    pub fn empty() -> Self;
}

impl Shape {
    /// `WrongType { key }` when `value` is not the shape's list. In this step every shape accepts any JSON array
    /// (and refuses anything else); 01/02 makes `KeyChanges` exactly `Vec<KeyChange>`, plan 04 the other three
    /// (`Vec<UserCommand>`, `Vec<Button>`, `Vec<Definition>`). One bad element fails the whole value.
    pub fn check(self, key: &str, value: &Structured) -> Result<(), SettingProblem>;
}

impl SettingDescriptor {
    // `check` gains the pair (Structured { shape }, SettingValue::Structured(value)) => shape.check(key, value);
    // any other value for a structured kind is `WrongType`.
}

impl ModuleSettings {
    /// The structured value at `key`; `None` when absent or not structured.
    pub fn structured(&self, key: &str) -> Option<&Structured>;
}
```

- **Shown check.** `SettingDescriptor::new` cannot know whether `hidden` follows, so the refusal is made where the
  descriptors are gathered: `SettingsSchema::new` refuses a structured descriptor whose `shown()` is true with
  `SchemaError::StructuredShown { key }` (new variant, message "the structured setting `{key}` must be hidden"). No
  `SettingError::StructuredShown` is added: `with_keymaps` (01/02) and `with_user_commands` (04/01) refuse a provision
  whose structured setting is shown with `DescriptorError::Provision` (the design's agent's call 22).
- **Wire form.** A structured value crosses the IPC as its JSON (`[]`, `[{"context":"panels",…}]`); TypeScript sees
  `SettingValue = boolean | string | number | Structured` with `type Structured = Array<unknown>`.
- **The store.** `decode(bytes, current, steps) -> Result<StoredSettings, StoreError>`: every value decodes (any JSON
  value is at worst `Structured`); `save_with` keeps a file aside only when it is broken (`Err(StoreError::Broken)`).
  `settings.json` keeps format 1: the values were already raw JSON.
- **The engine.** `settings::update` refuses a key whose descriptor's kind is `Structured { .. }` with
  `CommandError::Setting(SettingProblem::WrongType { key })` before the check of the value; the read-only refusal still
  comes first.
- **The schema.** A stored value of the wrong shape resolves to the default with `WrongType` as its problem (the path
  every setting already takes); an unknown structured key is kept for the next save, as any unknown key.

## Tests

- `crates/core/src/settings/mod.rs`, `mod tests`:
  - negative: `a_structured_setting_refuses_a_toggle_value` (`check(&Toggle(true))` → `WrongType`),
    `a_structured_setting_refuses_an_object` (`{"a":1}` → `WrongType`), `a_toggle_refuses_a_structured_value`
    (`check(&Structured(json!([])))` on a toggle → `WrongType`), `an_object_decodes_as_structured_not_as_text`
    (the untagged decode of `{"a":1}` is `Structured`, of `"x"` is `Text`, of `true` is `Toggle`, of `7` is `Number`).
  - positive: `a_list_fits_every_shape` (`[]` and `[1, "a"]` pass each of the four shapes),
    `a_structured_value_round_trips_as_its_json` (`serde_json::to_string` of `Structured(json!([{"a":1}]))` is
    `[{"a":1}]`), `module_settings_give_a_structured_value`, `the_kind_is_tagged_structured_with_its_shape`
    (`{"kind":"structured","shape":"key-changes"}`).
- `crates/core/src/settings/schema.rs`, `mod tests`: negative `refuses_a_shown_structured_setting`,
  `a_stored_object_for_a_structured_setting_falls_back_to_the_empty_list` (problem `WrongType`); positive
  `a_stored_list_for_a_structured_setting_is_taken`, `a_structured_setting_has_no_options_in_its_view`.
- `crates/store/src/settings_file.rs`, `mod tests`: the old `one_bad_value_does_not_cost_the_others` and
  `saving_over_a_file_with_a_bad_value_keeps_the_original_aside` are replaced by negative
  `a_list_value_is_loaded_not_skipped` (`WITH_BAD_VALUE`'s `[12]` loads as `Structured`, `b.good` as a toggle) and
  positive `saving_over_a_file_with_a_list_value_keeps_no_copy_aside` (no `settings.broken.json` written);
  `a_structured_value_survives_a_save_and_a_load` (positive).
- `crates/engine/src/settings.rs`, `mod tests`: negative `update_refuses_a_structured_key_as_wrong_type` (a schema
  with a hidden structured setting `demo.list`; `update(json!([]))` → `Setting(WrongType)`, nothing saved, no event).
- `app/ui/src/logic/use-settings.test.tsx`: negative `a hidden structured setting draws no row` (a `SettingView` of
  kind `structured`, `shown: false`, value `[]` in the fixture's settings).

## Checks

- `cargo nextest run -p commander-core -p commander-store -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/logic/use-settings.test.tsx src/state` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npm run test:e2e:core` (nothing changes: no structured setting is declared yet)

## Docs

`docs/architecture/README.md`, "The app's data folder and settings": a setting is a toggle, a choice, a number or a
structured value (a list of a closed shape, always hidden, written only by its own commands); every value of the file
is read, a value of the wrong shape falls back to its default.

## Commit

`feat(core): structured setting values`

## Pre-flight

- `SettingError::StructuredShown` is not added (it would have no raiser): the schema and the provisions refuse a
  shown structured setting; the design's "Implementation" says so.
- `Shape::check(self, key, value)` takes the key for `WrongType { key }`; the design's signature was changed to it.
