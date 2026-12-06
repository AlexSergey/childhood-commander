# 003/04/02 — The settings sheet

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

The kit contract gains the settings sheet and the settings button; the modern kit draws the sheet as a modal
`<dialog>` over the panels and the button at the top right of the window's strip; the screen keeps the sheet open or
closed, opens it from the button and `⌘,`, closes it on `Escape` and its close button. The design:
[`../00-design.md`](../00-design.md), "The window", "Implementation" ("The UI": "The settings screen", the kit
contract); decision 3; agent's call 15 of the design; the agent's calls of [`readme.md`](./readme.md).

## Consumes

Step 04/01: `useSettings`, `useKeymap({ paused, onOpenSettings })`, `SettingRowModel`; step 01/07: the fixture
`settingsView` and the mocks' `get_settings` answer; step 02/04: the gear icon (`Icon`, `'gear'`); step 03/01: the
`Frame`'s top strip (`data-tauri-drag-region`); step 03/05: `FrameProps.divider`.

## Files

- `app/ui/src/kit/contract.ts` — `SettingsSheetProps`, `ThemeKit.SettingsSheet`, `FrameProps.settingsButton` and
  `FrameProps.settings` as the design writes them.
- `app/ui/src/app/use-settings-screen.ts` (new) — the open state; `show` only opens (the settings are already in
  the state).
- `app/ui/src/app/screen.tsx` — the button, the sheet slot (`null` while closed), `paused` and `onOpenSettings`.
- `app/ui/src/themes/modern/settings-sheet.tsx` (new) — a `<dialog>` opened with `showModal()`, labelled by its title,
  a close button (`ui.kit.close`), the rows: label left, control right, the problem line under the row.
- `app/ui/src/themes/modern/setting-control.tsx` (new) — a segmented control (`role="radiogroup"`, arrow keys move
  the choice) for up to 3 options, a native `<select>` above 3, a switch (`role="switch"`, `aria-checked`) for a
  toggle; each labelled by its row's label.
- `app/ui/src/themes/modern/settings-sheet.css` (new) — semantic tokens only; imported by `index.ts`.
- `app/ui/src/themes/modern/frame.tsx` — the settings button, gear icon, `aria-label` the button's label, no
  `data-tauri-drag-region` attribute (Tauri drags only on the element that carries it, step 03/01), at the right end
  of the strip; draws `settings`.
- `app/ui/src/themes/modern/index.ts` — `SettingsSheet`.
- `app/ui/src/test/plain-kit/index.tsx` — its own `SettingsSheet` (a `<dialog>` with radio buttons, a checkbox) and
  the button in its `Frame`.
- `app/ui/src/locales/en.json` — `ui.kit.settings` ("Settings", the button), `ui.settings.title` ("Settings").

## Produces

```ts
// app/use-settings-screen.ts
export const useSettingsScreen: () => {
  readonly close: () => void; readonly open: boolean; readonly show: () => void };
```

- The sheet draws the rows `useSettings()` gives; they are in the state from the start (step 01/07). Should the
  start's `get_settings` have been refused, the sheet still opens with its title and close button and no rows, so
  the keys are never paused behind an invisible sheet.
- `Escape` reaches the `<dialog>`'s `cancel` event: prevented and turned into `onClose`, so the screen's state is the
  only truth. Closing gives the focus back to the element focused before `show` (agent's call 6).
- While open, `paused: true`: no key reaches the core, `⌘,` included; a module view pauses as before.

## Tests

- `themes/modern/settings-sheet.test.tsx` — Negative: `an empty sheet still has its title and close button`,
  `a choice of more than three options is a select, not a segmented control`, `no problem line without a problem`.
  Positive: `draws a row per setting with its label and control`, `the segmented control chooses on click and on
  arrow keys`, `the switch sets the opposite value`, `Escape calls onClose once`, `the problem line shows its text`.
- `themes/modern/modern.test.tsx` (or the frame's own test file if plan 03 split it) — Positive: `the settings
  button is outside the drag region and opens the settings` (the button carries no `data-tauri-drag-region`).
- `app/screen.test.tsx` — Negative: `keys do not reach the core while the sheet is open`, `with the settings refused
  at the start the sheet opens empty and closes on Escape`, `opening the sheet sends no command`. Positive: `the
  button opens the sheet with the settings`,
  `command-comma opens the sheet`, `Escape and the close button close it and give the focus back to the button`.
- `app/app.test.tsx` — Positive: `choosing a language sends update_setting core.ui.locale and the screen follows
  the new dictionary`: the mock answers `update_setting` with `setting-changed` then `locale-changed` (`ru`, as the
  existing `events.localeChanged` fixture; the test's settings view adds `ru` to the locale's options, and `ru` has
  its own fixture dictionary, as the test `loads the new dictionary on locale-changed` does); the sheet's labels and the panels' status are awaited in its texts.
- `app/kit-swap.test.tsx` — Positive: `opening the settings and choosing a language send the same commands`
  (`update_setting`), and `draws every element of the contract` includes the button and the sheet.
- No literal string: every text above comes from `en.json` or the core's dictionary (`i18n/keys.test.ts`).

## Checks

- `npx vitest run src/themes src/app src/kit` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npm run test:cov:ui` (90 % kept)
- `npm run test:e2e:ui`; the screenshots of `smoke.spec.ts` and `demo.spec.ts` change with the button: rewritten with
  `npm run test:e2e:update --workspace app/ui` in this commit and each one looked at

## Docs

None (step 05/03).

## Commit

`feat(ui): the settings sheet and its button in the window's strip`

## Notes from the implementation

- `SettingsSheet` gets the close button's label from `ui.kit.close` through `useI18n` (as `Dialog` does); the title comes in as a prop.
- `ChoiceControl` and `ToggleControl` are now exported from `models.ts`: `setting-control.tsx` names them.
- The sheet restores the focus itself on unmount (as `Dialog`), so the screen keeps only the open state; the plain kit's sheet
  is a plain `<dialog open>` and does not handle `Escape`, so the screen tests that close it use the modern kit.
- The segmented control is a `radiogroup` of `role="radio"` buttons with a roving `tabindex`; the arrow keys wrap around.
