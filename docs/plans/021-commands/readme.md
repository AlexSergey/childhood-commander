# 021 — Commands: hotkeys, menu bar, button bar, user commands

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, macos, system, store,
modules, testing, sandbox, app, ui, docs

## Goal

Every command of the app is reachable the way the user likes: from the keys of the classic layout (or the Mac's ⌘
keys), from the macOS menu bar, from a configurable button bar, from the right-click menu, from a command palette that finds any action by name,
and the user adds commands
of their own that run an external program on the items under the cursor or selected. The keymap is owned by the
hotkeys module and every list of commands is built from the modules' actions, so they never disagree. The design:
[`00-design.md`](./00-design.md).

## Plans

Twenty-seven steps, one commit each, run strictly in this order (one implementer at a time); the design's
"Implementation", "Plans" gives the reasons.

1. **[The hotkeys module](./01-hotkeys/readme.md)** (`01-hotkeys`): the keymap per context, the presets (classic by
   default, the Mac's), the user's changes, the key editor on the settings screen, the function-key check.
   1. [Structured settings](./01-hotkeys/01-structured-settings.md)
   2. [The keys' core](./01-hotkeys/02-the-keys-core.md)
   3. [The engine's merged keymap](./01-hotkeys/03-the-engines-merged-keymap.md)
   4. [The module `hotkeys`](./01-hotkeys/04-the-hotkeys-module.md)
   5. [The function keys](./01-hotkeys/05-the-function-keys.md)
   6. [The key editor's IPC](./01-hotkeys/06-the-key-editors-ipc.md)
   7. [The key editor on screen](./01-hotkeys/07-the-key-editor-on-screen.md)
2. **[The menu bar](./02-menu-bar/readme.md)** (`02-menu-bar`): commands placed in menus, built by the core, drawn
   natively by the shell, enabled by the panel's state; F9 and the asked quit.
   1. [Places and the bar's data](./02-menu-bar/01-places-and-the-bars-data.md)
   2. [The engine's bar](./02-menu-bar/02-the-engines-bar.md)
   3. [The native bar](./02-menu-bar/03-the-native-bar.md)
   4. [Popups and F9](./02-menu-bar/04-popups-and-f9.md)
   5. [Quit](./02-menu-bar/05-quit.md)
3. **[The context menu](./03-context-menu/readme.md)** (`03-context-menu`): ours, built the same way; Finder's
   services for the items wait for plan 019 ([deferred](../../deferred/context-menu-services.md)).
   1. [The context menu's command](./03-context-menu/01-the-context-menus-command.md)
   2. [The right-click and ⇧F10](./03-context-menu/02-the-right-click-and-shift-f10.md)
4. **[User commands and the user menu](./04-user-commands/readme.md)** (`04-user-commands`, after plan 02): the
   module `commands`, typed placeholders, the first-run confirmation.
   1. [The types](./04-user-commands/01-the-types.md)
   2. [The adapters](./04-user-commands/02-the-adapters.md)
   3. [The run](./04-user-commands/03-the-run.md)
   4. [The module `commands`](./04-user-commands/04-the-module-commands.md)
   5. [The commands' IPC and editor](./04-user-commands/05-the-commands-ipc-and-editor.md)
   6. [The question and the user menu](./04-user-commands/06-the-question-and-the-user-menu.md)
5. **[The button bar and the command palette](./05-button-bar-palette/readme.md)** (`05-button-bar-palette`):
   buttons for actions and user commands (files dropped on a button wait for plan 019,
   [deferred](../../deferred/button-bar-drop-and-app-icons.md)); the palette.
   1. [The buttons' data](./05-button-bar-palette/01-the-buttons-data.md)
   2. [The button bar on screen](./05-button-bar-palette/02-the-button-bar-on-screen.md)
   3. [The palette's core](./05-button-bar-palette/03-the-palettes-core.md)
   4. [The palette on screen](./05-button-bar-palette/04-the-palette-on-screen.md)
6. **[Sandboxes, end to end and the docs](./06-cases-and-docs/readme.md)** (`06-cases-and-docs`).
   1. [The cases](./06-cases-and-docs/01-the-cases.md)
   2. [End to end](./06-cases-and-docs/02-end-to-end.md)
   3. [The docs](./06-cases-and-docs/03-the-docs.md)

## Acceptance

- One keymap: a key, its menu item, its button and its line in the palette run the same action, and the menu shows the key the keymap binds.
- The classic preset is the default; every key can be changed, a conflict is shown before it is saved.
- A user command runs its program with an argument list built from typed placeholders, never a shell line built by
  joining strings; it runs the first time only after a confirmation that shows the program and its arguments.
- The cases of `hotkeys` and `commands` pass in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built as designed in 27 steps, commits `e5de09f..7c589cd`, plus the final review's fix wave (F1–F12). Results:
`npm run pre-push` green (1985 Rust tests, 910 UI unit tests), e2e core 61, e2e UI 522. The four final reviews found
no Critical issue; their Important ones were fixed in the wave and approved on re-review.

Measurements: `find_commands` takes about 0.5 ms per call (release build), re-merging the dictionary on each keystroke;
the snapshot grew from 5 888 to 12 988 bytes (the keymap, the menu bar, the buttons).

Decisions taken during the build:

- A native key equivalent only for a chord holding ⌘, or a function key F1–F20 with any modifiers; a ⌃ chord without
  ⌘ gets none (⌃A, ⌃E, ⌃K are macOS's text-editing keys).
- Menu and popup ids carry the command's JSON (`m:`/`p:`), never a position, so a stale menu runs what it showed.
- The context menu's place is `Selection` whenever something is selected.
- Key labels write the modifiers in the order of macOS: ⌃⌥⇧⌘.
- ⌘Q stays the system's Quit and asks nothing; F10 asks.
- Sandbox programs: one `stays_home` rule; `home` itself is allowed as a folder or an argument; links are refused.
- A removal of a user command saves the list, its key changes and its buttons in one multi-key save.
- An edit never overwrites a stored list that failed its check, and a refused stored value is written back unchanged by
  every save until it is set.
- A listed name with a line break refuses the run of a command with `SelectedListFile`.
- Tests that need a module live in `crates/e2e`.

Defects the reviews caught: a non-atomic keymap edit, `set_menu` calls arriving out of order, positional menu ids, a
panic leaving the action slot taken, link escapes from the sandbox guard, `encode_*` returning an empty list on
failure, the lost keep of damaged settings, key recording capturing typing after a click in WebKit, and a program's
output with its line breaks collapsed.

Deferred: Finder's services in the context menu and drops and app icons on buttons (plan 019), quit while an operation
runs ([`docs/deferred/`](../../deferred/README.md)). Known issue: the window between the sandbox's program guard and
the program's start ([`operations-program-guard-race`](../../known-issues/operations-program-guard-race.md)).

The user's look: pending, with the hand checks: 01/05 the function-key notice; 02/03 the accelerators (no double run,
no key taken from a field); 02/04 the F9 popup; 02/05 F10 asks, ⌘Q and the close button quit; 03/02 right-click,
⌃-click, ⇧F10; 04 the user menu on F2 and ⇧⌘U; 06 `npm run dev:sandbox -- commands`.
