# 006 — Dialogs: confirmations and conflicts: design

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, ui, testing, docs

**Updated:** 2026-12-07 — additions from the feature catalogue.

## Intent

The user's task (translated): "Draft plan 006: pop-ups, for example when a file already exists, or when we ask on
delete whether we really want to delete."

## Goals

1. **One dialog system** from the core: the core asks a typed question, the theme draws it, the user's answer goes
   back as a command. Every theme draws every dialog (plan [002](../002-base-architecture/00-design.md): a dialog is a
   view of the closed set, `ModuleView::Confirm` and its kin).
2. **The dialogs the operations need** (plan [005](../005-first-operations/readme.md)):
   - **Confirm a delete**: what is deleted (the name, or the count and the first names), the total size, to the Trash
     or permanently — the permanent one says plainly it cannot be undone and its button is the danger style.
   - **A conflict on copy or move**: the existing item and the incoming one side by side (name, size, date, which is
     newer), and the answers: replace, skip, keep both (a new name), compare; "for all the remaining conflicts".
   - **Confirm a copy or a move**: the destination, editable; the counts; the options of plan 005.
   - **A new folder's name**, validated by the core (empty, a slash, an existing name).
   - **An error during an operation**: what failed and why, with skip, retry, cancel.
3. **Keyboard first**: every dialog fully usable from the keys (Enter for the default, Esc to cancel, letters for the
   answers); the default answer is never the destructive one.

Added on 2026-12-07 from the feature catalogue:

4. **More answers to a conflict**, each also "for all the remaining conflicts": replace if the existing item is
   older; replace if the sizes differ; rename the existing item (it takes `name 2.ext`, the incoming item takes the
   name); resume an interrupted copy (append the rest), offered only when the existing file is shorter than the
   incoming one and its bytes are the incoming file's first bytes.
5. **"Skip all" for errors**: the error dialog's skip for this item and every later failing item of the same
   operation, each still listed in the report.
6. **A question before writing into a locked or read-only item**: replacing (or moving to the Trash) an item with the
   locked flag or without write permission asks first, naming the item and why; the answers replace, skip, and both
   for all. The app never elevates to do it
   ([`../../restrictions/deletion-safety.md`](../../restrictions/deletion-safety.md), "No administrator rights").
7. **A settings section "Confirmations"** listing every question the app asks, each with a switch where it may be
   turned off: before a delete to the Trash, before a copy, before a move, before a drag and drop (plan
   [019](../019-clipboard-and-macos-integration/00-design.md)). The permanent delete's question, the conflict
   question and the locked item's question are listed as always asked, with the reason, and have no switch.
8. **Questions carry typed fields**: a `Form` view of fields — text, choice, secret, check box — validated by the core
   and answered back as data, so later dialogs (the search of plan [012](../012-search/00-design.md), the
   multi-rename of plan [015](../015-multi-rename/00-design.md), the compress dialog and the password prompt of plan
   [016](../016-archives/00-design.md), the mask dialog of plan
   [009](../009-selection-and-folder-sizes/00-design.md)) are drawn by every theme without new kinds.

## Non-goals

- Dialogs of later features (search, settings of a module): they use the same system when they come.

## Design

- **The question is data**: `Question { id, kind, texts, answers: Vec<Answer>, default }` from the core; the UI never
  decides what to ask or what an answer means. `answer_question { id, answer, for_all }` goes back.
- **Modal per window**, one at a time, queued by the engine; an operation waits on its question; cancelling the dialog
  cancels the operation (its done part reported).
- **Accessible**: `<dialog>` with focus trapped, the title and the description read by VoiceOver, the danger stated
  in words, not only colour.
- **In the modern theme**: an overlay surface at the top elevation, a calm entrance, the default button the accent,
  the destructive one the danger style and never the default.

### The additions of 2026-12-07

- **`ConflictAnswer`** (core) is `Replace | Skip | KeepBoth | RenameExisting | ReplaceIfOlder | ReplaceIfSizeDiffers |
  Resume | Compare`; the question offers only the answers that make sense for the pair (no `Resume` for folders or
  when the existing file is not a prefix; no "older" answer when a date is unknown). An answer "for all" is stored on
  the running operation as its `ConflictPolicy` and applied to each later conflict, still checked per item; a rule
  that does not apply to an item (`ReplaceIfOlder` on a newer existing item) skips it, and the report says so.
- **Resume** is checked by the core's plan, not guessed: the executor of plan 005 compares the existing file with the
  same number of first bytes of the incoming one before it appends; a mismatch turns the item back into a conflict.
  The append writes to a temporary copy of the existing file and renames it into place, as every write does.
- **Rename the existing item** is a move within its folder through `commander-operations`, asked before the copy
  starts writing, and listed in the report.
- **`Form`**: a `Question` may hold `fields: Vec<Field>`, `Field { id, label, kind }` with `FieldKind = Text { value,
  placeholder } | Choice { options, selected } | Secret | Check { on }`. The UI sends `answer_question { id, answer,
  for_all, values: Vec<(FieldId, FieldValue)> }`; the core validates every value and answers a refusal per field
  (its text shown under the field), so the UI never validates. A secret is never logged, never journaled and never
  sent back in a view; the new folder's name is the first `Form` with one text field.
- **`ErrorAnswer`** is `Retry | Skip | SkipAll | Cancel`; `SkipAll` is the operation's `ErrorPolicy` for the rest of
  the run.
- **Locked and read-only**: the plan step of plan 005 reads the item's flags and permissions; a `Question` of kind
  `Protected { item, why: Locked | ReadOnly | NotOwner }` comes before the first write. Replacing it clears the
  locked flag only on that item and only after the answer; an item the user may not change is reported, never
  forced.
- **The "Confirmations" section** is a `CoreSection::Confirmations` of plan 008's settings screen, with the settings
  `core.confirm.trash`, `core.confirm.copy`, `core.confirm.move` and `core.confirm.drop` (booleans, on by default).
  The questions that may never be skipped are not settings at all: the section lists them from a constant of the
  core, so no stored value can turn them off.

### Testing

The engine's questions on fixture cases; the sandbox cases of plan 004 answer the questions in their steps; e2e: every
dialog in every state, keyboard only; screenshots. The new answers each have a sandbox case, negatives first: resume
refused on a file that is not a prefix, "replace if older" skipping a newer item, a locked item never replaced
without its answer.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-04 (the recommended ones, and one addition on plan 004):

1. **Ask before every delete**, to the Trash too, as the classic layout does; a setting may skip the question for the
   Trash only, never for a permanent delete.
2. **A centred dialog drawn by the theme**, not a native sheet.

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

3. **The conflict answers grow** by replace if older, replace if the size differs, rename the existing item and
   resume, each with "for all".
4. **Resume only on a checked prefix**: the existing file's bytes must equal the start of the incoming one.
5. **"Skip all" for errors**, every skipped item still in the report.
6. **Ask before writing into a locked or read-only item**; never elevate.
7. **A "Confirmations" section** lists every question; the permanent delete's, the conflict's and the locked item's
   are always asked and cannot be turned off.
8. **A `Form` view with typed fields** (text, choice, secret, check box), validated by the core and answered as data,
   for every later dialog that asks for values.

## Agent's calls (to check)

1. "Keep both" names the new item `name 2.ext`, as Finder does.
2. "Compare" shows sizes and dates only in this plan; comparing contents is the viewer's later work.
3. "Rename the existing item" uses the same `name 2.ext` rule as "keep both".
4. A rule "for all" that does not fit an item skips that item rather than asking again; the report names it.
5. The drag-and-drop switch is listed from the start and takes effect with plan 019.
