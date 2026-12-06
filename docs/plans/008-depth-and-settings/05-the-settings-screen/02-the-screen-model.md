# 008/05/02 — The settings screen's model

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

Everything the settings screen draws, as one model built by one hook from the core's `SettingsView`: the sections in
the core's order, the current one, the page of its rows with their descriptions and controls, the file's notice, and
the search with its query, its counts, its marks and its "nothing matches". The query and the current section are
the hook's own React state, so each mount starts fresh. The old sheet keeps working on the new row model until step
04 replaces it. The design: [`../00-design.md`](../00-design.md), "The settings screen" ("Search", "The settings
file"), "Implementation" ("The UI": `logic/models.ts`, `logic/use-settings.ts`, the new `ui.*` texts; "Tests":
`logic/use-settings.test.tsx`); decision 5; agent's calls 14, 21 and 22 of the design; agent's calls 1, 5, 6 and 7
of [`readme.md`](./readme.md); review focus 3 and 4 of [`../readme.md`](../readme.md).

## Consumes

Step 05/01: `searchSettings`, `markParts`, `normalizeQuery`, `TextPart`. Plan 02: `SettingView.section`,
`SettingView.description`, `SettingsView.readOnly`, `SettingsView.notice` (`SettingsNotice { title, text }`),
`SettingsView.sections` (`SettingSectionView { id, kind, title, description }`), the regenerated
`ipc/bindings.generated.ts`, `settingsView` of `src/test/fixtures.ts` with its sections and descriptions. Plan 03 (step
03/02): `disabled` on `ChoiceControl` and `ToggleControl` (`logic/models.ts`) and `SettingControl` honouring it; this
step only sets it from `readOnly` and never adds the field again.

## Files

- `app/ui/src/logic/models.ts` — `SettingRowModel` changed; `SettingsSectionModel`, `SettingsPageModel`,
  `SettingsSearchModel`, `SettingsNoticeModel`, `SettingsScreenModel` (new), as the design writes them.
- `app/ui/src/logic/use-settings.ts` — `useSettingsModel` (new); the row builder shared by it and `useSettings`;
  `useSettings` kept for the sheet until step 04 removes it, returning the new row model.
- `app/ui/src/logic/index.ts` — exports `useSettingsModel`.
- `app/ui/src/locales/en.json` — `ui.settings.search.none` "Nothing matches “{query}”", `ui.settings.search.hint`
  "Esc clears the search." (the two the model uses; the kit's texts come with step 03).
- `app/ui/src/themes/modern/settings-sheet.tsx`, `app/ui/src/test/plain-kit/index.tsx` — a row's label drawn as its
  parts' text joined (`row.label.map((part) => part.text).join('')`); nothing else changes, so no screenshot does.
- `app/ui/src/themes/modern/settings-sheet.test.tsx`, `app/ui/src/app/kit-swap.test.tsx` — rows built in the new
  shape where a test builds one.
- `app/ui/src/test/fixtures.ts` — `readOnlySettingsView` (new): `settingsView` (with plan 02's sections and
  descriptions) with `file: 'newer-version'`, `readOnly: true` and the notice `core.setting.file.newer-version.title`
  and `core.setting.file.read-only.text`; the dictionary gains those two English texts.
- `app/ui/src/logic/use-settings.test.tsx` — rewritten for `useSettingsModel`; the `useSettings` cases kept until
  step 04 as `describe('useSettings')`.

## Produces

```ts
// logic/models.ts
export type SettingRowModel = {
  readonly control: ChoiceControl | ToggleControl;
  /** One unmarked part when no query is active. */
  readonly description: readonly TextPart[];
  readonly key: string;
  readonly label: readonly TextPart[];
  /** What is wrong with the stored value, in the core's words; `null` when nothing. */
  readonly problem: null | string;
};
export type SettingsSectionModel = {
  readonly current: boolean;
  readonly id: string;
  readonly kind: 'core' | 'module';
  /** While a query is active: its matching settings (0 when listed by its title alone); `null` otherwise. */
  readonly matches: null | number;
  /** Makes it current; the query stays. */
  readonly open: () => void;
  readonly title: string;
};
export type SettingsPageModel = {
  readonly description: string;
  readonly id: string;
  /** While a query is active: the matching rows only, or all of them when the section is listed by its title alone. */
  readonly rows: readonly SettingRowModel[];
  readonly title: readonly TextPart[];
};
export type SettingsSearchModel = {
  /** The trimmed query is not blank. */
  readonly active: boolean;
  readonly change: (query: string) => void;
  /** "Esc clears the search." while active; `null` otherwise. */
  readonly hint: null | string;
  /** "Nothing matches “x”" when nothing matches; `null` otherwise. */
  readonly nothing: null | string;
  readonly query: string;
};
export type SettingsNoticeModel = { readonly text: string; readonly title: string };
export type SettingsScreenModel = {
  readonly close: () => void;
  readonly notice: null | SettingsNoticeModel;
  readonly page: null | SettingsPageModel;
  /** Only the matching ones while a query is active. */
  readonly sections: readonly SettingsSectionModel[];
  readonly search: SettingsSearchModel;
  readonly title: string;
};

// logic/use-settings.ts
export const useSettingsModel: (options: { readonly close: () => void }) => null | SettingsScreenModel;
```

- `null` while `state.settings` is `null`. Otherwise the sections are `SettingsView.sections` in their order (`kind`
  `'core'` or `'module'`, `title` through `tText`); the rows of a section are the shown settings whose `section` is
  its `id`, in the core's order, built as today (a choice or a toggle; anything else left out) with `description`
  through `tText` and `disabled` = `readOnly` on the control. A read-only file's controls also send nothing when
  called (the kit disables them; the hook does not rely on it).
- The search input of step 01 is built from the translated texts of the sections and their rows (labels and
  descriptions; never option labels or keys). The query is kept as typed; `active` is `normalizeQuery(query) !==
null`; the marks use the trimmed query.
- The current section: the stored id when listed (every section without a query, the matching ones with one), else
  the first listed one; `search.change(next)` stores the id that is current under the next query, so clearing it
  keeps that section current (agent's call 1). `open()` of a section stores its id and leaves the query.
- `page` is `null` only when nothing is listed. Its `title` is marked by the title's ranges; its `rows` are the
  matching rows with their marks, or every row unmarked when the section is listed by its title alone;
  without a query every row with one unmarked part per text.
- `matches` is `null` without a query, else the count of the section's matching settings.
- `nothing` is `t('ui.settings.search.none', { query: { kind: 'text', value: trimmed } })` when the query is active and
  no section is listed; `hint` is `t('ui.settings.search.hint')` while active.
- `notice` is `SettingsView.notice` with both texts through `tText`; `title` is `t('ui.settings.title')`; `close` is
  the option passed in.

## Tests

`logic/use-settings.test.tsx`, `describe('useSettingsModel')`, rendered with `renderHook` in the core wrapper over
`settingsView` (General: theme, language; Demo: `demo.flag`, which has a problem) and the hidden divider.

- Negative: `nothing until the settings are loaded` (`null`), `a hidden setting is not listed` (no row
  `core.ui.divider` in any section), `a read-only file disables every control` (`readOnlySettingsView`: every
  control's `disabled` is `true`; calling `choose` sends no `update_setting`), `choosing the value already chosen
sends nothing`.
- Positive: `every control is enabled while the settings can be written` (`settingsView`: every `disabled` is
  `false`; moved here from the `useSettings` cases of step 03/02, which step 04 removes), `starts on the first
  section` (General current, `matches` `null`, the page General with theme and language),
  `opening a section shows its rows` (`open()` of Demo: Demo current, its one row `demo.flag`), `a row carries its
  description and problem` (`demo.flag`: description "A setting only the tests have.", problem "The stored value has the
  wrong type"), `a query keeps only the matching sections with their counts` (`'the'`: General `matches` 2 — the theme
  by its label and description, the language by its description — and Demo `1`, by its description), `a section listed
  by its title alone has a count of 0 and shows all its rows` (`'gener'`: General `matches` 0, both rows, the title
  parts `[{ text: 'Gener', mark: true }, { text: 'al', mark: false }]`), `the page shows only the matching rows, marked`
  (`'lang'`: the page holds only `core.ui.locale`, its label two parts: `Lang` marked, then the rest of `Language`
  unmarked), `opening a section keeps the query`, `the current section moves to the first match when it no longer
  matches` (current Demo, query `'lang'` → General current), `clearing the query brings every section back` (after
  `'lang'` then `''`: both sections, General still current, its page whole, `hint` `null`), `nothing matching gives no
  page and the heading` (`'xyz'`: `sections` `[]`, `page` `null`, `nothing` "Nothing matches “xyz”", `hint` "Esc clears
  the search."), `the notice carries the core's texts` (`readOnlySettingsView`: the notice's title and text in English;
  `settingsView`: `notice` `null`).
- `describe('useSettings')`: today's cases, kept for the sheet, with the rows in the new shape.

Each count in a test is the number the fixture's English texts give, written as a literal in the test (no counting
in the test).

## Checks

- `npx vitest run src/logic src/themes/modern/settings-sheet.test.tsx src/app src/i18n` (in `app/ui`)
- `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:cov:ui` (90 % kept)
- `npm run test:e2e:ui` passes with no screenshot changed

## Docs

None (plan 06).

## Commit

`feat(ui): the settings screen's model with its sections, search and notice`
