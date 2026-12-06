# The macOS menu bar: every command in the app's menu

**Since:** 2026-12-06

## Problem

The commands (search, selection, sorting, operations) must be reachable from the macOS menu bar, next to the app's
own menu and File; the user thinks this may need to come before the search and selection (the user, 2026-12-06).

## Direction

- **A native menu bar** built with Tauri's menu API: the app's menu (About, Settings, Quit), then File, Edit,
  Selection, Commands, View, Go, Window, Help; the exact menus are written in the plan.
- **Built from the modules' actions** (plan [002](../plans/002-base-architecture/00-design.md), "A module"): a module
  declares its actions and the menu each belongs to; the menu shows the key the [hotkeys](./hotkeys.md) module binds
  to it, so the menu, the keymap and the action bar never disagree.
- **Enabled only when it can run**: an action that needs a selection is greyed without one; the core tells the shell
  which actions are available for the panel's state.
- **Translated** with the rest of the app's text ([more languages](./more-languages.md)).
- **Built before [search](./search.md) and [selection](./selection.md)** (the user, 2026-12-06), so their commands land
  straight into it.
- Open: whether it is one plan with the [hotkeys](./hotkeys.md) module, since the menu shows the keys; whether the
  text-mode theme also gets an in-window menu bar.
