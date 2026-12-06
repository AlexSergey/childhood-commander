# 003/02/03 — The CSS guard

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, docs

The app runs in the WebKit of macOS 13, Safari 16. A guard reads every CSS file of `app/ui/src/` and rejects what
Safari 16 does not have, and a transition or animation of a property that makes the browser lay the page out again:
motion only on transform, opacity and colours. It is a unit test, so every commit runs it. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The UI": the checks).

## Consumes

Plan 002: the CSS files of `src/` (step 01's when it is built first), `cssFilesUnder` of `src/test/css.ts` (step 01;
when this step runs before it, it creates that one function).

## Files

- `app/ui/src/test/css-rules.ts` (new) — the rules as one function (below).
- `app/ui/src/test/css-guard.test.ts` (new) — the rules on samples, then on every `src/**/*.css`.
- `docs/quality.md` — the guard (below).

## Produces

```ts
// src/test/css-rules.ts — test-only
export type CssProblem = { readonly line: number; readonly rule: CssRule };
export type CssRule =
  | 'color-mix' | 'at-property' | 'linear-easing' | 'starting-style' | 'nesting' | 'transition-all'
  | 'backdrop-filter-unprefixed' | 'motion-on-layout';
export const cssProblems: (css: string) => readonly CssProblem[];
```

- `color-mix` — `color-mix(`; `at-property` — `@property`; `linear-easing` — `linear(` as a function (not
  `linear-gradient(`, not the keyword `linear`); `starting-style` — `@starting-style`; `nesting` — a rule block that
  holds another rule block (only `@media`, `@supports`, `@container`, `@layer` and `@keyframes` hold blocks);
  `transition-all` — `all` in `transition` or `transition-property`; `backdrop-filter-unprefixed` — a block with
  `backdrop-filter` and no `-webkit-backdrop-filter`.
- `motion-on-layout` — a property named by `transition`, `transition-property` or set inside `@keyframes` that is not
  `transform`, `opacity`, `color`, `background-color`, `border-color`, `outline-color`, `fill`, `stroke` or
  `box-shadow` (the focus ring).
- Comments are stripped first; the line is the problem's line in the file.

## Tests

`src/test/css-guard.test.ts`:

- Negative (one sample each): `rejects color-mix()`, `rejects @property`, `rejects the linear() easing`,
  `rejects @starting-style`, `rejects a nested rule`, `rejects transition: all`, `rejects transition-property: all`,
  `rejects backdrop-filter without its -webkit- twin`, `rejects a transition of width`,
  `rejects a keyframe that moves top`, `reports the line of the problem`.
- Positive: `accepts linear-gradient() and the linear keyword`, `accepts a rule inside @media and @container`,
  `accepts transitions of transform, opacity and colours`, `accepts backdrop-filter with its twin`,
  `ignores a rule written in a comment`, `every CSS file of src/ passes` (each problem reported as
  `path:line rule`; the test fails if it finds no CSS file at all).

## Checks

- `npx vitest run src/test/css-guard.test.ts` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`

## Docs

`docs/quality.md`, "Layer 2", TypeScript: a line for the CSS guard (`app/ui/src/test/css-guard.test.ts`, run with
the UI's unit tests): the Safari 16 baseline of macOS 13 and motion only on transform, opacity and colours.

## Commit

`test(ui): the CSS guard for the Safari 16 baseline and cheap motion`

## Notes from the implementation

- `animation-timing-function` is allowed inside `@keyframes` (it is not motion); a `transition` whose first token is a time (no property named) counts as `transition-all`.
- The guard does no colour detection; colours stay with the token-usage test.
