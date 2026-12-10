# 009 — Selection and folder sizes: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, store, operations,
system, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-09 — select by mask starts in plan 026; the copy loses its mask there.

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

Carried from the idea "Selection" (since 2026-12-06, now deleted): the user badly misses operations with the
selection — selecting entries from the keyboard and by a pattern, comparing two panels to see what differs, and
keeping a selection in a file (the user, 2026-12-06).

## Goals

1. **Space selects and sizes**: it toggles the entry under the cursor and moves the cursor to the next entry; on a
   folder it also computes the folder's size and shows it in the size column. Both "moves on" and "computes" are
   settings.
2. **The usual set**: select all, unselect all, invert, select every entry with the extension of the one under the
   cursor, restore the selection the last operation cleared, and Shift with the arrows selecting as the cursor moves.
3. **By pattern**: select, or unselect, the entries matching a mask (`*.txt`, `*test.*`, several patterns, patterns
   that exclude), files only or folders too; the last masks are remembered. The `+` / `-` dialog and its command come
   first, with plan [026](../026-select-by-mask/00-design.md) (the user, 2026-12-09); this plan folds that command into
   `select` and adds the remembered masks.
4. **Compare the panels**: select in each panel the entries the other one lacks (by name and extension); options:
   also those that differ (by size, by date, only the newer one), files only or folders too, case ignored or not.
   Of ten common files and an eleventh only in the right panel, the eleventh is the one selected.
5. **Save and load**: the selection written to a text file (one name per line, or full paths) and loaded back.
6. **Folder sizes and counts**: compute the size of the folder under the cursor, of the selected folders or of every
   folder in the panel; show for the cursor or the selection the count of files and folders and their total size.
7. **Shown everywhere**: the status line says how many entries are selected and their total size, folders counted
   when their size is known.
8. **Where the space goes**: for the folder under the cursor, its folders and files listed by size, largest first,
   each with its share of the whole; Enter on a line goes into that folder and shows its own breakdown.
9. **Move to a new folder**: one command asks a folder's name, makes the folder in the panel's folder and moves the
   selection (or the cursor's entry) into it, as one operation confirmed and run by `commander-operations`; the
   cursor lands on the new folder.

## Non-goals

- Copying the selected names or paths to the clipboard: plan
  [019](../019-clipboard-and-macos-integration/00-design.md), which reads this plan's selection.
- Rebinding the keys, the menu bar: plan [021](../021-commands/00-design.md); this plan gives the defaults in the
  core's keymap.
- Copying the differences the compare found (synchronising): plan
  [017](../017-compare-sync-and-file-tools/00-design.md), which builds on this compare.
- Searching with the same masks across folders: plan [012](../012-search/00-design.md).
- The quick filter that hides what does not match: plan [010](../010-navigation/00-design.md).

## Design

### What exists

Space is `KeyCommand::ToggleSelect` (`crates/core/src/keymap.rs`), sent as `toggle_select`; `Panel::toggle_select`
(`crates/engine/src/panels.rs`) flips one `EntryId` in the panel's set, never the parent row, and refreshes the status
`core.panel.summary` (`{count} items, {selected} selected`). It neither moves the cursor nor sizes a folder. Opening
another folder clears the selection; `EntryView.size` is `None` for a folder.

### The selection in the core

The selection stays the engine's state (plan [002](../002-base-architecture/00-design.md), decision 1). The idea
proposed its commands as actions of a module; a module cannot change the panel's state, so they are core commands
instead, bound as `KeyCommand`s, which the menu of plan 021 reaches alike. One new IPC command,
`select { panel, request: SelectRequest }`, replaces `toggle_select`:

```
SelectRequest = Toggle { entry, advance: bool } | Range { from, to } | All | None | Invert
              | SameExtension | Restore | ByMask { pattern: NamePattern, mode: Add | Remove, folders: bool }
              | Names { names: Vec<String> }
```

- `..` is never selected; `All` and `Invert` act on files and folders alike (`ByMask` on files only unless
  `folders`).
- A re-read of the same folder (a watcher, a refresh) keeps the selection by name; opening another folder clears it.
- **Restore**: before an operation of plan 005 starts, the engine keeps the selection's names per panel; after it,
  the items done are unselected and the failed ones stay selected; `Restore` selects again the kept names still
  listed.
- **Masks**: the core's `NamePattern` (plan 005; syntax of plan
  [017](../017-compare-sync-and-file-tools/00-design.md): `*`, `?`, `;` between masks, `|` before exclusions, a
  trailing `/` for folders only, a mask without wildcards matching part of a name, case ignored). Without a `/` mask,
  `ByMask` matches files only unless `folders` is on. The mask dialog is a `Form` of plan 006 (a text field, the folders check box) and the last ten masks;
  `commander-store` keeps them in `recent.json` (`{ format, version, lists: { masks: [...] } }`), the place plans 010
  and 012 add their own lists to. An invalid mask is refused with the core's text. The `+`/`-` dialog is the engine's
  own question since plan 026 (`select_by_mask { panel, mode }` asks, the mask comes back through `answer_question`);
  this plan's `ByMask` takes over the applying, and the folders check box and the remembered masks join that dialog.

### Compare the panels

`compare_panels { options: CompareOptions { differ: Option<Differ>, folders: bool, case: CaseRule } }`, with
`Differ = Size | Date | Newer`. The core compares the two listings (no IO), replaces both panels' selections and
says in each status how many it selected. Folders are compared by name only (their contents are plan 017's).

### Save and load

- **Save**: `save_selection { panel, form: Names | Paths }` asks for a file name in the panel's folder (default
  `selection.txt`) and requests `Operation::WriteText { file, lines }`, written by `commander-operations` like every
  write: to a temporary name, renamed into place, an existing file asked about by plan 006's conflict question.
- **Load**: `load_selection { panel, entry }` reads the file under the cursor through a new port
  `ContentSource::read_head(path, limit)` (`commander-core`, implemented in `commander-system`; plan 013's viewer
  reuses it), at most 1 MiB, UTF-8 only. A line that is a bare name, or a full path whose folder is the panel's,
  selects that entry; the status says how many lines matched nothing.

### Folder sizes

- `size_folders { panel, which: Cursor | Selection | All }` starts a sizing on a worker thread: a recursive walk
  through the zone's `FolderSource` (so it works on any zone), links counted as themselves and never followed,
  cancellable (`Escape`, and opening another folder cancels it). Space on a folder starts it for that folder.
- `EntryView.size` becomes `SizeView = Bytes(ByteSize) | Unknown | Counting | Counted { bytes, partial }`;
  `partial` when a subfolder could not be read. Sizes stream by `PanelChanged` every 100 ms at most; they live with
  the listing and are dropped when the folder is re-read.
- **Counts**: `count_entries { panel }` walks the cursor's entry or the selection the same way and shows a core view:
  files, folders, links, total bytes, unreadable folders.
- The status line becomes `{count} items, {selected} selected, {bytes}`, the bytes of the selected files and of the
  selected folders whose size is known; "at least" when one is not.

### Default keys (the core's keymap)

Space (toggle, advance, size); Shift+↑/↓ (select as the cursor moves); ⌘A (all); ⇧⌘A (none); ⌘= (select by mask);
⌘- (unselect by mask); keypad `*` and ⌥⌘I (invert); ⌥⌘= (same extension); keypad `/` and ⌥⌘R (restore); ⌥⇧Enter
(size every folder). `+` and `-`, with and without Shift (the keypad's included), are already bound by plan 026.

### Settings

In `CoreSection::Panels`: `core.panels.space-advances` and `core.panels.space-sizes-folder` (booleans, on by
default).

### Safety and testing

Nothing here writes but `WriteText`, which goes through the reach and `commander-operations` and never replaces
without the conflict question. Tests, negatives first: `..` never selected; a mask matching nothing selects nothing;
an invalid mask refused; a too-large or non-UTF-8 list refused; list lines naming nothing counted; a link to a folder
not followed while sizing; an unreadable subfolder gives `partial`; a cancelled sizing leaves `Unknown`. Then each
request, the compare's eleven-file case, save then load round trip. Sandbox case file
`fixtures/sandboxes/selection.toml` (save into an existing name asks; load selects). e2e: Space through a folder,
a mask, invert, compare, the status line's bytes.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Space toggles, moves on and sizes a folder**, both behaviours settings, on by default.
2. **Selection commands are core commands**, not a module's actions; the menu of plan 021 reaches them as keymap
   commands.
3. **One mask language** for the selection, the search (plan 012) and the compare; the copy's own mask goes with plan
   026 (the user, 2026-12-09).
4. **The last ten masks are remembered**, in the app's data folder only.
5. **Compare the panels** selects what the other lacks, with the options to add what differs by size, date or only
   the newer one; folders by name only.
6. **Save writes through `commander-operations`** like any write; load reads at most 1 MiB of UTF-8.
7. **Folder sizes only on the user's command** (Space, the size commands), never on opening a folder (rules, 8).
8. **After an operation the done items are unselected, the failed stay selected**, and Restore brings back the rest.

The user's choices of 2026-12-10, from a look at the ideas of other file managers:

9. **Where the space goes** comes with the folder sizes, computed only on the user's command, as decision 7 says.
10. **Move to a new folder** is a command of this plan, since it acts on the selection.

## Agent's calls (to check)

1. Hard links are counted each time they are listed: `FolderSource` has no file identity; a local probe may come
   later.
2. A size is the logical size; the allocated size on disk is not shown in this plan.
3. The default keys above, until plan 021 lets the user change them.
4. Selecting by mask, files only by default, as the classic layout does.
5. Sizes stream at most every 100 ms.
6. The new folder's name proposed: the name of the cursor's entry without its extension when one entry is moved,
   else "New folder"; a taken name gets the free name of plan 005 (`name (2)`).
7. The breakdown is a view of its own over the panel, closed by Escape, not a virtual folder.
