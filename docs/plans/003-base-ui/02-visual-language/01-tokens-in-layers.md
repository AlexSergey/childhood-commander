# 003/02/01 — The tokens in layers

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, docs

`tokens.css` becomes four files in layers: the palette, the semantic tokens with the file list's own group, motion
and typography; `modern.css` reads only semantic tokens and no raw size; the token test grows into the token-use
test. The design: [`../00-design.md`](../00-design.md), "The visual language", "Implementation" ("The UI": the
tokens); the palette is the reference project's, the user's own design.

## Consumes

Step 01/02: the panel's rows as `modern.css` draws them after the row window. Plan 002: `modern.css`, `tokens.css`,
`tokens.test.ts`.

## Files

- `app/ui/src/themes/modern/tokens/primitive.css` (new) — every colour value of the kit: graphite 1000 `#08090b`,
  950 `#0e0f12`, 900 `#15171b`, 875 `#1a1d23`, 850 `#1c1f25`, 800 `#1f232a`, 750 `#262b33`, 725 `#2a2f38`, 700
  `#313741`, 650 `#3a414d`, 600 `#444b57`, 500 `#5a616d`, 400 `#8a919c`, 300 `#a3a9b4`, 200 `#c9ced6`, 100 `#eceef2`;
  iris 200 `#9aa6ff`, 300 `#a7b1ff`, 400 `#8b98ff`, 500 `#7c8cff`, 600 `#5465eb`, 700 `#4553dc`; green-400 `#3dd68c`,
  cyan-400 `#4cc3e6`, amber-400 `#f5b544`, red-400 `#ff6b70`, red-600 `#d9363e`, red-700 `#c42a30`; `--p-white`
  `#ffffff`; precomputed alphas `--p-white-a4/a6/a10/a16/a24/a36/a56`, `--p-black-a50/a70`, `--p-iris-500-a14/a24`
  (the cursor's tint: at 16 % the hidden text on it is 4.46:1, under AA; at 14 % it is 4.64:1).
- `app/ui/src/themes/modern/tokens/semantic.css` (new) — surfaces: window graphite 950, raised 900, overlay 850,
  hover 800, pressed 750, scrim black 50 %; borders `--border-subtle/default/strong` white 6/10/16 %,
  `--border-control` 36 %; text primary 100, secondary 300, tertiary 400, disabled 500, `--text-danger` red-400,
  `--text-on-accent` white (graphite 100 is 3.6:1 on iris-600, white 4.7:1); `--accent-text` iris-400,
  `--accent-fill` `linear-gradient(iris-600, iris-700)`;
  `--focus-ring: 0 0 0 2px var(--surface-window), 0 0 0 4px var(--accent-text)`; `--elevation-1` `inset 0 1px 0`
  white 4 %, `--elevation-2` + `0 8px 24px -8px` black 50 %, `--elevation-3` + `0 24px 64px -16px` black 70 %;
  `--space-1..8` (4 px grid), `--radius-1..6` = 2, 3, 4, 6, 10, 14 px, `--size-row: 24px`, `--size-titlebar: 40px`,
  `--size-icon: 16px`, `--size-dialog-min: 320px`; the file list's group `--list-surface` (raised),
  `--list-surface-inactive` (window: a step darker), `--list-text`, `--list-text-secondary`, `--list-text-hidden`
  (tertiary), `--list-header-text` (tertiary), `--list-row-hover` (hover), `--list-cursor-fill` (iris-500 14 %),
  `--list-cursor-edge`
  (iris-400), `--list-cursor-inactive-edge` (graphite 500), `--list-selected-text` and `--list-selected-mark`
  (amber-400). Under `@media (prefers-contrast: more)`: borders one step stronger (16/24/36/56 %), secondary and
  tertiary text one step lighter, `--elevation-1` without its highlight, the cursor's tint at 24 %.
- `app/ui/src/themes/modern/tokens/motion.css` (new) — `--duration-1..4` = 80, 120, 200, 320 ms,
  `--ease-standard: cubic-bezier(0.2, 0, 0, 1)`; all durations `0ms` under `prefers-reduced-motion: reduce`.
- `app/ui/src/themes/modern/base/typography.css` (new) — `--font-sans` (`system-ui, -apple-system, sans-serif`),
  `--font-mono` (`ui-monospace, monospace`), `--font-size-1..5` (11, 12, 13, 15, 18 px); the theme root at 13 px with
  `font-variant-numeric: tabular-nums`.
- Every token file declares its tokens on `[data-theme='modern'], [data-theme='modern'] ::backdrop` (a `::backdrop`
  inherits no custom property before Safari 17.4).
- `app/ui/src/themes/modern/modern.css` — reads the new names only (`--surface-app` → `--surface-window`,
  `--text-muted` → `--text-secondary`, …); no `px` value in a declaration but `1px` (`100vh`, `fr`, `%` and
  `0` are not raw sizes; the condition of an `@container` or `@media` rule is not a declaration and may write `px`,
  as a custom property cannot be read there); `:focus-visible` draws `--focus-ring`; the
  dialog's `::backdrop` reads `--surface-scrim`; the panels per "The panels" of the design (inactive a step darker,
  the cursor's tint and edge, the inactive hairline, the selected mark).
- `app/ui/src/themes/modern/index.ts` — imports the four token files in layer order, then `modern.css`.
- `app/ui/src/themes/modern/tokens.css`, `tokens.test.ts` — removed.
- `app/ui/src/themes/modern/tokens/usage.test.ts` (new) — the token-use test.
- `app/ui/src/test/css.ts` (new) — `cssFilesUnder`, `declarations`, `varReads` (below).

## Produces

```ts
// src/test/css.ts — test-only
export type CssFile = { readonly path: string; readonly text: string };
export const cssFilesUnder: (dir: string) => readonly CssFile[];               // every *.css, sorted by path
export const declarations: (css: string, media?: string) => ReadonlyMap<string, string>;
      // `--name: value` of the theme blocks; `media` picks those inside that @media (e.g. 'prefers-contrast: more')
export const varReads: (css: string) => readonly string[];                      // every `var(--name` read
```

The token names above are the contract plan 03 and the contrast test read.

## Tests

`tokens/usage.test.ts`:

- Negative: `a colour value appears only in primitive.css` (`#…`, `rgb(`, `hsl(` in any other CSS of the kit),
  `a primitive is read only inside tokens/`, `every var() the kit reads is defined by the kit`,
  `a component writes no px radius`, `a component writes no raw length but the hairline` (every CSS file of the kit
  outside `tokens/` and `base/`; `px` in declarations only, as above),
  `a token file declares its tokens on the theme and its backdrop`.
- Positive: `spacing is on a 4 px grid`, `the radii are 2, 3, 4, 6, 10 and 14 px`, `the row is 24 px`,
  `the durations are 80, 120, 200 and 320 ms`, `reduced motion sets every duration to 0ms`,
  `prefers-contrast more redefines the borders`.
- `modern.test.tsx` passes unchanged (class names and roles are kept).

## Checks

- `npx vitest run src/themes` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npm run test:e2e:ui`; the changed screenshots rewritten with `npm run test:e2e:update --workspace app/ui`, each
  one looked at

## Docs

`docs/architecture/README.md`, the `themes/` row: a kit's tokens live in layers (`tokens/primitive`, `semantic`,
`motion`, `base/typography`); colours only in `primitive.css`.

## Notes from the implementation

- The cursor tint is 14 % (`--p-iris-500-a14`), as the brief's ruling says; `--surface-danger` (red-700) is added for the danger button.
- The token test's raw-length rule: no `px` in a declaration but `1px` (`vh`, `fr`, `%` and `@media` conditions allowed). The focus ring is a `box-shadow` with a transparent 1px outline kept for forced colours.
- A selected row's mark is a 4 px `border-inline-start` (transparent on every row, so nothing shifts); the cursor edge is an inset `box-shadow`.
- `modern.css` does not style the extension, date or header columns yet; plan 03 does.
- The six e2e screenshots were rewritten.

## Commit

`feat(ui): the modern kit's tokens in layers`
