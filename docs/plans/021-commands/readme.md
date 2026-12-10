# 021 — Commands: hotkeys, menu bar, button bar, user commands

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, macos, system, store,
modules, testing, sandbox, app, ui, docs

## Goal

Every command of the app is reachable the way the user likes: from the keys of the classic layout (or the Mac's ⌘
keys), from the macOS menu bar, from a configurable button bar, from the right-click menu, from a command palette that finds any action by name,
and the user adds commands
of their own that run an external program on the items under the cursor or selected. The keymap is owned by the
hotkeys module and every list of commands is built from the modules' actions, so they never disagree. The design:
[`00-design.md`](./00-design.md).

## Plans

1. **The hotkeys module**: the keymap per context, the presets (classic by default, the Mac's), the user's changes,
   the key editor on the settings screen, the function-key check.
2. **The menu bar**: actions placed in menus, built by the core, drawn natively by the shell, enabled by the panel's
   state.
3. **The context menu**: ours, built the same way, with Finder's services for the items.
4. **User commands and the user menu**: the module `commands`, typed placeholders, the first-run confirmation.
5. **The button bar**: buttons for actions and user commands, files dropped on a button.
6. **Sandboxes, end to end and the docs.**

## Acceptance

- One keymap: a key, its menu item, its button and its line in the palette run the same action, and the menu shows the key the keymap binds.
- The classic preset is the default; every key can be changed, a conflict is shown before it is saved.
- A user command runs its program with an argument list built from typed placeholders, never a shell line built by
  joining strings; it runs the first time only after a confirmation that shows the program and its arguments.
- The cases of `hotkeys` and `commands` pass in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
