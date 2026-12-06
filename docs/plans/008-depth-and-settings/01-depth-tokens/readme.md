# 008/01 — The depth tokens and their checks

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui, docs

The modern kit's tokens gain the reference project's depth: the new primitives (every one an `rgba()` or a hex in
`primitive.css`), the sheen, the elevation triplets, the sidebar and tile surfaces, the accent sheen and the glows,
the fading separators, the warning notice, the focus ring with its halo, the half-step spaces and the new radii and
sizes, the full type scale, and the calmer motion. The checks grow with them: the contrast test reads angled, radial
and layered gradients and every new surface and fill; the token-use test pins the new scales; every glow is `none`
under `prefers-contrast: more`. Components only move off the removed names (`--surface-danger`, `--elevation-1..3`,
`--font-size-1..5`) to the nearest new token; plans 03 and 04 restyle them. The design:
[`../00-design.md`](../00-design.md), "The visual language", "Implementation" ("The tokens", "The checks"); agent's
calls 8, 9, 10, 17 and 25 of the design; review focus 5 of [the global plan](../readme.md).

**Depends on:** nothing of this global plan; it runs beside plan 02 (no shared file). Plans 03 and 04 read its token
names.

## Steps

| #   | Step                                                          | Status      | Consumes |
| --- | ------------------------------------------------------------- | ----------- | -------- |
| 01  | [The contrast parser reads every gradient](./01-the-gradient-parser.md) | ✔️ done     | plan 003 |
| 02  | [Colours and depth](./02-colours-and-depth.md)                | ✔️ done     | 01/01    |
| 03  | [Scales, type and motion](./03-scales-type-and-motion.md)     | ✔️ done     | 01/02    |

The steps run in the order of the table: 02 needs 01's parser for its new pairs, and 02 and 03 both change
`semantic.css` and `modern.css`.

## Agent's calls (to check)

1. **`colours()` moves into `src/test/contrast.ts`** and is exported beside `parseColour`, so the parser is tested on
   its own token maps and the kit's test only lists pairs (01/01).
2. **A gradient's first argument is its line or shape** (`180deg`, `to right`, `ellipse at 50% 0%`) and is skipped
   when it does not start with `var(`, `#` or `rgb`; every later argument is a colour stop whose trailing positions
   (`48%`) are dropped, and a stop that is not a colour throws with its text (01/01).
3. **A layered value is folded from the bottom up**: each stop of an upper layer is composited over each colour of
   the layers under it; the bottom layer must be opaque (a pair with a transparent bottom uses `over`, as today)
   (01/01).
4. **The removed names are replaced in the components by the nearest token, not restyled**: `--surface-danger` →
   `--danger-fill`, `--elevation-3` → `--elevation-3-shadow` (01/02); `--font-size-2` → `--type-footnote-size` (12 px,
   unchanged), `--font-size-5` → `--type-title-3-size` (18 → 17 px, the dialog's title per the design),
   `--font-size-3` at the theme root → `--type-body-size` (01/03). Plan 04 moves each element to its step of the
   scale.
5. **`--list-row-hover` is now an alpha**, so its pairs move from the plain list surfaces to "over `--list-surface`"
   (01/02); a plain pair on an alpha would ignore the alpha.
6. **Two pairs the design lists fail by the test's own arithmetic** (computed with the WCAG formula on the design's
   values): `--text-tertiary` on `--surface-pressed` is 4.48:1, and `--text-on-accent` on `--accent-sheen` is 3.36:1
   over iris 600 and 3.79:1 over iris 700 at the sheen's 100 % stop. Accepted on 2026-12-06 (the user's decision to take the
   recommended calls): the `--surface-pressed` pairs hold `--text-primary` and `--text-secondary` only (nothing tertiary is
   drawn on a pressed fill: the current section and the raised segment use primary text), and `--text-on-accent` is
   checked on `--accent-fill`, the sheen's lower layer, since the sheen reaches 45 % only at the button's far corner,
   away from its centred label. The rule of plan 003 ("a failing pair changes its token, never the list") would
   otherwise change a colour of the reference palette (01/02). Accepted for the split too: the
   design's pairs and its components table say so, a comment beside `--surface-pressed` says "primary or secondary
   text only", and plan 03's segmented control, plan 04's zone tabs and plan 05's current section use primary or
   secondary text on it.
7. **The durations test pins `--duration-5: 480ms`** as well; its name grows to say so (01/03).
8. **The theme root sets no `line-height`**: it keeps today's; each component takes its type step's `-line` when
   plans 03–05 restyle it, so plan 01 changes no line box (01/03).
9. **No unused primitive**: `--p-iris-500-a35` of the design's first draft is not added (nothing reads it, and an
   unread token drifts); the design's table no longer lists it (01/02).

## Conclusions

Built in 3 steps, as designed.

- **Built**: the contrast arithmetic of `src/test/contrast.ts` reads angled, positioned and radial gradients and
  layered fills, folded from the bottom up; the new primitives in `primitive.css`; the depth in `semantic.css` (the
  sheen, the elevation triplets, the sidebar and tile surfaces, the accent sheen, the glows, the fading separators,
  the warning notice, the focus ring with its halo); the half-step spaces, the radii and sizes, the type scale in
  `base/typography.css` and the calmer motion; every glow `none` under `prefers-contrast: more`. The token-use test
  pins the spaces (half steps read as `-5`), the type scale and the durations.
- **Decided**: the agent's calls above were built as written; call 6 (the two pairs that fail the arithmetic) was
  accepted on 2026-12-06 by the user's decision to take the recommended calls: no tertiary text on
  `--surface-pressed`, and white text checked on `--accent-fill`, not on the sheen.
- **Left for later**: nothing of this plan.
