# Drag and drop with other apps, as in Finder

**Since:** 2026-12-04

## Problem

The file manager the user works with on the Mac today does not let a folder be dragged out of its window into another
app, such as a browser, and that annoys the user a lot. The user wants no such limits: dragging between the panels and
other apps must work as it does from Finder (the user, 2026-12-04).

## Direction

- **Out of the app**: dragging entries from a panel starts a native macOS drag session with the real files and
  folders (their file URLs on the pasteboard), so any app that takes a drop from Finder takes it from us: a browser's
  upload field, a mail, a chat, an editor, the Dock, the Desktop, Finder itself. Several selected entries go as one
  drag.
- **Into the app**: a drop from Finder or another app onto a panel or a folder in it becomes a copy or a move
  (the modifier keys as in Finder: Option copies, Command moves), run by `commander-operations` with its usual
  confirmation of overwrites ([`../restrictions/deletion-safety.md`](../restrictions/deletion-safety.md)).
- **Between the panels**: the same drag, handled inside the app.
- **The UI–core split holds** (plan [002](../plans/002-base-architecture/00-design.md)): the UI says which entries
  (by id) the drag starts with; the core resolves their paths; the shell starts the native session. The web view
  never gets a path to hand out by itself.
- **How**: Tauri gives drops into the window out of the box; a drag out needs a native drag session (an existing
  plugin with a permissive licence, or our own call through `commander-macos`'s `ffi`), to be decided by its plan.
  Every theme gets it, since it lives below the kit.
- Open: dragging a file that is still being copied; files promised but not yet written (dragging out of an archive
  later); a drop onto the app's icon in the Dock.
