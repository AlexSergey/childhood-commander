# 002/04/03 — `t()` in the UI

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

The UI resolves a key with a small function of its own: `{name}` placeholders, plural forms by `Intl.PluralRules`,
sizes, counts and dates by `Intl` in the locale. No i18n library. The design: [`../00-design.md`](../00-design.md),
"Localization"; agent's call 5 of the design.

## Consumes

Plan 01/09: the generated `Text`, `TextArg`, `Dictionary`, `Locale` types.

## Files

- `app/ui/src/locales/en.json` — the UI's own texts, flat, keys `ui.<group>.<name>`; starts with the app's existing
  words (`ui.app.connecting`, `ui.app.version`) and the ones plan 05 needs are added there by its steps.
- `app/ui/src/i18n/keys.ts` — `export type UiKey = keyof typeof en` (imported `with { type: 'json' }`).
- `app/ui/src/i18n/translate.ts` — `translate`, `translateText`.
- `app/ui/src/i18n/plural.ts` — `pluralKey(dictionary, key, count, locale)`.
- `app/ui/src/i18n/format.ts` — `formatCount`, `formatSize`, `formatDate`.
- `app/ui/src/i18n/i18n-context.tsx` — `I18nProvider`, `useI18n`.
- `app/ui/src/i18n/index.ts` — the folder's public exports.
- Tests next to each file.

## Produces

```ts
export type UiKey = keyof typeof en;
export type Args = Readonly<Record<string, TextArg>>;

/** `{name}` replaced by its formatted argument; the plural form chosen by the `count` argument; the key itself when
 *  missing from both the locale and English. */
export const translate = (dictionary: Dictionary, locale: Locale, key: string, args?: Args): string;
export const translateText = (dictionary: Dictionary, locale: Locale, text: Text): string;

/** `key.<category>` for `Intl.PluralRules(locale).select(count)` when present, else `key.other`, else `key`. */
export const pluralKey = (dictionary: Dictionary, key: string, count: number, locale: Locale): string;

export const formatCount = (count: number, locale: Locale): string;          // Intl.NumberFormat
export const formatSize = (bytes: number, locale: Locale): string;           // decimal units, as Finder: "59.87 GB"
export const formatDate = (secs: number, locale: Locale): string;            // Intl.DateTimeFormat, medium

export type I18n = {
  readonly locale: Locale;
  readonly t: (key: UiKey, args?: Args) => string;
  readonly tText: (text: Text) => string;
};
/** The core's dictionary (from `get_dictionary`) and the UI's own, merged; English fills what a locale lacks. */
export const I18nProvider: (props: { readonly core: Dictionary; readonly locale: Locale;
                                     readonly children: ReactNode }) => ReactElement;
export const useI18n = (): I18n;
```

A `TextArg` is formatted by its kind: `count` → `formatCount`, `size` → `formatSize`, `date` → `formatDate`, `path`
and `text` as they are.

## Tests

`describe('negative cases')` first, then `describe('positive cases')`, in each test file:

- Negative: `shows the key when it is missing everywhere`, `leaves an unknown placeholder as written`,
  `falls back to .other when the locale's category is missing`, `falls back to English for a missing key`,
  `throws when useI18n is used outside its provider`.
- Positive: `replaces placeholders with formatted arguments`, `picks .one and .other in English`,
  `picks .few in Russian` (a fixture Russian dictionary), `formats sizes in decimal units`,
  `formats dates in UTC in tests`, `translates a Text from the core`, `t() resolves a UI key`.

## Checks

- `npx vitest run src/i18n` (in `app/ui`)
- `npm run lint:ts`, `npx eslint app/ui/src/i18n`

## Docs

None (plan 07 describes the UI's folders).

## Commit

`feat(ui): t() with plural forms and Intl formats`

## Notes from the implementation

- English fills a missing key in `I18nProvider`, which merges the UI's English dictionary under the core's; `translate`
  itself returns the key when it is missing.
- Sizes use the `Intl` unit style in steps of 1000 with two fraction digits.
