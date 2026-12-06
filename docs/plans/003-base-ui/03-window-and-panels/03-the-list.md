# 003/03/03 — The list

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

The modern panel draws its entries as a virtual list under four column headers — Name, Extension, Size, Date — over
any number of rows: it draws only the visible range, asks the core for those rows, draws a placeholder for a row not
yet arrived and keeps the cursor's row in view. A name that does not fit is cut with an ellipsis and keeps its
extension; hidden entries are dimmed; loading, empty and failed folders each look their own. The design:
[`../00-design.md`](../00-design.md), "The window", "Implementation" ("The UI": the virtual list); decision 5;
agent's calls 2, 3 and 7; review focus 3, 4 and 5.

## Consumes

Plan 01: `EntryModel` (`extension`, `modified`, `hidden`, `selected`), `PanelModel` (`total`, `rowAt`, `cursorIndex`,
`showRows`, `failed`), `EntryKind` `parent`. Plan 02: the `--list-*` tokens, `--size-row`, `Icon`, `iconForEntry`.
Step 03/02: `visibleRange`, `scrollToShow`.

## Files

- `app/ui/src/themes/modern/list-metrics.ts` (new) — `ROW_HEIGHT = 24` (mirrors `--size-row`), `OVERSCAN = 8`.
- `app/ui/src/themes/modern/use-virtual-rows.ts` (new) — the scroller's state (below).
- `app/ui/src/themes/modern/split-name.ts` (new) — `splitName`.
- `app/ui/src/themes/modern/column-headers.tsx` (new) — the four headers, labels `ui.kit.column.name`, `.extension`,
  `.size`, `.date`.
- `app/ui/src/themes/modern/panel.tsx` — the panel: zone tabs, path, headers, the scroller, status; the scroller holds
  a sizer `total × ROW_HEIGHT` tall and the `role="listbox"` block shifted by `first × ROW_HEIGHT`, both through the
  `style` prop; a placeholder row (`aria-hidden`, `data-placeholder`) where `rowAt` is `null`.
- `app/ui/src/themes/modern/entry-row.tsx` — icon, name (stem and tail, `<bdi>` for right-to-left names), extension,
  size, date; `data-hidden`, `data-selected`, `aria-posinset`, `aria-setsize`.
- `app/ui/src/kit/contract.ts` — `EntryRowProps` + `position`, `setSize`.
- `app/ui/src/logic/models.ts`, `use-panel.ts` (+ test) — `PanelModel.empty`.
- `app/ui/src/themes/modern/modern.css` — `.mk-panel` is a `container-type: inline-size` container; one grid of
  columns for the headers and rows; `@container` rules hide Extension under 520 px, Date under 360 px, Size under
  240 px; the panel, cursor and selection rules of step 02/01 on the new rows; a loading bar animated on `transform`.
- `app/ui/src/locales/en.json` — `ui.kit.column.name` "Name", `.extension` "Ext", `.size` "Size", `.date` "Modified",
  `ui.kit.empty` "This folder is empty". Each key is written whole in the source (`t('ui.kit.column.size')`), never
  built, so `i18n/keys.test.ts` finds it.
- The UI tests that draw the modern kit over `mockCore` (`app/app.test.tsx`, `app/screen.test.tsx`,
  `app/kit-swap.test.tsx`) answer `showRows`, which the kit now sends.
- `app/ui/src/test/plain-kit/index.tsx` — draws `rowAt(i)` for every `i` below `total` that is not `null`, with the
  new `EntryRow` props; no virtual list.
- `app/ui/src/test/layout.ts` (new) — `withLayout({ height })`: happy-dom lays nothing out, so the tests give the
  scroller its `clientHeight` and restore it after.
- `app/ui/src/themes/modern/{panel,split-name,list-metrics}.test.ts(x)` (new), `modern.test.tsx` — tests.

## Produces

```ts
export type EntryRowProps = { readonly entry: EntryModel; readonly onOpen: () => void; readonly onPoint: () => void;
  readonly panelActive: boolean; readonly position: number; readonly setSize: number };   // 1-based, `total`
// PanelModel + readonly empty: boolean    // no entry besides the parent row; the list says `ui.kit.empty`
export const splitName: (name: string, extension: string) => { readonly stem: string; readonly tail: string };
      // tail `.${extension}` when the name ends with it and is longer; else the whole name is the stem
export const useVirtualRows: (panel: PanelModel, scroller: RefObject<HTMLElement | null>) => RowRange;
      // reads scrollTop and clientHeight (scroll event, ResizeObserver when present); calls showRows(first, count)
      // when the range changes and count > 0; scrolls by scrollToShow when cursorIndex, total or the folder (the
      // path's names) changes, so a folder opened while the old one was scrolled far down shows its cursor's row
```

- Loading: `aria-busy`, the old rows stay, the bar shows. Failed: the list shows the panel's `status` (the core's
  text). Empty: `ui.kit.empty` under the parent row. Folders show an empty Size cell (agent's call 2 of the design).

## Tests

- Negative: `rowAt outside the window draws a placeholder, not a row`, `a zero-height scroller asks for no rows`,
  `the same range does not ask twice`, `a name of 255 characters keeps its extension` (the tail rendered whole),
  `a dot-name keeps its whole name as the stem` (`.zshrc`, extension `''`), `an emoji or right-to-left name is
  isolated` (`<bdi>`), `a failed folder shows the core's text and no rows`, `the parent row shows no size, extension
  or date`, `the header labels come from the dictionary` (no literal in the kit), `ROW_HEIGHT equals --size-row`
  (read from `semantic.css`), `the columns hide Extension first, then Date, then Size` (the `@container` widths read
  from `modern.css` are 520 > 360 > 240, and Name is never hidden).
- Positive: `draws only the visible range` (total 100 000, height 480: at most 37 rows), `asks the core for the
  visible range` (`showRows(0, 28)` at the top), `scrolling asks for the new range`, `holding down keeps the cursor
  row in view` (`cursorIndex` 0 → 5 000 in steps, every `showRows` count ≤ 256, the cursor's row drawn and inside
  the viewport each time), `the end and the start keep the cursor's row in view` (`cursorIndex` `total - 1`, then
  `0`: the row drawn, every `showRows` with `first >= 0` and `first + count <= total`), `a new folder scrolls to its
  cursor` (scrolled to row 5 000, then a new path with `cursorIndex` 0: `scrollTop` 0), `a hidden entry is dimmed`
  (`data-hidden`), `the cursor and the selection are marked apart` (`aria-selected`, `data-selected`),
  `a click points and a double click opens`, `an empty folder says so`, `a loading panel is busy and keeps its rows`.
- `app/ui/src/app/kit-swap.test.tsx` passes with both kits.

Every wait on a command is `await waitFor(…)`; no assertion right after a scroll event without it.

## Checks

- `npx vitest run src/themes src/kit src/logic src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npm run test:e2e:ui`; screenshots rewritten and looked at

## Docs

None (plan 05 describes the window).

## Commit

`feat(ui): the modern panel as a virtual list with its columns`

## Notes from the implementation

- The list asks for its range again when the folder (the path's names) or the total changes, not only when the range
  does: the core places its window on a new folder's cursor, which may leave a range that did not move without rows.
- The scroller holds the sizer, the `listbox` (absolute, shifted by `transform`) and the message line (empty or
  failed), which follows the sizer and so sits under the parent row.
- The column widths hide through `@container (not (min-width: …))`, which reads "under" without the range syntax.
- The loading bar's height is a new token, `--size-loading-bar` (2 px), since a component writes no raw length.
- The panel's tests moved from `modern.test.tsx` to `panel.test.tsx`. The kit-swap proof gives the scroller a height
  (`withLayout`) and leaves `show_rows` out of what it compares: the plain kit draws every row and asks for none.
  `screen.test.tsx` mocks no core and draws the plain kit, so it needs no `showRows` answer; `app.test.tsx` answers it.
- happy-dom names an option with spaces between its spans (`notes .txt …`), so the kit-swap queries match `/notes/`.
