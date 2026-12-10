# 021 — Commands: hotkeys, menu bar, button bar, user commands: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, macos, system, store,
modules, testing, sandbox, app, ui, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up two ideas:

- **Hotkeys** (since 2026-12-04): hotkeys matter a great deal to the user, as the app is driven from the keyboard. The
  user wants the key layout of the classic two-panel file manager the project grows from, as a separate module of its
  own (the user, 2026-12-04).
- **The macOS menu bar** (since 2026-12-06): the commands (search, selection, sorting, operations) must be reachable
  from the macOS menu bar, next to the app's own menu and File; the user thinks this may need to come before the
  search and the selection (the user, 2026-12-06).

## Goals

1. **The hotkeys module owns the keymap**: which key runs which action, per context, its presets and the user's
   changes; the other modules only declare their actions.
2. **The macOS menu bar** built from the modules' actions, showing their keys, enabled only when they can run.
3. **The right-click menu**: ours, built the same way, plus Finder's services for the items.
4. **A button bar** the user arranges; files dropped on a button run it on them.
5. **User commands**: an external program with parameters as typed placeholders, a confirmation the first time it
   runs; a user menu of them.
6. **A command palette**: one key opens a field that finds any action (user commands included) by its name as the
   user types, shows its key and where it sits in the menu, and runs it as its key would; actions that cannot run
   now are shown greyed.

## Non-goals

- The actions themselves: each comes with its plan (005 operations, 009 selection, 012 search, 018 properties, 019
  clipboard and opening…); this plan gives them keys and places.
- Running a command in the terminal under the panels: plan [024](../024-terminal/readme.md) adds that mode.
- Opening by Launch Services and the per-extension rules: plan
  [019](../019-clipboard-and-macos-integration/00-design.md); a rule there may name a user command of this plan.
- An in-window menu bar drawn by a theme: plan [025](../025-appearance/readme.md) may add one.
- Modules by other authors that add commands: idea [third-party modules](../../ideas/third-party-modules.md).

## Design

### The keymap: module `hotkeys`

- **A module of its own**, `commander-module-hotkeys`: it owns the keymap, its presets and its settings. The other
  modules only declare their actions; the hotkeys module binds keys to them by action id, so a module never knows its
  keys and a key never knows the module behind it. `ActionDescriptor::default_key` stays as a module's suggestion,
  used only when the preset binds nothing to the action and the chord is free.
- **Data**: the module contributes `Keymap { context: KeyContext, bindings: Vec<KeyBinding> }` per context, through a
  new descriptor field `keymaps`; the registry admits exactly one module that provides keymaps and falls back to
  `crates/core/src/keymap.rs`'s browsing keys without one. `KeyContext` is a closed enum: `Panels, QuickFilter,
  Viewer, Editor, Dialog` (a viewer, a player or a dialog has its own keys). A binding to an action no module declares
  is dropped and reported in the module's settings section.
- **The keymap is in the core**: the engine merges the preset, the user's changes and the free default keys and
  sends the result in the snapshot; the UI looks a key up and sends its command, so every theme has the same keys. A
  theme may show the keys (a function-key bar), never define them.
- **The default preset is the classic layout**, taken as a convention and written down by us, never copied from a
  product's files ([clean room](../../restrictions/repository.md)): F3 view, F4 edit, F5 copy, F6 move, ⇧F6 rename,
  F7 new folder, F8 to the Trash, ⇧F8 delete permanently, F2 the user menu, F9 the menu bar, F10 quit (asked); Tab
  the other panel; Space and Insert select; + and − select and unselect by pattern, \* invert; typing starts the quick
  search; Enter and Backspace into and up. It also binds the Mac's ⌘ keys where they do not clash (⌘C, ⌘V, ⌘⌫, ⌘I,
  ⌘↑, ⌘↓, ⌘,). The exact table is written in the module's first step.
- **The Mac preset**, for those who come from Finder: ⌘ keys only (⌘O open, ⌘⌫ Trash, ⌘⇧N new folder, ⌘D duplicate,
  ⌘Y Quick Look…). The user picks the preset and changes any key.
- **The key editor** on the module's section of the settings screen (plan
  [008](../008-depth-and-settings/readme.md): a module's shown settings are listed in its own section under
  "Modules", found by the settings search): the actions with their chords, a search, "record a chord", reset to the
  preset. A chord taken by another action in the same context is shown and refused until the user moves it; a chord
  macOS reserves (a list kept as data: ⌘Tab, ⌘Space, ⌃←, ⌃→, ⌘Q is ours) is warned about.
- **Function keys on a Mac keyboard** send the media keys by default (F3 is Mission Control) unless the system setting
  "Use F1, F2, etc. keys as standard function keys" is on: a `KeyboardSettings` port (`commander-macos`, the global
  preference read once at start and on activation) tells the module; the settings section and a one-time notice
  explain it, and every function-key action also has a ⌘ key in the classic preset.
- **Stored**: `hotkeys.preset` (a choice) and `hotkeys.changes` (a structured value: a list of `{ context, chord,
  command | none }`), through the settings store.

### The menu bar

- **A native menu bar** built with Tauri's menu API by the shell from the core's `MenuBar` data: `Menu { id: MenuId,
  title: Text, items: Vec<MenuItem> }`, `MenuItem = Action { action, title, chord, enabled, checked } | Submenu |
  Separator | System(SystemItem)` (About, Services, Hide, Hide others, Show all, Quit, Minimise, Zoom, Bring all to
  front, Enter full screen, Start dictation, Emoji: the system's own items). `MenuId` is closed: `App, File, Edit,
  Selection, Commands, View, Go, Window, Help`.
- **Built from the modules' actions**: `ActionDescriptor` gains `menu: Option<MenuPlace { menu: MenuId, group: u8,
  order: u8 }>`; a menu shows only the actions that exist, so a plan's commands land in their place when it is built.
  The item shows the chord the hotkeys module binds; the chord is the item's key equivalent, and a menu activation
  sends the same command as the key, so the menu, the keymap and the button bar never disagree.
- **Enabled only when it can run**: the engine sends `MenuChanged` when the active panel's cursor, selection or zone
  changes what an action's `Applies` allows; an action that needs a selection is greyed without one.
- **Translated** with the rest of the app's text (idea [more languages](../../ideas/more-languages.md)): every title
  is a `Text`.
- **The menus laid down** (from a survey of two-panel and Mac file managers, 2026-12-06), so every later plan knows
  where its commands go; the plan that brings each is in brackets:
  - **The app's menu**: About; Settings… (⌘,) [008]; check for updates [deferred: version check]; Services, Hide, Hide
    others, Show all, Quit — the system's own.
  - **File**: New window, New tab [011]; New folder [005], New file; Open, Open with…, Show package contents [019];
    View (F3) [013], Edit (F4) [014]; Copy (F5), Move (F6), Rename [005]; Duplicate; Make symlink, Make alias [018];
    Compress…, Extract…, Test archive [016]; Get info, Change attributes and dates… [018]; Calculate the size of the
    selected folders [009]; Checksums: create, verify; Split file, Combine files; Compare files by content [017];
    Move to Trash (F8), Delete permanently… (a separate, explicit choice) [005]; Close tab [011], Close window.
  - **Edit**: Undo, Redo [idea [undo](../../ideas/undo.md)]; Cut, Copy, Paste (files, as Finder does), Paste as
    symlink; Copy name, Copy path, Copy names and paths of the selected, Copy with details [019]; Select all [009];
    Find… [012]; Start dictation, Emoji — the system's own.
  - **Selection** [009]: Select or unselect the entry (Space); Select by pattern…, Unselect by pattern…; Select all,
    Unselect all, Invert; Select all with the same extension; Select files only, folders only; Restore selection;
    Compare the panels (the missing, the newer, the different); Show the selected only; Save selection to a file…,
    Load selection from a file…
  - **Commands**: Find files… [012]; Find duplicates [012]; Synchronise folders… [017]; Multi-rename… [015]; Open in
    terminal, Show the terminal [024]; User menu (F2) [this plan]; Swap the panels; The other panel to this folder;
    Connect to a server…, Disconnect [022]; Eject.
  - **View**: As list, tree, tiles [025]; Quick view in the other panel [013]; Sort by name, extension, size, date,
    Reverse [007]; Columns… [018]; Folders before files [007]; Show hidden files (⌘⇧.) [010]; Filter… [010]; Refresh; Show the path bar, the action bar, the
    button bar, the status line; Theme, Colour scheme [025]; Enter full screen.
  - **Go**: Back, Forward; Up (enclosing folder); Into; Home, Desktop, Documents, Downloads, Applications; Go to
    folder… (⇧⌘G); Recent folders; Favourites: add the folder, edit, the list [010]; Zones (disks, phones, servers)
    [022, 023]; Switch to the other panel (Tab).
  - **Window**: Minimise, Zoom; tabs: Next tab, Previous tab, Move the tab to the other panel [011]; Bring all to
    front.
  - **Help**: the system's search field; the app's help; Keyboard shortcuts [this plan]; Report an issue.

### The context menu

- A right-click (or ⌃-click, or the menu key of the keymap) on an entry, the selection, the panel's background, a
  column header or a zone tab opens a native popup menu (Tauri's `Menu::popup`) built by the core from the actions'
  `context: Vec<ContextPlace>` (`Entry, Selection, Background, ColumnHeader, ZoneTab`), the same `MenuItem` data.
- **Finder's services** for the items: a Services submenu through `commander-macos`'s `ffi` (the window's view offers
  the items' file URLs to the services system), plus Open with…, Quick Look and Share of plan 019 and Tags of plan 018
  when they are built.
- On a zone tab the menu offers Eject, Unmount and, for a partition not mounted, Mount (plan
  [022](../022-connections/00-design.md)).
- The right-click moves the cursor to the row first and never changes the selection, so the menu acts on what is
  shown.

### User commands and the user menu: module `commands`

- `UserCommand { id, name, program: AbsolutePath, args: Vec<Arg>, folder: FolderArg, output: Output }` with `Arg =
  Literal(String) | Placeholder(Placeholder)`. `Placeholder` is closed: `CursorPath, CursorName, SelectedPaths` (one
  argument per item), `SelectedListFile` (a file of paths, one per line, written by `commander-store` in the app's
  data folder and removed after the run), `ActiveFolder, OtherFolder, OtherCursorPath, DroppedPaths, Asked { prompt
  }` (asked in a dialog at run time). `FolderArg` is `ActiveFolder | OtherFolder | Fixed(AbsolutePath)`; `Output` is
  `Hidden | Shown` (the output and the exit code in a view).
- **No shell line is ever built**: the program runs directly with the argument vector, each placeholder one or more
  whole arguments, so a name with spaces or quotes stays one argument. A user who wants a shell picks `/bin/zsh` with
  a literal `-c` script and passes the placeholders as its positional arguments (`$1`, `$2`…), never inside the script
  text. The same values are given as `COMMANDER_ACTIVE_FOLDER`, `COMMANDER_OTHER_FOLDER`, `COMMANDER_CURSOR` in the
  environment.
- **Runs through a port**: the module returns `Outcome::Run(Invocation)`; the engine resolves the placeholders from
  the panels (checked by `check_listed`) and hands it to a `Programs` port (`commander-system`, `std::process` with an
  absolute program path, no shell, the crate guard's rule). Not an `Operation`: the program is the user's own, and the
  confirmation says the app cannot see what it changes.
- **The first run asks**: a confirmation names the program and the exact arguments of this run; the user's "trust"
  is kept with a digest of the command's definition, so any change of the program or its arguments asks again.
- **The user menu** (F2, Commands → User menu): the user's commands in the user's order and submenus, as a list view
  of the closed set; each command may have a key, set in the key editor like any action.
- **In a development build**: a dry run logs the invocation and runs nothing; a sandbox runs only a program inside
  the sandbox's `home` with every path argument inside it.
- Stored as a structured setting of the module (`commands.list`, `commands.menu`), edited on its settings section.

### The button bar

- An optional strip above the panels (View → Show the button bar): `Button { label, icon: ButtonIcon (Symbol(name) |
  AppIcon(AbsolutePath)), runs: ActionRef (Action(ActionId) | UserCommand(id) | UserMenu(id)) }`, stored as
  `commands.buttons`; arranged on the settings section and by dragging in an edit mode.
- **A drop on a button** runs a user command with the dropped files as `DroppedPaths` (the drop of plan 019, its paths
  checked as a paste's); a button of an action takes no drop and says so.

### Testing

- Negatives first: a chord bound twice in one context; a reserved chord; a binding to an unknown action; a menu item
  of an action that cannot run (greyed); a command whose program is gone or not absolute; a name with spaces, quotes
  and a line break passed as one argument; a changed command asking again; a drop on an action's button; a sandbox
  run of a program outside `home`.
- Fakes of `Programs` and `KeyboardSettings`; sandbox case files `hotkeys.toml` and `commands.toml` (plan
  [004](../004-sandbox/readme.md)) with a fixture script; e2e: the key editor, the button bar and a user command,
  keyboard only; the menu bar's data checked by golden files, the native menu by the shell's tests.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **One plan for the hotkeys module and the menu bar**, since the menu shows the keys.
2. **The classic layout is the default preset**, with the Mac's ⌘ keys added where they do not clash; a Mac preset
   besides; any key can be changed.
3. **A theme brings no preset**: the keys are the user's choice, whatever the theme.
4. **Function keys**: the system setting is detected and explained, and every function-key action has a ⌘ key too.
5. **The native menu bar for every theme**; no in-window menu bar in this plan.
6. **The menu comes before search and selection** (the user, 2026-12-06): recommended to build this plan before plans
   [009](../009-selection-and-folder-sizes/readme.md) and [012](../012-search/readme.md), so their commands land
   straight into it.
7. **User commands run without a shell**, with typed placeholders, and ask the first time and after every change.

The user's choices of 2026-12-10, from a look at the ideas of other file managers:

8. **A command palette**, built like the menus from the modules' actions, so it never lists an action the keymap
   lacks.

## Agent's calls (to check)

1. The UI looks keys up in the core's keymap (as today) rather than sending every key press to the core.
2. F9 opens the menu bar and F10 quits after asking, in the classic preset.
3. The modules are `hotkeys` and `commands`; the menu bar and the context menu are the core's and the shell's.
4. The selection file of `SelectedListFile` lives in the app's data folder and is removed after the run.
5. Keymap changes, user commands and buttons are structured setting values in `settings.json`, one bad value falling
   back to its default as every setting does.
6. The palette opens on ⇧⌘P; its matching (letters in order, words' starts first) is the core's; the actions run
   last come first, kept in memory only.
