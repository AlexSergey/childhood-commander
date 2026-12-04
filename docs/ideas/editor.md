# Editing files: code and text

**Since:** 2026-12-04

## Problem

The user wants to edit files in the app: code in the popular languages — JavaScript, TypeScript, PHP, Python, HTML,
CSS, Ruby and others — plain text and the rest, with search, hotkeys, fast moving around the file and syntax
highlighting (the user, 2026-12-04).

## Direction

- **An editor opened on F4** (the [hotkeys](./hotkeys.md) module's key) on the file under the cursor, in a panel (as
  the [quick view](./quick-view-in-the-other-panel.md)) or full window; several files as tabs.
- **What it does**: syntax highlighting by the file's language (detected by its name and content), search and replace
  with regular expressions, go to a line, multiple cursors, folding, bracket matching, auto indent, undo history, the
  encoding and the line endings kept as they were, a large file opened without freezing.
- **An editor component under a permissive licence** in the web view, the candidates compared in the editor's plan;
  its colours from the [file list's colour schemes](./file-list-colour-schemes.md) and the window's theme, its keys
  from the hotkeys module.
- **Saving is a write to the user's files**, so it goes through `commander-operations`
  ([`../restrictions/deletion-safety.md`](../restrictions/deletion-safety.md)): written to a temporary file and
  renamed into place, so a crash never leaves half a file; a file changed on disk since it was opened is never
  overwritten without asking (plan [006](../plans/006-dialogs/readme.md)'s conflict question).
- **The core reads and writes, the web view edits**: the file's text goes to the editor through a channel for that
  one file, and comes back the same way; the web view never names a path.
- Open: language features beyond highlighting (completion, errors, formatting) — likely not, the app is not an IDE;
  opening a file in the user's own editor instead, as a choice; editing files of a phone or a server zone.
