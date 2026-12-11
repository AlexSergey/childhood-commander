# 009/01 — The selection

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, operations, store,
testing, sandbox, e2e, app, ui, hotkeys, docs

Select from the keyboard: all, none, invert, the same extension, Shift with an arrow, and Restore, which brings back
what the last operation cleared; after an operation the items it finished are unselected and the others stay; Space
toggles and moves on as its setting says; the mask dialog gains a "Folders too" box and remembers the last ten masks.
The core declares the selection's requests, every new key command of the global plan and its fifteen core commands
with their texts and places, and the two settings of Space; the engine applies the requests under its lock and keeps
the names Restore brings back; the executor tells which items it finished; one IPC command, `select`, replaces
`toggle_select`; the presets bind the new keys. The design: [`../00-design.md`](../00-design.md), "Implementation"
("The core", "The engine", "The operations", "The presets", "The shell", "The adapters", "The UI", "Dictionary keys");
decisions 1, 2, 4, 8, 13, 14; agent's calls 1–5, 14, 15, 20; the controller's rulings C1 and C2.

**Depends on:** nothing of this global plan; plans 026 (the mask dialog, `select_by_mask`) and 021 (the core's
commands, the presets, the menu bar) are built.

## Steps

| #   | Step                                                                          | Status      | Consumes                 |
| --- | ----------------------------------------------------------------------------- | ----------- | ------------------------ |
| 01  | [The selection's core](./01-the-selections-core.md)                           | ✔️ done     | plans 021, 026           |
| 02  | [The selection in the engine](./02-the-selection-in-the-engine.md)            | ✔️ done     | 01/01                    |
| 03  | [What an operation leaves selected](./03-what-an-operation-leaves-selected.md) | ✔️ done     | 01/02                    |
| 04  | [The selection's IPC and keys](./04-the-selections-ipc-and-keys.md)           | ✔️ done     | 01/01, 01/02             |
| 05  | [The mask dialog's box and memory](./05-the-mask-dialogs-box-and-memory.md)   | ✔️ done     | 01/01, 01/04             |

The steps run in the order of the table, one implementer at a time: 01 declares every type the later steps send (a
new `KeyCommand` changes the generated bindings, so 01 regenerates them); 02 applies the requests in the engine and
keeps Restore's names; 03 makes an operation's end keep the items it did not finish; 04 is the selection's one IPC
change (`select` for `toggle_select`) and the new keys of both presets; 05 changes the form's text field for every
question (`suggestions`) and adds the remembered masks.

## Agent's calls (to check)

Taken while writing the steps (the design is silent or the code differs); each is also in the gaps file of the plan's
writers for the controller:

1. **`Requester` moves to 03/05.** Its `Engine` variant has no caller before the save of 03/05; a variant never built
   fails `clippy -D warnings`, and a one-variant enum would be a placeholder. 01/02 keeps
   `operations::request(state, action, panel, operation)` and only adds the kept names.
2. **`Tally` moves to 02/02**, with the walk that fills it; 01/01 adds `SizeScope` only (the key command needs it).
3. **What an operation leaves selected** (decision 8): a run that completed with no line (`Done`, no skipped, failed
   or refused line) clears the selection, as today; any other run that acted (a `Done` with such a line, a cancel after
   acting, a failure) keeps the selected names still listed but the ones its report says it finished. The design's
   "a `Done` run clears the selection" would clear a skipped item too, which decision 8 keeps selected.
4. **Shift with an arrow at the edge**: when the cursor cannot move (the last row and ⇧↓, the first and ⇧↑), the
   cursor's own row takes the toggled state, so the last row can be selected by ⇧↓.
5. **Settings read by the engine**: `core.panels.space-advances` is read under the lock as `SettingValue::Toggle`;
   any other value (none stored, a broken file) is the default, on.
6. **The mask's suggestions** are drawn as buttons under the field (the modern kit and the plain kit), named by the
   UI's key `ui.question.suggestions` ("Recent"); ↓ in the field moves to the first, Enter or Space on one puts
   it in the field and gives the field the focus back; the answer is still the typed text.
7. **A broken `recent.json` is replaced** by the next remembered mask (it holds nothing worth keeping aside); a newer
   one is never written (`NewerVersion`).
8. **The rename's item counts as finished** (`done`), as the copy's, the move's and the delete's do.

## Conclusions

Built in five steps, commits `984bec3..b5d1c3f`. The core declares the selection's requests (`SelectRequest`), every
new key command and the fifteen core commands of the global plan, and Space's two settings; the engine applies the
requests under its lock, keeps the names Restore brings back per panel with their folder, and never selects the parent
row; an operation unselects only the items its report says it finished (`OperationReport.done`); one IPC command,
`select`, replaced `toggle_select`; both presets bind the new keys (⌘A, ⇧⌘A, ⇧⌘I, ⌃⌘=, ⌃⌘R, ⇧↑ ⇧↓, ⌘= and ⌘-, the
classic preset's keypad `*`); the mask dialog gained "Folders too" and the last ten masks (`recent.json`), drawn as a
text field's `suggestions`.

Decided during the build: no plain `/` for Restore (ruling C1); ⌘A is the keymap's outside a text field and the field's
own inside it, never run twice (C2); the chord a menu can show comes first (C10); a `Done` run with no skipped, failed
or refused line clears the selection, any other keeps the names not done (C9); a `WriteText` run keeps the selection and
leaves Restore's names alone (C5); ⇧ with an arrow marks the rows the cursor leaves, also when it turns back (kept on
review as the classic feel), and at the edge toggles the cursor's own row. Caught by the reviews: an untested refused
Trash in what a run leaves selected (fixed with tests in `6952b4d`). Hand check pending: the keys in both presets, ⌘A in
the mask field and outside it, ⇧↓ reversing over rows already marked.
