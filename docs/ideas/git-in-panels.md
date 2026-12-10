# Git in the panels

**Since:** 2026-12-10

## Problem

Much of a developer's day is spent in folders under git, and the panels say nothing about it: which branch, what
changed, which files are new or ignored, who changed what and when. Checking means leaving for a terminal or another
app.

## Direction

The user's words (translated, 2026-12-10): "switch between branches, look at commits and authors, filter by every
piece of data, move through the history — in effect a full git client of our own inside a panel."

- **The status line** of a panel inside a repository names the branch and the counts of changed, staged and new files.
- **Marks on the entries**: changed, staged, new, ignored and conflicted files (and folders holding them) marked in
  the list, never by colour alone.
- **A changed file viewed as its change**: F3 on it can show the difference from the committed version, drawn as the
  file with its changed lines marked (plan [014](../plans/014-editor-and-text-compare/00-design.md)'s text compare,
  [013](../plans/013-viewer/00-design.md)'s viewer).
- **The history as a panel**: a repository's commits listed in a panel (or the other panel), with the graph of
  branches and merges, the author, the date, the message and the hash; Enter on a commit lists the files it changed,
  and F3 on one shows that change.
- **Filters over every field**: author, date range, message text, path (the commits that touched a file or a folder),
  branch, tag; combined, and kept as the panel's filter.
- **Moving through the history**: a folder as it was at a commit, browsed read only as a virtual folder; the history
  of one file, version by version, each comparable with the next or with the working copy; blame (who last changed
  each line) in the viewer.
- **Branches**: listed with their last commit and how far ahead or behind; switch to one from the list.
- **Safety**: everything is read only but the switch of branch, which changes the user's files and is therefore asked
  first, naming the branch and refusing (or asking what to do) while the working copy holds uncommitted changes that
  the switch would touch; no commit, merge, rebase, reset or push in the first version, those stay in the terminal
  (plan [024](../plans/024-terminal/00-design.md)) until a plan of their own decides each with its confirmation.
- Open: reading the repository through the `git` the user has installed or a library under an allowed licence; the
  cost on a huge repository (read in the background, streamed, cancelled when the panel leaves); a setting to turn it
  off; which writing commands come later (stage, commit, stash, fetch) and in what order; its own plan, likely after
  plans 012–014, whose virtual folders, viewer and compare it reuses.
