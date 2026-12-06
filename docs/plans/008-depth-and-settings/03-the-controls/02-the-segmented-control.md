# 008/03/02 — The segmented control

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

The segmented control as a recessed track with one raised segment under the chosen option, sliding to the new one
with a small overshoot; the chosen option is never accent-filled again. The track and the segment are two shared
classes, `mk-track` and `mk-track-segment`, which the zone tabs take in plan 04. Every setting control gains its
disabled state: a disabled choice or toggle is drawn `disabled` (out of the tab order, as a native disabled control
is) and sends nothing. The design:
[`../00-design.md`](../00-design.md), "Controls as there", "Implementation" ("The UI": `logic/models.ts`
`ChoiceControl` and `ToggleControl` + `disabled`; `setting-control.tsx` "the sliding segment through
`--segment-index` and `--segment-count` set by the `style` prop"; `zone-tabs.tsx`), "How the components use them"
(segmented control); agent's call 24; review focus 5 and 7.

## Consumes

Plan 01: `--surface-window`, `--surface-pressed`, `--surface-hover`, `--border-subtle`, `--border-default`,
`--elevation-1-shadow`, `--text-secondary`, `--text-primary`, `--text-disabled`, `--type-body-*`,
`--type-body-strong-weight`, `--size-control`, `--space-0-5`, `--space-3`, `--radius-3`, `--radius-4`,
`--duration-2`, `--duration-3`, `--ease-settle`, `--ease-standard`. Step 03/01: `controls.css`. No tertiary text on
`--surface-pressed` (plan 01's call 6): an option is secondary text, the chosen one primary.

## Files

- `app/ui/src/logic/models.ts` — `ChoiceControl` and `ToggleControl` + `readonly disabled: boolean`.
- `app/ui/src/logic/use-settings.ts` (+ test) — every control `disabled: false` (plan 05 sets it from `readOnly`).
- `app/ui/src/themes/modern/setting-control.tsx` — `Segmented`: the `radiogroup` takes `className="mk-track
  mk-segmented"`, `aria-disabled` when disabled, and through the `style` prop `--segment-index` (the chosen option's
  index) and `--segment-count` (the number of options); a first child `<span aria-hidden="true"
  className="mk-track-segment mk-segment-indicator" />`, not drawn when the value is none of the options; each option
  `className="mk-segment"`, `disabled={control.disabled}`. A disabled control's arrows and clicks send nothing. `Select`
  and `Switch` take `disabled={control.disabled}` (their look is step 03's).
- `app/ui/src/themes/modern/controls.css` — the rules below.
- `app/ui/src/themes/modern/settings-sheet.css` — `.mk-segmented`, `.mk-segment` rules removed.
- `app/ui/src/test/plain-kit/index.tsx` — the plain `SettingsSheet` passes `disabled` to its inputs.
- The tests that build `SettingRowModel`s by hand (today only `settings-sheet.test.tsx`; `app/kit-swap.test.tsx`
  builds none) add `disabled: false`.
- `app/ui/src/themes/modern/setting-control.test.tsx` (new) — tests.

## Produces

```ts
export type ChoiceControl = { readonly choose: (value: string) => void; readonly disabled: boolean;
  readonly kind: 'choice'; readonly options: readonly { readonly label: string; readonly value: string }[];
  readonly value: string };
export type ToggleControl = { readonly disabled: boolean; readonly kind: 'toggle';
  readonly set: (value: boolean) => void; readonly value: boolean };
```

```css
.mk-track             /* position relative; display inline-grid; grid-auto-flow column; grid-auto-columns 1fr;
                         height --size-control; padding --space-0-5; 1px --border-subtle; radius --radius-4;
                         background-color --surface-window */
.mk-track-segment     /* the raised look: 1px --border-default, radius --radius-3, background-color --surface-pressed,
                         box-shadow --elevation-1-shadow */
.mk-segment-indicator /* position absolute; top, bottom and left --space-0-5;
                         width calc((100% - 2 * var(--space-0-5)) / var(--segment-count));
                         transform translateX(calc(var(--segment-index) * 100%));
                         transition transform --duration-3 --ease-settle */
.mk-segment           /* position relative; padding 0 --space-3; radius --radius-3; transparent; --text-secondary;
                         body type with the body-strong weight; colour transition --duration-2; hover and
                         [aria-checked='true'] --text-primary; :disabled --text-disabled */
.mk-track[aria-disabled='true'] .mk-segment-indicator   /* border --border-subtle, background-color --surface-hover */
```

- Reduced motion needs no rule of its own: `--duration-3` is `0ms` there, so the segment jumps.

## Tests

`setting-control.test.tsx`:

- Negative: `a disabled segmented control chooses nothing on a click or an arrow`, `a value none of the options has
  draws no segment`, `the chosen option is not accent-filled` (no rule of `controls.css` for `.mk-segment` reads
  `--accent-*`), `a disabled select and switch are disabled`.
- Positive: `the segment sits under the chosen option` (`style` holds `--segment-index: 1` and `--segment-count: 3`
  for the second of three), `an arrow moves the choice and the segment` (ArrowRight from the first: `choose` called
  with the second, then re-rendered `--segment-index: 1`), `the arrows wrap at the ends` (ArrowLeft on the first
  chooses the last), `only the chosen option is in the tab order`.
- `use-settings.test.tsx`: positive `every control is enabled while the settings can be written` (`disabled:
  false`).

## Checks

- `npx vitest run src/themes src/logic src/app src/test` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`
- `npm run test:e2e:ui`; the `settings` screenshots rewritten with `npx playwright test --update-snapshots=all` (in
  `app/ui`), never deleting a file, each changed image looked at

## Docs

None (plan 06 describes the kit).

## Commit

`feat(ui): the segmented control as a recessed track with a sliding segment`
