# 019 — Clipboard and macOS integration

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, operations, macos,
system, modules, testing, sandbox, app, ui, docs

## Goal

The app lives with the rest of the Mac as Finder does: names, paths and files go through the clipboard both ways,
text and pictures pasted become new files, files are dragged between the panels and to and from any app through
folders that open under the drag, items open with their default app or one the user
picks, show in Quick Look, Finder and the Share menu, and Finder can open a folder in the app. Every write that comes
in this way is a copy or a move `Operation` with its confirmation. The design: [`00-design.md`](./00-design.md).

## Plans

1. **The pasteboard**: the `Pasteboard` port in `commander-macos`, copy names, paths, relative paths and the list.
2. **Files through the clipboard**: ⌘C of files, ⌘V and ⌥⌘V as a confirmed copy or move from outside the panels.
3. **Drag and drop**: into the app, out of it, between the panels.
4. **Opening**: the `Launcher` port (default app, Open with…, reveal in Finder, run a program), the per-extension
   rules for Enter, F3 and F4.
5. **Quick Look and Share.**
6. **Coming in**: the Finder service, the Dock icon, opening the app on given folders.
7. **Sandboxes, end to end and the docs.**

## Acceptance

- A file pasted or dropped into a panel is copied or moved only after a confirmation that names the items and the
  destination; nothing is replaced without asking.
- Text or a picture pasted into a panel becomes a new file under the name the user gave; nothing is replaced.
- A folder held under a drag opens, and a drop there goes into it.
- A drag out of a panel gives any app the real files and folders, several at once, as a drag from Finder does.
- Nothing leaves the Mac unless the user picks a sharing service; the web view never gets a path to hand out.
- The cases of `clipboard`, `drop` and `open` pass in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
