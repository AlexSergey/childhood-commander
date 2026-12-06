# 003/03/02 — The visible range

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, docs

The arithmetic of the virtual list, pure and theme-free: which rows a scroller of a given height shows at a given
scroll, with an overscan, and where to scroll so the cursor's row is in view. Every kit shares it; step 03 draws with
it. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The UI": `visibleRange`, `scrollToShow`).

## Consumes

Plan 002: `kit/index.ts`.

## Files

- `app/ui/src/kit/virtual-range.ts` (new) — `visibleRange`, `scrollToShow`.
- `app/ui/src/kit/virtual-range.test.ts` (new).
- `app/ui/src/kit/index.ts` — exports both.

## Produces

```ts
export type VisibleRangeInput = { readonly scrollTop: number; readonly viewportHeight: number;
  readonly rowHeight: number; readonly total: number; readonly overscan: number };
export type RowRange = { readonly first: number; readonly count: number };
export const visibleRange: (input: VisibleRangeInput) => RowRange;
/** The scroll top that brings `index` into view, or null when it is in view already. */
export const scrollToShow: (input: { readonly index: number; readonly scrollTop: number;
  readonly viewportHeight: number; readonly rowHeight: number }) => null | number;
```

`visibleRange` — `{ first: 0, count: 0 }` when `total`, `viewportHeight` or `rowHeight` is not above 0; else:

```
top          = min(max(scrollTop, 0), max(total × rowHeight − viewportHeight, 0))
firstVisible = floor(top / rowHeight)
endVisible   = min(ceil((top + viewportHeight) / rowHeight), total)
first        = max(firstVisible − overscan, 0)
count        = min(endVisible + overscan, total) − first
```

`scrollToShow` — `index × rowHeight` when the row starts above `scrollTop`; `(index + 1) × rowHeight −
viewportHeight` when it ends below the viewport; else `null`.

## Tests

`kit/virtual-range.test.ts`:

- Negative: `zero total gives no rows`, `a zero-height viewport gives no rows`, `a zero row height gives no rows`,
  `a negative scroll top counts as the top` (WebKit's bounce: `-40` → as `0`), `a scroll past the end shows the last
  rows` (`scrollTop 1 000 000`, viewport 480, row 24, total 100, overscan 8 → `{ first: 72, count: 28 }`),
  `the overscan never reaches before the first row` (`scrollTop 0` → `first 0`), `the overscan never reaches past
  the last row`, `a row in view needs no scroll` (→ `null`).
- Positive: `shows the rows of the viewport and the overscan` (`scrollTop 240`, viewport 480, row 24, total 1000,
  overscan 8 → `{ first: 2, count: 36 }`), `a row cut by the bottom edge is drawn` (`scrollTop 12`, viewport 480,
  overscan 0 → `count 21`), `fewer rows than the viewport are all drawn` (total 5 → `{ first: 0, count: 5 }`),
  `scrolls up to a row above the view` (index 3, `scrollTop 240` → `72`), `scrolls down to a row below the view`
  (index 40, `scrollTop 0`, viewport 480 → `504`), `100 000 rows cost no more than the viewport and the overscan`
  (viewport 480, overscan 8: `count ≤ 37` at any scroll of a 100 000-row list).

## Checks

- `npx vitest run src/kit` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`

## Docs

None (the design already places both in `kit/virtual-range.ts`).

## Commit

`feat(ui): the visible range of a virtual list`

## Notes from the implementation

- As planned. The lint rules sort object keys and type members alphabetically, so the code lists them that way.
