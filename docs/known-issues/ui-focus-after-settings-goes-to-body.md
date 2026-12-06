# After `⌘,` and `Escape` the focus goes to the page, not the panel

**Status:** open · **Updated:** 2026-12-06

## Symptom

Opened by `⌘,` and closed by `Escape` or Back, the settings screen gives the focus back to the page's body, not to
the active panel's list as the plan's review focus 1 asks
([`../plans/008-depth-and-settings/readme.md`](../plans/008-depth-and-settings/readme.md), "Review focus"). The keys
work at once all the same. Opened by the gear, the focus goes back to the gear, as designed.

## Cause

The settings screen gives the focus back to the element that had it when it opened. The panels hold no focusable
list: the keymap listens on the window, so after a key press the body has the focus, and the body gets it back.

## What was tried

Accepted as is in plan 008 (step 06/01): the keys reach the panels without a focus, which is what the review focus
was for; the e2e test of `⌘,` and `Escape` checks that the keys work.

## Options left

- A focusable list in the panels (the active panel's list takes the focus), when a plan needs one: a screen reader's
  reading of the rows, or a theme that moves the focus between the panels.
