# 008/06 — End to end, mockups and docs

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** e2e, ui, docs

The proof that the plan's acceptance holds and the record of what was built: the settings screen's keys, focus,
search, notice and the panels coming back, driven in WebKit and Chromium on the mocked core; the review focus that
only a browser shows (the narrowest window, increased contrast, reduced motion); every screen's screenshot in the new
look, with the main window under increased contrast added; the user's look at the app and the screenshots; the
approved WebKit screenshots kept as the mockups of 0.2.0; the docs brought up to what was built and the conclusions
written. The design: [`../00-design.md`](../00-design.md), "Screens", "Testing", "Implementation" ("End to end",
"Mockups", "Docs changed by the plan"); "Review focus" and "Acceptance" of [`../readme.md`](../readme.md).

Depends on plans 01–05: every contract they built is driven here; nothing new is built but tests, e2e fixtures and
docs. A defect a test finds is fixed in the step that finds it, in the plan's file it belongs to, and named in that
step's notes.

## Steps

| #   | Step                                                                  | Status      | Consumes       |
| --- | --------------------------------------------------------------------- | ----------- | -------------- |
| 01  | [The settings end to end](./01-settings-end-to-end.md)                | ✔️ done     | plans 02, 03, 05     |
| 02  | [Every screen in the new look](./02-every-screen-again.md)            | ✔️ done     | plans 01, 03, 04, 05 |
| 03  | [Mockups, docs and conclusions](./03-mockups-docs-and-conclusions.md) | ✔️ done     | 06/01–06/02          |

Steps 01 and 02 touch different specs and may run side by side; step 03 is the checkpoint and comes last.

## Agent's calls (to check)

1. **The e2e settings carry a module section in every spec**: `openBrowse` reads the shared `settingsView`, which
   lists `general` and `module.demo` (`demo.flag`), so the default `settings` screenshot shows the "Modules" heading;
   the `settings-module` screenshot shows the Demo page. The real app has no module section (the demo module declares
   no setting).
2. **Review focus 5 is checked by computed styles, not by pixels alone**: under `contrast: 'more'` the cursor, the
   switch and a focused control have `box-shadow` without a blur halo; under `reducedMotion: 'reduce'` every
   `transition-duration` on the screen is `0s`. The `main-window-contrast-more` screenshot is kept beside them.
3. **The mockups are the WebKit screenshots**, copied only after the user's look (as plan 003's call 3); a change the
   user asks for is made as a fix commit in the plan it belongs to before they are copied.
4. **The 0.1.0 mockups stay** as plan 003's record; `docs/mockups/README.md` gains `## 0.2.0` above them.
5. **Three e2e tests beyond the design's list**, for the review focus: under increased contrast and reduced motion
   by computed styles (06/02, call 2), the 900 × 600 window with the settings open (review focus 6) and an event
   that arrives while the settings are open showing when they close (review focus 2) (06/01).
6. **The e2e fixtures of a settings file land here, with their first use**: `readOnlySettings(file)`,
   `brokenSettings()` and the refusal `localeRefused` in `e2e/fixtures/browse.ts`, and `openBrowse`'s option
   `settings` (06/01).
7. **The mockup `module-view.png` is `demo.spec.ts`'s `demo-view-webkit.png`**, copied under the design's name
   (06/03).

## Conclusions

Built in 3 steps. The checkpoint of step 03 ran without the user, by their decision of 2026-12-06; their look is
pending ([the global plan](../readme.md), "Conclusions").

- **Built**: the `settings` spec (25 tests in each engine: the gear and `⌘,`, Back and `Escape`, the focus, the
  search, the read-only and broken files, the panels as they were, an event while open, the narrowest window, four
  screenshots) with its fixtures in `e2e/fixtures/browse.ts`; in `screens`, the checks of increased contrast and
  reduced motion by computed styles, each with a positive control, and the screenshots of every screen in the new
  look, with six new ones (`main-window-contrast-more`, `main-window-selection`, `main-window-notice`, `confirm`,
  `confirm-danger`, `progress`); the release's mockups ([`../../../mockups/README.md`](../../../mockups/README.md),
  0.2.0), copied from the WebKit screenshots.
- **Found and fixed by the screenshots**: the selected row's specks in WebKit and the progress row's padding (step
  02's notes).
- **Decided**: after `⌘,` and `Escape` the focus goes to the body, not the panel's list
  ([`../../../known-issues/ui-focus-after-settings-goes-to-body.md`](../../../known-issues/ui-focus-after-settings-goes-to-body.md)).
- **Left for later**: a module view's progress dialog has no screenshot of its own.
