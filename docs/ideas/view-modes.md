# View modes: list, tree, tiles

**Since:** 2026-12-04

## Problem

The first panels show a folder as a list (plan [003](../plans/003-base-ui/readme.md)). The user wants more ways to see
a folder: a tree and tiles (the user, 2026-12-04).

## Direction

- **Three modes per panel**, switched by a key and from the panel's header, kept per panel by the store:
  - **list** — today's columns;
  - **tree** — folders unfold in place, with their children indented; the cursor, the selection and the operations
    work across the levels;
  - **tiles** — a grid of large icons, and thumbnails for pictures, videos and documents (made by macOS, cached in
    the app's data folder, never by sending a file anywhere).
- **The architecture holds** (plan [002](../plans/002-base-architecture/00-design.md)): the mode is part of the panel's
  state in the core; the core sends the entries (for the tree, the unfolded levels), the kit draws them; the
  contract gets a component per mode, so every theme draws every mode — a text-mode theme may draw tiles as a grid of
  names.
- Big folders stay fast in every mode: the tree unfolds lazily, the tiles' thumbnails are made for the visible ones
  first, both on the virtual list.
- Open: a mode per folder remembered, or per panel; the tiles' size; whether the tree shows files or folders only.
