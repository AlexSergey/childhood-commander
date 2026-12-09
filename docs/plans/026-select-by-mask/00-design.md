# 026 — Select by mask: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-09 · **Modules:** core, engine, operations, modules,
testing, sandbox, e2e, app, ui, docs

## Intent

The user's task (translated): "I want the copy by mask to work differently. The selection key is `+`: the cursor is on
a file, I press `+`, a window asks for the mask, by default `*.<ext>` with the extension of the file under the cursor;
when the cursor is not on a file, `*.txt`. Take the mask out of the copy. Make it a separate small plan, a draft for
now." (the user, 2026-12-09, after checking plan 005 in its sandbox).

## Goals

1. **`+` selects by mask**: a small dialog asks for a mask and adds every entry it matches to the panel's selection;
   `-` asks the same way and removes the matches from the selection.
2. **A mask proposed from the cursor**: `*.<ext>` when the cursor is on a file with an extension, else `*.txt`; the
   proposal is selected in the field, so typing replaces it and Enter takes it as it is.
3. **The copy without a mask**: the copy's confirmation (plan [005](../005-first-operations/00-design.md)) loses its
   "only" field; what is copied is what is selected, or the cursor's entry.
4. **The status line** says how many entries the mask selected, and the panel's summary shows the new selection.

## Non-goals

- Every other selection command (all, none, invert, same extension, restore, Shift with the arrows), compare the
  panels, save and load a selection, folder sizes: plan [009](../009-selection-and-folder-sizes/00-design.md), which
  builds on this plan's command.
- Remembering the last masks: plan 009 (`recent.json`), which adds them to this dialog.
- Copying only the files of a whole tree that match a mask (what the copy's "only" field did inside the folders it
  copied): the search's results panel of plan [012](../012-search/00-design.md) finds them across a tree, `+` there
  selects them, the copy takes them.
- Rebinding the keys: plan [021](../021-commands/00-design.md).

## Design

### What exists

Space is the only selection command (`KeyCommand::ToggleSelect`, sent as `toggle_select`; `Panel::toggle_select` in
`crates/engine/src/panels.rs`). The core has `NamePattern` (plan 005: `*`, `?`, `;` between masks, `|` before
exclusions, a trailing `/` for folders only, case ignored), used by `CopyOptions::only`, which the copy's confirmation
fills from its `only` text field (`transfer_fields` in `crates/core/src/question.rs`).

### The command

- One IPC command `select_by_mask { panel, pattern: String, mode: MaskMode }`, `MaskMode = Add | Remove`. The core
  parses the pattern into `NamePattern` (an invalid one is refused with the core's text, nothing changes) and the
  engine adds or removes every listed entry whose name matches; `..` never. Files only, unless the mask ends in `/`
  (folders) — the classic default. Plan 009 later folds this into its `select { request }` as `ByMask`.
- **The proposal** is the core's: `mask_proposal(cursor: Option<&EntryView>) -> String` gives `*.<ext>` for a file
  with an extension and `*.txt` for anything else (a folder, `..`, a file with no extension, an empty panel). The UI
  shows it, never computes it.
- **The dialog** is a `Form` of plan [006](../006-dialogs/00-design.md): one text field holding the proposal, all of
  it selected; Enter selects, Escape cancels. The title says which: "Select by mask" or "Unselect by mask".

### Keys

`+` and keypad `+` select by mask; `-` and keypad `-` unselect by mask (the core's keymap; on a Mac keyboard `+` is
`⇧=`, so the keymap matches the character, not the key). Plan 009's ⌘= and ⌘- join them later.

### The copy without its mask

`CopyOptions::only` and the `only` field go; the copy's confirmation keeps the destination and verify. The executor's
filtering by mask (the walk that skips names and leaves no empty folder) is removed with its tests; the sandbox case
"a copy by mask *.txt creates no empty folder" is replaced by "a selection by mask, then a copy, takes only the
selected". `NamePattern` stays: this plan, search and compare use it.

### Testing

Negatives first: an invalid mask refused and nothing changes; a mask matching nothing selects nothing and says so;
`..` never selected; `-` on an empty selection changes nothing; a folder not selected by `*.txt`; the proposal for a
folder, `..`, a file without an extension and an empty panel is `*.txt`. Then: `*.jpg` proposed on `a.jpg` selects
every `.jpg`; `-` removes them; `*.txt;*.md`; `*|b*` excludes; a trailing `/` selects folders. The engine's tests, the
module harness for the copy without `only`, a sandbox case file `fixtures/sandboxes/select-by-mask.toml` with its
golden, e2e: `+`, Enter, the selection and the status line; `-`.

## Open questions

1. **Losing "copy only `*.txt` from inside a whole tree"**: today the copy's mask filters inside the folders it copies.
   With the mask gone, that needs search (plan 012) first. Fine to lose it until then, or keep the copy's mask as an
   advanced option?

## Decisions

The user's answers of 2026-12-09:

1. **`+` opens a mask dialog that selects**; the mask proposed is `*.<ext>` of the file under the cursor, else
   `*.txt`.
2. **The copy loses its mask**; it copies the selection.
3. **A small plan of its own**, before plan 009's other selection commands.

## Agent's calls (to check)

1. `-` unselects by mask with the same proposal.
2. Files only unless the mask ends in `/`, as plan 009 already says.
3. A file without an extension proposes `*.txt`, as a folder does.
4. The keymap matches the `+` character, so both `⇧=` and keypad `+` work.
5. No mask history in this plan: plan 009 adds it.
