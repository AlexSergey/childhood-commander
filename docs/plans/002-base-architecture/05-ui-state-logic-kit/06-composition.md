# 002/05/06 — The composition and theme switching

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

`src/app/`: picks the kit by the core's theme setting, loads it as its own lazy chunk, swaps it at runtime with the
panels' state untouched, and lays the screen out through it. The start screen of plan 001 is replaced. The design:
[`../00-design.md`](../00-design.md), "Themes: the kit" ("Switching"); decision 2.

## Consumes

Step 02: `createCoreStore`, `connectCore`, `useCore`; step 03: every hook; step 04: `KitProvider`, `useKit`,
`ThemeName`; step 05: `modernKit`; plan 04/03: `I18nProvider`.

## Files

- `app/ui/src/app/themes.ts` — `THEME_LOADERS: Readonly<Record<ThemeName, () => Promise<ThemeKit>>>` (`modern` →
  `import('../themes/modern')`), `loadKit(name)`.
- `app/ui/src/app/use-theme-kit.ts` — `useThemeKit(theme, loaders = THEME_LOADERS)`, with `loaders: Readonly<Record<
  string, () => Promise<ThemeKit>>>`: the loaded kit, the previous one kept on screen while the next loads; a name
  missing from `loaders` loads `modern`. `App` takes `loaders` as a prop with the same default, so a test can add a
  second kit.
- `app/ui/src/test/plain-kit/index.tsx` — created here, minimal: `plainKit = { name: 'modern', … } satisfies ThemeKit`
  (plain unstyled elements; it borrows a shipped name for the type and is never in `THEME_LOADERS`). Step 05/07
  completes it; no other test kit is written.
- `app/ui/src/app/screen.tsx` — `Screen`: `useKeymap()`, then `kit.Frame` (its `title` from the state's `appInfo` and
  `ui.app.version`) with `kit.Panel` (left, right, each with `kit.ZoneTabs`), `kit.ActionBar`, `kit.Progress` for a
  running operation, and each open module view in `kit.Dialog` + `kit.ModuleView`, and `notice` from `useNotice()`.
- `app/ui/src/app/app.tsx` — `App({ store })`: `connectCore` once, `I18nProvider` with the core's dictionary and
  locale, `KitProvider` with the theme's kit, `data-theme` on the root element; "Connecting to the core…" until the
  snapshot and the dictionary are in. Replaces `src/app.tsx` and `src/app.test.tsx` (moved, not duplicated).
- `app/ui/src/main.tsx` — creates the store, renders `App`.
- `app/ui/src/styles.css` — only the page reset; the colours move into the kits.
- `app/ui/e2e/core-mock.ts` — answers `subscribe` (keeps the channel; `transformCallback` returns an id and the mock
  delivers messages to it), `hello` and `get_dictionary`; the smoke spec and its screenshot updated, and looked at in
  both engines.
- `app/ui/src/test/fixtures.ts` — extended (created by step 05/02) with what the composition's tests need.

## Produces

`App`, `Screen`, `useThemeKit`, `THEME_LOADERS`: the screen plan 06 drives end to end and plan 003 designs.

## Tests

- Negative: `shows connecting until the snapshot and the dictionary are in`, `an unknown theme loads modern`,
  `a refused command shows the core's text and changes nothing else`.
- Positive: `draws both panels through the kit`, `swaps the kit on theme-changed and keeps the panels' state` (`App`
  given `loaders` with `plain` → `plainKit`, then a `theme-changed` to `plain`),
  `loads the new dictionary on locale-changed`, `shows a module view in a dialog and closes it`.

## Checks

- `npx vitest run src/app` (in `app/ui`), `npm run test:ui` (all UI unit tests still pass)
- `npm run test:e2e:ui` (the smoke on the new screen; screenshots updated with `npm run test:e2e:update --workspace
  app/ui` and every new image looked at)
- `npm run lint:ts`, `npm run lint:code`, `npm run knip`, `npm run build --workspace app/ui` (one chunk per theme in
  `dist/`)

## Docs

None (plan 07).

## Commit

`feat(ui): compose the screen through the theme kit, switched at runtime`

## Notes from the implementation

- The screen draws `kit.ModuleView` only: the kit's module view brings its own dialog. A loader that fails falls back to
  modern with a notice (`ui.app.theme-failed`); if modern fails too, the app shows an alert (`ui.app.kit-failed`)
  instead of loading forever.
- The title comes from the dictionary (`ui.app.title`). `app.tsx` moved into `src/app/`.
