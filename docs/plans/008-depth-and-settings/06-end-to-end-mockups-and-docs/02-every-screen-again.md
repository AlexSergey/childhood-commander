# 008/06/02 — Every screen in the new look

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** e2e

Every screen of the design looked at again in the new look, the main window under increased contrast added, and the
two media settings checked in the browser: under increased contrast no glow and a focus ring still visible without
its halo; under reduced motion nothing on the screen moves. Plans 04 and 05 rewrote each screenshot they changed in
their own commits; this step adds what no step's own feature asked for and looks at every image once more, side by
side, in both engines. The design: [`../00-design.md`](../00-design.md), "Screens", "Implementation" ("End to end":
`main-window-contrast-more`; the tokens under `prefers-contrast: more` and `prefers-reduced-motion: reduce`); review
focus 5 and 6 of [`../readme.md`](../readme.md); agent's call 2 of [`readme.md`](./readme.md).

## Consumes

Plan 01: the glow tokens (`--glow-accent`, `--glow-danger`, `--accent-sheen-shadow`, `--list-cursor-glow`) `none`
under `prefers-contrast: more`, `--focus-ring` without its halo, every duration `0ms` under `prefers-reduced-motion:
reduce`. Plan 04: the window in the new look and its rewritten screenshots (`screens.spec.ts`, `demo.spec.ts`,
`smoke.spec.ts`). Plan 05: the settings screen. Plan 003: `e2e/open-browse.ts`, `screens.spec.ts`'s helpers.

## Files

- `app/ui/e2e/screens.spec.ts` — the tests below.
- `app/ui/e2e/screenshots/screens.spec.ts/modern/main-window-contrast-more-{webkit,chromium}.png` (new).
- Every other screenshot under `app/ui/e2e/screenshots/` — looked at; rewritten only when one is found not to match
  the approved look of plans 04 and 05, the fix made in the plan's file it belongs to and named in this step's notes.

## Produces

The screenshot `main-window-contrast-more`; with step 01's and plans 04–05's, the full set the user looks at in step 03.

## Tests

`e2e/screens.spec.ts`:

- Negative:
  - `under increased contrast nothing glows` (`page.emulateMedia({ contrast: 'more' })`: the active panel's cursor row,
    the settings switch turned on and the primary button of a confirmation, each read on the element and on its
    `::after` (`getComputedStyle(element, '::after')`, where every glow sits), have a computed `box-shadow` with no
    blur radius above 0 — every shadow a hard ring or `none`);
  - `under reduced motion nothing moves` (`page.emulateMedia({ reducedMotion: 'reduce' })`: the settings screen
    opened, every element in it and the segmented control's segment and the switch's thumb have a computed
    `transition-duration` and `animation-duration` of `0s`; the screen is at its final place on the first frame read).
- Positive:
  - `under increased contrast the focus ring is still visible` (the search field focused: its `box-shadow` holds the
    accent ring, a spread of 4px, and no halo);
  - `the main window under increased contrast looks the same` (screenshot `main-window-contrast-more`).

## Checks

- `npx playwright test e2e/screens.spec.ts --update-snapshots=missing` (in `app/ui`): it writes only the new image
  (`=all` would rewrite every image of the spec, which plans 04 and 05 already wrote and this step only compares),
  never deleting a file, every written image looked at in both engines; then `npm run
  test:e2e:ui` passes twice in a row
- Every image under `app/ui/e2e/screenshots/` opened once, WebKit beside Chromium, against the design's "The window"
  and "The settings screen"
- `npm run lint:ts`, `npm run lint:code`

## Docs

None (step 03).

## Commit

`test(e2e): every screen in the new look, increased contrast and reduced motion`

## Notes from the implementation

- The tests are in `e2e/screens.spec.ts`. Each of the two negative tests first reads what it later expects gone (the
  cursor's glow, a running transition) without the media set, so it cannot pass by reading nothing.
- New screenshots, both engines: `main-window-contrast-more` (as the step says), and the gaps earlier reviews found:
  `main-window-selection` (selected rows and the inactive panel's cursor), `main-window-notice`, `confirm`,
  `confirm-danger` and `progress` (the frame's running operation).
- Two fixes in files of other plans, found by looking at the new images:
  - `themes/modern/dialogs.css` (plan 04): the frame's progress row had no padding and a full-width Cancel; it now has
    the notice line's padding (on the progress, so an idle row keeps no height) and Cancel sits at the end.
  - `themes/modern/modern.css` (plan 04): WebKit painted stray pieces of the coloured start border of a selected,
    rounded row; the accent bar is now a `::before` of the row, and the border stays transparent so layout is unchanged.
    `window.test.ts` names the bar.
- Left out: a module view's progress dialog has no screenshot of its own.
