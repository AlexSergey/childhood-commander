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
- **The menus laid down now** (from a survey of two-panel and Mac file managers, 2026-12-06), so every later plan knows
  where its commands go. A menu shows only the actions that exist; the idea or plan that brings each is in brackets.
  - **The app's menu**: About; Settings… (⌘,) [plan 008]; check for updates [deferred: version check]; Services, Hide,
    Hide others, Show all, Quit — the system's own.
  - **File**: New window, New tab; New folder [005], New file; Open, Open with…, Show package contents; View (F3)
    [[viewer](./viewer.md)], Edit (F4) [[editor](./editor.md)]; Copy (F5), Move (F6), Rename [005]; Duplicate; Make
    symlink, Make alias; Compress…, Extract…, Test archive [[archives](./archives.md)]; Get info, Change attributes and dates…; Calculate the
    size of the selected folders [[selection](./selection.md)]; Checksums: create, verify; Split file, Combine files;
    Compare files by content [[file tools](./file-tools.md)]; Move to Trash (F8), Delete permanently… (a separate, explicit choice) [005]; Close tab,
    Close window.
  - **Edit**: Undo, Redo [[undo](./undo.md)]; Cut, Copy, Paste (files, as Finder does), Paste as symlink; Copy name, Copy path, Copy names
    and paths of the selected, Copy with details; Select all; Find… [[search](./search.md)]; Start dictation, Emoji —
    the system's own.
  - **Selection** [[selection](./selection.md)]: Select or unselect the entry (Space); Select by pattern…, Unselect by
    pattern…; Select all, Unselect all, Invert; Select all with the same extension; Select files only, folders only;
    Restore selection; Compare the panels (the missing, the newer, the different); Show the selected only; Save
    selection to a file…, Load selection from a file…
  - **Commands**: Find files… [[search](./search.md)]; Find duplicates; Synchronise folders…
    [[sync](./synchronise-folders.md)]; Multi-rename… [[multi-rename](./multi-rename.md)]; Open in terminal, Show the terminal
    [[terminal](./terminal-under-the-panels.md)]; Swap the panels; The other panel to this folder; Connect to a
    server…, Disconnect [[connections](./connections.md)]; Eject.
  - **View**: As list, tree, tiles [[view modes](./view-modes.md)]; Quick view in the other panel
    [[quick view](./quick-view-in-the-other-panel.md)]; Sort by name, extension, size, date, Reverse [007]; Folders
    before files [007]; Show hidden files (⌘⇧.) [[hidden-files](./hidden-files.md)]; Filter… [[search](./search.md)]; Refresh; Show the path bar, the
    action bar, the status line; Theme [[themes](./themes.md)], Colour scheme
    [[colours](./file-list-colour-schemes.md)]; Enter full screen.
  - **Go**: Back, Forward; Up (enclosing folder); Into; Home, Desktop, Documents, Downloads, Applications; Go to
    folder… (⇧⌘G); Recent folders; Favourites: add the folder, edit, the list
    [[favourites](./favourites-and-history.md)]; Zones (disks, phones, servers)
    [[connections](./connections.md), [android](./android-devices.md)]; Switch to the other panel (Tab).
  - **Window**: Minimise, Zoom; tabs: Next tab, Previous tab, Move the tab to the other panel
    [[tabs](./folder-tabs.md)]; Bring all to front.
  - **Help**: the system's search field; the app's help; Keyboard shortcuts [[hotkeys](./hotkeys.md)]; Report an
    issue.
- **Built before [search](./search.md) and [selection](./selection.md)** (the user, 2026-12-06), so their commands land
  straight into it.
- Open: whether it is one plan with the [hotkeys](./hotkeys.md) module, since the menu shows the keys; whether the
  text-mode theme also gets an in-window menu bar.
