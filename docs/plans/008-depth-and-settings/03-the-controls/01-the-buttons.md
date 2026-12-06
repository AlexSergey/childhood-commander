# 008/03/01 — The buttons

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

The kit's buttons in four variants — primary (the accent sheen, its glow on hover), secondary (the raised surface
with the sheen), ghost (no fill until hover) and danger (the red fill, never glowing) — a press that scales to 0.97,
the focus ring above every variant, and a square icon button. Every button the kit draws today takes its variant:
a confirmation's confirm button is primary or danger, Cancel is secondary, a dialog's close and the gear are ghost
icon buttons. The design: [`../00-design.md`](../00-design.md), "The visual language" ("The accent, used sparingly",
"Controls as there", "Motion, calm"), "How the components use them" (primary, secondary / ghost, danger); agent's
call 8.

## Consumes

Plan 01 (which already moved every reader of a removed token to its new name; this step only restyles):
`--accent-sheen`, `--accent-sheen-shadow`, `--glow-accent`, `--danger-fill`, `--surface-raised-sheen`,
`--surface-raised`, `--surface-hover`, `--surface-pressed`, `--border-default`, `--border-strong`, `--border-subtle`,
`--text-on-accent`, `--text-disabled`, `--focus-ring`, `--type-body-strong-*`, `--type-footnote-*`, `--size-control`,
`--size-control-small`, `--space-1-5`, `--radius-4`, `--duration-1`, `--duration-2`, `--ease-standard`, `--scale-press`.

## Files

- `app/ui/src/themes/modern/controls.css` (new) — the button rules below; imported by `index.ts` after `modern.css`.
- `app/ui/src/themes/modern/modern.css` — `.mk-button` and `.mk-button[data-tone='danger']` removed (now in
  `controls.css`); `.mk-titlebar-settings` keeps only its place (`position: absolute`, `inset-inline-end:
  var(--space-2)`), moved here from `settings-sheet.css`.
- `app/ui/src/themes/modern/settings-sheet.css` — `.mk-titlebar-settings` rules removed.
- `app/ui/src/themes/modern/confirm.tsx` — Cancel `data-variant="secondary"`; the confirm button
  `data-variant={danger ? 'danger' : 'primary'}` in place of `data-tone`.
- `app/ui/src/themes/modern/progress.tsx` — Cancel `data-variant="secondary"`.
- `app/ui/src/themes/modern/dialog.tsx`, `settings-sheet.tsx` — the close button `className="mk-icon-button
  mk-dialog-close"`, `data-size="small"`.
- `app/ui/src/themes/modern/frame.tsx` — the gear `className="mk-icon-button mk-titlebar-settings"`.
- `app/ui/src/themes/modern/index.ts` — `import './controls.css'`.
- `app/ui/src/themes/modern/depth.test.ts` (new), `modern.test.tsx` — tests.

## Produces

```css
.mk-button            /* inline-flex, height --size-control, padding 0 --space-3, gap --space-1-5, 1px transparent
                         border, radius --radius-4, body-strong type, background-origin border-box, position relative;
                         transitions: transform --duration-1, background-color/border-color/color --duration-2,
                         each named and each with --ease-standard (never `transition: all`) */
.mk-button[data-size='small']      /* height --size-control-small, padding 0 --space-2, footnote type */
.mk-button[data-variant='primary'] /* background --accent-sheen; box-shadow --accent-sheen-shadow; text --text-on-accent */
.mk-button[data-variant='primary']::after
                      /* inset -1px, radius inherit, box-shadow --glow-accent alone, opacity 0 -> 1 on :hover,
                         transition opacity --duration-2; pointer-events none */
.mk-button[data-variant='secondary'] /* background --surface-raised-sheen, --surface-raised; border --border-default;
                                        hover: border --border-strong, background-color --surface-hover */
.mk-button[data-variant='ghost']   /* transparent; --text-secondary; hover --surface-hover and --text-primary */
.mk-button[data-variant='danger']  /* background --danger-fill; box-shadow inset 0 1px 0 var(--border-strong);
                                      --text-on-accent; no ::after */
.mk-button:active:not(:disabled)   /* transform: scale(var(--scale-press)); secondary and ghost --surface-pressed */
.mk-button:focus-visible           /* box-shadow --focus-ring; written after every variant */
.mk-button:disabled                /* border --border-subtle, background --surface-hover, no shadow, --text-disabled;
                                      ghost stays transparent; ::after display none */
.mk-icon-button       /* square ghost: width and height --size-control (small: --size-control-small), padding 0,
                         radius --radius-4, --text-secondary; hover --surface-hover, --text-primary; :active the
                         press scale; [aria-pressed='true'] --surface-pressed and --text-primary (the gear while the
                         settings are open, wired by plan 05) */
```

- Shadows are never transitioned: the only transitions are of `transform`, `opacity` and colours.
- No new component and no new `ui.*` text.

## Tests

`depth.test.ts` (reads every CSS file of the kit with `cssFilesUnder` of `src/test/css.ts`):

- Negative: `a glow token is the only value of its box-shadow` (every declaration whose value reads `--glow-accent`,
  `--glow-danger`, `--accent-sheen-shadow` or `--list-cursor-glow` holds nothing else; the design, "How the
  components use them"), `no transition names box-shadow`,
  `a danger button never glows` (no rule for `[data-variant='danger']` reads a `--glow-*` token and it has no
  `::after`).
- Positive: `the primary glow sits on a pseudo-element faded by opacity` (the `::after` rule reads `--glow-accent`;
  its `:hover` rule sets `opacity: 1`), `the focus ring of a button is declared after its variants` (the index of
  `.mk-button:focus-visible` in `controls.css` is after every `[data-variant=` rule).

`modern.test.tsx`:

- Negative: `a danger confirm never makes its confirm button the default` (kept) and `its confirm button is a danger
  button, not a primary one` (`data-variant="danger"`).
- Positive: `a normal confirm's button is primary and Cancel secondary`, `a dialog's close is an icon button named
  Close` (`getByRole('button', { name: 'Close' })` has class `mk-icon-button`), `the gear is an icon button`.

## Checks

- `npx vitest run src/themes src/test` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui`; the changed screenshots (at least `demo-view`, `settings`, the gear in every main window)
  rewritten with `npx playwright test --update-snapshots=all` (in `app/ui`), never deleting a file, each changed image
  looked at

## Docs

None (plan 06 describes the kit).

## Commit

`feat(ui): the modern kit's buttons in four variants and the icon button`
