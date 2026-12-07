# 006/01/04 — The resume check and the confirmations

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, operations, engine, ui,
docs

Two last pieces of the core's side. `is_prefix_of` in `commander-operations` reads two files in blocks of 1 MiB and
says whether the existing one is the start of the incoming one — the only check that lets a conflict offer Resume; it
reads and never writes. The confirmations: `Confirmation` names every question the "Confirmations" section lists,
`ALWAYS_ASKED` the three no setting may skip (the permanent delete, the conflict, the protected item), and
`Question::confirmation` says which one a question is. The core gains `CoreSection::Confirmations` with its four
switches, `core.confirm.trash`, `.copy`, `.move` and `.drop`, on by default; the settings screen lists them as it
lists every toggle (the UI's fixture gains them, so the `settings` screenshots change). Nothing skips a question yet:
the engine does in plan 02. The design: [`../00-design.md`](../00-design.md), "Implementation" ("Conflicts, errors and
protected items": the resume check; "The confirmations"; the `prefix.rs` and `confirmations.rs` tests); decisions 4
and 7, agent's calls 5 and 11 of the design; agent's call 15 of [the plan](./readme.md); review focus 6 (the stored
values that name no setting) of [the global plan](../readme.md).

## Consumes

01/01: `Question`, `QuestionBody::{Delete, Transfer, Error, Form}`, `DeleteMode`, `Transfer`. 01/03: `Prefix`,
`QuestionBody::{Conflict, Protected}`. Plan 002/008: `CancelToken`, `FixtureTree`, `Node::File` (sparse),
`CoreSection`, `SettingSection::{id, title_key, description_key}`, `SettingDescriptor::{new, in_section}`,
`core_settings`, `SettingsSchema::sections`, the UI's `settingsView` and `dictionary` fixtures
(`app/ui/src/test/fixtures.ts`), `e2e/settings.spec.ts`'s screenshots.

## Files

- `crates/operations/src/prefix.rs` (new) — `is_prefix_of`, `PrefixError`; its tests.
- `crates/operations/src/lib.rs` — `mod prefix;`, `pub use prefix::{PrefixError, is_prefix_of};`.
- `crates/core/src/confirmations.rs` (new) — `Confirmation`, `ALWAYS_ASKED`; its tests.
- `crates/core/src/question.rs` — `Question::confirmation`; its test in `question/tests.rs`.
- `crates/core/src/settings/mod.rs` — `CoreSection::Confirmations` (after `Panels`), its id, title and description
  keys; the test of the section ids.
- `crates/core/src/settings/core_settings.rs` — the four toggles in `CoreSection::Confirmations`, after the divider;
  the module's doc and tests.
- `crates/core/src/settings/schema.rs` — `sections_list_the_core_then_the_modules_in_order` expects `confirmations`
  after `general`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the section's keys and the four settings' labels and
  descriptions (below).
- `crates/core/src/lib.rs` — `mod confirmations;`, `pub use confirmations::{ALWAYS_ASKED, Confirmation};`.
- `crates/engine/src/settings.rs` — the tests that list the sections expect `confirmations`.
- `app/ui/src/test/fixtures.ts` — `settingsView` and `dictionary` (below).
- `app/ui/src/logic/use-settings.test.tsx`, `app/ui/src/themes/modern/settings-screen.test.tsx`,
  `app/ui/src/test/plain-kit/` tests and any other test that counts the fixture's sections or rows — the counts follow.
- `app/ui/e2e/screenshots/settings.spec.ts/modern/settings*.png` — rewritten (the sidebar lists "Confirmations").
- `docs/architecture/README.md` — below.

## Produces

```rust
// commander-operations, prefix.rs — as the design spells it
/// `Matches` when `shorter` yields exactly `len` bytes and `longer` yields at least `len` bytes that equal them;
/// `Differs` at the first difference, when `shorter` ends early or runs past `len`, or when `longer` ends first.
/// Reads both in blocks of 1 MiB (`BLOCK`), each block filled until full or the end; checks `cancel` before each.
pub fn is_prefix_of(shorter: impl Read, longer: impl Read, len: u64, cancel: &CancelToken)
    -> Result<Prefix, PrefixError>;
#[derive(Debug, thiserror::Error)]
pub enum PrefixError { Read(#[from] std::io::Error), Cancelled }   // the design's messages
const BLOCK: usize = 1 << 20;

// commander-core, confirmations.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confirmation { Trash, Copy, Move, Drop, PermanentDelete, Conflict, Protected }
impl Confirmation {
    /// `core.confirm.trash|copy|move|drop`; `None` for the three that are always asked.
    pub fn setting(self) -> Option<&'static str>;
}
pub const ALWAYS_ASKED: [Confirmation; 3] =
    [Confirmation::PermanentDelete, Confirmation::Conflict, Confirmation::Protected];

// question.rs
impl Question {
    /// Delete Trash → Trash, Delete Permanent → PermanentDelete, Transfer Copy → Copy, Move → Move, DropCopy and
    /// DropMove → Drop, Conflict → Conflict, Protected → Protected; Error and Form → `None`.
    pub fn confirmation(&self) -> Option<Confirmation>;
}

// settings/mod.rs
pub enum CoreSection { General, Panels, /// The questions the app asks before it acts.
                       Confirmations }
// SettingSection::id: `confirmations`; title_key / description_key: the two catalog keys below.

// core_settings.rs: after the divider, for each of Trash, Copy, Move, Drop:
SettingDescriptor::new(SettingKey::new(setting)?, SettingKind::Toggle, SettingValue::Toggle(true))
    .in_section(CoreSection::Confirmations)
```

The catalog and `en.json` (the four settings' keys come from `core_keys()` as every setting's do):

| Key                                              | English                                                          |
| ------------------------------------------------ | ---------------------------------------------------------------- |
| `core.setting.section.confirmations.title`       | Confirmations                                                    |
| `core.setting.section.confirmations.description` | The questions the app asks before it acts. Some are always asked. |
| `core.confirm.trash.label`                       | Before moving to the Trash                                       |
| `core.confirm.trash.description`                 | Ask before items are moved to the Trash.                         |
| `core.confirm.copy.label`                        | Before copying                                                   |
| `core.confirm.copy.description`                  | Ask before items are copied, with the destination to check.      |
| `core.confirm.move.label`                        | Before moving                                                    |
| `core.confirm.move.description`                  | Ask before items are moved, with the destination to check.       |
| `core.confirm.drop.label`                        | Before a drag and drop                                           |
| `core.confirm.drop.description`                  | Ask before dropped items are copied or moved.                    |

The UI's fixture (`app/ui/src/test/fixtures.ts`): `settingsView.sections` gains `{ id: 'confirmations', kind: 'core',
title: text('core.setting.section.confirmations.title'), description:
text('core.setting.section.confirmations.description') }` between `general` and `module.demo`; `settingsView.settings`
gains the four toggles (`kind: { kind: 'toggle' }`, `value: true`, `section: 'confirmations'`, `shown: true`, label
and description `text('core.confirm.<name>.label|description')`, `options: []`, `problem: null`) after the divider;
`dictionary` gains their English words, copied from `en.json`.

## Tests

- `crates/operations/src/prefix.rs`: negative `a_longer_existing_file_is_no_prefix` (`shorter` yields more than
  `len`), `a_difference_in_the_last_byte_is_no_prefix`, `an_incoming_file_shorter_than_len_is_no_prefix`,
  `a_cancelled_check_stops` (`Err(Cancelled)`, nothing read), `a_read_failure_is_reported` (a reader that fails:
  `Err(Read(_))`); positive `an_equal_start_is_a_prefix` (byte slices), `an_empty_existing_file_is_a_prefix`
  (`len` 0), `files_of_a_fixture_tree_are_compared_in_blocks` (sparse `old.bin` of 1 MiB + 1 and `new.bin` of 2 MiB:
  `Matches`; the test then writes one byte `1` at offset 1 MiB of `old.bin`, inside the tree: `Differs`).
- `crates/core/src/confirmations.rs`: negative `the_always_asked_have_no_setting`,
  `no_setting_names_an_always_asked_question` (no core setting is `core.confirm.permanent-delete`,
  `core.confirm.conflict` or `core.confirm.protected`; the core's schema checks `core.confirm.permanent-delete` as
  `UnknownKey`); positive `every_confirmation_but_the_always_asked_has_its_setting`,
  `the_four_settings_are_on_by_default_in_confirmations` (toggles, `Toggle(true)`, section `Confirmations`, shown).
- `crates/core/src/question/tests.rs`: positive `each_question_names_its_confirmation` (every builder: the mapping
  above; `error_question` and `form_question` → `None`).
- `crates/core/src/settings/`: `section_ids_are_general_panels_and_module_dot_id` gains `confirmations` and its two
  keys; `the_core_declares_the_theme_the_locale_and_the_divider` becomes `the_core_declares_its_settings_in_order`
  (theme, locale, divider, then the four); `sections_list_the_core_then_the_modules_in_order` expects `general`,
  `confirmations`, `module.alpha`, `module.beta`.
- `crates/core/src/texts.rs`: the existing checks pass (every setting has its label and description).
- `crates/engine/src/settings.rs`: `the_view_lists_general_and_not_the_empty_panels` expects `general`,
  `confirmations`; `a_module_setting_brings_its_section_after_the_core` expects `general`, `confirmations`,
  `module.demo`.
- `app/ui`: `src/logic/use-settings.test.tsx`, positive `'lists the Confirmations section with its four switches'`
  (the section's rows are four toggles, on); the existing tests pass with their counts updated.

## Checks

- `cargo nextest run -p commander-operations -p commander-core -p commander-engine -p commander-store -p commander-e2e`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npx playwright test --update-snapshots=all` (in `app/ui`), then `npm run test:e2e:ui`; each rewritten `settings*`
  image looked at before the commit

## Docs

`docs/architecture/README.md`, "The app's data folder and settings": the core's settings add `core.confirm.trash`,
`core.confirm.copy`, `core.confirm.move` and `core.confirm.drop` (on by default) in the section `Confirmations`
(after `Panels`); the questions that are always asked are not settings at all (`ALWAYS_ASKED`), so no stored value
can skip them. The settings view's always-asked rows are 02/03's.

## Commit

`feat(core): the resume check and the confirmations a setting may skip`
