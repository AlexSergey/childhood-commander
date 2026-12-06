# 008/02/02 — The settings view carries sections, descriptions and the notice

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** core, engine, app, ui, docs

`get_settings` returns the richer view: each `SettingView` carries its description and the id of its section; the
view carries the ordered sections that list at least one shown setting (General, Panels, then the modules in the
registry's order) with their kind, title and description, whether the file is read-only, and the notice the screen
shows for a file that was not loaded, in the core's words. No new command; `update_setting` and `SettingChanged` are
unchanged. The bindings are regenerated and the UI's fixtures and the e2e dictionary carry the new fields; nothing
drawn changes (the sheet of plan 003 ignores them until plan 05 replaces it). The design:
[`../00-design.md`](../00-design.md), "What the core adds", "Implementation" ("The core": `command.rs`,
`settings/schema.rs`'s `sections`, the file texts; "The engine"; "The app"); agent's calls 4, 6 and 7 of the design;
agent's calls 2, 4 and 7 of [the plan](./readme.md); review focus 3 of [the global plan](../readme.md).

## Consumes

Step 02/01: `CoreSection`, `SettingSection` (`of`, `id`, `title_key`, `description_key`),
`SettingDescriptor::description_key`, `section`. Plan 003: `SettingView`, `SettingsView`, `SettingsFile`
(`is_read_only`), `ResolvedSettings::views`, `SettingsState::view`, the bindings test, `settingsView` and
`dictionary` of `app/ui/src/test/fixtures.ts`, `dictionary()` of `app/ui/e2e/fixtures/browse.ts`.

## Files

- `crates/core/src/command.rs` — `SettingView` + `description`, `section`; `SettingSectionKind`,
  `SettingSectionView`, `SettingsNotice`; `SettingsView` + `read_only`, `notice`, `sections`;
  `SettingsFile::notice`.
- `crates/core/src/settings/schema.rs` — `SettingsSchema::sections`; `views` fills `description` and `section`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the five file texts below.
- `crates/core/src/lib.rs` — exports `SettingSectionKind`, `SettingSectionView`, `SettingsNotice`.
- `crates/engine/src/settings.rs` — `SettingsState::view` fills the new fields.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated.
- `app/ui/src/test/fixtures.ts` — `settingsView` and `dictionary` (below).
- `app/ui/e2e/fixtures/browse.ts` — `dictionary()` adds `demo.flag.description`, `demo.module.name`,
  `demo.module.description` beside `demo.flag.label`, in the same English words as the UI's fixture below.
- `app/ui/src/state/` — nothing: `CoreState.settings` holds the `SettingsView` as given and `setting-changed`
  spreads it, so the new fields are kept; the existing reducer tests prove it once the fixture carries them.

## Produces

```rust
// command.rs; every new type derives Clone, Debug, PartialEq, Eq, Serialize, TS
pub struct SettingView { pub key: String, pub kind: SettingKind, pub value: SettingValue, pub label: Text,
    /// Its description: `<key>.description`.
    pub description: Text,
    /// The id of its section (`SettingSection::id`).
    pub section: String,
    pub options: Vec<SettingOption>, pub problem: Option<SettingProblemView>, pub shown: bool }

#[serde(rename_all = "kebab-case")]
pub enum SettingSectionKind { Core, Module }

#[serde(rename_all = "camelCase")]
pub struct SettingSectionView { pub id: String, pub kind: SettingSectionKind, pub title: Text,
                                pub description: Text }

#[serde(rename_all = "camelCase")]
pub struct SettingsNotice { pub title: Text, pub text: Text }

pub struct SettingsView { pub file: SettingsFile,
    /// `file.is_read_only()`: every control is disabled and nothing is sent.
    pub read_only: bool,
    /// `file.notice()`.
    pub notice: Option<SettingsNotice>,
    /// `SettingsSchema::sections`.
    pub sections: Vec<SettingSectionView>,
    pub settings: Vec<SettingView> }

impl SettingsFile {
    /// What the settings screen says about the file: nothing when it was loaded.
    pub fn notice(self) -> Option<SettingsNotice>;
    // Loaded: None; Broken: file.broken.title + file.broken.text; NewerVersion: file.newer-version.title +
    // file.read-only.text; Unreadable: file.unreadable.title + file.read-only.text
}

// settings/schema.rs
impl SettingsSchema {
    /// The sections that list at least one shown setting, in order: the core's (`CoreSection` order), then each
    /// module's in the order the modules were given.
    pub fn sections(&self) -> Vec<SettingSectionView>;
    // core: `Core`, module: `Module`; `title` and `description` are `Text::new` of the section's keys
}
// `ResolvedSettings::views`: `description: Text::new(descriptor.description_key())`,
// `section: SettingSection::of(descriptor)?.id()`, for every setting, hidden ones too.

// texts.rs, the catalog
SETTING_FILE_BROKEN_TITLE = "core.setting.file.broken.title";
SETTING_FILE_BROKEN_TEXT = "core.setting.file.broken.text";
SETTING_FILE_NEWER_VERSION_TITLE = "core.setting.file.newer-version.title";
SETTING_FILE_UNREADABLE_TITLE = "core.setting.file.unreadable.title";
SETTING_FILE_READ_ONLY_TEXT = "core.setting.file.read-only.text";

// engine settings.rs
SettingsView { file: self.file, read_only: self.file.is_read_only(), notice: self.file.notice(),
               sections: schema.sections(), settings: self.resolved.views(schema) }
```

`crates/core/locales/en.json` gains:

| Key                                      | English                                                                        |
| ---------------------------------------- | ------------------------------------------------------------------------------ |
| `core.setting.file.broken.title`         | The settings file was damaged                                                  |
| `core.setting.file.broken.text`          | It was set aside and the defaults are in use. What you change now is saved.    |
| `core.setting.file.newer-version.title`  | The settings were saved by a newer version of the app                          |
| `core.setting.file.unreadable.title`     | The settings file could not be read                                            |
| `core.setting.file.read-only.text`       | The settings cannot be changed now. Restart or update the app, then try again. |

The TypeScript the bindings give: `SettingView` + `description: Text`, `section: string`;
`SettingSectionKind = "core" | "module"`; `SettingSectionView = { id: string, kind: SettingSectionKind, title: Text,
description: Text }`; `SettingsNotice = { title: Text, text: Text }`; `SettingsView` + `readOnly: boolean`,
`notice: SettingsNotice | null`, `sections: Array<SettingSectionView>`.

The UI's fixture (`app/ui/src/test/fixtures.ts`):

- `settingsView`: `readOnly: false`, `notice: null`, `sections: [{ id: 'general', kind: 'core', title:
  text('core.setting.section.general.title'), description: text('core.setting.section.general.description') }, {
  id: 'module.demo', kind: 'module', title: text('demo.module.name'), description: text('demo.module.description')
  }]`; each setting gains `description: text('<key>.description')` and `section` (`general` for the theme and the
  locale, `panels` for the divider, `module.demo` for `demo.flag`).
- `dictionary` gains `core.setting.section.general.title` "General", `core.setting.section.general.description`, the
  three `core.ui.*.description`, `demo.flag.description` "A setting only the tests have.", `demo.module.name` "Demo",
  `demo.module.description` "What the demo module does." (the English words of the core's are copied from `en.json`).

## Tests

- `command.rs`: negative `a_loaded_file_has_no_notice`; positive `a_broken_file_says_the_defaults_are_used` (its
  title and text keys), `a_newer_or_unreadable_file_says_it_cannot_be_changed` (each title, both
  `core.setting.file.read-only.text`); `settings_view_serializes_camel_case_with_a_kebab_file_state` grows: `readOnly`
  true, `notice.title.key`, `sections[0].kind` `"core"`, a setting's `description.key` and `section`.
- `settings/schema.rs`: negative `a_section_of_hidden_settings_only_is_not_listed` (the core's schema: no `panels`
  in `sections()`); positive `sections_list_the_core_then_the_modules_in_order` (modules `alpha` then `beta`, each
  with a shown toggle, and a module `gamma` with a hidden one only: ids `general`, `module.alpha`, `module.beta`),
  `views_carry_the_section_and_the_description` (the divider: `panels`, `core.ui.divider.description`; `demo.flag`:
  `module.demo`).
- `texts.rs`: the existing English checks pass with the five file keys in the catalog.
- `engine` `settings.rs`: negative `a_read_only_file_is_sent_read_only_with_its_notice` (a newer file: `read_only`,
  the notice's title `core.setting.file.newer-version.title`); positive
  `the_view_lists_general_and_not_the_empty_panels` (sections are exactly `general`),
  `a_module_setting_brings_its_section_after_the_core` (the `demo.flag` module: `general`, `module.demo`, kind
  `Module`, title key `demo.module.name`).
- `app`: the bindings test with the regenerated file; the command tests pass unchanged.
- `ui`: every test passes unchanged on the grown fixture (`src/state`, `src/logic`, `src/app`, `src/themes`).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-testing -p commander-e2e`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (no screenshot changes)
- `npm run pre-push` (the end of the plan)

## Docs

`docs/architecture/README.md`, "The app's data folder and settings", the bullet "A setting's view carries its
resolved texts": a `SettingView` also carries its description and its section's id; `SettingsView` carries the
ordered sections that list a shown setting (General, Panels, then the modules), `readOnly` and the file's `notice`
in the core's words, so the UI lists and words nothing of its own.

## Commit

`feat(core): the settings view carries sections, descriptions and the file's notice`
