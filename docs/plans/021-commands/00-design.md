# 021 — Commands: hotkeys, menu bar, button bar, user commands: design

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, macos, system, store,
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
    Connect to a server…, Disconnect [028]; Eject [022].
  - **View**: As list, tree, tiles [025]; Quick view in the other panel [013]; Sort by name, extension, size, date,
    Reverse [007]; Columns… [018]; Folders before files [007]; Show hidden files (⌘⇧.) [010]; Filter… [010]; Refresh; Show the path bar, the action bar, the
    button bar, the status line; Theme, Colour scheme [025]; Enter full screen.
  - **Go**: Back, Forward; Up (enclosing folder); Into; Home, Desktop, Documents, Downloads, Applications; Go to
    folder… (⇧⌘G); Recent folders; Favourites: add the folder, edit, the list [010]; Zones (disks, phones, servers)
    [022, 023, 028]; Switch to the other panel (Tab).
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
  [022](../022-volumes/00-design.md)).
- The right-click moves the cursor to the row first and never changes the selection, so the menu acts on what is
  shown.

### User commands and the user menu: module `commands`

- `UserCommand { id, name, program: AbsolutePath, args: Vec<Arg>, folder: FolderArg, output: Output }` with `Arg =
  Literal(String) | Placeholder(Placeholder)`. `Placeholder` is closed: `CursorPath, CursorName, SelectedPaths` (one
  argument per item), `SelectedListFile` (a file of paths, one per line, written by `commander-store` in the app's data
  folder and removed after the run; a listed path holding a line break refuses the run, since it would read as two
  paths), `ActiveFolder, OtherFolder, OtherCursorPath, DroppedPaths, Asked { prompt }` (asked in a dialog at run time).
  `FolderArg` is `ActiveFolder | OtherFolder | Fixed(AbsolutePath)`; `Output` is `Hidden | Shown` (the output and the
  exit code in a view).
- **No shell line is ever built**: the program runs directly with the argument vector, each placeholder one or more
  whole arguments, so a name with spaces or quotes stays one argument. A user who wants a shell picks `/bin/zsh` with
  a literal `-c` script and passes the placeholders as its positional arguments (`$1`, `$2`…), never inside the script
  text. The same values are given as `COMMANDER_ACTIVE_FOLDER`, `COMMANDER_OTHER_FOLDER`, `COMMANDER_CURSOR` in the
  environment.
- **Runs through a port**: the module returns `Outcome::Run(Invocation)`; the engine resolves the placeholders from
  the panels (every path taken from the panels' own listing) and hands it to a `Programs` port (`commander-system`,
  `std::process` with an absolute program path, no shell, the crate guard's rule). Not an `Operation`: the program is
  the user's own, and the confirmation says the app cannot see what it changes.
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

## Implementation

Written on 2026-12-10 from the code at `f1f9a9b` (plans 002–008, 004–006 and 026 built). Every contract below is
exact: a step that needs a change to it changes it here first, in the same commit, and names it in its plan's
conclusions. The agent's calls this section takes are listed at the end ("Agent's calls (to check)").

### What exists and this plan changes

- **The keymap**: `crates/core/src/keymap.rs` holds `Modifier`, `KeyChord` (serialized only), `KeyCommand` (eight
  kinds) and `default_keymap()` (17 browsing bindings). `Registry::keymap()` (`crates/engine/src/registry.rs`) appends
  every action's `default_keys` (the design's `default_key` is a list in the code) and `register` refuses a default key
  already bound (`RegistryError::KeyTaken`). The snapshot carries the list once; nothing changes it in a session. The
  UI's `useKeymap` (`app/ui/src/logic/use-keymap.ts`) matches `KeyboardEvent.key` and every modifier exactly and maps
  a `KeyCommand` to its IPC call (`commandFor`); `keyLabel` writes a chord.
- **Actions**: `ActionDescriptor { id, applies, default_keys }`; the action bar (`useActionBar`) shows each action's
  first default key. `Target::applies` decides whether an action can run; `start_action` refuses `not-applicable`.
- **Settings**: `SettingKind` is `Toggle | Choice | Number`, `SettingValue` the untagged `bool | string | u32`; no
  setting holds a list. A module's section is listed when it has a shown setting.
- **Nothing** of a menu, a program run, the function-key preference or a file drop exists. The only file drop the
  design names is plan 019's; it is not built.

### Where the code lives

| Crate / folder              | Files added or changed                                                                                       |
| --------------------------- | ------------------------------------------------------------------------------------------------------------ |
| `commander-core`            | `keymap.rs` (Deserialize, new kinds), `keymaps.rs` (new: contexts, presets, changes, the merge), `commands.rs` (new: the core's commands), `menu.rs` (new: places, `MenuBar`, the native shapes), `palette.rs` (new: the matching), `user_command.rs` (new: user commands, buttons, `invocation_of`), `programs.rs` (new: the `Programs` and `SelectionList` ports), `keyboard.rs` (new: `KeyboardSettings`), `module.rs` (`ActionDescriptor.menu`, `.context`, `ModuleDescriptor` provisions), `settings/` (`Structured`), `question.rs` (`QuestionBody::Program`, `program_question`, `quit_question`), `event.rs`, `command.rs`, `error.rs`, `texts.rs`, `locales/en.json`, `lib.rs` |
| `commander-engine`          | `registry.rs` (one keymap provider, one user-commands provider, no `KeyTaken`), `keys.rs` (new: the merged keymap, the key editor, `edit_keymap`), `menus.rs` (new: the bar, availability, the context menu), `programs.rs` (new: the run of a user command), `palette.rs` (new: `find_commands`, the recent list), `quit.rs` (new: the quit question), `engine.rs`, `state.rs`, `questions.rs` (`Asker::Program`, `Asker::Quit`), `settings.rs`, `testing.rs`, `tests/` |
| `commander-system`          | `programs.rs` (new: `SystemPrograms`)                                                                         |
| `commander-macos`           | `keyboard.rs` (new: `MacKeyboard`), `ffi.rs` (the global preference read)                                    |
| `commander-store`           | `selection_list.rs` (new: `FileSelectionList`), `settings_file.rs` (structured values)                       |
| `commander-operations`      | `guarded_programs.rs` (new: `GuardedPrograms`), `dry_run.rs` (the `program` log line)                         |
| `commander-testing`         | `fake_programs.rs`, `fake_keyboard.rs`, `memory_selection_list.rs` (new); `harness.rs` (the provisions); `tree_snapshot.rs` (`without`) |
| `modules/hotkeys` (new)     | `commander-module-hotkeys`: `lib.rs`, `presets.rs` (the two tables), `reserved.rs`, `locales/en.json`        |
| `modules/commands` (new)    | `commander-module-commands`: `lib.rs`, `locales/en.json`                                                     |
| `commander-sandbox`         | `case_file.rs` (steps `key`, `setting`, `bind`, `unbind`, `reset-keys`, `save-command`, `run-command`), `checklist.rs` |
| `commander-e2e`             | `tests/sandboxes.rs`, `tests/sandboxes/run.rs` (the new steps), `tests/menu.rs` (new: the bar's goldens)     |
| `commander-app`             | `menu.rs`, `menu/accelerator.rs`, `menu/tests.rs` (new), `commands.rs`, `events.rs` (`send`, quit), `lib.rs` (menu events, focus), `compose.rs` (ports, modules), `build.rs`, `capabilities/default.json`, `tests/bindings.rs`, `tests/config.rs` |
| `app/ui`                    | `ipc/`, `state/`, `logic/` (`use-keymap.ts`, `key-label.ts`, `use-native-menu.ts`, `use-key-editor.ts`, `use-palette.ts`, `use-button-bar.ts`, `use-user-commands.ts`, `chord-of.ts`), `kit/contract.ts`, `themes/modern/` (key editor, palette, button bar, commands editor, program question), `test/plain-kit/`, `locales/en.json`; e2e `keys.spec.ts`, `palette.spec.ts`, `button-bar.spec.ts`, `user-commands.spec.ts`, `core-mock.ts`, `sandbox-cases.ts`, `screens.spec.ts` |
| `fixtures/`                 | `sandboxes/hotkeys.toml`, `sandboxes/commands.toml` and their goldens, `golden/menu-bar-classic.json`, `golden/menu-bar-mac.json`; every `.json` golden (the snapshot's new fields) |

Two new modules, three new ports (`Programs`, `SelectionList`, `KeyboardSettings`), no new crate besides the modules,
no new dependency: the menu is Tauri's own `tauri::menu` (2.12.5, on by default on the desktop), and the function-key
preference needs one more feature of `objc2-foundation`, `NSUserDefaults` (`docs/dependencies.md` updated in that
step).

### The core: keys (`commander-core`)

```rust
// crates/core/src/keymap.rs
// Modifier and KeyChord gain Deserialize; a chord deserializes through KeyChord::new, so a stored or sent chord is
// checked and its modifiers sorted. A one-letter key is stored lower-case: KeyChord::new lower-cases it.
impl KeyChord {
    /// Whether the chord has no modifier and is not a function key: such a chord types into a field and is never a
    /// menu's key equivalent.
    pub fn is_plain(&self) -> bool;
    /// Whether the key is F1–F20.
    pub fn is_function_key(&self) -> bool;
    /// The chord as the UI's `keyLabel` writes it, the modifiers in macOS's order ⌃⌥⇧⌘ (`⇧⌘N`, `⇧F6`), for the
    /// texts with a `{chord}` argument.
    pub fn label(&self) -> String;
}

/// What a key, a menu item, a button or a line of the palette does; the UI turns it into its command.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum KeyCommand {
    MoveCursor { to: CursorMove }, ToggleSelect, Open, SwitchPanel, OpenParent, OpenSettings,
    RunAction { action: ActionId }, SelectByMask { mode: MaskMode },
    // new:
    /// Runs a user command on the active panel.
    RunUserCommand { command: UserCommandId },
    /// The UI pops up the user menu at the active panel.
    UserMenu,
    /// The UI pops up the whole menu bar as one menu at the active panel (F9).
    ShowMenu,
    /// The UI asks for the context menu of the cursor's entry and pops it up.
    ContextMenu,
    /// The UI opens the command palette.
    OpenPalette,
    /// The UI opens the settings at the keys' section.
    ShowKeys,
    /// Shows or hides the button bar (the setting `commands.button-bar`).
    ToggleButtonBar,
    /// Asks whether to quit (F10); ⌘Q is the system's Quit and does not ask.
    Quit,
}
// CursorMove, MaskMode and ActionId gain the Ord and Hash they lack, so a command can key a set.
// default_keymap() stays: the keymap when no module provides one (tests, a build without the hotkeys module).

// crates/core/src/keymaps.rs (new)
/// Where a binding applies. Today only the panels; the quick filter (plan 010), the viewer (013) and the editor (014)
/// add their contexts; a dialog's keys stay the question's own (letters per answer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum KeyContext { Panels }

/// The bindings of one context.
pub struct Keymap { pub context: KeyContext, pub bindings: Vec<KeyBinding> }

/// A named key layout: `id` is a kebab-case option of the preset setting.
pub struct Preset { pub id: &'static str, pub keymaps: Vec<Keymap> }

/// What the one module that owns the keymap declares.
pub struct Keymaps {
    /// The presets, the first the default.
    pub presets: Vec<Preset>,
    /// The chords macOS takes for itself, warned about in the key editor.
    pub reserved: Vec<KeyChord>,
    /// The choice that picks the preset; its options are exactly the presets' ids.
    pub preset_setting: SettingKey,
    /// The hidden structured setting of the user's changes (`Shape::KeyChanges`).
    pub changes_setting: SettingKey,
    /// The hidden toggle set once the function-key notice was shown.
    pub notice_setting: SettingKey,
}

/// One change of the user's: `command: None` frees the chord.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyChange { pub context: KeyContext, pub chord: KeyChord, pub command: Option<KeyCommand> }

/// A binding that was left out, and why.
pub enum Dropped {
    /// It runs an action no module declares, or a user command that is gone.
    UnknownCommand { chord: KeyChord, command: KeyCommand },
    /// Two changes bind the chord (a hand-edited file); the first is kept.
    Twice { chord: KeyChord },
}

/// The keymap in use: the preset, the user's changes over it, then each declared default key still free.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergedKeymap { pub bindings: Vec<KeyBinding>, pub dropped: Vec<Dropped> }

/// Pure: `base` (the preset's panels keymap, or `default_keymap()`), then `changes` in order (a chord bound again
/// replaces, `None` frees it), then for every command in `defaults` with no chord yet each of its default chords that
/// is free and named by no change (a chord the user freed stays free). `known` says whether a command exists now (an
/// action declared, a user command defined).
pub fn merge_keymap(
    base: &[KeyBinding],
    changes: &[KeyChange],
    defaults: &[(KeyCommand, Vec<KeyChord>)],
    known: &dyn Fn(&KeyCommand) -> bool,
) -> MergedKeymap;

/// What `bind` refuses: the chord runs another command in the context.
pub fn chord_taken(bindings: &[KeyBinding], chord: &KeyChord, command: &KeyCommand) -> Option<KeyCommand>;

/// Whether the system's function-key preference sends F1–F12 to the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum FunctionKeys { Standard, Media }

// crates/core/src/keyboard.rs (new)
/// The system's keyboard preferences; `commander-macos` reads them, `commander-testing` fakes them.
pub trait KeyboardSettings: Send + Sync {
    /// Read now: the global preference "Use F1, F2, etc. keys as standard function keys".
    fn function_keys(&self) -> FunctionKeys;
}
```

**The core's own commands** (`crates/core/src/commands.rs`, new): the commands that are not a module's action, as data
an action has.

```rust
/// A command of the core's, described as an action is: its name and description texts, where it applies, its menu
/// place and context places.
pub struct CoreCommand {
    /// The kebab-case id: `core.command.<id>.name`, the sandbox's `bind { command = "<id>" }`.
    pub id: &'static str,
    pub command: KeyCommand, pub name: CoreKey, pub description: CoreKey, pub applies: Applies,
    pub menu: Option<MenuPlace>, pub context: Vec<ContextPlace>,
}
/// Every command of the core's, in the key editor's order (the six cursor moves, open, open-parent, switch-panel,
/// toggle-select, select-by-mask add and remove, open-settings, show-keys, user-menu, show-menu, context-menu,
/// open-palette, toggle-button-bar, quit). `RunAction` and `RunUserCommand` are not here: they are described by their
/// action and their user command.
pub fn core_commands() -> Vec<CoreCommand>;
```

### The core: menus and the palette

```rust
// crates/core/src/menu.rs (new)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum MenuId { App, File, Edit, Selection, Commands, View, Go, Window, Help }

/// Where a command sits: its menu, its group (a separator between groups) and its order in the group.
pub struct MenuPlace { pub menu: MenuId, pub group: u8, pub order: u8 }

/// Where a right-click lands. A column header (plan 007) and a zone tab (plan 022) are added by their plans.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ContextPlace { Entry, Selection, Background }

/// An item of the system's own, worded and acted by macOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SystemItem {
    About, Services, Hide, HideOthers, ShowAll, Quit, Undo, Redo, Cut, Copy, Paste, SelectAll, Minimise, Zoom,
    BringAllToFront, EnterFullScreen,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum MenuItem {
    /// `chord`: the first chord the keymap binds to the command; `checked`: `Some` for a toggle.
    Command { command: KeyCommand, title: Text, chord: Option<KeyChord>, enabled: bool, checked: Option<bool> },
    Submenu { title: Text, items: Vec<MenuItem> },
    Separator,
    System { item: SystemItem },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Menu { pub id: MenuId, pub title: Text, pub items: Vec<MenuItem> }

/// The menu bar, and the user menu (F2), built by the engine from the commands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MenuBar { pub menus: Vec<Menu>, pub user: Vec<MenuItem> }

/// What the active panel allows now: `applies` met or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Availability { pub cursor: bool, pub selection: bool }
impl Availability { pub fn allows(self, applies: Applies) -> bool; }

/// A described command: the core's or an action, with its texts, places and the applies rule. Lives in
/// `commands.rs` beside `CoreCommand` (born in 01/02 without `menu` and `context`, which 02/01 adds).
pub struct Described { pub command: KeyCommand, pub title: Text, pub description: Text, pub applies: Applies,
    pub menu: Option<MenuPlace>, pub context: Vec<ContextPlace> }

/// Pure: the bar from the described commands, the merged keymap and the availability. Every menu in `MenuId`'s
/// order; within a menu the groups in order with a separator between, each group's commands by `order` then title
/// key; the system items at their fixed places (the app's menu: About, then Settings…, then Services, Hide, Hide
/// others, Show all, Quit; Edit: Undo, Redo, Cut, Copy, Paste, Select all before the commands; View: Enter full
/// screen last; Window: Minimise, Zoom, Bring all to front). A menu with neither a command nor a system item is left
/// out. Commands › "User commands" is a submenu of the user menu when it is not empty. `user` is the user menu.
pub fn menu_bar(commands: &[Described], user: &[MenuItem], keymap: &[KeyBinding], at: Availability,
    checked: &dyn Fn(&KeyCommand) -> Option<bool>) -> MenuBar;

/// Pure: the context menu of `place` from the same commands, in menu order, separators between menus' groups.
pub fn context_menu(commands: &[Described], place: ContextPlace, keymap: &[KeyBinding], at: Availability)
    -> Vec<MenuItem>;

// The native shapes: what the UI sends the shell after it resolved every Text (`set_menu`, `popup_menu`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum NativeItem {
    /// `id`: the UI's handle, echoed in `MenuActivated`.
    Command { id: String, title: String, chord: Option<KeyChord>, enabled: bool, checked: Option<bool> },
    Submenu { title: String, items: Vec<NativeItem> },
    Separator,
    System { item: SystemItem },
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
pub struct NativeMenu { pub id: MenuId, pub title: String, pub items: Vec<NativeItem> }
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
pub struct NativeMenuBar { pub menus: Vec<NativeMenu> }

// crates/core/src/palette.rs (new)
/// One line of the palette.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PaletteEntry {
    pub command: KeyCommand, pub title: Text, pub chord: Option<KeyChord>,
    /// The titles of the menu and submenu it sits in, outermost first; empty when it has no menu place.
    pub place: Vec<Text>,
    pub enabled: bool,
    /// The matched runs of the resolved title, as `[start, end)` character indices, for marking.
    pub marks: Vec<(u32, u32)>,
}
/// Pure: whether `query`'s letters appear in `name` in order, case ignored (Unicode lower case; diacritics are not
/// folded: no new dependency), and how well: a run that starts a word scores above one inside a word, fewer runs
/// above more; `None` when it does not match. An empty query matches everything with no marks. The exact scoring is
/// 05/03's: `1000 + 15 × word-start runs − 10 × runs − min(first index, 50)`.
pub fn rank(query: &str, name: &str) -> Option<Ranked>;
pub struct Ranked { pub score: u32, pub marks: Vec<(u32, u32)> }
```

### The core: user commands, buttons and programs

```rust
// crates/core/src/user_command.rs (new)
/// A user command's id: numbered by the engine when it is saved, stable in the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct UserCommandId(u32);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UserCommand {
    pub id: UserCommandId,
    /// The user's name, shown as typed.
    pub name: String,
    /// An absolute path; checked when it is saved and again when it runs.
    pub program: PathBuf,
    pub args: Vec<Arg>,
    pub folder: FolderArg,
    pub output: Output,
    /// The user menu's submenu it sits in; `None` at the menu's top. One level.
    pub group: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Arg { Literal { text: String }, Placeholder { placeholder: Placeholder } }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Placeholder {
    CursorPath, CursorName,
    /// One argument per selected item (the cursor's entry when nothing is selected).
    SelectedPaths,
    /// One argument: the path of a file listing the selected paths, one per line.
    SelectedListFile,
    ActiveFolder, OtherFolder, OtherCursorPath,
    /// Asked in a dialog at run time; `prompt` is the user's own words.
    Asked { prompt: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum FolderArg { ActiveFolder, OtherFolder, Fixed { path: PathBuf } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Output { Hidden, Shown }

impl UserCommand {
    /// `Entry` when an argument needs the cursor, `Selection` when one needs the selection, else `Anywhere`.
    pub fn applies(&self) -> Applies;
    /// What the confirmation's trust is kept for: the program, the arguments and the folder (not the name, the
    /// output or the group).
    pub fn definition(&self) -> Definition;
    /// Refuses a program that is not absolute, an empty name, an `Asked` with an empty prompt, a `Fixed` folder
    /// that is not absolute: `InvalidFields` with the field ids `name`, `program`, `args`, `folder`.
    pub fn check(&self) -> Result<(), CommandError>;
}

/// The part of a command the user trusted; compared whole, so any change asks again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Definition { pub program: PathBuf, pub args: Vec<Arg>, pub folder: FolderArg }

/// What a run is resolved from, taken from the panels by the engine.
pub struct RunPlaces { pub target: Target, pub other_cursor: Option<EntryRef> }

/// One argument of an invocation: a path of the user's is checked by the reach, the list file is the app's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InvocationArg { Literal(OsString), Path(PathBuf), AppFile(PathBuf) }

/// A program to run, no shell involved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub program: PathBuf, pub args: Vec<InvocationArg>, pub folder: PathBuf,
    /// `COMMANDER_ACTIVE_FOLDER`, `COMMANDER_OTHER_FOLDER`, `COMMANDER_CURSOR` (when there is a cursor).
    pub env: Vec<(&'static str, OsString)>,
    pub output: Output,
}

/// Pure: each placeholder becomes whole arguments (a name with spaces, quotes or a line break stays one argument);
/// `asked` holds the answers of the `Asked` placeholders in order; `list_file` the written list when the command
/// has `SelectedListFile`. Refuses `NotApplicable` without the cursor or the other panel's cursor it needs.
pub fn invocation_of(command: &UserCommand, at: &RunPlaces, asked: &[String], list_file: Option<&Path>)
    -> Result<Invocation, CommandError>;

/// A button of the button bar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Button {
    pub id: ButtonId, pub label: String, pub symbol: Option<ButtonSymbol>,
    /// `RunAction`, `RunUserCommand` or `UserMenu`; any other is refused when saved.
    pub runs: KeyCommand,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct ButtonId(u32);
/// The kit's icons a button may show; every kit draws each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ButtonSymbol { Folder, Copy, Move, Trash, Terminal, Star, Gear, Play }

/// What the one module that owns the user commands declares.
pub struct UserCommands {
    pub list_setting: SettingKey,      // Shape::UserCommands
    pub buttons_setting: SettingKey,   // Shape::Buttons
    pub trusted_setting: SettingKey,   // Shape::Trusted
    pub button_bar_setting: SettingKey, // a shown toggle
}

// crates/core/src/programs.rs (new)
/// Runs a program to its end; never through a shell. `commander-system` runs it, `GuardedPrograms` checks it first.
pub trait Programs: Send + Sync {
    fn run(&self, invocation: &Invocation) -> Result<ProgramEnd, ProgramError>;
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramEnd {
    /// The exit code; `None` when a signal ended it.
    pub code: Option<i32>,
    /// With `Output::Shown`: standard output then standard error, the first 64 KiB, lossy UTF-8.
    pub output: Option<String>,
    /// A dry run: nothing was started.
    pub dry_run: bool,
}
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum ProgramError {
    #[error("the program is not there")] NotFound,
    #[error("the program cannot be run")] NotExecutable,
    /// The reach refused the program or a path argument.
    #[error("refused: {reason:?}")] Refused { reason: Text },
    #[error("the program could not be started: {kind}")] Io { kind: std::io::ErrorKind },
}
/// `program` fills the texts' `{path}` (a `TextArg::Path`, so a sandbox report writes it relative).
impl ProgramError { pub fn text(&self, program: &Path) -> Text; }

/// The file of `SelectedListFile`: written in the app's data folder (`commander-store`), emptied after the run.
pub trait SelectionList: Send + Sync {
    fn write(&self, paths: &[PathBuf]) -> Result<PathBuf, StoreError>;
    fn clear(&self) -> Result<(), StoreError>;
}
```

Rules of saving and of arguments (2026-12-10, review of 04/01):

- `encode_commands`, `encode_trusted` and `encode_buttons` return `Result<Structured, CommandError>`; a list that cannot
  be written (a path that is not UTF-8) is `Internal`, never an empty list, so a save cannot wipe the user's data.
  `UserCommand::check` refuses a program or a `Fixed` folder that is not UTF-8 (`core.field.path.not-utf8`), so a
  checked command always encodes.
- A stored list that failed its shape check is never overwritten by an edit: an edit of `commands.list`,
  `commands.trusted` or `hotkeys.changes` (`edit_keymap`, and the key changes dropped with a removed command) is refused
  with the setting's problem (`Setting(WrongType)`) and nothing is saved, instead of writing the default back over the
  value. The cost: the user must fix the bad value by hand in the file before editing it (the keymap reset is refused
  too), and until then every save writes it back unchanged.
- A `CursorName` such as `-rf` is read as an option by many programs. Accepted by design: there is no shell, the program
  is the user's own and the program question shows every argument. The editor's help advises a literal `--` before
  name placeholders and prefers the path placeholders.

### The core: settings, the descriptor, questions, the snapshot and the events

```rust
// crates/core/src/settings/mod.rs
pub enum SettingKind { Toggle, Choice { .. }, Number { .. },
    /// A value of a closed shape; always hidden, edited by its own commands.
    Structured { shape: Shape } }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Shape { KeyChanges, UserCommands, Buttons, Trusted }
pub enum SettingValue { Toggle(bool), Text(String), Number(u32),
    /// Any other JSON value; `Shape::parse` checks it. Last, so the untagged decode tries the others first.
    Structured(Structured) }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "Array<unknown>")]   // every shape is a list; `unknown` would swallow the whole `SettingValue` union
pub struct Structured(serde_json::Value);
impl Structured { pub fn new(value: serde_json::Value) -> Self; pub fn value(&self) -> &serde_json::Value;
    pub fn empty() -> Self;
    /// The value as key changes; `None` when it is not a list of them.
    pub fn key_changes(&self) -> Option<Vec<KeyChange>>; }
impl Shape {
    /// `WrongType { key }` when the value is not the shape's list (`Vec<KeyChange>`, `Vec<UserCommand>`,
    /// `Vec<Button>`, `Vec<Definition>`); one bad element fails the whole value, which falls back to its default
    /// (empty) while the stored value is written back as it was until the key is set (`ResolvedSettings` keeps it,
    /// `to_stored` writes it, `set` drops it). Each shape is exact from the step that brings its type (01/02
    /// `KeyChanges`, 04/01 the other three); before it, any JSON list passes.
    pub fn check(self, key: &str, value: &Structured) -> Result<(), SettingProblem>;
}
impl ModuleSettings { pub fn structured(&self, key: &str) -> Option<&Structured>; }
// SettingsSchema::new refuses a structured setting that is not hidden: SchemaError::StructuredShown { key } (a
// descriptor alone cannot know whether `.hidden()` follows); with_keymaps and with_user_commands refuse a shown one
// with DescriptorError::Provision.
// Engine::update_setting refuses a structured key (`wrong-type`): only edit_keymap and edit_user_commands write it.
// The store decodes every value (a value no longer skips: it is Structured); settings.json keeps the format 1.

// crates/core/src/module.rs
pub struct ActionDescriptor {
    pub id: ActionId, pub applies: Applies, pub default_keys: Vec<KeyChord>,
    /// Its place in the menu bar; `None` keeps it out of the bar (the palette still lists it).
    pub menu: Option<MenuPlace>,
    /// The right-click menus it is in.
    pub context: Vec<ContextPlace>,
}
pub enum DescriptorError { /* … as today, then: */ Provision { key: String } }   // born in 01/02
impl ModuleDescriptor {
    /// The keymap the module owns; refused (`DescriptorError::Provision`) when a setting it names is not the
    /// module's own of the right kind, or a preset id is not an option of the preset setting.
    pub fn with_keymaps(self, keymaps: Keymaps) -> Result<Self, DescriptorError>;
    /// The user commands the module owns; the same check.
    pub fn with_user_commands(self, commands: UserCommands) -> Result<Self, DescriptorError>;
    pub fn keymaps(&self) -> Option<&Keymaps>;
    pub fn user_commands(&self) -> Option<&UserCommands>;
}

// crates/core/src/question.rs
pub enum QuestionBody { /* … as today, then: */
    /// Before a user command's first run, or its first after a change.
    Program { name: String, program: String, args: Vec<String>, folder: String, note: Text },
}
/// "Run “{name}”?": the body above; Run (`AnswerKey::Confirm`, letter R, `Tone::Danger`) and Cancel as a button;
/// the default Cancel (a program of the user's may change anything).
pub fn program_question(name: &str, invocation: &Invocation) -> Question;
/// "Quit Childhood Commander?": Quit (`Confirm`, letter `core.answer.quit.key` Q) and Cancel; the default Quit.
pub fn quit_question() -> Question;
/// The `Asked` placeholders of one run: one text field per prompt (`asked-<n>`), labelled by the prompt.
pub fn asked_question(name: &str, prompts: &[&str]) -> Question;
// None of the three is a confirmation setting: no stored value skips them (as ALWAYS_ASKED).

// crates/core/src/command.rs
pub struct Snapshot { /* … as today (keymap: the merged panels keymap; actions: keys from it), then: */
    pub menu: MenuBar,
    pub buttons: ButtonBarView,
    pub function_keys: FunctionKeys,
}
pub struct ButtonBarView { pub shown: bool,
    /// The toggle's key (`commands.button-bar`) that `toggle-button-bar` updates; empty without a provider.
    pub setting: String,
    pub buttons: Vec<ButtonView> }
impl ButtonBarView { pub fn none() -> ButtonBarView; /* hidden, no key, no button */ }
pub struct ButtonView { pub id: ButtonId, pub label: String, pub symbol: Option<ButtonSymbol>, pub runs: KeyCommand,
    /// The command's title, for the tooltip and a button without a label.
    pub title: Text, pub enabled: bool }
pub struct SettingSectionView { /* … as today, then: */
    /// The editor the section shows after its settings: the keys or the commands; set from the module's provision.
    pub editor: Option<SectionEditor> }
#[serde(rename_all = "kebab-case")] pub enum SectionEditor { Keys, Commands }

/// The key editor's page (`get_key_editor`).
pub struct KeyEditorView {
    pub preset: String,
    pub rows: Vec<KeyRow>,
    /// The dropped bindings, in the core's words (`core.keys.dropped.*`).
    pub dropped: Vec<Text>,
    /// The function-key explanation when the preference sends the media keys.
    pub notice: Option<Text>,
}
pub struct KeyRow {
    pub command: KeyCommand, pub context: KeyContext, pub title: Text, pub description: Text,
    pub chords: Vec<ChordView>,
    /// Whether the user's changes touch the row.
    pub changed: bool,
}
pub struct ChordView { pub chord: KeyChord, pub warning: Option<Text> }

/// A change of the keymap (`edit_keymap`).
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum KeymapEdit {
    /// Adds `chord` to `command`; refused `key-taken` when the chord runs another command in the context.
    Bind { context: KeyContext, chord: KeyChord, command: KeyCommand },
    /// Frees `chord`.
    Unbind { context: KeyContext, chord: KeyChord },
    /// Drops every change: the preset again.
    Reset,
}

/// The commands' page (`get_user_commands`). 04/04 brings `commands` and `placeholders`; 05/01 adds `buttons` and
/// `runnable` (with `RunnableView`) and the three button edits of `UserCommandsEdit`. Both live in `user_command.rs`.
pub struct UserCommandsView {
    pub commands: Vec<UserCommand>,
    pub buttons: Vec<Button>,
    /// Every placeholder with its label, in the editor's order.
    pub placeholders: Vec<PlaceholderView>,
    /// What a button may run: every action, every user command and the user menu, with titles.
    pub runnable: Vec<RunnableView>,
}
pub struct PlaceholderView { pub placeholder: Placeholder, pub label: Text }
pub struct RunnableView { pub command: KeyCommand, pub title: Text }

/// A change of the user commands or the buttons (`edit_user_commands`).
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum UserCommandsEdit {
    /// `id: None` adds it with a new id; refused `invalid-fields` by `UserCommand::check`.
    SaveCommand { command: UserCommandDraft },
    /// Drops the command's key changes and its buttons with it, in one save of the settings file (a multi-key write).
    RemoveCommand { id: UserCommandId },
    MoveCommand { id: UserCommandId, to: u32 },
    SaveButton { button: ButtonDraft },
    RemoveButton { id: ButtonId },
    MoveButton { id: ButtonId, to: u32 },
}
// UserCommandDraft and ButtonDraft: the struct without its id or with `id: Option<_>`.

// crates/core/src/event.rs
pub enum Event { /* … as today, then: */
    /// The keymap, the actions' keys or the commands changed (a preset, a change, a user command).
    KeymapChanged { keymap: Vec<KeyBinding>, actions: Vec<ActionView>, menu: MenuBar },
    /// What can run now changed: the bar with its items enabled anew.
    MenuChanged { menu: MenuBar },
    /// The button bar changed: shown, its buttons or what they can run.
    ButtonsChanged { buttons: ButtonBarView },
    /// The function-key preference changed (read on activation).
    FunctionKeysChanged { function_keys: FunctionKeys },
    /// A user command could not run or failed; `reason` in the core's words.
    ProgramFailed { command: UserCommandId, reason: Text },
    /// Quit was confirmed; the shell ends the app.
    QuitConfirmed,
    /// Sent by the shell only, never by the engine: a native menu item was chosen; `item` is the UI's id.
    MenuActivated { item: String },
}

// crates/core/src/error.rs — CommandError gains (the first three in 01/06, the fourth in 04/01):
//   KeyTaken { chord: KeyChord, command: Text } → "key-taken" (text core.error.key-taken)
//   UnknownCommand { command: u32 }             → "unknown-command"
//   NotAProvider                                → "no-provider": no module owns the keymap or the user commands
//   CommandNotApplicable { name: String }       → "command-not-applicable": a user command's run lacks its item
//                                                  (`NotApplicable` holds an action id, which a user command has not)
// and the user command's field problems use the existing InvalidFields.
```

### The engine (`commander-engine`)

```rust
// crates/engine/src/engine.rs
pub struct Ports { pub zones, pub clock, pub operations, pub settings,
    pub programs: Arc<dyn Programs>, pub selection_list: Arc<dyn SelectionList>,
    pub keyboard: Arc<dyn KeyboardSettings> }
impl Engine {
    pub fn key_editor(&self) -> Result<KeyEditorView, CommandError>;
    pub fn edit_keymap(&self, edit: KeymapEdit) -> Result<(), CommandError>;
    pub fn context_menu(&self, panel: PanelId, entry: Option<EntryId>) -> Result<Vec<MenuItem>, CommandError>;
    pub fn find_commands(&self, query: &str) -> Result<Vec<PaletteEntry>, CommandError>;
    pub fn run_user_command(&self, command: UserCommandId, panel: PanelId) -> Result<(), CommandError>;
    pub fn user_commands(&self) -> Result<UserCommandsView, CommandError>;
    pub fn edit_user_commands(&self, edit: UserCommandsEdit) -> Result<(), CommandError>;
    pub fn ask_quit(&self) -> Result<(), CommandError>;
    /// The app became active: reads the function-key preference again; `FunctionKeysChanged` when it differs.
    pub fn app_activated(&self);
}
```

- **The registry** admits at most one module with `keymaps()` and one with `user_commands()`
  (`RegistryError::ProvidedTwice { what, module }`); `KeyTaken` goes: a default key that is taken is simply not used.
  `Registry::described()` lists the core's commands and every action as `Described`, in the key editor's order.
- **The merged keymap** (`keys.rs`) is computed when the engine starts and again on every change of the preset
  setting, the changes setting or the user commands: base = the chosen preset's `Panels` keymap (or
  `default_keymap()` without a provider), `merge_keymap` with the changes and every action's default keys, `known` =
  an action the registry declares or a user command defined. It lives in `State.keys` (`Keys { merged }`: the key
  editor's page is computed on demand) and every change sends `KeymapChanged` and (from 05/01) `ButtonsChanged`.
  `update_setting` on the preset key goes through the same path. `edit_keymap` writes the changes setting through the
  settings path (save, `SettingChanged`), so a read-only file refuses it `settings-read-only` (the engine's own
  `settings::write` of 01/05: `update`'s path without its refusal of a hidden or structured key, used by every
  engine-side write of this plan). `Bind` on a chord the context binds to another command is refused `key-taken` with
  that command's title; on a chord already on the command it does nothing.
- **Availability** (`menus.rs`): in `Inner::send_events`, before the outbox is taken (so after every command that
  changes the active panel's cursor, selection or listing, or the active panel itself), the engine computes
  `Availability` of the active panel; when it differs from the last
  one sent it queues `MenuChanged` and `ButtonsChanged`. `menu_bar` takes `checked` = the button bar's setting for
  `ToggleButtonBar`. `Engine::snapshot()` records the availability its bar was built with in `State.menus.at`, so a
  snapshot taken between a command's unlock and its `send_events` swallows that `MenuChanged` (the snapshot holds the
  newer bar); only `hello` and tests call it.
- **The context menu**: `context_menu(panel, Some(entry))` puts the cursor on the entry (as `move_cursor` would, the
  selection untouched; `PanelChanged` sent) and answers `ContextPlace::Selection` whenever something is selected
  (whichever row was clicked: the actions act on the panel's target, which carries the whole selection), else `Entry`;
  the parent row and `None` answer `Background`. `unknown-entry` for a stale entry.
- **The palette** (`palette.rs`): every described command and user command, each title resolved in the current
  locale from the merged dictionary (a user command's title is its name), ranked by `rank`; ties: the recently run
  first, then menu order. `State.recent` holds the last 20 commands run through `run_action` or `run_user_command`,
  newest first, in memory only. An empty query lists the recent first, then every command in menu order.
- **A user command's run** (`programs.rs`): `run_user_command` refuses an unknown id `unknown-command`, a run while an
  action or a program runs `action-running` (one slot, `State.action`), and a command whose `applies` the target does
  not meet `command-not-applicable`; then a worker thread `commander-program`: fails `core.program.failed.line-break`
  when the command has `SelectedListFile` and a listed path holds a line break (`listable`; nothing is asked, written or
  run); asks `asked_question` when the command has `Asked` placeholders (`Asker::Program(id)`, Cancel ends the run
  silently); writes the list through `SelectionList` when it has `SelectedListFile`; builds the `Invocation` with
  `invocation_of`; asks `program_question` unless the command's `definition()` is in the trusted setting, and on Run
  stores it there; runs `Programs::run`; empties the list; then: a failure → `ProgramFailed`; `Output::Shown` (or a
  non-zero exit) → `ModuleShows` of the provider module (`core.program.output.title`, the output as
  `core.program.output.body`); a dry run → `ModuleShows` with `core.program.dry-run`. Both panels are listed again
  (`Arrival::Refreshed`): a program may change anything.
- **Quit**: `ask_quit` pushes the engine's own `quit_question` (`Asker::Quit`, answered under the lock as the mask
  dialog is); Quit queues `QuitConfirmed`.
- **The function keys**: read once in `Engine::new` and on `app_activated`; the snapshot carries them. When they are
  `Media`, the preset binds a function key and the notice setting is off, the engine shows the notice once as a
  `ModuleShows` text view of the provider (`core.keys.function-keys.title`, `.text`) at `hello` and sets the notice
  setting.

### The modules

- **`commander-module-hotkeys`** (`modules/hotkeys`): no actions; its descriptor `with_keymaps` the two presets
  below, the reserved chords and three settings: `hotkeys.preset` (a shown choice, options `classic` and `mac`,
  default `classic`), `hotkeys.changes` (hidden, `Shape::KeyChanges`, default `[]`), `hotkeys.function-keys-notice`
  (a hidden toggle, default off). `run` answers `ModuleError::Failed` with `hotkeys.module.failed` (it is never called).
  Registered in every build, before `file-operations`.
- **`commander-module-commands`** (`modules/commands`): no actions; `with_user_commands` and four settings:
  `commands.button-bar` (a shown toggle, default off), `commands.list` (hidden, `Shape::UserCommands`),
  `commands.buttons` (hidden, `Shape::Buttons`), `commands.trusted` (hidden, `Shape::Trusted`). Registered in every
  build, after `file-operations`.
- **`file-operations`** declares its actions' places: File group 1 New folder (0), New file (1); group 3 Copy (0),
  Move (1), Rename (2), Copy as (3); group 6 Move to Trash (0), Delete permanently (1). Context: copy, copy-as, move,
  rename, trash, delete in `Entry` and `Selection`; make-folder and make-file in `Background`.
- **`demo`** declares no place; its `F2` default stays a suggestion the classic preset's F2 takes.

**The core's commands' places**: App group 1: Settings… (`open-settings`); File group 0: Open (`open`); Selection
group 0: Select or unselect the entry (`toggle-select`); group 1: Select by mask… , Unselect by mask…; Commands group
0: Find a command… (`open-palette`), User menu (`user-menu`); View group 0: Show the button bar
(`toggle-button-bar`, checked); Go group 0: Up (`open-parent`), Switch to the other panel (`switch-panel`); Help group
0: Keyboard shortcuts (`show-keys`). Context: `open` in `Entry`; select-by-mask and unselect in `Background`. Every
other place the design lays down is taken by the plan that brings its command.

### The presets (`modules/hotkeys/src/presets.rs`)

Only commands that exist today get keys; a later plan's command adds its keys to both tables in its own step.
`⌥` chords are avoided: on macOS `⌥`+letter types another character, so `KeyboardEvent.key` is not the letter.

| Command                          | Classic (default)            | Mac                     |
| -------------------------------- | ---------------------------- | ----------------------- |
| cursor previous, next            | ↑, ↓                         | ↑, ↓                    |
| cursor first, last               | Home, End                    | Home, End               |
| cursor page up, page down        | PageUp, PageDown             | PageUp, PageDown        |
| open                             | Enter, ⌘↓                    | Enter, ⌘↓, ⌘O           |
| open-parent                      | Backspace, ⌘↑                | ⌘↑                      |
| switch-panel                     | Tab                          | Tab                     |
| toggle-select                    | Space, Insert                | Space                   |
| select-by-mask add               | +, ⇧+                        | +, ⇧+                   |
| select-by-mask remove            | -, ⇧-                        | -, ⇧-                   |
| open-settings                    | ⌘,                           | ⌘,                      |
| user-menu                        | F2, ⇧⌘U                      | ⇧⌘U                     |
| file-operations.make-file        | ⇧F4, ⌃⌘N                     | ⌃⌘N                     |
| file-operations.copy             | F5, ⇧⌘C                      | ⇧⌘C                     |
| file-operations.copy-as          | ⇧F5, ⌘D                      | ⌘D                      |
| file-operations.move             | F6, ⇧⌘M                      | ⇧⌘M                     |
| file-operations.rename           | ⇧F6, ⌘R                      | ⌘R                      |
| file-operations.make-folder      | F7, ⇧⌘N                      | ⇧⌘N                     |
| file-operations.trash            | F8, Delete, ⌘Backspace       | ⌘Backspace              |
| file-operations.delete           | ⇧F8, ⇧Delete, ⌥⌘Backspace    | ⌥⌘Backspace             |
| show-menu                        | F9                           | —                       |
| quit                             | F10                          | —                       |
| context-menu                     | ⇧F10                         | ⌃Enter                  |
| open-palette                     | ⇧⌘P                          | ⇧⌘P                     |
| show-keys, toggle-button-bar     | —                            | —                       |

Every function-key command of the classic preset has a ⌘ chord but three: F9 (the menu bar is on screen and macOS's
own ⌃F2 reaches it), F10 (⌘Q, the system's Quit) and ⇧F10 (the right-click). **Reserved** (warned about, never
refused): ⌘Tab, ⇧⌘Tab, ⌘Space, ⌃Space, ⌃←, ⌃→, ⌃↑, ⌃↓, ⇧⌘3, ⇧⌘4, ⇧⌘5, ⌘H, ⌥⌘H, ⌘M, ⌘Q, ⌘\`.

### The shell (`commander-app`)

- **Commands** (29, each one line): the 19 of today, then `get_key_editor`, `edit_keymap(edit)`,
  `context_menu(panel, entry)`, `find_commands(query)`, `run_user_command(command, panel)`, `get_user_commands`,
  `edit_user_commands(edit)`, `ask_quit` into the engine, and `set_menu(menu: NativeMenuBar)`,
  `popup_menu(menu: NativeMenu, x: f64, y: f64)` into the shell's menu (`app/tauri/src/menu.rs`). Each is listed in
  `build.rs`, granted in `capabilities/default.json` and in the UI's `COMMANDS`.
- **The native bar** (`menu.rs`): `set_menu` builds a `tauri::menu::Menu` from the `NativeMenuBar` on the main thread
  (`run_on_main_thread`) and `set_as_app_menu`; Window and Help are set as the system's window and help menus; a
  `System` item is the matching `PredefinedMenuItem` with the system's own title (`None`); a `Command` item a
  `MenuItem` (or `CheckMenuItem` when `checked`) whose id is the UI's id and whose accelerator is
  `accelerator(chord)`. An unchanged bar is not rebuilt; only `enabled`/`checked` changes are set on the items.
- **Accelerators** (`menu/accelerator.rs`): `accelerator(chord: &KeyChord) -> Option<String>` in Tauri's syntax
  (`Shift+F6`, `Cmd+Shift+N`, `Cmd+Backspace`); only a chord holding Command, or a function key F1–F20 (the core's
  `KeyChord::is_function_key`) with any modifiers, gets one (the controller's ruling, narrowed at the final review): any
  other chord on any other key would take typing or a text-editing key (⌃A, ⌃E, ⌃K) from every text field; `None` too
  for a key Tauri cannot name. The menu then shows no key for that item; the palette and the key editor show it.
- **Menu events**: `app.on_menu_event` sends `Event::MenuActivated { item }` through the `EventForwarder`
  (`EventForwarder::send`, new) on the same channel as the engine's events. A key the web page handles
  (`preventDefault`) never reaches the menu; a key it leaves (the keymap paused, a text field) reaches the menu's key
  equivalent and comes back as `MenuActivated`, which the UI drops while paused, so a key never runs twice and never
  runs under a dialog. Checked by hand in plan 02's shell step and noted in its conclusions.
- **Popups**: `popup_menu` builds a `Menu` the same way and `popup_menu_at` the window at the logical point.
- **Quit**: the forwarder's thread calls `AppHandle::exit(0)` on `QuitConfirmed` after forwarding it.
- **Activation**: `WindowEvent::Focused(true)` calls `engine.app_activated()`.
- **Composition**: `Host` gains `keyboard` and `programs`; `compose` wraps `Host.programs` in `GuardedPrograms` on the
  mode's reach and builds `FileSelectionList` on the data folder; `Host::system()` gives `MacKeyboard` and
  `SystemPrograms`; the shell's tests give `FixedKeyboard` and `FakePrograms`.

### The adapters

- **`SystemPrograms`** (`commander-system`, `programs.rs`): `std::process::Command::new(&invocation.program)` (an
  absolute path, checked again: `NotFound`, `NotExecutable` from the metadata before the start), `args` as given,
  `current_dir(folder)`, the three variables added to the app's environment, stdin null; with `Output::Hidden` the
  output is discarded, with `Shown` both streams are read on two threads up to 64 KiB each, the rest drained. It
  waits for the exit; no time limit (the program is the user's own).
- **`GuardedPrograms`** (`commander-operations`): the reach admits the program and every `InvocationArg::Path` and
  the folder: a sandbox's reach refuses anything outside its `home` (`ProgramError::Refused`), admits `home` itself
  as the folder or a path argument, and refuses a program, a folder or a path argument that is a link or resolves
  outside `home` (`stays_home`: not a link itself, resolved strictly inside `home`); a dry run logs one `program` line
  (the program, the arguments, the folder) in the run's log and answers `dry_run: true` without starting it; the real
  disk passes it on.
- **`FileSelectionList`** (`commander-store`): `selection.txt` in the data folder (`DataFolder::file` takes a plain
  name), written atomically (one path
  per line, the exact bytes), `clear` writes it empty. Nothing is ever removed: the single deletion point stays the
  only one.
- **`MacKeyboard`** (`commander-macos`): `NSUserDefaults.standardUserDefaults` `boolForKey:
  "com.apple.keyboard.fnState"` through `ffi` (the global domain); true → `Standard`.
- **Fakes** (`commander-testing`): `FakePrograms` (records each invocation, answers a scripted end or error),
  `FixedKeyboard(FunctionKeys)` with a setter, `MemorySelectionList` (the last list kept in memory).

### The UI (`app/ui`)

- **`ipc/`**: one function per new command (`getKeyEditor`, `editKeymap`, `contextMenu`, `findCommands`,
  `runUserCommand`, `getUserCommands`, `editUserCommands`, `askQuit`, `setMenu`, `popupMenu`); `mock.ts` answers each.
- **`state/`**: the store keeps `menu`, `buttons`, `functionKeys` from the snapshot and applies `keymap-changed`,
  `menu-changed`, `buttons-changed`, `function-keys-changed`; `menu-activated` and `quit-confirmed` are handed to
  their hooks, not stored.
- **`logic/use-keymap.ts`**: `commandFor` gains the new kinds: `run-user-command` → `runUserCommand`, `user-menu`
  and `show-menu` → the native popup of `menu.user` or the whole bar at the active panel's top-left (through
  `useNativeMenu`'s `popup`), `context-menu` → `contextMenu(active, cursor)` then the popup at the cursor's row,
  `open-palette` and `show-keys` → the UI's own state (as `open-settings`), `toggle-button-bar` → `updateSetting` of
  the key the snapshot's `buttons` names, `quit` → `askQuit`. `matches` compares a one-letter key in either case (with
  Shift held `KeyboardEvent.key` is upper case). The hook also exports `runCommand(command)` for the menu, the
  buttons and the palette, under the same pause rule.
- **`logic/use-native-menu.ts`** (new): resolves `snapshot.menu` with `tText` into a `NativeMenuBar`, each command
  item's id `m:` and its command's wire form (an id names what it runs, not its place: a choice on an older bar
  still runs what it showed); calls `setMenu` after `hello` and whenever the menu or the locale changes, one at a
  time with only the newest bar waiting; `popup(items, point)` names each command item `p:` and its command's wire
  form (as the bar's `m:`) and calls `popupMenu`; on
  `menu-activated` runs the command of the id through `runCommand`, dropped while the keymap is paused.
- **`logic/chord-of.ts`** (new): a `KeyboardEvent` → `KeyChord` (the key as `matches` reads it, a letter lower-cased,
  the modifiers held), `null` for a modifier alone; the key editor records with it.
- **`logic/use-key-editor.ts`** (new): the model of the keys' section: `getKeyEditor` on open and after each
  `keymap-changed`; rows filtered by the pure `settings-search.ts` rule (title or description or chord label holds
  the query); per row `record` (the next chord pressed becomes `editKeymap(bind)`; Escape stops recording), `remove`
  (`unbind`), and `reset` for all; a `key-taken` refusal shown under its row in the core's words.
- **`logic/use-user-commands.ts`** (new): the commands' section: `getUserCommands`, a draft per edited command and
  button, `save`, `remove`, `move`; `invalid-fields` shown under the fields as the question model does.
- **`logic/use-palette.ts`** (new): the query, `findCommands` on each change (the last answer wins), the highlighted
  line, Enter runs its command through `runCommand` when enabled and closes, Escape closes, ↑ ↓ move; the focus goes
  back on close.
- **`logic/use-button-bar.ts`** (new): `snapshot.buttons` as models (label or the title, the symbol, enabled, `run`);
  the edit mode's drag sends `moveButton`.
- **The kit** (`kit/contract.ts`): `ThemeKit` gains `KeyEditor` (`KeyEditorProps { model }`), `CommandsEditor`,
  `Palette` (`PaletteProps { model }`, drawn in the frame's `question` slot when open) and `ButtonBar`
  (`ButtonBarProps { model }`, in a new frame slot `FrameProps.buttonBar`, above the panels, `null` when hidden);
  `SettingsScreen` draws a section's `editor` after its rows; `QuestionModel` gains the `program` body (the name, the
  program, the arguments one per line, the folder, the note). Each argument is shown exactly: its white space kept
  (`white-space: pre-wrap`), a line break as ↵, and an empty argument as a marked `ui.question.empty-argument`
  ("(empty)"), decided in `logic/question-model.ts`, never a blank line. The modern kit and the plain test kit draw
  each.

### Dictionary keys

The core's (`texts.rs` catalog, `crates/core/locales/en.json`):

| Key                                               | English                                                                      |
| ------------------------------------------------- | ---------------------------------------------------------------------------- |
| `core.menu.app`, `.file`, `.edit`, `.selection`, `.commands`, `.view`, `.go`, `.window`, `.help` | Childhood Commander, File, Edit, Selection, Commands, View, Go, Window, Help |
| `core.menu.user-commands`                         | User commands                                                                |
| `core.command.<id>.name` / `.description` for `move-cursor-previous`, `-next`, `-first`, `-last`, `-page-up`, `-page-down`, `open`, `open-parent`, `switch-panel`, `toggle-select`, `select-by-mask`, `unselect-by-mask`, `open-settings`, `show-keys`, `user-menu`, `show-menu`, `context-menu`, `open-palette`, `toggle-button-bar`, `quit` | Previous entry, Next entry, First entry, Last entry, Page up, Page down, Open, Up, Switch to the other panel, Select or unselect the entry, Select by mask…, Unselect by mask…, Settings…, Keyboard shortcuts, User menu, Show the menu, Context menu, Find a command…, Show the button bar, Quit; each description one sentence written in its step |
| `core.command.user.name`                          | {name}                                                                       |
| `core.command.user.description`                   | Runs {program}.                                                              |
| `core.keys.reserved`                              | macOS uses {chord} itself; the app may never get it.                        |
| `core.keys.dropped.unknown`                       | {chord} was bound to a command that is gone.                                 |
| `core.keys.dropped.twice`                         | {chord} was bound twice; the first binding is kept.                         |
| `core.keys.function-keys.title`                   | The function keys control the Mac                                            |
| `core.keys.function-keys.text`                    | F1–F12 now change the brightness, the sound and more. Hold fn with them, turn on “Use F1, F2, etc. keys as standard function keys” in the system's Keyboard settings, or use the ⌘ keys. |
| `core.error.key-taken`                            | {chord} already runs “{command}”.                                            |
| `core.error.unknown-command`                      | This command is gone.                                                        |
| `core.error.no-provider`                          | No module keeps the keys or the commands.                                    |
| `core.question.program.title`                     | Run “{name}”?                                                                |
| `core.question.program.note`                      | The app cannot see what the program changes. It asks again whenever the command changes. |
| `core.answer.run.label`, `core.answer.run.key`    | Run, R                                                                       |
| `core.question.asked.title`                       | “{name}” needs                                                               |
| `core.field.asked.label`                          | {prompt}                                                                     |
| `core.question.quit.title`                        | Quit Childhood Commander?                                                    |
| `core.answer.quit.label`, `core.answer.quit.key`  | Quit, Q                                                                      |
| `core.program.output.title`                       | “{name}” ended with code {code}                                              |
| `core.program.stopped.title`                      | “{name}” was stopped                                                         |
| `core.program.output.body`                        | {output}                                                                     |
| `core.program.dry-run`                            | Dry run: “{name}” was not started.                                           |
| `core.program.failed.not-found`                   | The program {path} is not there.                                             |
| `core.program.failed.not-executable`              | The program {path} cannot be run.                                            |
| `core.program.failed.io`                          | The program {path} could not be started.                                     |
| `core.program.failed.line-break` | A selected name holds a line break, so the list of paths cannot be written. Nothing was run. |
| `core.placeholder.<kind>` for `cursor-path`, `cursor-name`, `selected-paths`, `selected-list-file`, `active-folder`, `other-folder`, `other-cursor-path`, `asked` | The path under the cursor, The name under the cursor, The selected paths (one argument each), A file listing the selected paths, This panel's folder, The other panel's folder, The path under the other panel's cursor, Asked when it runs |
| `core.field.path.not-utf8` | Use a path that is plain text (UTF-8). |
| `core.field.program.not-absolute`, `core.field.folder.not-absolute`, `core.field.prompt.empty` | Give the program's full path, starting with /., Give the folder's full path, starting with /., Say what to ask. (a blank name reuses `core.field.problem.empty`) |
| `core.error.command-not-applicable`               | “{name}” needs an item that is not here.                                     |
| `core.field.runs.invalid`                         | A button runs an action, a command of yours or the user menu.               |

The modules': `hotkeys.module.name` Keys, `hotkeys.module.description` Which key runs which command, and the key
layout., `hotkeys.preset.label` Key layout, `.description` The keys you start from; any key can be changed below.,
`hotkeys.preset.option.classic` Classic two-panel, `hotkeys.preset.option.mac` Mac, the hidden settings' labels and
descriptions, `hotkeys.module.failed` The keys module does not run commands.; `commands.module.name` Commands,
`commands.module.description` Your own commands, the user menu and the button bar., `commands.button-bar.label` Show
the button bar, `.description` A row of buttons above the panels., the hidden settings' labels and descriptions,
`commands.module.failed`.

The UI's (`app/ui/src/locales/en.json`): the program question's headings `ui.question.program` Program,
`ui.question.arguments` Arguments, `ui.question.folder` In folder (as the conflict's headings are the UI's),
`ui.question.empty-argument` (empty);
`ui.keys.search` Search the commands, `ui.keys.record` Add a key,
`ui.keys.recording` Press the keys…, `ui.keys.remove` Remove {chord}, `ui.keys.reset` Reset to the layout,
`ui.keys.changed` Changed, `ui.keys.none` No key; `ui.palette.placeholder` Find a command, `ui.palette.none` No
command matches; `ui.commands.new` New command, `ui.commands.args` Arguments, `ui.commands.add-text` Add text,
`ui.commands.add-placeholder` Add a placeholder, `ui.commands.folder` Run in, `ui.commands.folder.fixed` This folder,
`ui.commands.output` Output, `ui.commands.output.hidden` Hidden, `ui.commands.output.shown` Shown in a window,
`ui.commands.group` Submenu, `ui.commands.name` Name, `ui.commands.program` Program, `ui.commands.prompt` Question,
`ui.commands.folder.active` This panel's folder, `ui.commands.folder.other-panel` The other panel's folder,
`ui.commands.group.shown` Submenu: {group}, `ui.commands.cancel` Cancel, `ui.commands.edit` Edit, `ui.commands.none`
No commands yet., `ui.commands.save` Save, `ui.commands.remove` Remove, `ui.commands.up` Move up,
`ui.commands.down` Move down; `ui.buttons.new` New button, `ui.buttons.label` Label, `ui.buttons.symbol` Icon,
`ui.buttons.symbol.<name>` for each `ButtonSymbol`, `ui.buttons.symbol.none` None, `ui.buttons.runs` Runs,
`ui.buttons.edit` Arrange the buttons, `ui.buttons.done` Done, `ui.buttons.arrange-hint` Drag a button, or move it with
⇧← and ⇧→., `ui.kit.buttons` Buttons.

### The sandbox cases

New steps (`Step`): `key { panel, key, modifiers = [] }` (the runner looks the chord up in the snapshot's keymap and
calls what the UI would; a chord bound to nothing does nothing and the report says `key F9 unbound`), `bind { chord,
command }` and `unbind { chord }` (`edit_keymap`; `command` as `file-operations.make-folder` or a core command's id),
`reset-keys` (`edit_keymap(Reset)`), `setting { key, value }` (`update_setting`), `save-command { name, program,
args, folder, output, group }` (args as strings, `{cursor-path}`-style tokens for placeholders; `{sandbox}/` at the
start of `program` or `folder` stands for the sandbox's root; a save of a name already saved changes that command) and
`run-command { panel, name }`. `key` and `setting` come in 01/04, `bind`, `unbind` and `reset-keys` in 01/06,
`save-command` and `run-command` in 04/04, each with its checklist line. The runner judges the sandbox's tree without
its data folder (`.commander-data`: the settings and the selection list are the app's own state, proved by the
events), so a negative case may change a setting. It records no `MenuChanged` and no `ButtonsChanged` (the bar is
checked by `tests/menu.rs`). The UI's replay (`sandboxes.spec.ts`) skips a case holding a step the page cannot play
as a person would (`setting`, `bind`, `unbind`, `reset-keys`, `save-command`, `run-command`), with its reason; those
cases hold on the Rust runner, and their flows on screen are the UI specs'. Other fixture scripts of `commands.toml`
(`write-names.sh`, `read-list.sh`) write each path's last component only, so no temporary path reaches a golden. The
fixture script is an ordinary
`[[case.file]]` of the case, `home/<case>/bin/write-args.sh` with `mode = 493` (`0755`) and the text `#!/bin/sh` and
`for a; do printf '%s\n--\n' "$a"; done > "$(dirname "$0")/args.txt"`: each argument and a `--` line, so an
argument holding a line break is still told apart.

`hotkeys.toml` (01/04 and 01/06): negative 1 in the Mac preset F7 does nothing; 2 binding F5 to New folder is
refused and F5 still asks to copy (the copy question answered Cancel, so the negative case changes nothing); 3 F8
unbound then pressed trashes nothing; 4 a reserved chord (⌘Space) is bound with its warning (the report's `warning`
line), the tree unchanged; positive 1 F7 then a name makes a folder; 2 ⇧F6 renames; 3 the Mac preset: ⇧⌘N makes a
folder; 4 New folder bound to ⌃⌘K makes a folder; 5 Reset brings F7 back.
`commands.toml` (04/04 and 06/01): negative 1 a program that is not absolute is refused at save; 2 Cancel at the
first run's question runs nothing; 3 a program that is gone fails and writes nothing; 4 a program outside `home` is
refused by the sandbox (`/bin/echo`); positive 1 a name with spaces and quotes, and a text with a line break, each
arrive as one argument (a line break inside a file name is proved by `invocation_of`'s and `SystemPrograms`' tests); 2
the second run asks nothing; 3 a changed argument asks again; 4 `SelectedPaths` gives one argument per selected item; 5
the selection list file lists the selected paths. `hotkeys` and `commands` join `TESTED`.

### End to end

- **Rust** (`crates/e2e/tests/menu.rs`): the bar of the release build's modules with each preset, as
  `fixtures/golden/menu-bar-classic.json` and `menu-bar-mac.json`; the context menus of the three places;
  availability greys an `Entry` action on an empty folder.
- **The shell** (`app/tauri/src/menu/tests.rs`, Tauri's `test` feature): accelerators of every preset chord, plain
  chords left without one, a bar built with every `SystemItem`, an activation forwarded as `MenuActivated`.
- **The UI** (mocked core, keyboard only): `keys.spec.ts` (record a chord, a taken chord refused under its row,
  remove, reset, the function-key notice), `palette.spec.ts` (⇧⌘P, typing narrows, greyed lines, Enter runs, Escape
  closes), `button-bar.spec.ts` (shown from the View toggle, a click runs, a greyed button does nothing, arranging),
  `user-commands.spec.ts` (create a command, F2 pops the user menu, the first run's question, a second run without
  it), `menu.spec.ts` (F9, an activation, the bar after `hello`, the Mac preset; 02/04 and 06/02), `quit.spec.ts`
  (F10), `context-menu.spec.ts` (the right-click, ⇧F10), `one-keymap.spec.ts` (06/02); `screens.spec.ts` gains the key
  editor, the palette, the button bar (and while arranging), the program question, the commands' section, a user
  command's output and the function-key notice.

### Docs changed by the plan

`docs/architecture/README.md` (the ports, the crates table, "The keymap", "Commands": 29, "Events", a new "Menus"
paragraph, the kit's new components), `docs/architecture/modules.md` (the two provisions, menu and context places),
`docs/testing.md` (the new steps and features), `docs/dependencies.md` (`objc2-foundation`'s `NSUserDefaults`),
`docs/restrictions/privacy.md` (a user command runs only the program the user set, never through a shell),
`docs/plans/README.md` (021's row), this plan's readmes and conclusions.

### Plans

| #   | Plan                    | Steps | After  | What                                                                               |
| --- | ----------------------- | ----- | ------ | ---------------------------------------------------------------------------------- |
| 01  | `01-hotkeys`            | 7     | —      | structured settings, the keys' core and merge, the module, the function keys, the key editor |
| 02  | `02-menu-bar`           | 5     | 01     | places, the bar's data, availability, the native bar and its events, F9 and quit   |
| 03  | `03-context-menu`       | 2     | 02     | the context menu's data and command, the right-click and ⇧F10                      |
| 04  | `04-user-commands`      | 6     | 01, 02 | the types and ports, the adapters, the run, the module, the editor, the user menu  |
| 05  | `05-button-bar-palette` | 4     | 02, 04 | the button bar and the palette                                                     |
| 06  | `06-cases-and-docs`     | 3     | all    | the sandbox cases completed, the e2e flows, the docs and `npm run pre-push`        |

The steps run strictly in order, 01/01 → 06/03, one implementer at a time: a later plan's step may build on any
earlier step, and plan 04 needs plan 02 (its run fills the bar's user menu, its F2 pops it up).

Twenty-seven steps, one commit each, each building and passing; a step that changes an IPC contract does the whole
change (core, engine, app, regenerated bindings, UI `ipc/` and logic, the e2e mock and fixtures, every `.json`
golden).

1. **`01-hotkeys`**
   1. *Structured settings*: `SettingKind::Structured`, `Shape`, `SettingValue::Structured`, the store's decode, the
      schema's check (core `settings/`, store `settings_file.rs`, bindings).
   2. *The keys' core*: Deserialize on chords and commands, `KeyContext`, `KeyChange`, `Keymaps`, `Preset`,
      `merge_keymap`, `chord_taken`, `core_commands()` with their texts (core `keymap.rs`, `keymaps.rs`,
      `commands.rs`, `texts.rs`, `en.json`).
   3. *The engine's merged keymap*: the provider in the registry (`ProvidedTwice`, no `KeyTaken`), `State.keys`,
      the snapshot's keymap and actions' keys from it, `KeymapChanged` on a preset change (engine `registry.rs`,
      `keys.rs`, `engine.rs`, `settings.rs`; bindings, UI state, the `.json` goldens).
   4. *The module `hotkeys`*: the crate, the two presets and the reserved list, registered first; the sandbox's
      `key`, `bind`, `unbind`, `setting` steps and a first `hotkeys.toml` (modules/hotkeys, compose, crate guard
      table, sandbox, e2e `TESTED`).
   5. *The function keys*: `KeyboardSettings`, `FixedKeyboard`, `MacKeyboard` with `NSUserDefaults`
      (`docs/dependencies.md`), `app_activated`, the snapshot's `functionKeys`, the one-time notice.
   6. *The key editor's IPC*: `KeyEditorView`, `KeymapEdit`, `get_key_editor`, `edit_keymap`, `key-taken`,
      `SectionEditor`; the UI's `ipc/`, `useKeyEditor`, `chord-of.ts`, the mock.
   7. *The key editor on screen*: the kit's `KeyEditor` (modern, plain), the settings screen's editor slot,
      `matches` in either case, `keys.spec.ts`, its screenshot.
2. **`02-menu-bar`**
   1. *Places and the bar's data*: `MenuId`, `MenuPlace`, `ContextPlace`, `SystemItem`, `MenuItem`, `MenuBar`,
      `Availability`, `menu_bar`, `context_menu` (pure), `ActionDescriptor.menu` and `.context`, the places of
      file-operations and the core's commands, the menu titles.
   2. *The engine's bar*: the snapshot's `menu`, `MenuChanged` on availability, the `KeymapChanged` menu; the goldens
      `menu-bar-*.json` (crates/e2e `menu.rs`).
   3. *The native bar*: `NativeMenuBar`, `set_menu`, `menu.rs`, `accelerator.rs`, `MenuActivated` through the
      forwarder, the shell's tests; the UI's `useNativeMenu`, `runCommand`; the hand check of the key equivalents.
   4. *Popups and F9*: `popup_menu`, `ShowMenu`, the popup of the bar at the active panel.
   5. *Quit*: `quit_question`, `Asker::Quit`, `ask_quit`, `QuitConfirmed`, the forwarder's exit, F10.
3. **`03-context-menu`**
   1. *The context menu's command*: `Engine::context_menu` (the cursor moved, the place chosen), `context_menu` IPC,
      the mock.
   2. *The right-click and ⇧F10*: the kit's rows and background call it on `contextmenu`, `ContextMenu` key, e2e.
4. **`04-user-commands`**
   1. *The types*: `UserCommand`, `Arg`, `Placeholder`, `FolderArg`, `Output`, `Definition`, `Invocation`,
      `invocation_of`, `Button`, `UserCommands`, the `Programs` and `SelectionList` ports, `program_question`,
      `asked_question`, `QuestionBody::Program`, the fakes.
   2. *The adapters*: `SystemPrograms`, `GuardedPrograms` (reach, dry-run line), `FileSelectionList`, the
      composition's ports.
   3. *The run*: `run_user_command`, `Asker::Program`, the trust, `ProgramFailed`, the output view, the listings
      again, `RunUserCommand` in the merged keymap and the menu's user part.
   4. *The module `commands`*: the crate, its settings, registered; `save-command` and `run-command` steps, the
      fixture script, a first `commands.toml`.
   5. *The commands' IPC and editor*: `UserCommandsView`, `UserCommandsEdit`, `get_user_commands`,
      `edit_user_commands`, `run_user_command`; `useUserCommands`, the kit's `CommandsEditor`.
   6. *The question and the user menu*: the program question drawn by every kit, F2's popup of `menu.user`,
      `user-commands.spec.ts`.
5. **`05-button-bar-palette`**
   1. *The buttons' data*: `ButtonBarView`, `ButtonsChanged`, `ToggleButtonBar`, the save, remove and move of a
      button in the engine.
   2. *The button bar on screen*: the kit's `ButtonBar`, the frame's slot, the edit mode's arranging,
      `button-bar.spec.ts`.
   3. *The palette's core*: `rank`, `PaletteEntry`, `find_commands`, `State.recent`.
   4. *The palette on screen*: `usePalette`, the kit's `Palette`, `OpenPalette`, `palette.spec.ts`.
6. **`06-cases-and-docs`**
   1. *The cases*: `hotkeys.toml` and `commands.toml` completed (negatives first), their goldens and checklists.
   2. *End to end*: the remaining flows keyboard only, the screenshots.
   3. *The docs* listed above, the conclusions and `npm run pre-push`.

**What each plan produces for the later ones.** 01: `KeyCommand` (with every new kind), `UserCommandId`, `KeyContext`,
`KeyChange`, `MergedKeymap`, `merge_keymap`, `core_commands`, `CoreCommand`, `Described`, `Shape`/`Structured`,
`DescriptorError::Provision`, `CommandError::{KeyTaken, UnknownCommand, NotAProvider}`, `KeymapChanged`, the
registry's provider, `settings::write`, `KeyEditorView`, `chord-of.ts`, the sandbox's `key`, `setting`, `bind`,
`unbind` and `reset-keys` steps. 02: `MenuBar`, `MenuItem`, `MenuPlace`, `ContextPlace`,
`Availability`, `menu_bar`, `context_menu`, `Described`, `MenuChanged`, `NativeMenu`, `set_menu`, `popup_menu`,
`useNativeMenu.popup`, `MenuPoint`, `panelAnchor`, `runCommand`. 03: `Engine::context_menu`, `cursorAnchor`. 04:
`UserCommand` (filling `user_command.rs`, where 01/02 put `UserCommandId`), `Button`, `ButtonId`, `ButtonSymbol`,
`decode_buttons`/`encode_buttons`, `run_user_command`, `UserCommandsView { commands, placeholders }`,
`UserCommandsEdit`'s three command edits, `State.recent` and its writers. 05: the button edits and the view's
`buttons`/`runnable`, `ButtonBarView`, `find_commands` (the reader of `State.recent`).

**Who can write the step files in parallel.** The step files were written by three writers at once from this section
and then cross-checked into one order; the implementation runs strictly in order (01 → 02 → 03 → 04 → 05 → 06), so
no step is built in parallel with another.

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

The user's decisions of 2026-12-10 (the draft's agent's calls, on the user's instruction "take the recommended
decisions"):

9. The UI looks keys up in the core's keymap (as today) rather than sending every key press to the core.
10. F9 opens the menu bar and F10 quits after asking, in the classic preset.
11. The modules are `hotkeys` and `commands`; the menu bar and the context menu are the core's and the shell's.
12. The selection file of `SelectedListFile` lives in the app's data folder and is removed after the run.
13. Keymap changes, user commands and buttons are structured setting values in `settings.json`, one bad value falling
    back to its default as every setting does.
14. The palette opens on ⇧⌘P; its matching (letters in order, words' starts first) is the core's; the actions run
    last come first, kept in memory only.

## Agent's calls (to check)

Taken while writing "Implementation" (2026-12-10):

1. **Structured values are raw JSON checked by a closed `Shape`** (`SettingValue::Structured`, always hidden) and
   changed only through their own commands (`edit_keymap`, `edit_user_commands`), so the core checks every change.
2. **The two modules are data**: `hotkeys` and `commands` declare provisions (`Keymaps`, `UserCommands`) and no
   action. The placeholders are resolved by the core's pure `invocation_of`, called by the engine, instead of a
   module's `Outcome::Run`: one path, checked once, the module never in a program's way.
3. **The core's own commands are described like actions** (`core_commands`: names, applies, places), so the key
   editor, the menu and the palette list them; a menu item carries a `KeyCommand`, not only an action id.
4. **Only the contexts and places that have commands now**: `KeyContext::Panels`, `ContextPlace::{Entry, Selection,
   Background}`; plans 007, 010, 013, 014, 022 and 028 add theirs. A dialog keeps its own keys (letters per answer).
5. **The UI words the menus**: it resolves `MenuBar` with `t()` and sends `NativeMenuBar` to the shell
   (`set_menu`, `popup_menu`); a chosen item comes back as `MenuActivated` on the one channel and runs through the
   keymap's own path, dropped while the keymap is paused.
6. **A plain chord is never a menu key equivalent** (it would take the key from every text field): its item shows no
   key; the palette and the key editor show it.
7. **F9 pops the whole bar up as one menu** at the active panel: macOS gives no way to open the menu bar itself
   (its own ⌃F2 still does). F10 asks through the engine's own quit question; ⌘Q stays the system's Quit.
8. **The presets' ⌘ chords** are those of the table; `⌥`+letter chords are avoided (they type another character);
   F9, F10 and ⇧F10 have no ⌘ twin. The Mac preset keeps Enter to open and Space to select until plans 013 and 014
   decide. A letter chord matches in either case.
9. **The reserved chords are the module's data and only warned about**, never refused.
10. **The trust is a copy of the command's definition** (program, arguments, folder) in `commands.trusted`, compared
    whole: no digest, no new dependency.
11. **The selection list is one file, `selection.txt` in the data folder, overwritten and emptied after the run**, never
    removed: the single deletion point stays the only code that removes a file (decision 12 read this way).
12. **A user command shares the one action slot** and waits for its program without a time limit or a cancel; its
    output is shown as a view of the module `commands`, 64 KiB per stream; both panels are listed again after it.
13. **The user menu has one level of submenus**, by a command's `group`; no separate `commands.menu` value.
14. **A button's icon is one of a closed set of the kit's symbols**; an application's icon and a drop on a button
    wait for plan 019 ([deferred](../../deferred/button-bar-drop-and-app-icons.md)), and so does the
    `DroppedPaths` placeholder.
15. **Finder's services in the context menu wait for plan 019**
    ([deferred](../../deferred/context-menu-services.md)): offering the items to the services needs a responder of
    our own in `commander-macos`'s `ffi`; the app menu's system Services item stays.
16. **The function-key preference is read through `NSUserDefaults`**: one more feature of `objc2-foundation`, no new
    crate; the one-time notice is a view at `hello`, remembered in a hidden setting.
17. **The Edit menu keeps the system's Undo, Redo, Cut, Copy, Paste and Select all** for the text fields until plan
    019 gives Cut, Copy and Paste of files.
18. **The program question's default is Cancel and Run is drawn as dangerous**: the program may change anything.
19. **The palette's recent commands** are the actions and user commands run, the last 20, in memory.
20. **A default key that is taken is simply not used**: `RegistryError::KeyTaken` goes, since a preset now owns the
    chords (the demo's F2 yields to the user menu).

Taken while splitting the design into steps and cross-checking them (2026-12-10):

21. **The steps run strictly in order**, 01/01 → 06/03, and a type is born in the earliest step that needs it, later
    steps only extending it: `UserCommandId` and `DescriptorError::Provision` in 01/02, `CoreCommand` and `Described`
    in 01/02 (their `menu` and `context` in 02/01), `CommandError::{KeyTaken, UnknownCommand, NotAProvider}` in
    01/06, `Shape::check` exact per shape in the step that brings its type (01/02, 04/01).
22. **A structured setting**: `Structured` is `Array<unknown>` in TypeScript; a shown one is refused by
    `SettingsSchema::new` (`SchemaError::StructuredShown`) and by the provisions (`Provision`), so
    `SettingError::StructuredShown` is not added; the store reads every value, and only a broken file is kept aside.
23. **The merge's details**: a preset binding to a command that does not exist is left out silently (only the
    user's changes are reported dropped); a default key is used only for a command that no preset binding and no
    change names; the stored changes stay compact (a chord's earlier changes go when it is bound or freed again).
24. **The engine writes its own settings through `settings::write`** (01/05): `update`'s save-then-apply path
    without the refusal of a hidden or structured key; every engine-side write of this plan uses it.
25. **Words the design did not name**: `CoreCommand.id`, `KeyChord::label`, `core.answer.quit.key` Q,
    `core.answer.run.key` R, `core.command.user.description`, `core.field.folder.not-absolute`,
    `core.field.runs.invalid`, `core.error.command-not-applicable` (`CommandNotApplicable { name }`: `NotApplicable`
    holds an action id); `ProgramError::text` takes the program's path; the program question's headings are the UI's
    own keys (`ui.question.*`).
26. **The palette ignores case only** (diacritics would need a new dependency); its scoring is 05/03's, its titles
    are resolved with `Dictionary::words`.
27. **The native menu**: the shell plans the bar without Tauri (tested off the main thread) and builds it on the main
    thread; only a chord holding ⌘, or F1–F20, gets an accelerator (controller's ruling in 02/03, narrowed at the
    final review: a ⌃ chord without ⌘ on another key gets none);
    a popup leaves the system items out;
    the logic finds a panel through the kit's `data-panel` attribute (`panelAnchor`, `cursorAnchor`); a right-click
    on the inactive panel makes it the active one, so the chosen item runs where the menu was opened.
28. **The UI's wiring**: `useKeymap` returns `runCommand` and hears `menu-activated` through `CoreStore.listen`;
    `useNativeMenu` gives `commandOf`, `popup` and `showBar`; the palette runs its line after it closed.
29. **A removed user command takes its key changes and its buttons with it** in the same edit and the same one save
    of the settings file, so a failed save keeps all: ids are the largest plus one, so a later command may get the id
    back and must not inherit them.
30. **The sandbox**: the runner judges the tree without the data folder (settings, the selection list) and records no
    `MenuChanged` or `ButtonsChanged`; the UI's replay skips the cases holding a step only the core's runner plays
    (`setting`, `bind`, `unbind`, `reset-keys`, `save-command`, `run-command`); `{sandbox}/` marks the sandbox's root
    in a saved command; a second save of a name changes that command; the negative "F5 still copies" answers the copy
    question with Cancel; `commands.toml`'s first positive puts the line break in a literal argument.
31. **A run's end**: every run not ended by a Cancel lists both panels again (`keep_selection: true`); a dry run's
    view lists the program and its arguments; a dry run checks the program through `Reach::check`, which refuses a
    program reached through a link.
32. **The button bar**: `ButtonBarView.setting` names the toggle `toggle-button-bar` updates; `ButtonsChanged` is
    queued only when the bar differs from the last one sent; the button edits and the view's `buttons` and
    `runnable` are 05/01's.
