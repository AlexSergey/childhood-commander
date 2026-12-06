# 003/04/01 — The settings' rows and the ⌘, key

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, app, ui

`⌘,` is bound in the core's default keymap to `OpenSettings`, a command the UI keeps for itself; `useSettings` turns
the settings the state already holds (step 01/07) into the rows the sheet draws, with the texts the core resolved.
Nothing is drawn yet: step 02 draws the sheet. The design: [`../00-design.md`](../00-design.md), "Implementation"
("The core": the keymap; "The UI": `useSettings`, `useKeymap`).

## Consumes

Step 01/03: `KeyCommand::OpenParent` and the keymap it extends (12 bindings), `useKeymap`'s `open-parent` case;
step 01/07: `CoreState.settings`, `setting-changed` kept in the state, `SettingView.shown`, `options`
(`SettingOption`), `problem` (`SettingProblemView`), `SettingValue` as `boolean | number | string`,
`core.ui.divider`, the fixture `settingsView`; plan 002: `send`, `updateSetting`, `useI18n` (`tText`), `useCore`.

## Files

- `crates/core/src/keymap.rs` — `KeyCommand::OpenSettings` (doc: "the UI opens its settings screen; the engine never
  receives it"); `default_keymap` binds `","` with `Modifier::Command` to it (a chord with a modifier, bound
  with the sibling of the `browse` helper that step 01/03 added for `⌘↑`).
- `app/ui/src/ipc/bindings.generated.ts` — regenerated: `{ "kind": "open-settings" }` in `KeyCommand`.
- `app/ui/src/logic/models.ts` — `ChoiceControl`, `ToggleControl`, `SettingRowModel` as the design writes them.
- `app/ui/src/logic/use-settings.ts` (new), `app/ui/src/logic/index.ts` — `useSettings`.
- `app/ui/src/logic/use-keymap.ts` — the options; `open-settings` calls `onOpenSettings`; `paused` stops matching.
- `app/ui/src/app/screen.tsx` — `useKeymap({ onOpenSettings: …, paused: false })`; the callback is a no-op until
  step 02 gives the screen its open state (this line is the only one step 02 replaces).
- `app/ui/src/test/fixtures.ts` — `⌘,` in the snapshot's keymap.

## Produces

```ts
// logic/use-keymap.ts
export const useKeymap: (options: { readonly onOpenSettings: () => void; readonly paused: boolean }) => void;
// logic/use-settings.ts
export const useSettings: () => readonly SettingRowModel[] | null;   // null while `CoreState.settings` is null
```

`useSettings()` lists the `shown` settings of kind `toggle` or `choice` of `CoreState.settings` in the core's order:
`label`, each option's `label` (from `SettingView.options`) and `problem` (`SettingView.problem.text`, or `null`)
are the core's `Text`s resolved with `tText`; no text key is built in the UI. `choose` and `set` send `update_setting`
through `send` and change nothing locally — the value changes when `setting-changed` arrives.

## Tests

- `crates/core/src/keymap.rs` — Negative: `the_default_keymap_binds_no_chord_twice` (kept). Positive:
  `the_default_keymap_binds_command_comma_to_open_settings`; `key_command_serializes_internally_tagged` adds
  `{"kind":"open-settings"}`; the length test goes from 12 to 13.
- `logic/use-settings.test.tsx` — Negative: `is null until the settings are loaded`,
  `never lists a hidden setting` (`core.ui.divider` absent), `choosing the current value sends nothing`,
  `a refused update shows the notice and keeps the old value`. Positive: `lists theme and language with the option
  labels the core gave`, `a problem is shown as the core's text`, `choose sends update_setting with the value`
  (`{ update: { key: 'core.ui.locale', value: 'en' } }`), `a toggle sends its new value`.
- `logic/use-keymap.test.tsx` — Negative: `command-comma never sends a command to the core`,
  `a key while paused sends nothing and calls nothing`. Positive: `command-comma calls onOpenSettings`.

## Checks

- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `npx vitest run src/logic src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`

## Docs

None (step 05/03 writes the architecture).

## Commit

`feat(ui): the settings' rows and the ⌘, key`

## Notes from the implementation

- `useSettings` is not re-exported from `logic/index.ts` yet: nothing imports it until step 02, and the unused-export check
  would fail; step 02 adds the line when `screen.tsx` uses it.
- `ChoiceControl` and `ToggleControl` are not exported from `models.ts` (only `SettingRowModel` names them).
- A setting of kind `number`, or a choice/toggle whose value has another type, is left out of the rows.
- The fixture dictionary gained the texts of the theme, language and demo-flag settings and the wrong-type problem.
