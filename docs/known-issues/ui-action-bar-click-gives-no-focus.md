# A click on an action bar button leaves no focus to give back in WebKit

**Status:** open · **Updated:** 2026-12-06

## Symptom

In WebKit, the app's engine, a mouse click does not focus a button. A dialog opened by a click on an action bar
button (`app/ui/src/themes/modern/action-bar.tsx`) remembers the body as the element that had the focus, and gives
the focus back to it when it closes, not to the button. The keys still work: the keymap listens on the window.

## Cause

WebKit on macOS follows the system's rule that a click does not focus a button. The gear was given the focus on click
in plan 003 for the same reason; the action bar's buttons were not.

## What was tried

Nothing: named for the user's look in plan [003](../plans/003-base-ui/readme.md) and still so after plan
[008](../plans/008-depth-and-settings/readme.md).

## Options left

- Focus the button on click, as the gear does (`event.currentTarget.focus()`), with a WebKit e2e test that the focus
  is back on it after its dialog closes.
