# 008/02/01 — Sections and descriptions of the settings

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** core, engine, testing

A core setting declares its section, `General` or `Panels`, and the schema refuses a core setting without one; a
module's setting is listed in its module's own section and may not be placed in a core one. Every setting has a
description, `<key>.description`; the core's English dictionary holds the descriptions of its three settings and the
titles and descriptions of its two sections, and a module with a shown setting must ship its descriptions, its name
and its description. No IPC type changes yet. The design: [`../00-design.md`](../00-design.md), "What the core adds",
"Implementation" ("The core": `settings/mod.rs`, `settings/schema.rs`'s `NoSection`, `module.rs`, "The core's
settings", "New texts"); agent's call 6 of the design; agent's calls 1–3, 5 and 6 of [the plan](./readme.md).

## Consumes

Plan 003: `SettingDescriptor` (`hidden`, `shown`, `label_key`, `option_key`), `core_settings`, `SettingsSchema::new`,
`SchemaError`, `ModuleDescriptor::new`, `required_keys`, `DescriptorError`, `ModuleId`, `TextKey::derived`,
`TextKey::core`, the `catalog!` of `texts.rs`, `setting_keys`, `core_keys`.

## Files

- `crates/core/src/settings/mod.rs` — `CoreSection`, `SettingSection`; `SettingDescriptor.section`, `in_section`,
  `section`, `description_key`.
- `crates/core/src/settings/core_settings.rs` — the theme and the locale `in_section(CoreSection::General)`, the
  divider `in_section(CoreSection::Panels)` (still `hidden`).
- `crates/core/src/settings/schema.rs` — `SchemaError::NoSection`; `SettingsSchema::new` checks it.
- `crates/core/src/module.rs` — `DescriptorError::CoreSection`; `ModuleDescriptor::new` checks it; `required_keys`
  grows.
- `crates/core/src/texts.rs` — four catalog keys; `setting_keys()` adds every core setting's `<key>.description`.
- `crates/core/locales/en.json` — the seven texts below.
- `crates/core/src/lib.rs` — exports `CoreSection`, `SettingSection`.
- `crates/engine/src/actions.rs`, `crates/engine/src/settings.rs` (tests) — the English of the test modules that
  declare `demo.flag` gains `demo.flag.description`, `demo.module.name`, `demo.module.description`.
- `crates/testing/src/harness.rs` (tests) — the English keys of the `demo.loud` module gain `demo.loud.description`,
  `demo.module.name`, `demo.module.description`.

## Produces

```rust
// settings/mod.rs
/// The section of the settings screen a core setting is listed in. A module's settings are listed in the module's
/// own section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreSection { General, Panels }                       // listed in this order

/// The section of a listed setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingSection { Core(CoreSection), Module(ModuleId) }
impl SettingSection {
    /// A `core.` key: its declared section, `None` without one; any other key: `Module` of the key's first segment,
    /// `None` when that is not a module id.
    pub fn of(descriptor: &SettingDescriptor) -> Option<SettingSection>;
    pub fn id(&self) -> String;               // "general", "panels", "module.<id>"
    pub fn title_key(&self) -> TextKey;       // core.setting.section.<general|panels>.title | <id>.module.name
    pub fn description_key(&self) -> TextKey; // core.setting.section.<general|panels>.description
                                              // | <id>.module.description
}

// SettingDescriptor gains `section: Option<CoreSection>`, `None` from `new`
impl SettingDescriptor {
    /// Places a core setting in a section of the settings screen.
    #[must_use] pub fn in_section(mut self, section: CoreSection) -> Self;   // beside `hidden`
    pub fn section(&self) -> Option<CoreSection>;
    /// The text key of the setting's description: `<key>.description`.
    pub fn description_key(&self) -> TextKey;                              // beside `label_key`, `TextKey::derived`
}

// settings/schema.rs
pub enum SchemaError { Duplicate { key: String },
    /// A core setting declares no section.
    #[error("`{key}` has no section")]
    NoSection { key: String } }
// `SettingsSchema::new` refuses, after the duplicate check, any descriptor whose key's module is `core` and whose
// `section()` is `None`.

// module.rs
pub enum DescriptorError { …,
    /// A module's setting placed in a core section.
    #[error("`{key}` is placed in a core section")]
    CoreSection { key: String } }
// `ModuleDescriptor::new` refuses a setting with `section().is_some()`, before the namespace check of texts.
// `required_keys`: actions' names and descriptions, then each setting's label and description (label, description,
// setting by setting), then `<id>.module.name` and `<id>.module.description` when a setting is `shown()`, then the
// module's texts.
```

```rust
// texts.rs, the catalog
SETTING_SECTION_GENERAL_TITLE = "core.setting.section.general.title";
SETTING_SECTION_GENERAL_DESCRIPTION = "core.setting.section.general.description";
SETTING_SECTION_PANELS_TITLE = "core.setting.section.panels.title";
SETTING_SECTION_PANELS_DESCRIPTION = "core.setting.section.panels.description";
// `SettingSection::title_key` / `description_key` of a core section use these constants (`TextKey::core`).
```

`crates/core/locales/en.json` gains, in its sorted order:

| Key                                         | English                                                                |
| ------------------------------------------- | ---------------------------------------------------------------------- |
| `core.setting.section.general.title`        | General                                                                |
| `core.setting.section.general.description`  | How the app looks and which language it speaks.                        |
| `core.setting.section.panels.title`         | Panels                                                                 |
| `core.setting.section.panels.description`   | How the two panels show your folders.                                  |
| `core.ui.theme.description`                 | The look of the whole window.                                          |
| `core.ui.locale.description`                | The language of the app's texts. “Same as the system” follows your Mac.  |
| `core.ui.divider.description`               | Where the line between the panels sits; drag it to move it.            |

## Tests

- `settings/mod.rs`: negative `a_core_key_without_a_section_has_no_section` (`core.ui.extra`, a toggle without
  `in_section`: `SettingSection::of` is `None`); positive `a_module_setting_is_in_its_module_section` (`demo.flag` →
  `Module(demo)`), `section_ids_are_general_panels_and_module_dot_id` (`"general"`, `"panels"`, `"module.demo"`),
  `section_texts_follow_the_convention` (`core.setting.section.general.title`, `…panels.description`,
  `demo.module.name`, `demo.module.description`), `the_description_key_is_the_key_dot_description`
  (`core.ui.theme.description`).
- `settings/core_settings.rs`: positive `the_theme_and_the_locale_are_in_general`, `the_divider_is_in_panels`
  (still not shown: `the_divider_is_not_shown` unchanged).
- `settings/schema.rs`: negative `rejects_a_core_setting_without_a_section` (`SettingsSchema::new(&[&[toggle
  ("core.ui.extra")]])` is `Err(NoSection { key: "core.ui.extra" })`); every existing test passes (the module
  settings it builds are `demo.*`).
- `module.rs`: negative `rejects_a_module_setting_in_a_core_section` (`toggle("demo.flag").in_section(General)` →
  `CoreSection { key: "demo.flag" }`); positive `required_keys_hold_each_settings_description`,
  `a_module_with_a_shown_setting_needs_its_name_and_description` (the full list: `demo.action.peek.name`,
  `demo.action.peek.description`, `demo.flag.label`, `demo.flag.description`, `demo.module.name`,
  `demo.module.description`, `demo.view.title`), `a_module_without_settings_needs_no_name`;
  `required_keys_list_actions_settings_and_texts` is updated to the new list.
- `texts.rs`: positive `english_holds_every_core_settings_description`; `every_key_the_core_emits_is_in_english`,
  `english_has_no_key_the_core_never_emits` and `no_catalog_or_setting_key_is_malformed_or_repeated` pass on the
  grown lists.
- `engine`, `testing`: every existing test passes with the grown test dictionaries.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-testing -p commander-module-demo`
- `cargo nextest run -p commander-e2e` (the registry refuses nothing of the demo module, which declares no setting)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run test:e2e:ui` (the mocked core reads the core's `en.json`; nothing drawn changes)

## Docs

`docs/architecture/README.md`, "The app's data folder and settings": a core setting declares its section (`General`:
the theme and the language; `Panels`: the hidden divider), a module's settings are listed in its own section, and
every setting has a description `<key>.description`; a module with a shown setting ships `<id>.module.name` and
`<id>.module.description`.

## Commit

`feat(core): every setting has a section and a description`
