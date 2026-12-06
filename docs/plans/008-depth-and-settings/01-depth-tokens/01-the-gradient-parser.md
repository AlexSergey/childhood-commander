# 008/01/01 — The contrast parser reads every gradient

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui, docs

The contrast test learns to read the surfaces this plan adds: a `linear-gradient()` with an angle and stop positions,
a `radial-gradient()` with its shape and position, and a layered value (`<gradient>, var(--fill)`) read by
compositing each stop of the top layer over the fill under it. No token changes yet: the kit's pairs pass as before,
and the parser is proven on token maps of its own. The design: [`../00-design.md`](../00-design.md),
"Implementation" ("The checks"); agent's call 10 of the design; agent's calls 1–3 of [the plan](./readme.md).

## Consumes

Plan 003: `src/test/contrast.ts` (`Rgba`, `parseColour`, `resolveToken`, `composite`, `contrastRatio`),
`themes/modern/tokens/contrast.test.ts` (its private `colours`, `surfaceColours`, `failures`, the pairs).

## Files

- `app/ui/src/test/contrast.ts` — `Tokens`, `colours` (moved from the test and grown), a private `splitTopLevel`.
- `app/ui/src/themes/modern/tokens/contrast.test.ts` — imports `colours` and `Tokens` instead of its own; the new
  parser tests.

## Produces

```ts
// src/test/contrast.ts — test-only
export type Tokens = ReadonlyMap<string, string>;

/**
 * The colours a token is drawn in, one per stop:
 * - a colour: itself (`#…`, `rgb()`, `rgba()`);
 * - `var(--x)`: the colours of `--x` (so a token naming a gradient or a layered value is read through);
 * - `linear-gradient(…)` / `radial-gradient(…)`: the first argument is skipped unless it starts with `var(`, `#` or
 *   `rgb` (an angle, `to <side>`, a shape or `at <position>`); every other argument is a stop: its trailing
 *   positions (`45%`, `100%`) are dropped and the rest is read as a colour (a `var()` resolved, one colour); a stop
 *   that is not a colour throws `cannot parse the colour "<text>"`;
 * - a layered value (commas outside parentheses): folded from the bottom layer up, each stop of an upper layer
 *   composited over each colour under it (`composite`); the bottom layer must be opaque, else it throws
 *   `the bottom layer of <name> is not opaque`.
 */
export const colours: (tokens: Tokens, name: string) => readonly Rgba[];

// private: the comma-separated parts of a value or of a function's arguments, commas inside parentheses kept
const splitTopLevel: (value: string) => readonly string[];
```

- Order of the result: the stops in the order written; for a layered value, top stop by top stop, each over every
  colour under it in order.
- `contrast.test.ts`: `surfaceColours` and `failures` keep their shape and read `colours` from `src/test/contrast.ts`;
  `--accent-fill` (`linear-gradient(var(), var())`) is still read at its two stops.

## Tests

`tokens/contrast.test.ts`, in `describe('contrast arithmetic')`:

- Negative (added): `a gradient stop that is not a colour fails with its text` (`--g: linear-gradient(180deg,
  var(--a), nope 50%)` throws `nope`).
- Positive (added), each on a token map of its own (`--a: #000000`, `--b: #ffffff`); a result is compared as the
  `Rgba` values `colours` returns (`composite` does not round):
  - `a gradient with an angle and stop positions is read at each stop` — `linear-gradient(115deg, var(--a) 45%,
    var(--b) 100%)` gives `rgb(0 0 0)`, `rgb(255 255 255)`;
  - `a radial gradient is read at each stop` — `radial-gradient(ellipse at 50% 0%, var(--b), var(--a) 70%)` gives
    `rgb(255 255 255)`, `rgb(0 0 0)`;
  - `a layered fill composites its top layer over the bottom` — `--sheen: linear-gradient(180deg, rgba(255, 255,
    255, 0.5), rgba(255, 255, 255, 0) 48%)`, `--fill: var(--a)`, `--layered: var(--sheen), var(--fill)` gives
    `{ a: 1, b: 127.5, g: 127.5, r: 127.5 }`, `rgb(0 0 0)`.
- The kit's four tests (`every text pair reaches 4.5:1`, …) pass unchanged.

## Checks

- `npx vitest run src/themes/modern/tokens` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`

## Docs

`docs/testing.md`, "Where things live", the modern kit's contrast test: the colour arithmetic in
`app/ui/src/test/contrast.ts` reads plain colours, angled, positioned and radial gradients and layered fills.

## Commit

`test(ui): the contrast test reads angled, radial and layered gradients`
