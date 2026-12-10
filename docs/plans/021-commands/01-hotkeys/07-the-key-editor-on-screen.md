# 021/01/07 — The key editor on screen

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** ui, e2e, docs

The key editor drawn by every kit on the keys' section of the settings screen, after the section's settings (the
preset choice): the commands with their chords, a search, "Add a key" that records the next chord, a remove button
per chord, a warning under a reserved chord, a refusal under its row, "Reset to the layout", the dropped bindings and
the function-key notice. `show-keys` opens the settings at that section. The end-to-end flows run keyboard only; the
screenshot is added. The design: [`../00-design.md`](../00-design.md), "Implementation", "The UI" (the kit's
`KeyEditor`, `SettingsScreen` drawing a section's `editor`), "End to end" (`keys.spec.ts`, `screens.spec.ts`);
decision 9.

## Consumes

01/02: `KeyCommand::ShowKeys`. 01/06: `SectionEditor`, `SettingSectionView.editor`, `KeyEditorView`, `useKeyEditor`,
`KeyEditorModel`, `KeyRowModel`, `ChordModel`, `getKeyEditor`, `editKeymap`, `ui.keys.*`. As built: `kit/contract.ts`
(`ThemeKit`, `SettingsScreenProps`), `logic/models.ts` (`SettingsPageModel`), `logic/use-settings.ts`
(`useSettingsModel`, `currentFor`), `app/screen.tsx` (`SettingsSlot`, `useKeymap`'s options),
`app/use-settings-screen.ts`, `logic/use-keymap.ts` (`commandFor`, `KeymapOptions`), `themes/modern/` (`index.ts`,
`settings-screen.tsx`, `settings-page.tsx`, `search-field.tsx`, `settings-screen.css`), `test/plain-kit/index.tsx`,
`app/ui/e2e/settings.spec.ts` (the settings' fixtures and helpers), `e2e/core-mock.ts`, `e2e/screens.spec.ts`.

## Files

- `app/ui/src/kit/contract.ts` — `KeyEditorProps`, `ThemeKit.KeyEditor`, `SettingsScreenProps.editor`.
- `app/ui/src/logic/models.ts` — `SettingsPageModel.editor`; `app/ui/src/logic/use-settings.ts` — sets it from the
  section's `editor`; takes an `initialSection`.
- `app/ui/src/app/screen.tsx` — `KeyEditorSlot` (calls `useKeyEditor`, draws `kit.KeyEditor`), passed as the
  `SettingsScreen`'s `editor` when the page's editor is `keys`; `onShowKeys`.
- `app/ui/src/app/use-settings-screen.ts` — `showSection(id)`: opens the settings at a section.
- `app/ui/src/logic/use-keymap.ts` — `KeymapOptions.onShowKeys`; `case 'show-keys'`; its test.
- `app/ui/src/themes/modern/key-editor.tsx` (new), `key-editor.css` (new, imported by the kit as the other sheets),
  `key-editor.test.tsx` (new); `themes/modern/settings-page.tsx` — draws `editor` after the rows;
  `themes/modern/index.ts` — `KeyEditor`.
- `app/ui/src/test/plain-kit/index.tsx` — a plain `KeyEditor` and the `editor` slot.
- `app/ui/e2e/fixtures/keys.ts` (new) — `keysSettings()` (the settings with the section `module.hotkeys`, `editor:
  'keys'`, its preset choice), `keyEditor(over?)` (a `KeyEditorView`: rows Open (`Enter`, `⌘ArrowDown`), Copy (`F5`,
  `⇧⌘c`), New folder (`F7`, `⇧⌘n`), Keyboard shortcuts (none), a `⌘Space` warning on a row in the warning variant;
  the English of every core text it names in its dictionary).
- `app/ui/e2e/keys.spec.ts` (new); `app/ui/e2e/screens.spec.ts` — the key editor's image;
  `app/ui/e2e/screenshots/screens.spec.ts/modern/key-editor-{chromium,webkit}.png` (new, looked at before the
  commit).

## Produces

```ts
// app/ui/src/kit/contract.ts
export type KeyEditorProps = { readonly model: KeyEditorModel };
export type SettingsScreenProps = {
  readonly model: SettingsScreenModel;
  /** Drawn on the page after its rows: the section's editor; `null` for a section without one. */
  readonly editor: ReactNode;
};
export type ThemeKit = { /* … */ readonly KeyEditor: ComponentType<KeyEditorProps> };

// app/ui/src/logic/models.ts
export type SettingsPageModel = { /* … */ readonly editor: null | SectionEditor };

// app/ui/src/app/use-settings-screen.ts
// gains: readonly showSection: (id: string) => void  — opens the settings with `id` current (when loaded)
// and `section: null | string`, the section to open at, read once by `useSettingsModel` on mounting.

// app/ui/src/logic/use-keymap.ts
type KeymapOptions = { readonly onOpenSettings: () => void; readonly onShowKeys: () => void; readonly paused: boolean };
// commandFor: case 'show-keys' → onShowKeys()
```

- **`onShowKeys`** (`screen.tsx`): `settings.showSection(id)` where `id` is the section of the loaded settings whose
  `editor` is `keys`; nothing when there is none (the UI hardcodes no module id).
- **The modern `KeyEditor`**: a heading-less block under the page's rows: the notice (when any) as the page's notice
  box; a search field (`ui.keys.search`, the existing `search-field.tsx`); the list (`role="list"`) of rows, each the
  title (marked parts), the description, the chords as key caps (`keyLabel`) each with a remove button
  (`aria-label` = `removeLabel`), a warning under a reserved chord, "Changed" when `changed`, "No key" when none, the
  "Add a key" button that shows "Press the keys…" while recording, and the row's `problem` (`role="alert"`); then the
  dropped bindings as a list of sentences; then "Reset to the layout". While a row records, its button keeps the focus
  and the capture listener of `useKeyEditor` stops the `keydown` from reaching the settings screen, so Escape stops the
  recording and does not close the settings.
- **The plain kit** draws the same structure without styling, for the unit tests.
- Every text on screen comes from the UI's dictionary (`ui.keys.*`) or the core's texts; no command, chord or title is
  made up by the UI.

## Tests

- `app/ui/src/themes/modern/key-editor.test.tsx`: negative `a row without a chord says No key`, `no notice and no
  dropped list when the core gives none`; positive `draws each chord with its remove button named by the chord`,
  `a reserved chord shows its warning`, `a recording row says Press the keys…`, `a row's problem is an alert`.
- `app/ui/src/logic/use-settings.test.tsx`: positive `a section with an editor gives it to its page`, `the settings
  open at the asked section`.
- `app/ui/src/logic/use-keymap.test.tsx`: positive `show-keys calls onShowKeys and sends nothing`.
- `app/ui/src/app/screen.test.tsx`: positive `the keys section draws the key editor after its rows` (plain kit).
- `app/ui/e2e/keys.spec.ts` (mocked core, keyboard only; the settings opened by `⌘,`, the keys section reached by
  the arrows of the sections' list), `describe('negative cases')`: `a taken chord is refused under its row` (Add a
  key on New folder, `F5` → `edit_keymap` bind sent; the refusal `key-taken` with “F5 already runs “Copy”.” shown under
  the row, the row unchanged), `Escape stops recording and the settings stay open` (no `edit_keymap` sent),
  `a modifier alone keeps recording`; `describe('positive cases')`: `a recorded chord is bound` (Add a key on New
  folder, `Control+Meta+K` → bind `{ key: 'k', modifiers: ['control', 'command'] }`; the mocked answer pushes
  `keymap-changed` and the next `get_key_editor` shows `⌃⌘K` on the row), `remove sends unbind`
  (the remove button of `F7`), `reset sends reset`, `the search narrows the rows` (typing `copy`), `the function-key
  notice is shown` (an editor with `notice`), `show-keys opens the settings at the keys` (a keymap binding `F1` to
  `show-keys` in the fixture; `F1` → the keys section current).
- `app/ui/e2e/screens.spec.ts`: `key-editor looks the same` (the keys section with the warning variant).

## Checks

- `npx vitest run src/themes/modern/key-editor.test.tsx src/logic src/app src/kit` (in `app/ui`), `npm run lint:ts`,
  `npm run lint:code`, `npx knip`, `npm run test:cov` (the UI's coverage bar)
- `npm run test:e2e:update --workspace app/ui` for the new screenshot only (both images looked at), then
  `npm run test:e2e:ui` (every other screenshot unchanged, the settings' included: a section without an editor draws
  nothing more)

## Docs

`docs/architecture/README.md`, "UI": the kit's `KeyEditor`, the settings screen's editor slot, `show-keys`.

## Commit

`feat(ui): the key editor on the keys' settings section`
