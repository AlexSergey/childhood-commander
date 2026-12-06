# 003/03/05 — The divider

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

The panels are split by a divider the user drags with the pointer or moves with the arrow keys; it stops at 20 % and
80 % and its place is kept by the store as the core's setting `core.ui.divider` (per mille of the width). It is
written once, when the drag or the key is released, never on every move. The design:
[`../00-design.md`](../00-design.md), "The window", "Implementation" ("The UI": `DividerModel`, `useDivider`);
agent's call 4 of the design; review focus 5.

## Consumes

Step 01/07: `core.ui.divider` (`Number { min: 200, max: 800 }`, default 500, not shown), its label
`core.ui.divider.label`, `SettingValue` with numbers, `CoreState.settings`, `setting-changed` kept in the state, the
fixture `settingsView` and the mocks' `get_settings` answer. Step 03/01: the frame's `panels` area. Plan 002:
`updateSetting`, `send`, `useI18n`, `useCore`.

## Files

- `app/ui/src/logic/models.ts` — `DividerModel` (below).
- `app/ui/src/logic/use-divider.ts` (new, + test), `app/ui/src/logic/index.ts` — `useDivider`.
- `app/ui/src/kit/contract.ts` — `FrameProps.divider: DividerModel | null` (plan 04 adds the settings button and the
  sheet beside it).
- `app/ui/src/app/screen.tsx` — `divider={useDivider()}`.
- `app/ui/src/themes/modern/divider.tsx` (new) — the separator; `frame.tsx` lays the panels out as
  `minmax(0, <f>fr) var(--size-divider) minmax(0, <1 − f>fr)` through the `style` prop; 50/50 and no separator while
  the model is `null`.
- `app/ui/src/themes/modern/modern.css`, `tokens/semantic.css` — `--size-divider: 8px`; the handle a hairline
  `--border-default`, `--accent-text` on hover, drag and focus; `cursor: col-resize`; `touch-action: none`.
- `app/ui/src/test/plain-kit/index.tsx` — the `Frame` takes `divider` and draws nothing for it.
- `app/ui/src/themes/modern/divider.test.tsx` (new).

## Produces

```ts
export type DividerModel = { readonly fraction: number; readonly min: number; readonly max: number;   // 0.2, 0.8
  readonly label: string; readonly commit: (fraction: number) => void };
export const useDivider: () => DividerModel | null;
```

- `useDivider` reads `core.ui.divider` from `CoreState.settings` (no `get_settings` of its own): `fraction = value /
  1000`, `min`, `max` from its kind's bounds `/ 1000`, `label` its `Text` resolved. `null` while the settings are
  `null`, and when the setting is missing. `commit(f)` sends `update_setting` with `Math.round(f × 1000)` through
  `send` and shows `f` at once; the stored value comes back by `setting-changed`; a refusal puts the stored fraction
  back.
- The separator: `role="separator"`, `aria-orientation="vertical"`, `aria-valuenow` = `round(fraction × 100)`,
  `aria-valuemin` = `round(min × 100)`, `aria-valuemax` = `round(max × 100)` (20 and 80 from the core's bounds, never
  written in the kit), `aria-label` the label, `tabIndex` 0. A pointer drag (pointer capture)
  follows `(clientX − left) / width` of the panels area, clamped to `min..max`, kept in the component's state, and
  commits once on `pointerup`. `ArrowLeft` / `ArrowRight` step 2 %, clamped, and commit on `keyup`; both keys stop
  their propagation.

## Tests

- `logic/use-divider.test.tsx` — Negative: `is null until the settings are loaded`, `is null when the setting is
  missing`, `a refused commit puts the stored fraction back and shows the notice`. Positive: `reads 500 as one half
  with bounds 0.2 and 0.8`, `commit sends update_setting with per mille` (`0.65` → `{ key: 'core.ui.divider',
  value: 650 }`; awaited with `waitFor`).
- `divider.test.tsx` — Negative: `a drag past the left edge stops at 20 %`, `a drag past the right edge stops at
  80 %`, `nothing is committed while dragging` (moves only: `commit` not called), `an arrow at the bound stays`
  (`aria-valuenow` 80 after `ArrowRight` at 80), `arrow keys never reach the core's keymap`, `no separator before the
  model`. Positive: `a drag commits once on release` (`commit` called once, with `0.8`), `the arrows step 2 % and
  commit on release`, `the separator says where it is` (role, orientation, now 50, min 20, max 80, the label).
- `app/ui/src/app/kit-swap.test.tsx` and `screen.test.tsx` pass.

## Checks

- `npx vitest run src/logic src/themes src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npm run test:e2e:ui`; screenshots rewritten and looked at
- By hand: `npm run dev` at 900 × 600; the divider stops at 20 % and 80 %, no column overlaps, a restart keeps it

## Docs

None (plan 05 describes the window).

## Commit

`feat(ui): the divider between the panels, kept by the store`

## Notes from the implementation

- The grid tracks are whole per mille (`minmax(0, 200fr)`, `minmax(0, 800fr)`) instead of `<f>fr` / `<1 − f>fr`: two
  fractions can add up to just under 1, and a grid with fewer than one `fr` in all leaves a sliver of the width unused.
- The frame holds the live place of a drag (`onPreview`) so the columns follow the pointer; the divider holds its own
  live value and commits once on release. The column gap is set to 0 while the divider is drawn (it is the gap).
- The fixture dictionary got `core.ui.divider.label` for the separator's name.
- The e2e screenshots did not change: the hairline is within the tolerance and the panels keep their places.
