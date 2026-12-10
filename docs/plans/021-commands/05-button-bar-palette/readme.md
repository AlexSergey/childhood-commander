# 021/05 — The button bar and the command palette

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, app, ui, e2e, docs

An optional strip of buttons above the panels, each running an action, a user command or the user menu, shown from
View › Show the button bar and arranged on the commands' settings section or by moving the buttons in an arranging
mode; and a command palette on ⇧⌘P that finds any command (user commands included) by its name as the user types,
shows its key and its menu place, greys what cannot run now and runs a line as its key would. The core builds the bar's
view and ranks the palette's lines; the UI only draws them. A drop of files on a button and an application's icon wait
for plan 019 ([deferred](../../../deferred/button-bar-drop-and-app-icons.md)). The design:
[`../00-design.md`](../00-design.md), "The button bar", "Implementation" ("The core: menus and the palette", "The core:
user commands, buttons and programs", "The core: settings, the descriptor, questions, the snapshot and the events",
"The engine", "The UI", "Dictionary keys", "End to end"); decisions 8 and 14; agent's calls 14 and 19.

**Depends on:** plan 02 (`Described`, `Availability`, the menu bar and `MenuChanged`, `runCommand`, the native menu's
`menu-activated`) and plan 04 (`UserCommand`, `UserCommandId`, `Button`, `ButtonId`, `ButtonSymbol`, the module
`commands` and its settings, `UserCommandsView`, `UserCommandsEdit`, `edit_user_commands`, `run_user_command`,
`useUserCommands`, the kit's `CommandsEditor`).

## Steps

| #   | Step                                                          | Status      | Consumes                          |
| --- | ------------------------------------------------------------- | ----------- | --------------------------------- |
| 01  | [The buttons' data](./01-the-buttons-data.md)                 | ✅ approved | 01/01, 01/03, 01/05, 02/01, 02/02, 04/01, 04/04, 04/05 |
| 02  | [The button bar on screen](./02-the-button-bar-on-screen.md)  | ✅ approved | 02/03, 04/05, 05/01               |
| 03  | [The palette's core](./03-the-palettes-core.md)               | ✅ approved | 01/03, 02/01, 02/02, 04/01, 04/03, 04/04 |
| 04  | [The palette on screen](./04-the-palette-on-screen.md)        | ✅ approved | 01/02, 02/01, 02/03, 05/03        |

The steps run in the order of the table: 01 is an IPC change (the snapshot's `buttons`, `ButtonsChanged`, the three
button edits of `UserCommandsEdit`, `UserCommandsView`'s `buttons` and `runnable`) and needs plan 04's module and
settings; 02 draws 01's data; 03 is the second IPC change (`find_commands`) and needs plan 02's described commands and
plan 04's recent list (`State.recent`, written by 04/03), which it only reads; 04 draws 03's answer.

## Agent's calls (to check)

None beyond the design's; the gaps this plan's steps had to close are named in each step's "Produces".

## Conclusions

Built in four steps. The buttons are the commands module's data (`commands.buttons`), sent in the snapshot and by
`ButtonsChanged`, drawn above the panels and arranged in place; the palette finds any command by its name through
`find_commands` (case ignored, word starts first, the recent first on an empty query). Measured: `find_commands` takes
about 0.5 ms per call in a release build. A drop on a button and an app's icon on a button are deferred to plan 019.
