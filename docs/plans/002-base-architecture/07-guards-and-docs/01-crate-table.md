# 002/07/01 — The crate table

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** repo

The crate dependency guard gets the `commander-operations` row of the design's table and proves the edges plan 002
built. The design: [`../00-design.md`](../00-design.md), "Crates" ("`scripts/check-crate-deps.ts` gets the
`operations` row").

## Consumes

The crates of plans 02–06 (`engine`, `store`, `system`, `module-demo`, the app's and the e2e's new dependencies);
plan 001's guard and its tests.

## Files

- `scripts/check-crate-deps.ts` — `TABLE` gains `['commander-operations', ['commander-core', 'commander-macos']]`.
- `scripts/check-crate-deps.test.ts` — the new cases below.

## Produces

The guard every later crate is checked by; the table matches the design's and
[`architecture/README.md`](../../../architecture/README.md)'s.

## Tests

`node --test` cases, negative first:

- Negative: `refuses operations depending on engine`, `refuses operations depending on store`,
  `refuses engine depending on store`, `refuses engine depending on system`, `refuses a module depending on engine`.
- Positive: `allows operations on core and macos`, `allows the workspace as built` (the real `cargo metadata` passes:
  `npm run check:crate-deps`).

## Checks

- `npm run test:scripts`, `npm run check:crate-deps`
- `npm run lint:code`, `npm run lint:ts`

## Docs

- [`../../../quality.md`](../../../quality.md), "Whole repository": the guard's table includes `operations`.

## Commit

`chore(repo): the crate guard knows the operations crate`

## Notes from the implementation

- The case "refuses the engine depending on the store" was already covered by an earlier test under another name. The
  table rows of `operations` are not column-aligned by prettier.
