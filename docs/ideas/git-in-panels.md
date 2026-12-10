# Git in the panels

**Since:** 2026-12-10

## Problem

Much of a developer's day is spent in folders under git, and the panels say nothing about it: which branch, what
changed, which files are new or ignored. Checking means leaving for a terminal.

## Direction

- **The status line** of a panel inside a repository names the branch and the counts of changed, staged and new files.
- **Marks on the entries**: changed, staged, new, ignored and conflicted files (and folders holding them) marked in
  the list, never by colour alone.
- **A changed file viewed as its change**: F3 on it can show the difference from the committed version, drawn as the
  file with its changed lines marked (plan [014](../plans/014-editor-and-text-compare/00-design.md)'s text compare,
  [013](../plans/013-viewer/00-design.md)'s viewer).
- Read only: the app never writes to a repository; switching branches or committing stays in the terminal (plan
  [024](../plans/024-terminal/00-design.md)).
- Open: reading the repository through the `git` the user has installed or a library under an allowed licence; the
  cost on a huge repository (read in the background, cancelled when the panel leaves); a setting to turn it off.
