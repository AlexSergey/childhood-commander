# 008/04/04 — The notice line and the dialogs

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

The frame's notice line becomes the warning notice of step 03/04 (an amber tint, an amber hairline, the alert icon,
the core's text as its title), the same component the settings screen uses for its file notice. The dialogs — a
module's view, a confirmation, the progress — move to their own sheet, `dialogs.css`, and take level 3 with the
sheen, radius 14, the title in title-3, the buttons in their variants (step 03/01) and the progress bar as a recessed
track with the accent fill. The design: [`../00-design.md`](../00-design.md), "The window" (the notice line,
dialogs), "Implementation" (`dialogs.css` "the dialog, the confirmation and the progress, moved out of
`modern.css`"; `Notice` "also the frame's notice line with `title` only"), "How the components use them" (notice,
dialog); review focus 5 and 6.

## Consumes

Plan 01: `--surface-raised-sheen`, `--elevation-3-surface`, `--elevation-3-border`, `--elevation-3-shadow`,
`--surface-scrim`, `--surface-window`, `--border-subtle`, `--accent-fill`, `--text-primary`, `--type-title-3-*`,
`--type-body-*`, `--size-dialog-min`, `--space-1-5`, `--space-2`, `--space-3`, `--space-4`, `--space-5`,
`--space-6`, `--radius-pill`, `--radius-6`. Step 03/01: the button variants, `mk-icon-button`. Step 03/04: `Notice`.

## Files

- `app/ui/src/themes/modern/frame.tsx` — the notice line `<div className="mk-frame-notice"><Notice text={null}
  title={notice} tone="warning" /></div>` in place of the `<p role="status">`.
- `app/ui/src/themes/modern/dialogs.css` (new) — `.mk-dialog`, `::backdrop`, `.mk-dialog-title`,
  `.mk-dialog-close`, `.mk-confirm-items`, `.mk-confirm-buttons`, `.mk-progress`, `.mk-progress-bar`, moved out of
  `modern.css` and restyled (below); imported by `index.ts` after `controls.css`.
- `app/ui/src/themes/modern/modern.css` — the moved rules removed; `.mk-frame-notice` keeps its grid area, takes the
  padding below and no fill of its own.
- `app/ui/src/themes/modern/index.ts` — `import './dialogs.css'`.
- The settings sheet needs no change: it is a `.mk-dialog` (its `settings-sheet.css` holds no dialog rule) and takes
  the new look from `dialogs.css` until plan 05 removes it.
- `app/ui/src/themes/modern/modern.test.tsx`, `window.test.ts` — tests.

## Produces

```css
.mk-frame-notice      /* grid-area notice; padding --space-2 --space-2 0 */
.mk-dialog            /* min-width --size-dialog-min; padding --space-5; background --surface-raised-sheen,
                         --elevation-3-surface; 1px --elevation-3-border; box-shadow --elevation-3-shadow;
                         radius --radius-6; --text-primary; body type */
.mk-dialog::backdrop  /* background --surface-scrim */
.mk-dialog-title      /* margin 0 0 --space-3; title-3 type (size, line, weight, tracking) */
.mk-dialog-close      /* float inline-end (an icon button, step 03/01) */
.mk-confirm-items     /* margin --space-2 0; padding-inline-start --space-6 */
.mk-confirm-buttons   /* flex; justify-content flex-end; gap --space-2; margin-top --space-4 */
.mk-progress          /* grid; gap --space-2 */
.mk-progress-bar      /* appearance none; width 100%; height --space-1-5; 1px --border-subtle; radius --radius-pill;
                         background --surface-window; ::-webkit-progress-bar the same track;
                         ::-webkit-progress-value background --accent-fill, radius inherit */
```

## Tests

`modern.test.tsx`:

- Negative: `the frame draws no notice when there is none` (kept), `the notice line has no text under its title`
  (no `.mk-notice-text`).
- Positive: `the frame shows the notice` (kept: `role="status"` with the text `Refused`), `the notice line is the
  warning notice with its icon` (`.mk-notice[data-tone='warning']` with one hidden `svg`); the dialog, confirmation
  and progress cases pass unchanged.

`window.test.ts`:

- Negative: `modern.css holds no dialog rule` (no `.mk-dialog`, `.mk-confirm`, `.mk-progress` selector left in it).
- Positive: `a dialog is level 3 with the sheen and its title in title-3` (reads `dialogs.css`).

## Checks

- `npx vitest run src/themes src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (the refusal texts of `navigation.spec.ts` and `demo.spec.ts` still read the notice's
  status); the `demo-view`, `settings` and failed-open screenshots rewritten with `npx playwright test
  --update-snapshots=all` (in `app/ui`), never deleting a file, each changed image looked at
- `npm run pre-push` (the end of the plan)

## Docs

None (plan 06 describes the window and writes the conclusions).

## Commit

`feat(ui): the notice line and the dialogs in the new look`
