# 002/05/07 — The test kit and the swap proof

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

A second, test-only kit of plain markup is mounted over the same state as the modern kit; both draw the same elements
and send the same commands for the same keys and clicks. This is the proof that a theme only draws. The design:
[`../00-design.md`](../00-design.md), "Themes: the kit" ("Proof in this plan"); the acceptance of plan 002.

## Consumes

Step 06: `Screen`; step 05: `modernKit`; step 04: `ThemeKit`, `KitProvider`; step 01: `mockCore`, `calls()`.

## Files

- `app/ui/src/test/plain-kit/index.tsx` — completed (step 05/06 created it minimal; no new kit file):
  `plainKit = { name: 'modern', … } satisfies ThemeKit` (it borrows a shipped name for the type; it is never
  registered in `THEME_LOADERS`): unstyled elements, a different layout (the action bar first, panels stacked), the
  same roles and labels, the notice drawn too.
- `app/ui/src/app/kit-swap.test.tsx` — the proof.

## Produces

`plainKit` for tests; the swap proof every later kit is held to (a new kit is added to the test's list of kits).

## Tests

For each kit in `[modernKit, plainKit]`, on the same fixture snapshot and the same mocked core:

- Negative: `draws no module view before the core shows one`, `sends nothing for an unbound key`.
- Positive: `draws every element of the contract` (two panels, zone tabs, the action bar, the status lines, the
  notice of a refused command),
  `ArrowDown, Enter, Tab, Space and F2 send the same commands in the same order`, `a click on an entry sends the same
  command`, `a module view pushed by the core is drawn and closed the same way`. The recorded `calls()` of the two kits
  are compared with each other, not with a hand-written list.

## Checks

- `npx vitest run src/app/kit-swap.test.tsx` (in `app/ui`), `npm run test:cov:ui` (coverage still ≥ 90 %)
- `npm run lint:ts`, `npm run lint:code`, `npm run knip`

## Docs

- [`../../../testing.md`](../../../testing.md), "Where things live": the plain kit and the swap proof.

## Commit

`test(ui): a plain test kit proves the theme swap`

## Notes from the implementation

- The plain kit reuses the minimal one of step 06 and draws the same roles and labels in another layout. UI coverage had
  fallen under the 90 % floor; cleanup 30a brought it to 99.73 % lines and 98 % branches, and made the swap proof
  stricter (a marker proves the two kits differ).
