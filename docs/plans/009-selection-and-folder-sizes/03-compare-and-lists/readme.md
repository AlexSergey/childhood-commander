# 009/03 — Compare and lists

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, operations, system,
testing, sandbox, e2e, app, ui, docs

Compare the two panels and keep a selection in a file. The core compares two listings with no IO
(`compare_listings`) and words the compare form (`compare_question`); the engine asks it as a question of its own and
replaces both panels' selections with the answer. A list is loaded through a new port, `ContentSource` (the local disk
in `commander-system`, a fake in `commander-testing`), read on a worker, matched by the core (`match_list`) and
selected. A list is saved by a new operation, `Operation::WriteText`, which `commander-operations` writes like every
write (a temporary name, then the rename into place; an existing file asked about by plan 006's conflict question); the
engine requests it itself (`Requester::Engine`) after its own save form. A new sandbox step, `do = "command"`, plays the
core commands that have no default key. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The
core", "The engine", "The operations", "The shell", "The adapters", "The UI", "Dictionary keys", "The sandbox cases");
decisions 5 and 6; agent's calls 10–13 and 18.

**Depends on:** 01 (`KeyCommand::{ComparePanels, SaveSelection, LoadSelection}` and their core commands and texts,
01/01; `selection::keep`, 01/02; `Keep` in `Arrival::Refreshed`, 01/03; `FieldKind::Text.suggestions`, 01/05) and 02
(`SizeView` and `SizeView::known`, 02/01; `Panel::acted_on`, `Panel::say`, 02/03; `End::Settled`, 02/04), as the design orders the plans. Nothing of 04.

## Steps

| #   | Step                                                        | Status         | Consumes                     |
| --- | ----------------------------------------------------------- | -------------- | ---------------------------- |
| 01  | [Compare's core and engine](./01-compare-core-and-engine.md) | ✔️ done        | 01/01, 01/05, 02/01          |
| 02  | [Compare's IPC and the `command` step](./02-compare-ipc.md) | ✔️ done        | 03/01, 01/04, 02/04          |
| 03  | [Load a list](./03-load.md)                                 | ✔️ done        | 03/01, 03/02, 02/03, 02/04   |
| 04  | [`WriteText`](./04-write-text.md)                           | ✔️ done        | 01/02, 01/03                 |
| 05  | [Save a list](./05-save.md)                                 | ✔️ done        | 03/02, 03/03, 03/04, 02/03, 01/02 |

The steps run in the order of the table: 02 wires 01's engine command through the stack and adds the sandbox's
`command` step that 03 and 05 extend; 03 needs 01's `Panel::listed_rows` and `Panel::select_only`; 04 is the operation
alone, unreachable from the UI until 05 requests it; 05 joins the save form to 04's operation and closes the round trip
with 03's load.

## Agent's calls (to check)

1. **A written list keeps the selection** (04): `end` lists the folder again with `Keep::AllBut(vec![])` for a
   `WriteText` run, whatever its end, instead of clearing the selection on `Done`: the list's items are not the
   selection, and a save should not lose what it saved. The controller's ruling C5 accepted it; the design's
   "Implementation" says so (cross-check, 2026-12-11). `Requester` is born in 05 with its first caller (ruling C11).
2. **The compare pairs entries by class** (01): a file or a link is compared with the other side's files and links, a
   folder with its folders; a file `x` and a folder `x` are not a pair. Case ignored is `str::to_lowercase`.
3. **The dry run's act of `WriteText`** (04) is `{ act: write-text, to: <parent>/<name> }`, as a new file's: the log's
   record has no field for the number of lines, so the design's "`write-text <path> <lines>`" is the path alone.
4. **`WriteText`'s conflict** (04) reuses the copy's `Resolution` through a new `decide_written` in
   `executor/conflict.rs` (the protected question first, then plan 006's conflict question, no Resume, no "for all"),
   and the copy's `put_away_old` for a Replace.
5. **The compare form's and the save form's screenshots** are taken in the step that adds the form (02, 05), as plan
   026 did for the mask dialog; the compare form's UI flow is in `selection.spec.ts` from 02 on.

## Conclusions

Built in five steps, commits `211a5a2..3d73eb0`. Compare is the engine's own form (the options kept for the session),
`compare_listings` in the core with no IO, both selections replaced and each status said; a list is loaded through
the new port `ContentSource` (`LocalContent`, `O_NOFOLLOW`, at most 1 MiB of UTF-8, every problem said in the status)
and matched by `match_list`; a list is saved by the new operation `WriteText`, requested by the engine itself
(`Requester::Engine`) after its save form, written to a temporary name and renamed into place, an existing file asked
about by plan 006's conflict question; the sandbox gained the `command` step.

Decided during the build: the compare's case enum is `CompareCase` (C11); a written list keeps the selection (C5).
Caught by the reviews: a third copy of the name fold (one fold now, `471e0f4`). Known issue recorded: a reach refused
after a Replace swap leaves the old item hidden with no report line
([`operations-replace-refused-leaves-hidden-old`](../../../known-issues/fixed/operations-replace-refused-leaves-hidden-old.md)).
Hand check pending: compare from the menu on two real folders, save then load a list, saving onto an existing
`selection.txt`.
