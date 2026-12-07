# 006/02/03 — The confirmations in the engine and the settings

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, app, ui, docs

The settings decide in the engine, never in an executor: a question whose `confirmation()` has a setting that is off
is answered Confirm at once and never shown, its fields at their shown values; the permanent delete's, the conflict's
and the protected item's questions have no setting, so no stored value can skip them. The settings view gains
`alwaysAsked`, built from `ALWAYS_ASKED` and never from the store, and the settings screen lists those three rows after
the "Confirmations" switches, each with its reason and "Always asked" in place of a control, in both kits; they are
searched like the other rows. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The
confirmations"; "The engine": a question's life 1; "The UI": the settings rows; the screenshot
`settings-confirmations`); decisions 1 and 7, agent's calls 5 and 11 of the design; agent's calls 6–9 and 12 of
[the plan](./readme.md); review focus 6 of [the global plan](../readme.md).

## Consumes

01/04: `Confirmation` (`setting`), `ALWAYS_ASKED`, `Question::confirmation`, `CoreSection::Confirmations`, the four
settings, the UI fixture's Confirmations section. 02/01: `EngineQuestions::ask`, `tests/questions.rs`. 02/02:
`RecordingOperations::asking`, `replies`, `engine_with_operations`, `Requesting`. Plan 01: `Question::check`,
`delete_question`, `transfer_question`, `conflict_question`, `protected_question`. Plan 008: `SettingsState`
(`resolved`, `view`), `SettingsView`, `MemorySettingsStore::with`, `StoredSettings`, `SettingRowModel`,
`ToggleControl`, `useSettingsModel`'s `rowOf` and `rowsOf`, `SettingControl` (`themes/modern/setting-control.tsx`),
`settings-row.tsx`, the plain kit's settings row (`src/test/plain-kit/index.tsx`), `e2e/settings.spec.ts`.

## Files

- `crates/core/src/confirmations.rs` — `AlwaysAskedView`, `always_asked_views`; their tests.
- `crates/core/src/command.rs` — `SettingsView.always_asked`; the serialization test.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the six keys below.
- `crates/core/src/lib.rs` — the exports.
- `crates/engine/src/settings.rs` — `SettingsState::confirms`; `view` fills `always_asked`; the tests.
- `crates/engine/src/questions.rs` — `EngineQuestions::ask` answers a skipped confirmation.
- `crates/engine/tests/questions.rs` — the tests below.
- `app/tauri/tests/bindings.rs` — lists `AlwaysAskedView` before `SettingsView`;
  `app/ui/src/ipc/bindings.generated.ts` regenerated.
- `app/ui/src/logic/models.ts` — `AlwaysControl`; `SettingRowModel.control` gains it.
- `app/ui/src/logic/use-settings.ts` — the always-asked rows.
- `app/ui/src/themes/modern/setting-control.tsx` — draws `always`; `app/ui/src/themes/modern/settings-screen.css` —
  `.mk-setting-always` (tokens only).
- `app/ui/src/test/plain-kit/index.tsx` — draws `always` as plain text.
- `app/ui/src/locales/en.json` — `ui.settings.always-asked`.
- `app/ui/src/test/fixtures.ts` — `settingsView.alwaysAsked`, `dictionary` (below).
- `app/ui/e2e/settings.spec.ts` — the screenshot `settings-confirmations`;
  `app/ui/e2e/screenshots/settings.spec.ts/modern/settings-confirmations-{chromium,webkit}.png` (new).
- `docs/architecture/README.md`, `docs/restrictions/deletion-safety.md` — below.

## Produces

```rust
// commander-core, confirmations.rs
/// An always-asked question as the settings screen lists it; built from `ALWAYS_ASKED`, never from the store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct AlwaysAskedView { pub id: String, pub section: String, pub label: Text, pub reason: Text }
/// `permanent-delete`, `conflict`, `protected`, in `ALWAYS_ASKED`'s order; section `confirmations`; label and reason
/// `core.confirm.always.<id>.label|reason`.
pub fn always_asked_views() -> Vec<AlwaysAskedView>;

// command.rs
pub struct SettingsView { …, /// The questions no setting may skip, after the Confirmations section's settings.
                          pub always_asked: Vec<AlwaysAskedView> }

// commander-engine, settings.rs
impl SettingsState {
    /// False only when `setting` resolves to `Toggle(false)`; a missing or damaged value asks.
    pub(crate) fn confirms(&self, setting: &str) -> bool;
}
// `view` adds `always_asked: always_asked_views()`.

// questions.rs, EngineQuestions::ask: after the shutdown, cancel and module checks (so an action never gets a
// Confirm for a question it may not ask), before a new id —
// if let Some(setting) = question.confirmation().and_then(Confirmation::setting)
//     && !state.settings.confirms(setting)
//     && let Ok(reply) = question.check(AnswerKey::Confirm, false, Vec::new())
// { return Ok(reply) }   // nothing queued, no event
```

The catalog and `en.json`:

| Key                                                | English                                                          |
| -------------------------------------------------- | ---------------------------------------------------------------- |
| `core.confirm.always.permanent-delete.label`       | Before deleting permanently                                      |
| `core.confirm.always.permanent-delete.reason`      | A permanent delete cannot be undone, so it is always asked.      |
| `core.confirm.always.conflict.label`               | When an item already exists                                      |
| `core.confirm.always.conflict.reason`              | Writing over an item is never assumed.                           |
| `core.confirm.always.protected.label`              | Before changing a locked or read-only item                       |
| `core.confirm.always.protected.reason`             | A protected item is changed only on your answer.                 |

The bindings give `AlwaysAskedView = { id: string, section: string, label: Text, reason: Text }` and
`SettingsView.alwaysAsked: Array<AlwaysAskedView>`.

The UI:

```ts
// logic/models.ts
/** An always-asked question's row: it has nothing to change. */
export type AlwaysControl = { readonly kind: 'always'; readonly text: string };
export type SettingRowModel = { readonly control: AlwaysControl | ChoiceControl | ToggleControl; … };
// logic/use-settings.ts: after the shown settings' rows, one row per `view.alwaysAsked` in its `section`, key its
// `id`, label its `label`, description its `reason`, problem null, control `{ kind: 'always', text:
// t('ui.settings.always-asked') }`; `rowsOf(section)` and the search see them as every row; a read-only file changes
// nothing in them.
// themes/modern/setting-control.tsx: `always` → a `<span className="mk-setting-always">` with the text, no input.
// plain kit: the text in a `<span>`.
// locales/en.json: "ui.settings.always-asked": "Always asked"
// test/fixtures.ts: settingsView.alwaysAsked = the three views (section 'confirmations', the six keys); dictionary
// gains their English words.
```

## Tests

- `crates/engine/tests/questions.rs`: negative `the_always_asked_questions_are_shown_with_every_setting_off` (a store
  with the four switches `false` and `core.confirm.permanent-delete`, `core.confirm.conflict`, `core.confirm.protected`
  `false`: a permanent delete's, a conflict's and a protected item's questions are each shown),
  `a_damaged_trash_setting_still_asks` (`core.confirm.trash` = `"no"`: the Trash's question is shown),
  `a_skipped_question_whose_field_is_refused_is_shown` (copy off, a transfer whose required destination is empty:
  shown), `a_module_delete_question_is_refused_with_the_trash_off` (Trash off, the `Asking` module asks a
  `delete_question`: `ActionFailed` with `core.module.failed`, never a `Confirm`); positive
  `a_skippable_confirmation_turned_off_is_answered_without_showing` (Trash off: no `QuestionAsked`, `replies()` is
  Confirm, the question id counter not advanced), `a_skipped_copy_keeps_its_destination` (copy off, the destination
  field `/disk/out`: the reply's `values.text("destination")` is `/disk/out`),
  `turning_a_confirmation_back_on_asks_again` (`update_setting` to `true`, then the question is shown).
- `crates/engine/src/settings.rs`: negative `a_read_only_file_still_lists_the_always_asked` (a newer file: three
  rows); positive `the_view_lists_the_always_asked` (ids in order, section `confirmations`),
  `confirms_is_false_only_for_an_off_toggle`.
- `crates/core/src/confirmations.rs`: positive `the_always_asked_views_follow_the_constant` (ids
  `permanent-delete`, `conflict`, `protected`, each with its label and reason key); `command.rs`:
  `settings_view_serializes_camel_case_with_a_kebab_file_state` grows `alwaysAsked[0].id`.
- `app/ui/src/logic/use-settings.test.tsx`: negative `'gives an always-asked row no control to change'`, `'lists the
  always-asked rows of a read-only file'`; positive `'lists the always-asked rows after the section's switches'`,
  `'finds an always-asked row by its words'`.
- `app/ui/src/themes/modern/setting-control.test.tsx`: negative `'draws an always-asked row with no input'`; positive
  `'draws the always-asked text'`.
- `app/ui/e2e/settings.spec.ts`: positive `'the Confirmations section lists the always-asked questions'` (the three
  labels and "Always asked", no switch beside them) and its screenshot `['modern', 'settings-confirmations.png']`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-e2e`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/logic src/themes src/test src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`
- `npx playwright test --update-snapshots=all` (in `app/ui`), then `npm run test:e2e:ui`; the new
  `settings-confirmations` images looked at, and no other image changed

## Docs

- `docs/architecture/README.md`, "The app's data folder and settings": the engine answers a confirmation whose
  setting is off itself, so no executor reads a setting; `SettingsView.alwaysAsked` lists the three always-asked
  questions with their reason, built from `ALWAYS_ASKED`, and the screen shows them after the section's switches with
  "Always asked".
- `docs/restrictions/deletion-safety.md`, "Trash first" and "Overwrite is asked, never assumed", **Enforced by**: the
  permanent delete's, the conflict's and the protected item's questions are not settings at all (`ALWAYS_ASKED`), so
  no stored value skips them; only the Trash's, a copy's, a move's and a drop's may be turned off, and the engine, not
  the executor, answers those.

## Commit

`feat(engine): confirmations skipped by their settings and the always-asked rows`
