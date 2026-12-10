# One search field from empty to content

**Since:** 2026-12-10

## Problem

Finding a file usually starts with a name half remembered and sometimes ends with words inside it; jumping between a
name search, a recent list and a content search costs steps.

## Direction

- One field over the folder and everything below it: empty, it lists the files opened or changed lately; as the user
  types, names matched loosely (letters in order, starts of words first); then, below them, files whose content
  matches, as they are found.
- Enter opens the found file's folder with the cursor on it; the results can go to a panel as plan
  [012](../plans/012-search/00-design.md)'s virtual folder.
- Open: where "recent" comes from (the app's own history only, kept locally, or macOS's); the limits on content
  search; a key to open it. Plan 012 is its home.
