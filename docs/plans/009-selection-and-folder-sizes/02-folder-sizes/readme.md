# 009/02 — Folder sizes

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, system, testing,
modules, e2e, app, ui, docs

A folder's size is computed only on the user's command: Space on a folder, "Compute the selected folders' sizes",
"Compute every folder's size". A row's size becomes a `SizeView` (`bytes`, `unknown`, `counting`, `counted` with
`partial`); a walk through the zone's `FolderSource` counts what a folder holds, a link counted as itself and never
followed, an unreadable folder counted and the walk going on; each sizing runs on a worker of its own, publishes the
panel at most every 100 ms by `Clock::millis` and always at its end, and is cancelled by Escape, by a re-read or
another folder and by shutdown. "Count the selection" walks the selection the same way and says what it found in the
status line. With a selection, the status line says its size, or "at least" its size while a selected folder's size is
not whole. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The core": `SizeView`, `Tally`,
`Clock::millis`; "The engine": the walk, sizing, counting, the status line; "The presets"; "The shell"; "The
adapters"; "The UI": `size-text.ts`; "Dictionary keys"; "The sandbox cases": `End::Settled`), "Plans" 02; decisions
1, 7, 11, 12, 13, 15; agent's calls 6, 7, 8, 9.

**Depends on:** 01 (`SelectRequest::ToggleByKey`, `Engine::select`, `SizeScope`, `KeyCommand::{SizeFolders,
CancelSizing, CountEntries}`, the core commands `size-selected-folders`, `size-all-folders`, `count-entries`,
`cancel-sizing`, the setting `core.panels.space-sizes-folder`, the runner's `select` mapping of plan 01/04).

## Steps

| #   | Step                                                              | Status      | Consumes                  |
| --- | ----------------------------------------------------------------- | ----------- | ------------------------- |
| 01  | [`SizeView` through the stack](./01-size-view-through-the-stack.md) | ✔️ done     | 01/01, 01/04              |
| 02  | [The walk and sizing](./02-the-walk-and-sizing.md)                | ✔️ done     | 01/01, 01/02, 01/05, 02/01 |
| 03  | [Counting](./03-counting.md)                                      | ✔️ done     | 01/01, 02/01, 02/02       |
| 04  | [The sizes' IPC and keys](./04-the-sizes-ipc-and-keys.md)         | ✔️ done     | 01/01, 01/04, 02/02, 02/03 |

The steps run in the order of the table: 01 changes the row's size on the wire (the one IPC change of the size column:
core, engine, bindings, UI, mocks, `.json` goldens) and gives the clock its milliseconds; 02 builds the walk and the
sizing workers on them, and Space starts a sizing; 03 counts with the same walk; 04 brings the three commands through
the app and the UI, binds Escape and ⌥⇧Enter, and teaches the sandbox runner to wait for a sizing's end.

## Agent's calls (to check)

1. **The modern kit's size cell is unchanged**: it draws the row model's `size` text as today; "Counting…" and "≥ 4 kB"
   are texts `size-text.ts` makes, so no kit contract changes in this plan.
2. **A folder's own size counts nothing**: `Tally::add` counts a folder in `folders` and adds no bytes; only files and
   links add their logical size.
3. **The walk counts what is below its top**: `walk` lists `top` and below; the caller counts the top item itself (a
   count adds each top item, a sizing needs only the bytes).
4. **`prepare_listing` sets the panel's `counting` rows back to `unknown`** besides cancelling its sizings: a re-read
   that fails (`abandon`) leaves the old rows shown, which must not say "Counting…" for ever.
5. **`size_folders` and `count_entries` always publish the panel** (even when nothing is left to size or count), so the
   sandbox runner's `End::Settled` always has an event to end on; `cancel_sizing` publishes only when it cancelled
   something, and the runner ends it at once (`End::Nothing`).
6. **The runner writes a settling step's first `panel-changed` and the one that settles it**, never the throttled ones
   between them: how many there are depends on the machine's speed.
7. **A count of files and links only is said at once**, under the lock, with no worker.

## Conclusions

Built in four steps, commits `b5d1c3f..211a5a2`. A row's size is a `SizeView` end to end; the walk
(`crates/engine/src/walk.rs`) goes through the zone's `FolderSource` with an explicit stack, a link counted as itself
and never followed, an unreadable folder counted and the size partial; each sizing and each count runs on a worker of
its own, publishes at most every 100 ms by `Clock::millis` and always at its end, and is cancelled by a re-read,
another folder, Escape (`cancel_sizing`) and shutdown; the status line says the selection's size, or "at least" while
a selected folder's size is not whole; the sandbox runner ends a sizing's step at `End::Settled`.

Decided during the build: Space sizes only a folder it selects, and a partial folder's bytes stay out of the status
line's sum (the controller's ruling on review of 02/02); ⌥⇧Enter has no native menu accelerator, the key works from
the webview (C12). Caught by the reviews: sizing edge cases (`c3dad5a`), a duplicated token clean-up and a count of an
unknown zone that said a tally (`c96dc4d`). Hand check pending: Space on a large folder (the cell's "Counting…", then
the size), Escape stopping it, ⌥⇧Enter, a folder sorted by its computed size.
