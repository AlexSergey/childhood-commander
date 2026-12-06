# 003/02 — The modern visual language

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, docs

The modern kit gets the reference project's visual language as tokens in layers — primitives (the only colour
values), semantic tokens the components read, a `--list-*` group for the file list alone, motion and typography —
and the checks that keep it honest: every text pair at WCAG AA, no colour or raw size outside its layer, the Safari 16
baseline for every CSS file, and the kit's own icons. Nothing here changes what the panels show; plan 03 draws the
window with it. The design: [`../00-design.md`](../00-design.md), "The visual language (the modern kit)" and
"Implementation" ("The UI": the tokens, the checks); agent's call 10 of the design.

Step 01 runs after step 01/02 (it rewrites `modern.css`, whose panel rules 01/02 changes) and step 04 after step
01/03 (its icons cover `EntryKind::Parent`); steps 02 and 03 add new files and may run beside plan 01 in a second
worktree.

## Steps

| #   | Step                                             | Status      | Consumes     |
| --- | ------------------------------------------------ | ----------- | ------------ |
| 01  | [The tokens in layers](./01-tokens-in-layers.md) | ✔️ done     | 01/02        |
| 02  | [The contrast test](./02-contrast-test.md)       | ✔️ done     | 02/01        |
| 03  | [The CSS guard](./03-css-guard.md)               | ✔️ done     | plan 002     |
| 04  | [The icons](./04-icons.md)                       | ✔️ done    | 01/01, 01/03 |

Step 03 reads every CSS file of `src/`, so it runs after 02/01 when both are in one worktree (02/01's files are then
checked by it); alone it passes on plan 002's CSS.

## Agent's calls (to check)

1. **Alpha colours are precomputed primitives** (`--p-white-a10`: `rgb(255 255 255 / 10%)`), never `color-mix()`:
   the Safari 16 baseline has no `color-mix()`, and an alpha written once in `primitive.css` keeps colours in one
   file.
2. **Selected entries carry a mark and a colour**: a 2 px bar at the row's start (`--list-selected-mark`) and the
   amber text (`--list-selected-text`), so the selection never depends on colour alone; the cursor is a fill and an
   edge, so the two never look alike.
3. **The inactive cursor's hairline is the graphite 500 at 1 px**: the lightest grey that still reaches 3:1 on the
   inactive panel (≈ 3.08:1 on graphite 950), checked by the contrast test.
4. **The only raw length a component may write is the 1 px hairline**; every other length is a token (spacing,
   radius, sizes such as `--size-row`). The 002 leftovers (`min-width: 320px`, the 2 px outline) become tokens.
5. **The focus ring is a box shadow** (`--focus-ring`), not an outline: an outline does not follow the radius before
   Safari 16.4.
6. **The test helpers for CSS live in `src/test/`** (`css.ts`, `contrast.ts`, `css-rules.ts`): test-only, outside
   the import boundaries and the coverage, shared by the token, contrast and guard tests.
7. **The guard allows container queries**: Safari 16.0 has them, and plan 03 hides the Extension column with one.

## Conclusions

Built as designed in 4 steps.

- **Built**: `tokens/primitive.css` (the only colour values, alphas precomputed), `semantic.css` with the `--list-*`
  group and the sizes, `motion.css`, `base/typography.css`; `usage.test.ts` (no colour or raw length outside its
  layer), `contrast.test.ts` (every text pair at 4.5:1, every mark at 3:1, also under `prefers-contrast: more`), the
  CSS guard (`src/test/css-guard.test.ts`) for the Safari 16 baseline and cheap motion; the kit's own icons
  (`icons.tsx`).
- **Decided**: the agent's calls above were built as written; the cursor tint is 14 %, a selected row's mark is a
  4 px start border, and `--surface-danger` was added for the danger button (step 01's notes).
- **Left for later**: nothing of this plan.
