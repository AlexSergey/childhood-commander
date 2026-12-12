# 007/02/02 — The headers are tabs

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** ui, docs

The column headers become buttons that sort their panel, in the modern kit and in the test-only plain kit; the sorted
column shows its direction to the eye and to a screen reader. Every screenshot with a panel is written again. The
design: [`../00-design.md`](../00-design.md), "Implementation" ("The headers"), "Design" (the modern theme's quiet
headers); goal 1; decisions 1 and 7; agent's call 9.

## Consumes

02/01: `sortBy`. `PanelView.sort`; `usePanel` (`app/ui/src/logic/use-panel.ts`), `PanelModel` (`models.ts`),
`ColumnHeaders`, `Icon` (`chevron-down`), the tokens `--list-header-text`, `--accent-text`, `--size-accent-edge`,
`--list-row-hover`.

## Files

- `app/ui/src/logic/models.ts` — `ColumnModel`, `PanelModel.columns`; `use-panel.ts` and `use-panel.test.tsx`.
- `app/ui/src/themes/modern/column-headers.tsx` — `ColumnHeaders({ columns })`; `panel.tsx` passes them;
  `icons.tsx` — `chevron-up`; `column-headers.test.tsx` (new).
- `app/ui/src/themes/modern/modern.css` — `.mk-column` and the sorted header; `tokens/semantic.css` —
  `--list-header-active-text: var(--text-primary)`; `tokens/contrast.test.ts` — the token beside `--list-header-text`.
- `app/ui/src/test/plain-kit/index.tsx` — the four buttons; `app/ui/src/app/kit-swap.test.tsx`.
- `app/ui/src/locales/en.json` — `ui.kit.columns`: "Column headers". `ui.kit.column.*` are now read in `use-panel.ts`.
- `app/ui/src/themes/modern/panel.test.tsx` — `panelModel` gains `columns`.
- `app/ui/e2e/sorting.spec.ts` (new); `app/ui/e2e/screens.spec.ts` — one new screenshot.
- `app/ui/e2e/screenshots/` — every image that shows a panel.

## Produces

`ColumnModel` as in the design, and:

```tsx
// column-headers.tsx: `.mk-columns > span` stays the cells' selector
<div aria-label={t('ui.kit.columns')} role="table">
  <div className="mk-columns" role="row">
    <span aria-sort={column.sorted ?? undefined} className="mk-cell-size" role="columnheader">
      {/* preventDefault on mousedown: the click sorts, the focus stays where it was */}
      <button className="mk-column" onClick={column.sort} onMouseDown={keepFocus} type="button">
        {column.label}
        {/* the chevron, only when sorted; an icon is aria-hidden */}
      </button>
    </span>
```

- `keepFocus`, in `column-headers.tsx`: `(event: MouseEvent): void => { event.preventDefault(); }`, on `mousedown`.
- `usePanel`: `columns` in the order name, extension, size, modified; `sorted` is `view.sort.direction` for
  `view.sort.key`, else `null`; `sort` sends `sortBy(panel, id)`. The click also reaches the panel's own `onClick`,
  which activates it, as a click on the path does.
- CSS, with tokens only and nothing the Safari 16 baseline lacks: the button fills its cell, has no border or background
  and inherits the header's type; Size stays aligned to the end; hover is `--list-row-hover`; the sorted header is
  `--list-header-active-text` with a mark of `--size-accent-edge` in `--accent-text` at its bottom, drawn with
  `::after`; the cell's `overflow: hidden` must not cut the focus ring (an inset ring if it does). No animation.
- If the linter asks for a real `<table>` in place of the roles, the rule is silenced on that line with the reason: the
  rows below are a listbox, not table rows.
- `chevron-up`: `<path d="M4 10l4-4 4 4" />`.

## Tests

- `use-panel.test.tsx`, negative `a column the panel is not sorted by has no direction`; positive
  `the columns come in the order shown with the sorted one marked`, `sorting a column sends sort_by for its panel`.
- `column-headers.test.tsx`, negative `only the sorted column carries aria-sort`, `the arrow is hidden from a screen
reader`; negative `a click does not take the focus`; positive `each header is a button named by its column`, `a click
sorts by the column`.
- `panel.test.tsx`: the existing header test passes with its selector.
- `kit-swap.test.tsx`, positive `a click on the Size header sends sort_by` (both kits).
- `app/ui/e2e/sorting.spec.ts`, `describe('negative cases')`: `a refused sort says so and leaves the header`, `while a
question is shown ⌃⌥⌘6 sends nothing`; `describe('positive cases')`: `a click on Size sorts the panel, the largest
first` (`sort_by` with `{ key: 'size', panel: 'left' }`; the mocked `panel-changed` → `aria-sort` `descending`, the
  rows in the order sent), `a second click turns it round`, `Enter after a click on a header opens the cursor's entry`
  (`open_entry` sent, no second `sort_by`), `a header of the other panel makes it active`, `⌃⌥⌘5 sorts by date`,
  `the cursor's row stays in view after a sort` (the cursor's index from 2 to 90 of 100).
- `screens.spec.ts`: `the panel sorted by size looks the same` (`modern/sorted-by-size.png`).

## Pre-flight

- **The focus**: the keymap leaves Enter and Space to a focused button (`isAppKey`), so a header that took the focus
  on a click would sort again on Enter instead of opening the entry. WebKit on macOS does not focus a clicked button,
  Chromium does; preventing `mousedown` makes it one rule, proven in both browsers. A header focused by VoiceOver or
  Full Keyboard Access keeps Enter and Space.
- **The window after a sort**: the core shifts it only when the cursor left it, and the list scrolls to the cursor when
  its index changes and then asks for its own range, so no code changes in `use-virtual-rows.ts`.

## Checks

- in `app/ui`: `npx vitest run src/logic src/themes src/app src/i18n src/test`, then `npm run test:ui`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui`; then in `app/ui` `npx playwright test --update-snapshots=all`; **open every rewritten image**:
  only the headers may differ; then `npm run test:e2e:ui` again

## Docs

- `docs/architecture/README.md`, "UI": the headers as a table beside the listbox, `ColumnModel`, the UI never sorts.
- `docs/testing.md`: `sorting.spec.ts` among the specs.

## Commit

`feat(ui): the column headers sort their panel`
