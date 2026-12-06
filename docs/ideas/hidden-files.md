# Hidden files and folders

**Since:** 2026-12-06

## Problem

Whether hidden files and folders are shown must be a setting. By default all of them are shown (the user,
2026-12-06), unlike Finder.

## Direction

- **A setting, "Show hidden files", on by default**, on the settings screen, and a menu item that toggles it
  ([the menu bar](./app-menu.md): View → Show hidden files, ⌘⇧.). The toggle and the setting are one value, kept by
  the store.
- **Hidden** means what the core already marks (`Entry::hidden`): a name that starts with a dot, or the source marks
  it so. Open: whether macOS's hidden flag (`chflags hidden`, as on `~/Library`) counts too.
- **The core filters**, not the UI: when the setting is off, hidden entries are not sent to the panel, so counts,
  selection and operations never touch what is not shown.
- While they are shown, hidden entries are drawn dimmer by every theme, so they are easy to tell apart.
- Open: one setting for both panels or one per panel; whether a hidden folder the user enters by its path stays
  visible.
