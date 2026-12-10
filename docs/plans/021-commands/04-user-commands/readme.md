# 021/04 — User commands and the user menu

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, system, store,
operations, modules, testing, sandbox, e2e, app, ui, docs

The user adds commands of their own: an external program with an argument list built from typed placeholders (the
cursor's path or name, the selected paths, a file listing them, the two folders, the other cursor's path, a text
asked at run time), never a shell line built by joining strings. A command runs through a `Programs` port, checked by
the mode's reach (a sandbox runs only a program inside its `home`, never through a link, with its folder and path
arguments in `home` or inside it; a dry run logs it and runs nothing); its first run,
and its first after any change of the program, the arguments or the folder, asks a confirmation that shows the program
and the exact arguments. The module `commands` owns the list, the trust and (for plan 05) the buttons as structured
settings and its section on the settings screen holds the commands' editor; F2 pops up the user menu. The design:
[`../00-design.md`](../00-design.md), "User commands and the user menu: module `commands`" and "Implementation" ("The
core: user commands, buttons and programs", "The engine": a user command's run, "The modules", "The adapters", "The
UI", "Dictionary keys", "The sandbox cases"); decisions 7 and 12; agent's calls 2, 10–13, 18.

**Depends on:** plan 01 (`Structured`, `Shape`, `SettingKind::Structured`, `KeyCommand::RunUserCommand` and
`UserCommandId`, `KeyCommand::UserMenu`, the merged keymap and its recompute, the key editor,
`DescriptorError::Provision`, the registry's provider rule `ProvidedTwice`, the internal write of a structured setting,
the sandbox's `key` and `setting` steps). Of plan 02, step 03 fills the bar's `MenuBar.user` and its Commands › User
commands submenu (02/02's `menu_bar` and `MenuChanged`), and step 06 pops the user menu up (`useNativeMenu.popup`,
`runCommand`, 02/03 and 02/04); steps 01, 02, 04 and 05 need nothing of plan 02. So plan 04 runs after plan 02, not only
after plan 01.

## Steps

| #   | Step                                                                   | Status      | Consumes                  |
| --- | ---------------------------------------------------------------------- | ----------- | ------------------------- |
| 01  | [The types](./01-the-types.md)                                         | ✅ approved | 01/01, 01/02              |
| 02  | [The adapters](./02-the-adapters.md)                                   | ✅ approved | 04/01                     |
| 03  | [The run](./03-the-run.md)                                             | ✅ approved | 04/01, 04/02, 01/03, 01/05, 01/06, 02/02 |
| 04  | [The module `commands`](./04-the-module-commands.md)                   | ✅ approved | 04/01–04/03, 01/04–01/06, 02/02 |
| 05  | [The commands' IPC and editor](./05-the-commands-ipc-and-editor.md)    | ✅ approved | 04/03, 04/04, 01/07       |
| 06  | [The question and the user menu](./06-the-question-and-the-user-menu.md) | ✅ approved | 04/01, 04/05, 02/03, 02/04 |

The steps run in the order of the table: 01 is the core's data, the two ports, the questions (the program question's
body is an IPC change, so the UI's question model and both kits draw it here) and the fakes; 02 the real adapters and
their place in the composition; 03 the engine's run, the trust, the failure event and the user menu's data; 04 the
module that owns the settings, the engine's edits and the first case file; 05 the one IPC change that carries the
commands to the UI and their editor; 06 the F2 popup, the program question's screenshot and the end-to-end flow.

The design's split is kept with two moves the step rules force (each step builds and passes on its own; a step
that changes an IPC contract does the whole change): the program question's body is drawn by the kits in 01, where
the body enters the bindings; the engine's `edit_user_commands` and `user_commands` are in 04, where the sandbox's
`save-command` step needs them, and 05 carries them over the IPC. The buttons' edits and the page's `buttons` and
`runnable` are plan 05's (05/01); this plan stores the buttons' setting and gives `decode_buttons`/`encode_buttons`.

## Conclusions

Built in six steps. The core holds the user command, its placeholders and `invocation_of` (an argument vector, never a
shell line); `SystemPrograms` runs an absolute program, `FileSelectionList` writes the list file, `GuardedPrograms`
keeps a sandbox's programs inside its `home`; the engine runs a command on its own thread, asks the program question
unless the definition is trusted, and lists both panels again; the module `commands` owns the list, the editor and the
user menu.

Decided during the build: the sandbox's guard is one `stays_home` rule, `home` itself allowed as a folder or an
argument, links refused; a removal saves the list, its key changes and its buttons in one multi-key save; a listed name
with a line break refuses a run with `SelectedListFile` (final review); the program question shows each argument
exactly, an empty one named. Caught by the reviews: a panic leaving the action slot taken, link escapes from the
sandbox guard, `encode_*` returning an empty list on failure, a program's output with its line breaks collapsed.
Known issue: the window between the guard and the program's start
([`operations-program-guard-race`](../../../known-issues/operations-program-guard-race.md)). Hand check pending: 04,
the user menu on F2 and ⇧⌘U.
