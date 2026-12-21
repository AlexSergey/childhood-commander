# 010/01 — What the panel lists

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control,
testing, sandbox, e2e, app, ui, docs

The core decides which rows a panel shows: hidden files by the setting "Show hidden files", a quick filter typed over
the folder, and a filter by mask that stays until cleared. Nothing a filter leaves out reaches a count, the cursor, the
selection or an operation. Then quick search moves the cursor as a name is typed, and an agent reads and sets the
filter. The design: [`../00-design.md`](../00-design.md), "Behaviour" (Filters, Quick search, Hidden files),
"Implementation" ("What a panel shows", "Commands", "Settings", "The agent", "The UI", "The keys", "Dictionary keys"),
"Risks" (the panel's rows split in two); decisions 2 to 4 and 13; agent's calls 1 to 3, 15 and 18.

**Depends on:** nothing of this plan. It is the first plan of 010.

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The shown rows](./01-the-shown-rows.md) | ✅ approved | — |
| 02 | [The filters](./02-the-filters.md) | ✅ approved | 01/01 |
| 03 | [Quick search](./03-quick-search.md) | ✅ approved | 01/01 |
| 04 | [Seen by the agent](./04-seen-by-the-agent.md) | ✅ approved | 01/01 to 01/03 |

Strictly in this order; one commit each.

## What holds in every step

- **The panel's rows are split in two** (`Panel.all`, `Panel.entries`), and `entries` keeps its meaning: the rows
  shown. Every reader of `entries` (the cursor, the selection, the targets, sizing, the counts) stays as it is; only
  the listing, the sort and the filter write `all`. Every engine test that exists passes unchanged with the filter open
  (`PanelFilter::default()` shows everything).
- **The filter never reads the disk** and runs under the lock: it is a pass over the rows already listed.
- **A command is a core command** (`KeyCommand`, a row of `core_commands()`, its keys in both presets) dispatched by
  `use-keymap.ts`; a step that adds one does all of it: core, engine, app, bindings, the UI's `ipc` and dispatch, the
  Playwright replay's `effective`, the agent's `core_call` and `NOT_EXPOSED`, the goldens (rulings C2, C4).
- **Nothing here writes a user's file.** `toggle-hidden` writes `settings.json` as `toggle-folders-first` does; the mask
  filter's dialog remembers the mask in `recent.json` as the select-by-mask dialog does.
- **No text but the dictionary's**: every word the window or the agent shows is a key of `crates/core/locales/en.json`
  or `app/ui/src/locales/en.json`.
- **Tests**: no sleep, no wall clock (the quick search's pause runs on Vitest's fake timers), no real home, no real
  disk; negatives first.

## Conclusions

Built in four commits (`3c1b3c1d`, `c46cef93`, `00884c30`, `8694c39b`) and one fix (`0ca36fa5`), 2026-12-18. The user
has not looked yet (08/03).

- **The split of the rows held**: `entries` stayed the rows shown, so its readers did not change; the filter is a pass
  under the lock and never reads the disk.
- **Decided while building**: the status line is refreshed only when the rows shown change, so a notice survives a key
  that changes nothing; the tool's `text` is `Kind::Typed`, as an empty text clears the filter and `Kind::Text` refuses
  one; the case of a copy under a filter is a positive one, as it changes the tree.
- **Fixed by review**: the quick search took Escape and Backspace with any modifier, so `⌘⌫` within its second did
  nothing; it leaves every bound chord alone now.
- **Fixed by the final review** (`44fd8b4b`, `ae8e6eb0`): a letter with a mark was not found in a name stored
  decomposed; a compare took a file the other panel's filter hides for a missing one; a filter over many selected rows
  was quadratic.
- **Fixed by the final review, in the UI** (`76100d0c`, `33fe2b34`): the field did not show a filter set by an agent,
  lost a key typed before the core answered, and took the keys of an input method; a name with `-` opened the mask's
  dialog (once a text is typed only Space keeps its command); a Backspace held emptied the text and climbed out of the
  folder.
- **Fixed by the re-review, in the UI** (`c11a4315`): a file command's key pressed in the filter's field went to the native
  menu; under an open list the field's arrows and Enter acted on the covered rows.
