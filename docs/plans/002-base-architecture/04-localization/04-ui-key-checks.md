# 002/04/04 — The UI's texts and their checks

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

The UI's side of the checks: no key of `locales/en.json` unused, every locale file holds only known keys with the same
placeholders as English, and the current screen's words move into the dictionary. A missing English UI key is a
compile error already (`UiKey`). The design: [`../00-design.md`](../00-design.md), "Localization" ("Checks").

## Consumes

Step 03: `UiKey`, `useI18n`, `I18nProvider`, `locales/en.json`.

## Files

- `app/ui/src/test/translations.ts` — `checkTranslation(english, translation): readonly TranslationProblem[]` (the
  UI twin of the core's check: unknown keys, changed placeholders), test-only.
- `app/ui/src/i18n/keys.test.ts` — reads `src/**/*.{ts,tsx}` (not tests, not generated) with `node:fs`, collects the
  `'ui.…'` literals, compares them with `en.json` both ways; runs `checkTranslation` over every other
  `src/locales/*.json` (none yet).
- `app/ui/src/app.tsx` — "Connecting to the core…" and "Version …" come from `t('ui.app.connecting')` and
  `t('ui.app.version', { version: { kind: 'text', value: info.version } })` (an `Args` value is a `TextArg`) (the screen
  is replaced in plan 05; its words stay keys from now on).
- `app/ui/src/main.tsx`, `app/ui/src/app.test.tsx` — wrap the app in `I18nProvider` with an empty core dictionary and
  English (the core's dictionary is loaded by plan 05).

## Produces

The rule every later UI step follows: a new UI text is a key in `en.json`, used through `t()` with a literal key.

## Tests

- Negative: `every key of en.json is used in the source`, `every key used in the source is in en.json`,
  `a translation with an unknown key is reported`, `a translation that drops a placeholder is reported`.
- Positive: `every shipped translation passes the check`, `the start screen's words come from the dictionary`.

## Checks

- `npx vitest run src/i18n src/app.test.tsx` (in `app/ui`), `npm run test:e2e:ui` (the smoke still shows the same
  words)
- `npm run lint:ts`, `npm run lint:code`, `npm run knip`

## Docs

- [`../../../testing.md`](../../../testing.md), "Where things live": the key checks of the core and of the UI.

## Commit

`feat(ui): the start screen's words from the dictionary, with the key checks`

## Notes from the implementation

- knip reported unused re-exports of the i18n barrel; they were trimmed in step 07/04.
