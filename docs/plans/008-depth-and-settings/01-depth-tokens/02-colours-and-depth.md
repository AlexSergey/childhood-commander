# 008/01/02 — Colours and depth

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui, docs

The palette gains its alphas and the amber tint, and the semantic layer gains the depth: the sheen, the sidebar and tile
surfaces, the row hover, the fading separators, the named accent and danger stops, the accent sheen and its shadow, the
glows, the warning notice, the focus ring's halo and the elevation triplets. `--surface-danger` and `--elevation-1..3`
go; the two component rules that read them move to the new names. Under `prefers-contrast: more` every glow is `none`
and the halo and the top highlights go. The contrast test reads every new surface and fill. The design:
[`../00-design.md`](../00-design.md), "The visual language", "Implementation" ("The tokens": primitives, semantic
tokens, the contrast-more block; "The checks"); agent's calls 17 and 25 of the design; agent's calls 4–6 and 9 of [the
plan](./readme.md).

**Note:** two pairs of the first draft of the design fail by the test's arithmetic; the step follows agent's call 6
of [the plan](./readme.md) (accepted on 2026-12-06: the user's decision to take the recommended calls): no tertiary text on `--surface-pressed`, and
white text checked on `--accent-fill`, the sheen being a highlight.

## Consumes

Step 01/01: `colours`, `Tokens`, the layered and angled gradients. Plan 003: `primitive.css`, `semantic.css`,
`modern.css`, `contrast.test.ts`, `usage.test.ts` (unchanged in rule).

## Files

- `app/ui/src/themes/modern/tokens/primitive.css` — the primitives below, in the "Precomputed alphas" group (alphas)
  and beside `--p-amber-400` (the tint).
- `app/ui/src/themes/modern/tokens/semantic.css` — the semantic tokens below; `--surface-danger`, `--elevation-1`,
  `--elevation-2`, `--elevation-3` removed (also the `--elevation-1` line of the contrast-more block); a comment above
  `--surface-pressed`: "primary or secondary text only; tertiary text on it is under 4.5:1".
- `app/ui/src/themes/modern/modern.css` — `.mk-dialog` reads `box-shadow: var(--elevation-3-shadow)`;
  `.mk-button[data-tone='danger']` reads `background: var(--danger-fill)`. These are the only readers of the removed
  names outside `tokens/` (`--elevation-1` and `--elevation-2` have none); nothing else changes.
- `app/ui/src/themes/modern/tokens/contrast.test.ts` — the new pairs and the glow test.
- `app/ui/e2e/screenshots/**` — rewritten where they changed (the dialog's ring and scrim, the focus ring's halo).

## Produces

Primitives (`primitive.css`, the `rgba(r, g, b, a)` form):

| Token                 | Value                        | Token               | Value                       |
| --------------------- | ---------------------------- | ------------------- | --------------------------- |
| `--p-white-a0`        | `rgba(255, 255, 255, 0)`     | `--p-iris-500-a30`  | `rgba(124, 140, 255, 0.3)`  |
| `--p-white-a3`        | `rgba(255, 255, 255, 0.03)`  | `--p-iris-200-a45`  | `rgba(154, 166, 255, 0.45)` |
| `--p-white-a3-5`      | `rgba(255, 255, 255, 0.035)` | `--p-iris-500-a45`  | `rgba(124, 140, 255, 0.45)` |
| `--p-black-a55`       | `rgba(0, 0, 0, 0.55)`        | `--p-iris-600-a35`  | `rgba(84, 101, 235, 0.35)`  |
| `--p-black-a60`       | `rgba(0, 0, 0, 0.6)`         | `--p-iris-400-a14`  | `rgba(139, 152, 255, 0.14)` |
| `--p-graphite-700-a0` | `rgba(49, 55, 65, 0)`        | `--p-iris-400-a45`  | `rgba(139, 152, 255, 0.45)` |
| `--p-amber-400-a32`   | `rgba(245, 181, 68, 0.32)`   | `--p-red-400-a30`   | `rgba(255, 107, 112, 0.3)`  |
| `--p-iris-200-a0`     | `rgba(154, 166, 255, 0)`     | `--p-red-400-a45`   | `rgba(255, 107, 112, 0.45)` |
| `--p-iris-200-a25`    | `rgba(154, 166, 255, 0.25)`  | `--p-amber-400-tint` | `#342d21`                  |

Semantic tokens (`semantic.css`), exactly as the design writes them: `--surface-sidebar`, `--surface-raised-sheen`,
`--surface-tile`, `--surface-row-hover`, `--surface-scrim` (now `--p-black-a55`), `--border-solid`,
`--border-divider`, `--tile-border`, `--tile-border-hover`, `--separator-line`, `--separator-line-centred`,
`--separator-line-vertical`, `--accent-fill-top`, `--accent-fill-bottom`, `--accent-fill` (now
`linear-gradient(180deg, var(--accent-fill-top), var(--accent-fill-bottom))`), `--accent-sheen`,
`--accent-sheen-shadow`, `--accent-chip`, `--glow-accent`, `--glow-danger`, `--menu-item-active`,
`--menu-item-active-text`, `--danger-fill-top`, `--danger-fill-bottom`, `--danger-fill`, `--notice-warning-surface`,
`--notice-warning-border`, `--notice-warning-icon`, `--focus-ring` (with the halo `0 0 16px 2px
var(--p-iris-400-a45)`), `--elevation-1-surface/-border/-shadow`, `--elevation-2-surface/-border/-shadow`,
`--elevation-3-surface/-border/-shadow`, `--list-row-hover` (now `var(--surface-row-hover)`), `--list-cursor-glow`.

The contrast-more block adds, exactly:

```css
--glow-accent: none;
--glow-danger: none;
--accent-sheen-shadow: none;
--list-cursor-glow: none;
--focus-ring: 0 0 0 2px var(--surface-window), 0 0 0 4px var(--accent-text);
--tile-border: var(--border-control);
--elevation-1-shadow: none;
--elevation-2-shadow: 0 8px 24px -8px var(--p-black-a50);
--elevation-3-shadow: 0 24px 64px -16px var(--p-black-a70), 0 0 0 1px var(--p-black-a60);
--notice-warning-border: var(--p-amber-400);
```

The pairs of `contrast.test.ts` after the step (new lines marked +, changed ~):

```ts
const surfaces = ['--surface-window', '--surface-raised', '--surface-overlay', '--surface-hover'];
const listSurfaces = ['--list-surface', '--list-surface-inactive'];                       // ~ without --list-row-hover
const texts = ['--text-primary', '--text-secondary', '--text-tertiary'];
textPairs:
  pairs(texts, surfaces, 4.5)
+ pairs(texts, ['--surface-sidebar', '--surface-tile'], 4.5)
+ pairs(['--text-primary', '--text-secondary'], ['--surface-pressed'], 4.5)               // agent's call 6:
                                                                                          // no tertiary text there
+ pairs(texts, ['--surface-raised-sheen'], 4.5, '--surface-raised')
+ pairs(texts, ['--surface-raised-sheen'], 4.5, '--surface-overlay')
  pairs(['--text-danger'], ['--surface-raised'], 4.5)
+ pairs(['--text-danger'], ['--surface-raised-sheen'], 4.5, '--surface-raised')
~ pairs(['--accent-text'], ['--surface-window', '--surface-raised', '--surface-overlay', '--surface-sidebar'], 4.5)
~ pairs(['--text-on-accent'], ['--accent-fill', '--danger-fill'], 4.5)                    // --surface-danger gone;
                                                                                          // agent's call 6
+ pairs(['--menu-item-active-text'], ['--menu-item-active'], 4.5)
+ pairs(['--text-primary', '--text-secondary'], ['--notice-warning-surface'], 4.5)
  pairs(listTexts, listSurfaces, 4.5)
+ pairs(listTexts, ['--list-row-hover'], 4.5, '--list-surface')
  pairs(listTexts, ['--list-cursor-fill'], 4.5, '--list-surface')
markPairs (3:1), added:
+ { bg: '--surface-window', fg: '--border-control' }
+ { bg: '--surface-sidebar', fg: '--accent-text' }
+ { bg: '--notice-warning-surface', fg: '--notice-warning-icon' }
+ { bg: '--accent-fill', fg: '--text-on-accent' }          // the switch's thumb, on
+ { bg: '--surface-pressed', fg: '--text-secondary' }      // its thumb, off
```

Expected ratios by the design's values (normal tokens): tertiary on the sidebar 6.03–6.27, on the tile 5.31–5.65,
on the sheen over raised 5.19 and over overlay 4.72; the list's hidden text on the row hover 5.26; white on iris 600
4.73 and on red 600 4.62; accent text on the sidebar 7.33; secondary on the tint 5.76; the amber icon on the tint
7.50; the border control on the window 3.31. A pair that fails after the ruling stops the step and is reported.

## Tests

`tokens/contrast.test.ts`, `describe('the modern kit')`:

- Positive (added): `every glow token (--glow-accent, --glow-danger, --accent-sheen-shadow, --list-cursor-glow) is
  none under prefers-contrast more` (reads `declarations(semantic, 'prefers-contrast: more')`; also asserts
  `--focus-ring` there holds no `16px`).
- The four kit tests (`every text pair reaches 4.5:1`, `every mark reaches 3:1`, both again under
  `prefers-contrast more`) run on the grown lists.
- `tokens/usage.test.ts` passes unchanged: every `var()` read is defined (the two `modern.css` rules moved), no colour
  outside `primitive.css`, no primitive read outside `tokens/`.

## Checks

- `npx vitest run src/themes src/test` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui`; the changed screenshots rewritten with `npx playwright test --update-snapshots=all` (in
  `app/ui`), never deleting a file, each rewritten image looked at

## Docs

`docs/architecture/README.md`, the bullet "The modern kit's tokens in two layers": the semantic layer holds the
depth — the sheen laid over raised fills, the elevation triplets (`--elevation-N-surface`, `-border`, `-shadow`), the
sidebar and tile surfaces, the fading separators, the glows (all `none` under `prefers-contrast: more`).

## Commit

`feat(ui): the modern kit's depth tokens and their contrast pairs`
