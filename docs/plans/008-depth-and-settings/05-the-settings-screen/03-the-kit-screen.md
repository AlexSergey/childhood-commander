# 008/05/03 — The settings screen in the kit

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

The modern kit's settings screen, drawn from the model of step 02 and not mounted yet: the sidebar (Back, the search
field, the `<nav>` of sections with its roving focus, the "Modules" heading), the page (the file's notice, the title
and description, one panel of rows), each row a label, a description and the control, the marks in `<mark>`; its
keys and its focus. Plan 03's controls are used as they are. The design: [`../00-design.md`](../00-design.md), "The
settings screen" ("The layout", "Keys", "Search"), "Implementation" ("The UI": the modern kit's new files, the new
`ui.*` texts; "How the components use them": setting panel, current section, `<mark>`, search field, notice;
"Tests": `settings-screen.test.tsx`, `settings-row.test.tsx`); decision 2; agent's calls 13, 14 and 22 of the
design; agent's calls 2, 3, 4, 7 and 8 of [`readme.md`](./readme.md); review focus 1, 4, 6 and 7 of
[`../readme.md`](../readme.md).

## Consumes

Step 05/02: `SettingsScreenModel` and its parts, `TextPart`. Plan 03: `SearchField { value, label, clearLabel,
onChange, onEnter }` (`search-field.tsx`), `Notice { title, text, tone }` (`notice.tsx`), `SettingControl` with
`disabled` (`setting-control.tsx`), `Icon` names `chevron-left` and `alert` (`icons.tsx`), the button and track
classes of `controls.css`. Plan 01: the tokens the table "How the components use them" names (`--surface-sidebar`,
`--border-divider`, `--surface-pressed`, `--size-accent-edge`, `--size-settings-sidebar`, `--size-settings-page`,
`--size-control`, `--space-3-5`, `--space-10`, `--menu-item-active`, `--elevation-1-*`, `--type-*`, `--distance-2`,
`--ease-enter`, `--duration-3`).

## Files

- `app/ui/src/kit/contract.ts` — `SettingsScreenProps = { readonly model: SettingsScreenModel }` (new; `ThemeKit`
  changes in step 04).
- `app/ui/src/themes/modern/settings-screen.tsx` (new) — `SettingsScreen`: `<section className="mk-settings-screen"
  aria-label={model.title}>` holding the sidebar and the page; the focus to the search field on mount; `Enter` in the
  search; the `Escape` listener; the focus given back on unmount.
- `app/ui/src/themes/modern/settings-sidebar.tsx` (new) — `SettingsSidebar { back, search, sections, label }`: the
  Back button (ghost, `chevron-left`, `ui.settings.back`), the `search` slot, `<nav aria-label={label}>` of section
  buttons with a roving `tabindex`, the "Modules" heading (`ui.settings.modules`, caps label style) before the first
  `module` section, shown only when one is listed; a section's count in the accent text with its accessible name.
- `app/ui/src/themes/modern/settings-page.tsx` (new) — `SettingsPage { page, notice }`: the `Notice` (warning) when
  `notice` is not `null`, `<h1>` (title-2) with the marked title, the description (body, secondary), one
  `<div className="mk-settings-panel">` of rows.
- `app/ui/src/themes/modern/settings-row.tsx` (new) — `SettingsRow { row }` and `MarkedText { parts }` (a part with
  `mark` in a `<mark>`, the others as text; used by the page's title too).
- `app/ui/src/themes/modern/settings-screen.css` (new) — the screen's layout by the tables of the design; semantic
  tokens only; the entry fade a `@keyframes` animation of `transform` by `--distance-2` and `opacity` over
  `--duration-3` with `--ease-enter` (no `@starting-style`); imported by `index.ts`. Every class of the screen starts
  with `mk-settings-` (the root `mk-settings-screen`) and none is the sheet's (`mk-settings`, `mk-setting`,
  `mk-setting-*`): the sheet is still drawn until step 04, and a shared name would restyle it and change its
  screenshot.
- `app/ui/src/themes/modern/index.ts` — imports `settings-screen.css` (the component is registered in step 04).
- `app/ui/src/locales/en.json` — `ui.settings.back` "Back to the panels", `ui.settings.sections` "Settings sections",
  `ui.settings.modules` "Modules", `ui.settings.search.label` "Search settings", `ui.settings.search.clear` "Clear the
  search", `ui.settings.search.matches.one` "{count} matching setting", `ui.settings.search.matches.other` "{count}
  matching settings".
- `app/ui/src/i18n/keys.ts` — `UiKey` adds the base of every `.one`/`.other` pair (agent's call 8):
  ``type PluralBase<K> = K extends `${infer B}.${'one' | 'other'}` ? B : never``.
- `app/ui/src/i18n/keys.test.ts` — a used base key counts as using its `.one` and `.other` keys and is in `en.json`
  when its `.other` is.
- `app/ui/src/themes/modern/settings-screen.test.tsx`, `settings-row.test.tsx` (new).

## Produces

```ts
// kit/contract.ts
export type SettingsScreenProps = { readonly model: SettingsScreenModel };

// themes/modern/settings-screen.tsx
export function SettingsScreen({ model }: SettingsScreenProps): ReactElement;
// themes/modern/settings-sidebar.tsx
export function SettingsSidebar(props: {
  readonly back: () => void;
  readonly label: string;
  readonly search: ReactNode;
  readonly sections: readonly SettingsSectionModel[];
}): ReactElement;
// themes/modern/settings-page.tsx
export function SettingsPage(props: {
  readonly notice: null | SettingsNoticeModel;
  readonly page: SettingsPageModel;
}): ReactElement;
// themes/modern/settings-row.tsx
export function SettingsRow({ row }: { readonly row: SettingRowModel }): ReactElement;
export function MarkedText({ parts }: { readonly parts: readonly TextPart[] }): ReactElement;
```

- **The layout**: a grid of the sidebar (`--size-settings-sidebar`, `--surface-sidebar`, a `--border-divider` hairline
  on its right) and the page (padding `--space-7` `--space-10`, at most `--size-settings-page` wide, scrolling on its
  own). The hint (`search.hint`) stands above the page while a query is active; with `page` `null` the page holds
  only `<h1>{search.nothing}</h1>` (title-2).
- **The row** (`role="group"`, `aria-labelledby` its label, `data-setting={key}`): a grid of the text and the control,
  `minmax(0, 1fr) auto`, the control vertically centred; the label in body-strong, the description in footnote
  secondary under it, so a long description wraps inside its column and never under the control; the problem under
  the description, the `alert` icon and the core's text in `--text-danger`. The control's `aria-describedby` is the
  description's id, then the problem's when there is one. Rows are split by `--border-divider` hairlines inset
  `--space-4` from the panel's sides. `<mark>`: `--menu-item-active`, `--menu-item-active-text`, `--radius-2`.
- **The sections**: each a `<button>` of `--size-control` height, `aria-current="page"` on the current one only
  (`--surface-pressed`, primary text, an inset `--size-accent-edge` `--accent-text` edge on its left, `--radius-4`); the
  current one has `tabIndex={0}`, the others `-1`. `ArrowDown` / `ArrowUp` call the next / previous section's `open` and
  move the focus to it, stopping at the ends; `Home` / `End` the first / last. A section with `matches` above 0 shows
  the number in a `<span aria-label={t('ui.settings.search.matches', { count: { kind: 'count', value: matches } })}>`; 0
  and `null` show none.
- **The search** is plan 03's `SearchField` with `label` `ui.settings.search.label`, `clearLabel`
  `ui.settings.search.clear`, `onChange` `search.change`, `onEnter` focusing the first focusable element (`input`,
  `select`, `button:not([tabindex="-1"])`, `[tabindex="0"]`) of the first `[data-setting]` in the page, nothing when
  there is none (agent's call 2). The field clears a non-empty query on `Escape` and prevents the event (plan 03).
- **The keys**: on mount the search field takes the focus (see "The focus back" for the order). A `keydown` listener on
  `window`, added on mount and removed on unmount, calls `model.close()` on `Escape` unless the event is
  `defaultPrevented` or its target is a `<select>` (agent's call 3). The search field clears a non-empty query and stops
  the key, so that `Escape` never reaches the listener; an empty field lets it through (plan 03's call 6). The Back
  button calls `model.close()`.
- **The focus back**: one `useEffect` of `SettingsScreen` reads `document.activeElement` first, then focuses the
  search input, and focuses what it read in its unmount cleanup (agent's call 4). No child focuses on mount and no
  `autoFocus` is used: a child's effect, or `autoFocus` during the commit, would run before the read and the focus
  would go back to the unmounted search field.
- **Read-only**: the controls come `disabled` from the model; the notice is drawn above the title.
- Every on-screen text is the model's or a `ui.*` key through `useI18n`, as `Dialog` reads `ui.kit.close`.

## Tests

`themes/modern/settings-screen.test.tsx`, `describe('SettingsScreen')`, mounted in the i18n provider with a model
written in the test (General: theme with three options, language; Demo: `demo.flag`; a `close` spy; `open` spies
that re-render with the next model through a small harness of the test's own).

- Negative: `Enter with no match changes nothing` (`page` `null`: the focus stays in the search field, no spy
  called), `a section without a match is not in the list while searching` (the model's `sections` drawn and no other),
  `Escape in a non-empty search clears it and keeps the screen` (`search.change('')` called, `close` not), `Escape
inside an open select does not close the screen` (a `keydown` `Escape` on a `<select>` and one already
  `defaultPrevented`: `close` not called), `a read-only page disables every control and shows the notice` (every
  `radio`, `switch` and `combobox` is disabled — `disabled` or `aria-disabled="true"`, as plan 03 draws
  each —; the notice's title and text are drawn).
- Positive: `the search field has the focus on open`, `the current section is marked aria-current and no other`,
  `ArrowDown and ArrowUp move between the sections and open them` (and stop at the ends: `ArrowUp` on the first calls
  nothing), `Home and End open the first and the last section`, `Escape with an empty search closes` (`close` once),
  `the Back button closes`, `Enter in the search focuses the first matching control` (the checked radio of the first
  row), `the matches are marked` (`<mark>` holds "Lang" in the label), `a section shows its count of matching
settings` (the text "2", the accessible name "2 matching settings"; a section with 0 shows none), `the Modules
heading shows only with a module section` (shown with Demo listed, absent with General alone), `the focus goes back
to what had it when the screen unmounts`.

`themes/modern/settings-row.test.tsx`, `describe('SettingsRow')`:

- Negative: `a problem is tied to the control by aria-describedby` (no problem: only the description's id; a problem:
  both ids, in that order).
- Positive: `a choice of three is segmented` (`radiogroup`), `a choice of four is a select` (`combobox`), `a toggle is
a switch`, `the description describes the control`.

`i18n/keys.test.ts` — Positive: `a plural key is used through its base` (`ui.settings.search.matches` counts for its
`.one` and `.other`).

## Checks

- `npx vitest run src/themes/modern src/i18n src/kit` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npx knip` (the new components are reached through their tests until step 04 mounts them)
- `npm run test:cov:ui` (90 % kept); `npx vitest run src/test/css-guard.test.ts src/themes/modern/tokens` (the new
  CSS passes the guard and the token-use test)
- `npm run test:e2e:ui` passes with no screenshot changed (nothing is mounted yet)

## Docs

None (plan 06).

## Commit

`feat(ui): the settings screen of the modern kit: sidebar, search, sections and rows`
