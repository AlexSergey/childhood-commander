# 008/03/03 — The switch and the select

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui, docs

The switch as a pill: graphite when off; when on, the accent gradient and a faint accent glow fade in and the thumb
slides by `transform` with a small overshoot. The select as a field on the window's surface with its own chevron.
Both show their disabled state. The design: [`../00-design.md`](../00-design.md), "Controls as there", "Motion,
calm", "Implementation" (`setting-control.tsx` "the switch's thumb by `transform`; `disabled`"), "How the components
use them" (switch); agent's call 8; review focus 5.

## Consumes

Plan 01: `--surface-pressed`, `--surface-window`, `--surface-hover`, `--border-control`, `--border-default`,
`--accent-fill`, `--accent-fill-top`, `--accent-text`, `--glow-accent`, `--text-secondary`, `--text-primary`,
`--text-on-accent`, `--text-disabled`, `--focus-ring`, `--size-switch-width`, `--size-switch-height`,
`--size-switch-thumb`, `--size-switch-travel`, `--size-control`, `--size-icon`, `--space-1-5`, `--space-2`,
`--radius-pill`, `--radius-4`, `--type-body-*`, `--duration-2`, `--duration-3`, `--ease-settle`, `--ease-standard`.
Step 03/02: `disabled` on the controls.

## Files

- `app/ui/src/themes/modern/setting-control.tsx` — `Switch`: the `button role="switch"` is the track
  (`className="mk-switch"`), holding `<span aria-hidden="true" className="mk-switch-thumb" />`; `Select`: `<span
  className="mk-select-box">` around the `<select className="mk-select">` and `<Icon name="chevron-down" />` with the
  class `mk-select-chevron`.
- `app/ui/src/themes/modern/icons.tsx` (+ test) — `IconName` + `'chevron-down'` (a 16 px stroke, `currentColor`).
- `app/ui/src/themes/modern/controls.css` — the rules below.
- `app/ui/src/themes/modern/settings-sheet.css` — `.mk-switch`, `.mk-switch-knob`, `.mk-select` rules removed (the file
  keeps the sheet's row layout until plan 05 removes it).
- `app/ui/src/themes/modern/setting-control.test.tsx` — tests.

## Produces

```css
.mk-switch            /* position relative; inline-block; width --size-switch-width; height --size-switch-height;
                         padding 0; 1px --border-control; radius --radius-pill; background-color --surface-pressed;
                         border-color transition --duration-2; hover: border --text-secondary */
.mk-switch::before    /* inset -1px; radius inherit; background --accent-fill; opacity 0; opacity transition
                         --duration-3 */
.mk-switch::after     /* inset -1px; radius inherit; box-shadow --glow-accent alone; opacity 0; same transition */
.mk-switch[aria-checked='true']          /* border --accent-fill-top; ::before opacity 1; ::after opacity 0.6 */
.mk-switch-thumb      /* position absolute; z-index 1; top 1px; left 1px; --size-switch-thumb square; radius
                         --radius-pill; background-color --text-secondary; transform transition --duration-3
                         --ease-settle, background-color --duration-2 */
.mk-switch[aria-checked='true'] .mk-switch-thumb  /* --text-on-accent; transform translateX(var(--size-switch-travel)) */
.mk-switch:disabled   /* border --border-default; --surface-hover; ::before and ::after opacity 0; thumb
                         --text-disabled */
.mk-select-box        /* position relative; inline-flex; align-items center */
.mk-select            /* appearance none; height --size-control; padding 0 calc(--space-2 + --size-icon + --space-1-5)
                         0 --space-2; 1px --border-control; radius --radius-4; --surface-window; --text-primary; body
                         type; hover border --text-secondary; :focus-visible border --accent-text and --focus-ring;
                         :disabled border --border-default, --surface-hover, --text-disabled */
.mk-select-chevron    /* position absolute; inset-inline-end --space-2; --text-secondary; pointer-events none;
                         after a disabled select --text-disabled */
```

- The focus ring of the switch is the button's own (the global `:focus-visible` rule), so it follows the pill.

## Tests

`setting-control.test.tsx`:

- Negative: `a disabled switch sets nothing on a click`, `the switch's glow is the only value of its shadow` (covered
  for the whole kit by `depth.test.ts`; here: the `::after` rule of `.mk-switch` reads `--glow-accent` and nothing
  else), `the chevron is hidden from assistive technology` (the combobox's name stays the row's label).
- Positive: `the switch is on with aria-checked and its thumb`, `a click sets the opposite value`, `a choice of four
  is a select with its chevron`, `a select chooses the option picked`.
- `icons.test.tsx`: `names` gains `chevron-down`; every existing case passes for it.

## Checks

- `npx vitest run src/themes` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui`; the changed screenshots rewritten with `npx playwright test --update-snapshots=all` (in
  `app/ui`), never deleting a file, each changed image looked at (the e2e `settings` screenshot changes: the sheet
  draws the shared fixture's `demo.flag` as a switch beside the two segmented rows)

## Docs

None (the design's line of `icons.tsx` already lists `chevron-down`; plan 06 describes the kit).

## Commit

`feat(ui): the switch with its glow and the select with its chevron`
