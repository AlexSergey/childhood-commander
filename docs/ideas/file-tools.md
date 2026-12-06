# File tools: checksums, split and combine, compare by content

**Since:** 2026-12-06

## Problem

Small tools on files are missing: checking that a download is intact, cutting a big file into parts and joining them
back, and seeing whether two files are the same (the user, 2026-12-06, from the survey of the menus:
[the menu bar](./app-menu.md)).

## Direction

- **Checksums**: create SHA-256 (also SHA-1, MD5 for old sums) of the selected files, one sum file or one per file;
  verify a sum file, or a sum pasted from the clipboard, against the files and report each as matching or not.
- **Split**: a file cut into parts of a chosen size (or by a preset: a card, a mail limit), with a small file that
  describes the parts and the original's checksum; **Combine**: the parts joined back and the checksum checked.
- **Compare by content**: two files side by side, text with its differences marked line by line, binary with the
  first differing offsets; the [editor](./editor.md)'s highlighting for code.
- All run in the core off the UI's thread, stream big files in parts, can be stopped, show their progress.
- Open: whether they are one module (`commander-module-file-tools`) or each its own.
