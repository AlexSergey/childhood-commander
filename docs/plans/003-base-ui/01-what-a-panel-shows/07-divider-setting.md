# 003/01/07 — The divider setting

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, store, app, ui

Settings gain numbers, and a setting can be kept by the store without being listed on the settings screen: the
divider's position, `core.ui.divider`, per mille of the window's width. A setting's view carries its texts resolved
by the core (the options' labels, the problem's code and text), so the UI never builds a setting's text key. The UI
state holds the settings from the start: `connectCore` reads them once after `hello`, `setting-changed` keeps them
fresh. No component draws them yet (steps 03/05 and 04/02 do). The design: [`../00-design.md`](../00-design.md),
"The core" ("settings", "The settings' texts are resolved by the core", "New texts"), "The UI" (state); agent's call 4
of the design.

## Consumes

Plan 002: `SettingKind`, `SettingValue`, `SettingDescriptor` (`label_key`), `SettingView`, `SettingProblem`
(`code`, `text`), `core_settings`, `SettingsSchema::resolve`, `ResolvedSettings::views`, the store's `SettingsFile`,
`crates/e2e/tests/settings.rs`; the UI's `CoreState`, `reduce`, `connectCore`, `getSettings`, `hello`.

## Files

- `crates/core/src/settings/mod.rs` — `SettingKind::Number { min, max }`, `SettingValue::Number(u32)`,
  `SettingProblem::OutOfRange`, `DIVIDER_SETTING`; `SettingDescriptor` gains `shown` and `option_key`; `check`
  refuses a number out of range; `new` refuses `min > max`.
- `crates/core/src/settings/core_settings.rs` — the divider (`Number { min: 200, max: 800 }`, default 500, not shown).
- `crates/core/src/settings/schema.rs` — `views` copies `shown`, builds `options` (each label `option_key`) and
  `problem` (`SettingProblemView` from `code` and `text`): the one place a setting's text key is built.
- `crates/core/src/command.rs` — `SettingView.shown`, `options`, `problem: Option<SettingProblemView>`;
  `SettingOption`, `SettingProblemView`; its serialization test reads `problem.code`.
- `crates/core/src/texts.rs` — `SETTING_PROBLEM_OUT_OF_RANGE`; `crates/core/locales/en.json` —
  `core.setting.problem.out-of-range`, `core.ui.divider.label`.
- `crates/core/src/lib.rs` — exports `DIVIDER_SETTING`, `SettingOption`, `SettingProblemView`.
- `crates/store/src/settings_file.rs` — a round-trip test of a number (the untagged value already reads it).
- `crates/e2e/tests/settings.rs` — the divider survives a restart.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated.
- `app/ui/src/state/core-state.ts` — `settings: SettingsView | null` (initial `null`).
- `app/ui/src/state/reduce.ts` (+ test) — the action `settings-loaded`; `setting-changed` sets the value of the
  setting with that key and clears its problem; with `null` settings or an unknown key it returns the same state.
- `app/ui/src/state/connect.ts` (+ test) — after `hello`, `get_settings` beside the dictionary and the app info,
  dispatched as `settings-loaded`; a refusal is dispatched as `command-refused` (the notice), the settings stay
  `null` and the start goes on.
- `app/ui/src/test/fixtures.ts` — `settingsView`: `core.ui.theme` (choice `modern`), `core.ui.locale` (choice
  `system`, `en`), `core.ui.divider` (number 500, `shown: false`), a toggle `demo.flag` with a `wrong-type` problem;
  each choice's `options` with their labels.
- The UI tests that connect through `mockCore` of `app/ui/src/ipc/mock.ts` (`app/app.test.tsx`,
  `state/connect.test.tsx` and any other that calls `connectCore`) answer `getSettings` with `settingsView`;
  `app/ui/e2e/smoke.spec.ts`, `e2e/demo.spec.ts`, `e2e/fixtures/demo.ts` answer `get_settings` the same way, so no
  start shows a notice.

## Produces

As the design spells them, plus:

```rust
impl SettingDescriptor {
    /// Marks the setting as kept by the store but never listed on the settings screen.
    #[must_use] pub fn hidden(self) -> Self;
    pub fn shown(&self) -> bool;                                 // true unless `hidden` was called
}
pub enum SettingError { /* + */ BadRange { key: String } }       // min > max
pub const SETTING_PROBLEM_OUT_OF_RANGE: CoreKey;                 // "core.setting.problem.out-of-range"
```

- `SettingValue` stays untagged: a JSON number is `Number`, so the settings file's format does not change and needs no
  migration. TypeScript: `boolean | string | number`.
- `SettingView.options` lists a choice's options in the kind's order, each `{ value, label: <key>.option.<value> }`;
  empty for a toggle and a number. `SettingView.problem` is `{ code, text: core.setting.problem.<code> }`.
- TypeScript (state):

```ts
// state/reduce.ts
| { readonly settings: SettingsView; readonly type: 'settings-loaded' }
// CoreState + readonly settings: SettingsView | null
```

- English texts: `core.ui.divider.label` "Divider position"; `core.setting.problem.out-of-range` "The stored value is
  out of range; the default is used." (no placeholder, as the other problems).

## Tests

- Negative (core): `a_number_below_the_minimum_is_out_of_range` (199), `a_number_above_the_maximum_is_out_of_range`
  (801), `a_number_for_a_choice_is_the_wrong_type`, `a_text_for_a_number_is_the_wrong_type`,
  `a_range_with_min_above_max_is_refused`, `a_stored_199_or_801_falls_back_to_500_with_a_problem` (`resolve`:
  value `Number(500)`, problem `OutOfRange { key: "core.ui.divider" }`), `the_divider_is_not_shown`.
- Negative (engine): `updating_the_divider_out_of_range_is_refused` (`Setting(OutOfRange)`).
- Positive (core): `the_core_declares_the_theme_the_locale_and_the_divider` (the keys in that order),
  `the_divider_defaults_to_500`, `a_number_serializes_as_a_json_number`, `the_out_of_range_text_is_in_the_catalog`,
  `a_choice_view_carries_its_option_labels` (`core.ui.theme.option.modern` …), `a_toggle_and_a_number_have_no_options`,
  `a_problem_view_carries_its_code_and_text` (`wrong-type`, `core.setting.problem.wrong-type`).
- Positive (store): `a_number_survives_a_save_and_a_load`.
- Positive (e2e): `the_divider_survives_a_restart` (update to 650, a new engine on the same data folder reads 650).
- Negative (UI, `state/reduce.test.ts`): `a setting-changed before the settings are loaded changes nothing`,
  `a setting-changed of an unknown key changes nothing`. Positive: `settings-loaded keeps the settings`,
  `a setting-changed sets the value and clears its problem`.
- Negative (UI, `state/connect.test.tsx`): `a refused get_settings shows the notice and keeps the settings null`.
  Positive: `connecting reads the settings once after hello` (awaited, never a sync assert after a call).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-store -p commander-e2e`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `npm run lint:ts`, `npm run lint:code`, `npx vitest run src/i18n src/state src/app` (in `app/ui`),
  `npm run test:e2e:ui`

## Docs

None (the settings screen's plan documents what it lists).

## Notes from the implementation

- `SettingProblemView` and `SettingOption` are listed in `app/tauri/tests/bindings.rs` beside `SettingProblem`, which
  stays listed: `CommandError::Setting` still carries it.
- The store test's "bad value" file held `12`, which is now a valid number; it holds `[12]` (a value no setting can
  take), so the tests of an unrepresentable value still hold.
- `the_out_of_range_text_is_in_the_catalog` and `every_setting_problem_has_its_text` (now with `OutOfRange`) pin the
  catalog; `core_keys` already derives the label of the divider from the schema.
- `withSetting` in `reduce.ts` returns the same state for `null` settings and for an unknown key.
- `app/ui/e2e/core-mock.ts` needed no change: the specs pass `getSettings: settingsView` as an answer.

## Commit

`feat(core): number settings, the divider's position and the settings in the UI state`
