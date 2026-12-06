# 008/01/03 — Scales, type and motion

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui, docs

Every length the reference project's look and settings screen use becomes a token: the half-step spaces, two larger
radii and the pill, the control, search, sidebar, page, switch and accent-edge sizes. The type scale of eight steps
replaces `--font-size-1..5`; the font stacks gain their fallbacks and the theme root its smoothing. Motion gains a
fifth duration, three easings, the press scale and three distances, all at rest under reduced motion. The token-use
test's spacing rule reads the half steps. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The
tokens": scales, typography, motion; "The checks": `tokens/usage.test.ts`); agent's calls 8, 9 and 17 of the design;
agent's calls 4, 7 and 8 of [the plan](./readme.md).

## Consumes

Step 01/02: `semantic.css`, `modern.css` as it leaves them. Plan 003: `motion.css`, `base/typography.css`,
`usage.test.ts`, `src/test/css.ts` (`declarations`).

## Files

- `app/ui/src/themes/modern/tokens/semantic.css` — the spaces, radii and sizes below.
- `app/ui/src/themes/modern/base/typography.css` — the type scale; `--font-size-1..5` removed; the stacks; the root.
- `app/ui/src/themes/modern/tokens/motion.css` — the motion tokens and the reduced-motion block.
- `app/ui/src/themes/modern/modern.css` — `--font-size-2` (the title strip, the column header, the status line, the
  free space) → `--type-footnote-size`; `--font-size-5` (the dialog's title) → `--type-title-3-size`. Nothing else.
- `app/ui/src/themes/modern/tokens/usage.test.ts` — the scale tests below.
- `app/ui/e2e/screenshots/**` — rewritten (the smoothing and the dialog's title change the pixels).

## Produces

```css
/* semantic.css, added */
--space-0-5: 2px;  --space-1-5: 6px;  --space-3-5: 14px;  --space-10: 40px;  --space-12: 48px;
--radius-7: 18px;  --radius-8: 20px;  --radius-pill: 9999px;
--size-control: 28px;  --size-control-small: 24px;  --size-search-field: 32px;
--size-settings-sidebar: 220px;  --size-settings-page: 760px;
--size-switch-width: 30px;  --size-switch-height: 18px;  --size-switch-thumb: 14px;  --size-switch-travel: 12px;
--size-accent-edge: 2px;
```

```css
/* base/typography.css */
--font-sans: system-ui, -apple-system, 'Helvetica Neue', sans-serif;
--font-mono: ui-monospace, 'SF Mono', Menlo, monospace;
--type-<step>-size / -line / -weight / -tracking for
  label 11px 14px 600 0.06em · caption 11px 14px 500 0.01em · footnote 12px 16px 400 0 · body 13px 18px 400 0 ·
  body-strong 13px 18px 600 0 · callout 15px 20px 500 -0.005em · title-3 17px 22px 600 -0.01em ·
  title-2 22px 28px 600 -0.015em
[data-theme='modern'] { font-size: var(--type-body-size);
  font-variant-numeric: tabular-nums; -webkit-font-smoothing: antialiased; text-rendering: optimizelegibility; }
```

A tracking of `0` is written `0` (no unit). The root keeps today's line height (no `line-height` there): each
component takes its step's `-line` when plan 03, 04 or 05 moves it to the scale (agent's call 8 of [the
plan](./readme.md)).

```css
/* motion.css, added */
--duration-5: 480ms;
--ease-enter: cubic-bezier(0, 0, 0.2, 1);
--ease-exit: cubic-bezier(0.4, 0, 1, 1);
--ease-settle: cubic-bezier(0.34, 1.36, 0.64, 1);
--scale-press: 0.97;
--distance-1: 4px;  --distance-2: 8px;  --distance-3: 16px;
/* prefers-reduced-motion: reduce */
--duration-1..5: 0ms;  --scale-press: 1;  --distance-1..3: 0px;
```

## Tests

`tokens/usage.test.ts`, `describe('positive cases')`:

- `every space is N × 4 px with -5 read as a half` (replaces `spacing is on a 4 px grid`): reads every `--space-<N>` of
  `semantic.css`; `N` with a `-5` suffix is a half (`0-5` = 0.5, `1-5` = 1.5, `3-5` = 3.5); each value is exactly N × 4
  px (2, 6 and 14 px pass); the names sorted by their value are exactly `0-5, 1, 1-5, 2, 3, 3-5, 4, 5, 6, 7, 8, 10, 12`.
- `the radii are 2, 3, 4, 6, 10, 14, 18, 20 px and the pill` (replaces `the radii are 2, 3, 4, 6, 10 and 14 px`):
  `--radius-1..8` and `--radius-pill` = `9999px`.
- `the type scale has its sizes and lines` (new): the eight steps' `-size` = 11, 11, 12, 13, 13, 15, 17, 22 px and
  `-line` = 14, 14, 16, 18, 18, 20, 22, 28 px, in the table's order; no `--font-size-` name is declared.
- `the durations are 80, 120, 200, 320 and 480 ms` (was `… and 320 ms`).
- `reduced motion sets every duration to 0ms, the press scale to 1 and every distance to 0` (replaces `reduced motion
  sets every duration to 0ms`): `--duration-1..5` `0ms`, `--scale-press` `1`, `--distance-1..3` `0px`.
- `the row is 24 px`, `prefers-contrast more redefines the borders` and every negative test pass unchanged.

## Checks

- `npx vitest run src/themes src/test` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui`; the changed screenshots rewritten with `npx playwright test --update-snapshots=all` (in
  `app/ui`), never deleting a file, each rewritten image looked at
- `npm run pre-push` (the end of the plan)

## Docs

`docs/architecture/README.md`, the same bullet as 01/02: `base/typography.css` holds the type scale
(`--type-<step>-size`, `-line`, `-weight`, `-tracking`; label to title-2) and `motion.css` the durations, easings,
press scale and distances, all at rest under reduced motion.

## Commit

`feat(ui): the modern kit's type scale, half-step spaces and calm motion`
