# Hotkeys: the classic two-panel key layout, as a module

**Since:** 2026-12-04

## Problem

Hotkeys matter a great deal to the user: the app is driven from the keyboard. The user wants the key layout of the
classic two-panel file manager the project grows from, as a separate module of its own (the user, 2026-12-04).

## Direction

- **A module of its own**, `commander-module-hotkeys`: it owns the keymap — which key runs which action — its presets
  and its settings. The other modules only declare their actions (plan
  [002](../plans/002-base-architecture/00-design.md), "A module"); the hotkeys module binds keys to them by action id,
  so a module never knows its keys and a key never knows the module behind it.
- **The default preset is the classic layout**, taken as a convention and written down by us, never copied from a
  product's files ([`../restrictions/repository.md`](../restrictions/repository.md), "Clean room"): function keys for
  the main commands (view, edit, copy, move, new folder, delete), Tab to switch the panel, selection from the keyboard,
  quick search by typing, the usual keys to go up and into a folder. The exact table is written in the module's plan.
- **The Mac's own keys too**: a preset or additions with ⌘ shortcuts (⌘C, ⌘V, ⌘⌫, ⌘↑…) for those who come from Finder;
  the user picks the preset and changes any key in the settings.
- **The keymap is in the core**: the UI sends the key press, the core resolves it to an action, so every theme has the
  same keys (the decision of plan 002 that the state lives in the core); a theme may show the keys (a function-key
  bar), never define them.
- **A viewer, a player or a dialog has its own keys**, a keymap per context (the panels, the viewer, the player) that
  the same module holds.
- **Its settings get a section of the settings screen**: since plan
  [008](../plans/008-depth-and-settings/readme.md) a module's shown settings are listed in the module's own section,
  titled by its `<id>.module.name`, under "Modules" in the sidebar, and found by the settings search.
- Open: function keys on Mac keyboards send the media keys by default (F3 is Mission Control) unless the system setting
  "Use F1, F2, etc. keys as standard function keys" is on — detect it, explain it, offer ⌘ alternatives; conflicts with
  the system's own shortcuts; whether a theme brings a default preset (the text-mode theme the classic one).
