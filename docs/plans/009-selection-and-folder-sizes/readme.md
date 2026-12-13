# 009 — Selection and folder sizes

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, store, operations,
system, testing, sandbox, e2e, app, ui, docs

## Goal

Select from the keyboard, by mask, by comparing the two panels and from a saved list; compute the size of folders and
count what a selection holds, with the selected count and size always in the status line; see where a folder's
space goes; move the selection into a new folder by one command. The design:
[`00-design.md`](./00-design.md).

## Plans

Twenty-one steps, one commit each, run strictly in this order, 01/01 → 05/03, one implementer at a time (the
controller's ruling C4); the design's "Implementation", "Plans" gives the reasons.

1. [**The selection**](./01-selection/readme.md): the selection requests, Restore and what an operation leaves
   selected, the keys in both presets, the mask dialog's folders box and remembered masks.
   1. [The selection's core](./01-selection/01-the-selections-core.md)
   2. [The selection in the engine](./01-selection/02-the-selection-in-the-engine.md)
   3. [What an operation leaves selected](./01-selection/03-what-an-operation-leaves-selected.md)
   4. [The selection's IPC and keys](./01-selection/04-the-selections-ipc-and-keys.md)
   5. [The mask dialog's box and memory](./01-selection/05-the-mask-dialogs-box-and-memory.md)
2. [**Folder sizes**](./02-folder-sizes/readme.md): `SizeView`, the walk, sizing and counting, the status line's size.
   1. [`SizeView` through the stack](./02-folder-sizes/01-size-view-through-the-stack.md)
   2. [The walk and sizing](./02-folder-sizes/02-the-walk-and-sizing.md)
   3. [Counting](./02-folder-sizes/03-counting.md)
   4. [The sizes' IPC and keys](./02-folder-sizes/04-the-sizes-ipc-and-keys.md)
3. [**Compare and lists**](./03-compare-and-lists/readme.md): compare the panels, load and save a selection.
   1. [Compare's core and engine](./03-compare-and-lists/01-compare-core-and-engine.md)
   2. [Compare's IPC and the `command` step](./03-compare-and-lists/02-compare-ipc.md)
   3. [Load a list](./03-compare-and-lists/03-load.md)
   4. [`WriteText`](./03-compare-and-lists/04-write-text.md)
   5. [Save a list](./03-compare-and-lists/05-save.md)
4. [**The breakdown and the new folder**](./04-breakdown-and-new-folder/readme.md): where the space goes, move to a
   new folder.
   1. [The breakdown's core and engine](./04-breakdown-and-new-folder/01-the-breakdowns-core-and-engine.md)
   2. [The breakdown on screen](./04-breakdown-and-new-folder/02-the-breakdown-on-screen.md)
   3. [The operation `MoveToNewFolder`](./04-breakdown-and-new-folder/03-the-move-to-new-folder-operation.md)
   4. [The action move to a new folder](./04-breakdown-and-new-folder/04-the-move-to-new-folder-action.md)
5. [**Cases and docs**](./05-cases-and-docs/readme.md): `selection.toml`, end to end, the docs and
   `npm run pre-push`.
   1. [The cases](./05-cases-and-docs/01-the-cases.md)
   2. [End to end](./05-cases-and-docs/02-end-to-end.md)
   3. [The docs and the checkpoint](./05-cases-and-docs/03-the-docs-and-the-checkpoint.md)

## Acceptance

- Space toggles the entry, moves on and sizes a folder; both behaviours follow their settings.
- Select all, none, invert, same extension, restore and by mask work from the keyboard; `..` is never selected.
- Comparing ten common files and an eleventh only in the right panel selects the eleventh alone.
- A saved selection loads back to the same entries; saving onto an existing file asks first.
- A folder's size never follows a link, says when it is partial and can be cancelled; a folder with a computed size
  sorts by it (plan 007).
- The status line shows the selected count and size.
- A folder's breakdown lists its folders and files by size, largest first, with their shares.
- Move to a new folder makes the folder and moves exactly the selection into it, after a confirmation.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built as designed in twenty-one steps, commits `984bec3..f41e04b` and the docs commit of 05/03, with the reviews' fix
commits `6952b4d`, `c3dad5a`, `c96dc4d`, `471e0f4` and `cb69b6f`. Results on the branch's last commit: `npm run
pre-push` green (2341 Rust tests, 980 UI unit tests at 98.11 % of lines, 96 tests of the scripts), `npm run test:e2e`
green (core 70, UI 596 passed and 50 skipped: the sandbox cases only the core's runner plays), every golden and
screenshot unchanged by the run.

What was built: the selection's requests (`select` replaced `toggle_select`), Restore, what an operation leaves
selected and the keys of both presets ([01](./01-selection/readme.md)); `SizeView`, the walk, sizing, counting and the
status line's size ([02](./02-folder-sizes/readme.md)); compare, load and save of a list, `WriteText` and the sandbox's
`command` step ([03](./03-compare-and-lists/readme.md)); the breakdown and `MoveToNewFolder`, the ninth action of
`file-operations` ([04](./04-breakdown-and-new-folder/readme.md)); `selection.toml`, the end-to-end flows and the
docs ([05](./05-cases-and-docs/readme.md)). The IPC has thirty-six commands and `KeyCommand` twenty-four kinds.

Deviations from the design, each recorded as an agent's call of [`00-design.md`](./00-design.md) (21–33) on the
controller's rulings C1–C13: Restore is ⌃⌘R with no plain `/`; the chord a menu can show comes first; ⌘A is the
keymap's outside a text field only; a `Done` run with no line clears the selection, any other keeps what was not done;
a `WriteText` run keeps the selection; Space sizes only a folder it selects; ⌥⇧Enter has no native menu accelerator;
a link is sized as itself with its listed size (0 B on the local disk); the breakdown's words come from the core.

Defects the reviews caught: the guard refused every real move into a new folder, and a refusal after the folder was
made was reported as nothing changed; sizing edge cases; a count of an unknown zone that said a tally; a third copy of
the name fold. Known issue recorded: a reach refused after a Replace swap leaves the old item hidden with no report
line ([`operations-replace-refused-leaves-hidden-old`](../../known-issues/fixed/operations-replace-refused-leaves-hidden-old.md)).
The final review's minor findings are the controller's fix wave, after this checkpoint.

The user's look: pending, with the hand checks: the selection's keys in both presets and ⌘A in a field and outside it
(01); Space, ⌥⇧Enter and Escape on a large folder, and a folder sorted by its computed size (02); compare from the
menu, save then load a list, saving onto an existing `selection.txt` (03); the breakdown of a large folder and move to
a new folder from the File menu and the right-click menu (04); `npm run dev:sandbox -- selection` (05); the new
screenshots (`breakdown`, `main-window-counting`, `question-compare`, `question-save-selection`,
`question-select-by-mask-recent`, `settings-panels`).
