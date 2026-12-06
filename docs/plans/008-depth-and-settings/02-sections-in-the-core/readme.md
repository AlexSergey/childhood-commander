# 008/02 — Sections and descriptions in the core

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** core, engine, testing, app, ui,
docs

What the settings screen lists comes from the core: every setting declares its section (a core setting `General` or
`Panels`, a module's setting its module's own section) and has a description text; the settings view carries each
setting's section and description, the ordered list of sections that hold a shown setting with their titles and
descriptions, and the file's state in words (`read_only`, `notice`). Nothing is drawn yet: the UI's fixtures carry
the new fields and plan 05 draws them. The design: [`../00-design.md`](../00-design.md), "What the core adds",
"Implementation" ("The core", "The engine", "The app", the core's and the engine's tests); agent's calls 4, 6 and 7 of
the design; review focus 3 of [the global plan](../readme.md) (the core's half: the notice and `read_only`).

**Depends on:** nothing of this global plan; it runs beside plan 01 (no shared file). Plan 05 reads its view.

## Steps

| #   | Step                                                                         | Status      | Consumes |
| --- | ---------------------------------------------------------------------------- | ----------- | -------- |
| 01  | [Sections and descriptions of the settings](./01-sections-and-descriptions.md) | ✔️ done     | plan 003 |
| 02  | [The settings view carries sections, descriptions and the notice](./02-the-richer-settings-view.md) | ✔️ done     | 02/01 |

Step 01 changes no IPC type; step 02 does the whole IPC change in its commit (core, engine, bindings, the UI's
fixtures, the e2e dictionary).

## Agent's calls (to check)

1. **Step 01 is core-only and changes no IPC type**: the descriptors, the sections, the descriptions and the texts
   checks; `SettingSectionView`, `SettingsSchema::sections` and every field of `SettingsView` and `SettingView` come
   with step 02, so the bindings change once.
2. **The file notice's five texts land with `SettingsFile::notice` in step 02**, and the section texts with step 01:
   the English dictionary must hold exactly the keys the core can emit (`english_has_no_key_the_core_never_emits`),
   so a text lands with the code that emits it. The `Panels` texts land although `Panels` is not listed today: the
   core emits them whenever a shown setting is placed there, and `core_keys()` lists them.
3. **`SettingSection::of` reads a module key's first segment as a `ModuleId`** (`ModuleId::new(key.module())`); a
   segment that is not a valid module id gives `None`, as a `core.` key without a section does.
4. **`ResolvedSettings::views` skips a setting without a section** (`filter_map` with `?`, as it already does for a
   missing value): `SettingsSchema::new` refuses a core setting without one and `ModuleDescriptor` gives every module
   setting its module's, so nothing is skipped in practice.
5. **A module that lists `<id>.module.name` among its own texts and declares a shown setting is refused as a
   duplicate** by the existing check of `required_keys`; a module without a shown setting may not ship those texts
   (the harness reports them unused). No new rule.
6. **The test dictionaries of modules with a shown setting grow** with `<key>.description`, `<id>.module.name` and
   `<id>.module.description` in the same step (the engine's `actions.rs` and `settings.rs` tests, the testing
   harness's tests), since the registry refuses a module with a missing text.
7. **No new UI fixture is exported for later plans** (a read-only view, a module section with a second module): an
   unused export fails `knip`; plans 05 and 06 add them with their first use.

## Conclusions

Built in 2 steps, as designed.

- **Built**: every setting's section (`CoreSection`, `SettingSection`) and description, refused when missing; a
  module's settings in the module's own section with its `<id>.module.name` and `<id>.module.description`;
  `SettingsSchema::sections`, which lists only the sections with a shown setting; the `SettingsView` with its ordered
  `sections`, `readOnly` and the file's `notice` in the core's words, the regenerated bindings and the UI's fixtures.
- **Decided**: the agent's calls above were built as written. The language's description quotes the option's name:
  "The language of the app's texts. “Same as the system” follows your Mac." (a ruling of step 01's review). The
  module section's text keys are built in one place (the review's fix). `CoreSection` derives `Ord` for the order of
  the core's sections.
- **Left for later**: nothing of this plan; the `Panels` section is listed once it holds a shown setting.
