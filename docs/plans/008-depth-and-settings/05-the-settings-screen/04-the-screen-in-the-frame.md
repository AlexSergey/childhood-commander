# 008/05/04 — The screen in the window

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui, e2e

The settings screen takes the sheet's place: the kit contract names `SettingsScreen`, the frame draws it in place of
the panels and the action bar and keeps the panels mounted, `inert` and hidden; the gear becomes a toggle shown
pressed; the screen mounts `SettingsSlot`, which builds the model; the plain kit draws the same model unstyled. The
sheet, its CSS and tests, and `useSettings` are removed. The e2e spec of the settings follows the screen with its
screenshot taken again; its full rewrite is plan 06's. The design: [`../00-design.md`](../00-design.md), "The
settings screen" ("Where it lives", "Opening and closing"), "Implementation" ("The UI": `kit/contract.ts`, `app/`,
the plain kit, the modern kit's "removed" and `frame.tsx`; "Tests": the frame in `modern.test.tsx`,
`app/screen.test.tsx`, `app/kit-swap.test.tsx`); decision 2; agent's calls 12, 14, 15, 19 and 23 of the design;
agent's calls 4 and 5 of [`readme.md`](./readme.md); review focus 2 and 7 of [`../readme.md`](../readme.md).

## Consumes

Step 05/02: `useSettingsModel`, `SettingsScreenModel`; step 05/03: `SettingsScreen`, `SettingsScreenProps`. Plan 04:
`frame.tsx` and `modern.css` in the new look (the title strip's ghost icon button for the gear, the frame's grid).
Step 02/02: `dictionary()` of `e2e/fixtures/browse.ts` with `demo.flag.description`, `demo.module.name` and
`demo.module.description`, so the module section of the shared `settingsView` never shows a raw key. Plan 003:
`useKeymap({ onOpenSettings, paused })`, `useSettingsScreen`, `Screen`, the plain kit, `e2e/open-browse.ts`.

## Files

- `app/ui/src/kit/contract.ts` — `FrameProps.settingsButton = { label; pressed; press }`, `FrameProps.settings` (the
  screen while open; drawn in place of the panels and the action bar), `ThemeKit.SettingsScreen` replacing
  `SettingsSheet`; `SettingsSheetProps` removed.
- `app/ui/src/app/use-settings-screen.ts` — `toggle` added.
- `app/ui/src/app/screen.tsx` — `SettingsSlot`, the gear's `pressed` and `press`, `paused`.
- `app/ui/src/themes/modern/frame.tsx` — the settings slot (`<div className="mk-frame-settings">`) in the `panels` grid
  area, laid over the panels; the panels' `<main>` and the action bar `inert` and `data-covered` while `settings` is not
  `null`; the gear `aria-pressed={pressed}` and `onClick` focusing itself then calling `press`.
- `app/ui/src/themes/modern/modern.css` — `.mk-frame-settings` takes `grid-area: panels` (one grid item cannot take
  the panels' and the action bar's rows with the notice and operation rows between them); `[data-covered]` is
  `visibility: hidden` (laid out, so the lists keep their scroll). The action bar keeps its row, hidden: the frame's
  rows and the panels' height never change while the settings are open, so the virtual lists ask for no rows
  (`show_rows`) and come back as they were; the notice and operation lines stay visible between the screen and the
  hidden action bar.
- `app/ui/src/themes/modern/index.ts` — `SettingsScreen`; no `settings-sheet.css`.
- Removed: `app/ui/src/themes/modern/settings-sheet.tsx`, `settings-sheet.css`, `settings-sheet.test.tsx`; `useSettings`
  and its tests in `logic/use-settings.ts` and `.test.tsx`; its export in `logic/index.ts`.
- `app/ui/src/test/plain-kit/index.tsx` — `SettingsScreen` and `Frame` as the design writes them: a `<section
aria-label={title}>`, a Back `<button>`, an `<input type="search">` labelled by `ui.settings.search.label`, a
  `<nav>` of section buttons with `aria-current="page"`, then the page (`<h1>` with its `<mark>`s, the description,
  the notice as `<p role="status">`, each row a `role="group"` labelled by its label, its inputs `disabled` when
  read-only) or `<h1>{nothing}</h1>`; its `Frame` draws `settings` in place of the panels, which get `hidden`, and its
  gear button carries `aria-pressed`.
- `app/ui/src/themes/modern/modern.test.tsx`, `app/ui/src/app/screen.test.tsx`, `app/ui/src/app/kit-swap.test.tsx`,
  `app/ui/src/app/app.test.tsx` — the sheet's `dialog` becomes the screen's `region` named "Settings".
- `app/ui/e2e/settings.spec.ts` — today's tests on the screen (`getByRole('region', { name: 'Settings' })`, the gear
  by its name), the screenshot `settings` taken again.
- `app/ui/e2e/screenshots/settings.spec.ts/modern/settings-{webkit,chromium}.png` — rewritten.

## Produces

```ts
// kit/contract.ts
export type FrameProps = {
  // …as today, with:
  /** The settings screen while it is open, drawn in place of the panels and the action bar; `null` while closed. */
  readonly settings: ReactNode;
  /** The gear at the right end of the window's strip: shown pressed while the settings are open. */
  readonly settingsButton: { readonly label: string; readonly press: () => void; readonly pressed: boolean };
};
export type ThemeKit = { /* …, */ readonly SettingsScreen: ComponentType<SettingsScreenProps> /* , … */ };

// app/use-settings-screen.ts
export const useSettingsScreen: () => {
  readonly close: () => void;
  readonly open: boolean;
  readonly show: () => void;
  readonly toggle: () => void;
};
```

- `Screen`: `const loaded = useCore((state) => state.settings !== null)`; `const shown = screen.open && loaded`
  (agent's call 5). `settingsButton={{ label: t('ui.kit.settings'), pressed: shown, press: screen.toggle }}`,
  `settings={shown ? <SettingsSlot close={screen.close} /> : null}`, `useKeymap({ onOpenSettings: screen.show,
paused: shown })`. `SettingsSlot` calls `useSettingsModel({ close })` and draws `<kit.SettingsScreen model={model}
/>`, nothing while the model is `null`. Each opening mounts it again, so it starts on the first section with an
  empty query (agent's call 14 of the design).
- The panels stay mounted under the screen and keep taking the core's events; the notice line and the operation line
  stay visible under it (agent's call 12 of the design).

## Tests

- `themes/modern/modern.test.tsx` — Negative: `the panels are inert and hidden while the settings are shown` (the
  panels' area and the action bar have `inert` and `data-covered`; without `settings` neither). Positive: `the gear
shows pressed while the settings are open` (`aria-pressed` `true` / `false`; a click calls `press` after taking the
  focus). Today's settings-button tests follow the new prop names.
- `app/screen.test.tsx` — Negative: `keys do not reach the core while the settings are open`, `with the settings
refused at the start the gear opens nothing and the keys still reach the core`, `opening the settings sends no
command`, `draws no settings before the gear is used`. Positive: `the gear toggles the settings` (open, pressed;
  pressed again, closed, the panels' area no longer `inert`), `⌘, opens the settings`, `the settings screen starts
fresh on every opening` (a query typed and Demo opened; closed by Back and opened again: General current, the
  search empty), `Escape and the Back button close it and give the focus back to the gear`.
- `app/kit-swap.test.tsx` — Positive: `draws every element of the contract` includes the gear and the settings screen
  in both kits; `opening the settings and choosing a language send the same commands`; `the settings screen of both
kits from one model` (the same sections, the same rows with their marks for the query "lang", the same notice for
  a read-only file).
- `app/app.test.tsx` — `choosing a language sends update_setting core.ui.locale and the screen follows the new
dictionary` on the screen's `region`.
- `e2e/settings.spec.ts` — today's tests on the screen; `the settings look the same` (screenshot `settings`).

## Checks

- `npx vitest run src/app src/themes src/kit src/logic src/test` (in `app/ui`), `npm run lint:ts`, `npm run
lint:code`, `npx knip` (nothing left of the sheet)
- `npm run test:cov:ui` (90 % kept)
- `npx playwright test e2e/settings.spec.ts --update-snapshots=all` (in `app/ui`), every changed image looked at in
  both engines; then `npm run test:e2e:ui` passes; no screenshot file is deleted
- `npm run pre-push` (the end of the plan)

## Docs

None (plan 06).

## Commit

`feat(ui): the settings screen in place of the panels, opened and closed by the gear`
