# 008/04/03 — The rows and the cursor

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

The rows stay 24 px but sit 4 px in from the panel's sides with radius 4, so the cursor reads as a pill. Hover is
the 3 % white. The active panel's cursor is the accent tint, its 1 px accent edge and a soft accent glow; the
inactive panel's cursor keeps its graphite hairline; a selected entry keeps its amber text and a 2 px amber bar at its
start. Under increased contrast the glow goes and the edge stays. The design: [`../00-design.md`](../00-design.md),
"The window" (the rows), "How the components use them" (cursor, active panel); agent's call 16; review focus 2, 5
and 6.

## Consumes

Plan 01: `--list-row-hover` (now `--surface-row-hover`), `--list-cursor-fill`, `--list-cursor-edge`,
`--list-cursor-glow`, `--list-cursor-inactive-edge`, `--list-selected-mark`, `--list-selected-text`,
`--size-accent-edge`, `--size-row`, `--space-1`, `--radius-3`. Step 04/02: the panel's `overflow: hidden` and the
header's rules.

## Files

- `app/ui/src/themes/modern/modern.css` — the rules below in place of today's `.mk-entries` inset, `.mk-entry` start
  border, hover, cursor and selection rules.
- `app/ui/src/themes/modern/window.test.ts`, `list-metrics.test.ts` — tests.

## Produces

```css
.mk-entries           /* inset-inline --space-1 (was 0) */
.mk-columns           /* margin-inline --space-1, so the header's columns stay over the rows' */
.mk-columns, .mk-entry /* border-inline-start --size-accent-edge solid transparent (was --space-1) */
.mk-entry             /* position relative; radius --radius-3; height --size-row as today */
.mk-entry:hover       /* background --list-row-hover */
.mk-entry[data-selected]                       /* border-inline-start-color --list-selected-mark;
                                                  --list-selected-text (as today) */
.mk-entry[aria-selected='true']                /* box-shadow inset 0 0 0 1px --list-cursor-inactive-edge (as today) */
.mk-entry[aria-selected='true'][data-panel-active]
                      /* background --list-cursor-fill; box-shadow inset 0 0 0 1px --list-cursor-edge */
.mk-entry[aria-selected='true'][data-panel-active]::after
                      /* position absolute; inset 0; radius inherit; box-shadow --list-cursor-glow alone;
                         pointer-events none */
```

- Nothing moves: the cursor is not animated, so no transition is added.
- `ROW_HEIGHT` and `OVERSCAN` (`list-metrics.ts`) do not change; the sizer and the shifted block keep their height.

## Tests

`window.test.ts` (reads `modern.css`):

- Negative: `the cursor's edge and its glow are never one shadow list` (the rule that reads `--list-cursor-edge` does
  not read `--list-cursor-glow`), `a row writes no raw inset` (the rows' inset reads `--space-1`).
- Positive: `the active cursor's glow sits on its ::after`, `the selected bar is the accent edge size`, `the header's
  start border matches the rows'` (the same `--size-accent-edge` in `.mk-columns` and `.mk-entry`).

`list-metrics.test.ts`: `ROW_HEIGHT equals --size-row` (kept) and `the columns hide Extension first, then Date, then
Size` (kept).

`panel.test.tsx` passes unchanged (the virtual list's behaviour does not change).

## Checks

- `npx vitest run src/themes` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (the long-name check still finds the tail inside its cell; the mouse spec's placeholder click
  still sends nothing); every screenshot with rows rewritten with `npx playwright test --update-snapshots=all` (in
  `app/ui`), never deleting a file, each changed image looked at (the huge folder at row 50 000: the cursor pill and
  its glow inside the panel)

## Docs

None (plan 06 describes the window).

## Commit

`feat(ui): the rows as inset pills and the active cursor with its edge and glow`
