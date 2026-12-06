# 003/02/02 — The contrast test

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, docs

Every pair of a text and the surface it is drawn on reaches WCAG AA (4.5:1), and every mark a person must see — a
control's border, the cursor's edge, the selection mark, the focus ring — reaches 3:1, in the normal tokens and again
under `prefers-contrast: more`. The test reads the token files, resolves `var()`, composites an alpha over its
surface and computes the ratio. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The UI": the
checks).

## Consumes

Step 01: the token files and their names, `declarations` of `src/test/css.ts`.

## Files

- `app/ui/src/test/contrast.ts` (new) — the colour arithmetic (below).
- `app/ui/src/themes/modern/tokens/contrast.test.ts` (new) — the pairs and the test.

## Produces

```ts
// src/test/contrast.ts — test-only
// r, g, b 0..255; a 0..1
export type Rgba = { readonly r: number; readonly g: number; readonly b: number; readonly a: number };
export const parseColour: (value: string) => Rgba;     // `#rgb`, `#rrggbb`, `rgb(r g b / a%)`; anything else throws
export const resolveToken: (tokens: ReadonlyMap<string, string>, name: string) => string;
      // follows `var(--x)` chains; an undefined name or a cycle throws, naming it
export const composite: (top: Rgba, under: Rgba) => Rgba;             // `top` over an opaque `under`; a = 1
export const contrastRatio: (a: Rgba, b: Rgba) => number;   // WCAG 2.2 luminance: (L1 + 0.05) / (L2 + 0.05)
```

- A pair is `{ fg, bg, over?, min }`: `bg` with an alpha is composited over `over` (a surface token) first, then `fg`
  over that. A gradient token is checked at both its stops (`--accent-fill` as iris-600 and iris-700).
- The token table of the contrast-more run is the normal table with the `prefers-contrast: more` block over it.

The pairs, at 4.5:1 — text `--text-primary`, `--text-secondary`, `--text-tertiary` on `--surface-window`,
`--surface-raised`, `--surface-overlay`, `--surface-hover`; `--text-danger` on `--surface-raised`; `--accent-text` on
`--surface-window` and `--surface-raised`; `--text-on-accent` on both stops of `--accent-fill`; `--list-text`,
`--list-text-secondary`, `--list-text-hidden`, `--list-header-text`, `--list-selected-text` on `--list-surface`, on
`--list-surface-inactive`, on `--list-row-hover` and on `--list-cursor-fill` composited over `--list-surface`.
At 3:1 — `--border-control` over `--surface-raised`; `--list-cursor-edge` over `--list-surface`;
`--list-cursor-inactive-edge` over `--list-surface-inactive`; `--list-selected-mark` over `--list-surface` and over the
composited cursor fill; `--accent-text` (the focus ring's outer ring) over `--surface-window`.

A pair that fails changes its token in `semantic.css` or `primitive.css`, never the list or the bar.

## Tests

`tokens/contrast.test.ts`:

- Negative: `an unknown token in a pair fails with its name`, `a var() cycle fails with its names`,
  `a colour it cannot parse fails` (`color-mix(…)`), `grey on grey under 4.5 is reported` (`#777777` on `#555555`).
- Positive (the arithmetic): `black on white is 21`, `a colour on itself is 1`,
  `white at 50 % over black is rgb(128 128 128)` (rounded), `the ratio is symmetric`.
- Positive (the kit): `every text pair reaches 4.5:1`, `every mark reaches 3:1`,
  `every text pair reaches 4.5:1 under prefers-contrast more`, `every mark reaches 3:1 under prefers-contrast more`.
  Each failure message names the pair and its ratio to two decimals.

## Checks

- `npx vitest run src/themes/modern/tokens` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`

## Docs

`docs/testing.md`, "Where things live": the modern kit's token-use and contrast tests in
`app/ui/src/themes/modern/tokens/`.

## Notes from the implementation

- `parseColour` also reads `rgba(r, g, b, a)`, the form the alpha primitives are written in.
- `--surface-danger` (added by step 01) is checked with `--text-on-accent` on it at 4.5:1.
- A gradient token is split at its `var()` stops and each stop is checked.

## Commit

`test(ui): every text pair and mark of the modern kit meets WCAG AA`
