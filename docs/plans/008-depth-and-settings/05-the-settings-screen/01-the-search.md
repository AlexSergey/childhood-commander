# 008/05/01 — The settings search

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

The search of the settings screen as a pure function over the core's translated texts: a section is kept when its
title or one of its settings' labels or descriptions holds the query, case not mattering, the query trimmed; every
match is a range of the text, so the page can mark it. No React, no state, no dictionary: the model (step 02) hands
it the texts already translated. The design: [`../00-design.md`](../00-design.md), "The settings screen" ("Search"),
"Implementation" ("The UI": `logic/settings-search.ts`; "Tests": `logic/settings-search.test.ts`); decision 5;
review focus 4 of [`../readme.md`](../readme.md).

## Consumes

Nothing of this plan: the types are the search's own. `TextPart` is declared in `logic/models.ts` by this step
(step 02 adds the screen's other types beside it).

## Files

- `app/ui/src/logic/settings-search.ts` (new) — the four functions and their types, pure.
- `app/ui/src/logic/settings-search.test.ts` (new).
- `app/ui/src/logic/models.ts` — `TextPart`.

## Produces

```ts
// logic/models.ts
/** A run of a text; `mark` when the settings search found it. */
export type TextPart = { readonly mark: boolean; readonly text: string };

// logic/settings-search.ts
/** A run of a text in UTF-16 offsets, `end` exclusive. */
export type SearchRange = { readonly end: number; readonly start: number };
export type SearchSection = {
  readonly id: string;
  readonly settings: readonly { readonly description: string; readonly key: string; readonly label: string }[];
  readonly title: string;
};
export type SettingMatch = {
  readonly description: readonly SearchRange[];
  readonly key: string;
  readonly label: readonly SearchRange[];
};
/** A section the query found: the matching settings only, in the core's order. */
export type SectionMatch = {
  readonly id: string;
  readonly settings: readonly SettingMatch[];
  readonly title: readonly SearchRange[];
};

export const normalizeQuery: (query: string) => null | string;
export const findRanges: (text: string, query: string) => readonly SearchRange[];
export const searchSettings: (query: string, sections: readonly SearchSection[]) => readonly SectionMatch[];
export const markParts: (text: string, ranges: readonly SearchRange[]) => readonly TextPart[];
```

- `normalizeQuery` trims; `null` when what is left is empty. Only `searchSettings` calls it; `findRanges` takes the
  query as given.
- `findRanges` lower-cases both with `toLowerCase()` (no locale) and returns every non-overlapping range, left to
  right, the next search starting at the end of the last match. When `text.toLowerCase().length !== text.length`
  (`İ` becomes two code units), offsets in the lower-cased text do not map to the text, so a match gives one range
  `{ start: 0, end: text.length }` and no match gives none: never a wrong mark. An empty query gives `[]`.
- `searchSettings`: a blank query gives `[]`. A section is kept when its title has a range or at least one of its
  settings has a range in its label or description; `settings` keeps only those settings. The key of a setting is
  never searched, nor an option's label (the model passes none). Sections and settings keep the order given.
- `markParts`: the text cut at the ranges into marked and unmarked parts, no empty part; no range gives one unmarked
  part of the whole text (`[{ mark: false, text }]`), an empty text gives `[]`.

## Tests

`logic/settings-search.test.ts`, `describe('settingsSearch')`. Sections of the test: General (`Theme` "The look of
the whole window.", `Language` "The language of the app's texts. …") and a module section `Demo` (`Demo flag` "Turns
the demo on.").

- Negative: `a blank query finds nothing` (`''` and `'   '` give `[]`, `normalizeQuery('  ')` is `null`), `a query that
matches nothing keeps no section` (`'xyz'` → `[]`), `the setting key is not searched` (`'core.ui'` → `[]`), `a
section matching nothing is left out` (`'flag'` keeps only `module.demo`), `a text whose lower case changes its
length is not marked wrongly` (`findRanges('İstanbul', 'stan')` is `[{ start: 0, end: 8 }]`, `findRanges('İx',
'q')` is `[]`).
- Positive: `upper or lower case does not matter` (`'LANG'`, `'lang'` and `'Lang'` give the same ranges), `the query
is trimmed` (`'  lang '` equals `'lang'`), `a description matches` (`'window'` keeps General with `core.ui.theme`,
  its label ranges `[]`, its description ranges `[{ start: 22, end: 28 }]`), `every match is ranged`
  (`findRanges('a banana', 'an')` is `[{ start: 3, end: 5 }, { start: 5, end: 7 }]`; `findRanges('aaa', 'aa')` is
  `[{ start: 0, end: 2 }]`), `sections and settings keep the core's order` (`'the'` keeps General then Demo, Theme
  before Language), `a section is kept by its title alone with no matching setting` (`'gener'` keeps General with
  title ranges `[{ start: 0, end: 5 }]` and `settings: []`), `markParts splits a text at its ranges` (`markParts('a
banana', [{ start: 3, end: 5 }])` is `[{ text: 'a b', mark: false }, { text: 'an', mark: true }, { text: 'ana',
mark: false }]`; no ranges gives one unmarked part; a range at the start and one at the end give no empty part).

## Checks

- `npx vitest run src/logic/settings-search.test.ts` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npx knip` (the functions are used by their test until step 02 uses them)

## Docs

None (plan 06).

## Commit

`feat(ui): the settings search, a pure function over the core's texts`
