# Search: by name, by content, by regular expression

**Since:** 2026-12-06

## Problem

The user badly misses searching for files: by a name pattern (`*test.*`, `*.txt`), by the text inside them, narrowed
by a name pattern (`*.txt` containing "test"), and by a regular expression over the content (the user, 2026-12-06).

## Direction

- **Name patterns**: wildcards `*` and `?`, several patterns in one field (`*.txt; *.md`), patterns that exclude
  (`*.log` but not `debug*`), case ignored by default; the same pattern language as
  [selection by pattern](./selection.md), so one parser in the core serves both.
- **Content**: plain text or a regular expression, case sensitive or not, whole words, the encoding (UTF-8, UTF-16,
  the legacy ones) detected or chosen; "files that do not contain" as an option; binary files skipped unless asked.
- **Narrowing**: where to search (the current folder, the selected folders, a zone), how deep, whether to follow
  symlinks (never by default: [`../restrictions/deletion-safety.md`](../restrictions/deletion-safety.md)), hidden
  files or not; by size (from–to), by date (from–to, or "in the last N days"), by kind (files, folders).
- **Results as a panel**: the found entries are listed in a panel as a virtual folder, where every usual operation
  (view, copy, move, delete, select) works on them; a jump to the found file's folder with the cursor on it; for a
  content search, the matching line shown with the match highlighted, and the [viewer](./viewer.md) opened at it.
- **Runs in the core off the UI's thread**, in parallel, streams its results as it finds them, can be stopped, and
  reads big files in parts, never whole.
- **Saved searches**: a search's settings kept under a name and run again.
- **By attributes**: hidden, read-only, executable, symlinks; empty files and empty folders.
- **Duplicates**: files that are the same by name, by size, by content (a hash, computed only for the files of equal
  size), shown in groups, so the user selects which copies to act on.
- **Inside archives**: zip and the other archives the app can open, searched like folders.
- **A filter of the panel**: the current panel shows only the entries matching a pattern, without leaving the folder;
  the filter is shown in the panel and cleared with one key.
- Open: whether the search is a module (`commander-module-search`); whether it uses the system's Spotlight index for
  names when the user allows it, or always walks the disk itself.
