# 007/02 — The tabs and the keys

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, engine, modules, app, ui,
sandbox, e2e, docs

The order reaches the user: five commands with their keys in both layouts and their lines in the View menu, the column
headers as tabs in every kit, the case file, the docs. The design: [`../00-design.md`](../00-design.md),
"Implementation" ("Commands, keys and the menu", "The headers", "The sandbox cases"); decisions 1, 6, 7 and 8; agent's
calls 2 and 7–9.

**Depends on:** plan 01 (`Engine::sort_by`, `Engine::toggle_folders_first`, the settings).

## Steps

| #   | Step                                                               | Status      | Consumes     |
| --- | ------------------------------------------------------------------ | ----------- | ------------ |
| 01  | [The commands and the keys](./01-the-commands-and-the-keys.md)     | ✔️ done     | 01/03, 01/04 |
| 02  | [The headers are tabs](./02-the-headers-are-tabs.md)               | ✔️ done     | 02/01        |
| 03  | [The cases](./03-the-cases.md)                                     | ✔️ done     | 02/01        |
| 04  | [The docs and the checkpoint](./04-the-docs-and-the-checkpoint.md) | ✔️ done     | every step   |

The steps run in the order of the table.

## Agent's calls (to check)

None beyond the design's.

## Conclusions

The steps are built; the rest is written after the user's look.

- **The design changed** after the reviews: the shell sets a chosen check item back to the bar's state
  (`restore_check`); the repeats of a held sort key, of "Folders before files" and of Enter on a header send nothing; a
  double click opens nothing when its first click was seen on another entry (`usePanel`), and still opens when that click
  only brought the window to the front.
