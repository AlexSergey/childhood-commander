# 003/04 — The settings screen

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, app, ui, docs

The settings button at the top right of the window and `⌘,` open a settings sheet over the panels, in the reference
project's style: the theme and the language as its first rows, each with its control; a choice updates the core's
setting and the screen follows the core's events. The settings are in the UI state from the start (step 01/07);
whether the sheet is open is the screen's own state; what is listed, its labels, its problems and its values come
from the core. The design: [`../00-design.md`](../00-design.md), "The window", "Implementation" ("The core":
`KeyCommand::OpenSettings` and the default keymap; "The UI": `useSettings`, `useKeymap`, the kit contract and "The
settings screen"); decision 3 and agent's call 15 of the design.

Depends on plans 01 (`CoreState.settings`, `SettingView` with its resolved texts, `SettingValue::Number`, the hidden
`core.ui.divider` of step 01/07;
`KeyCommand::OpenParent` and the keymap of step 01/03), 02 (the gear icon of step 02/04) and 03 (the window's strip
and the `Frame` the button sits in, steps 03/01 and 03/05).

## Steps

| #   | Step                                                               | Status      | Consumes                          |
| --- | ------------------------------------------------------------------ | ----------- | --------------------------------- |
| 01  | [The settings' rows and the ⌘, key](./01-settings-in-the-state.md) | ✔️ done     | 01/03, 01/07                      |
| 02  | [The settings sheet](./02-the-settings-sheet.md)                   | ✔️ done     | 04/01, 01/07, 02/04, 03/01, 03/05 |

## Agent's calls (to check)

1. **A sheet with no settings still opens**: when the start's `get_settings` was refused, the sheet shows its title
   and close button and no rows, so the keys are never paused behind an invisible sheet; `Escape` always closes it.
2. **The settings are not read again when the sheet opens**: the state has them from the start and `setting-changed`
   keeps them fresh (step 01/07).
3. **A shown setting with no control in this plan is left out**: the sheet draws toggles and choices; a `Number`
   setting the core marks as shown would be skipped (none is: `core.ui.divider` is hidden).
4. **The state of the settings file** (`broken`, `newer-version`, `unreadable`) is not drawn on the sheet in this
   plan; a refused update says why through the notice (`core.error.settings-read-only`) (agent's call 15 of the
   design).
5. **Choosing the value a setting already has sends nothing.**
6. **Closing the sheet gives the focus back** to the element that had it before it opened: the settings button when
   it was clicked, the panel when `⌘,` opened it.

## Conclusions

Built as designed in 2 steps.

- **Built**: the settings' rows (`useSettings`, `SettingRowModel` with a choice or a toggle control), `⌘,` as the
  core's `KeyCommand::OpenSettings` handled by the UI; the settings button in the window's strip and the
  `SettingsSheet` of the kit contract, a segmented control and a switch, `Escape` and the close button, the focus given
  back on close.
- **Decided**: the agent's calls above were built as written.
- **Left for later**: the settings file's state on the sheet (agent's call 4); a control for a shown `Number`
  setting; after a mouse click Safari does not focus the settings button, so closing the sheet cannot give it back
  (named for the user's look).
