# 005 — The first operations: new folder, copy, move, delete: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** operations, core, engine, system,
modules, testing, sandbox, app, ui, docs

## Intent

The user's task (translated): "Draft plan 005: the first modules of operations — creating folders, copying, moving,
deleting."

## Goals

1. **Four operations**: a new folder, copy, move (and rename, a move within a folder), delete — on the entry under the
   cursor or on the selection, from the active panel to the other one.
2. **Safe by construction** ([`../../restrictions/deletion-safety.md`](../../restrictions/deletion-safety.md)):
   nothing destructive without the user's explicit action and a confirmation; delete to the Trash by default, a
   permanent delete separate; an existing item never replaced without asking; links copied as links, never followed.
3. **Fast and visible**: a long operation runs off the UI's thread, streams its progress (items, bytes, the current
   file, the time left), can be cancelled and ends in a defined state with a report.
4. **Every case tested in the sandbox** (plan [004](../004-sandbox/readme.md)) before anything runs on a real disk.

## Non-goals

- The dialogs' design (plan [006](../006-dialogs/readme.md)): this plan uses its confirmation and its conflict
  question.
- Queues of operations, background operations while browsing other folders, copying to a remote place, archives.

## Design

### Where the code lives

- **`commander-operations`** (plan 002): the only crate that writes to the user's files. It executes an `Operation`
  the engine hands it: `MakeFolder { in, name }`, `Copy { items, to }`, `Move { items, to }`, `Delete { items, mode:
  Trash | Permanent }`. The single deletion point is here; `clippy.toml` lets nothing else delete or overwrite, and a
  test checks that it is the only one.
- **The modules** (`commander-module-folders`, `commander-module-copy-move`, `commander-module-delete`, or one module
  `file-operations` — open question 1) declare the actions (their texts, where they apply) and turn the target into an
  `Operation` as data; they never write.
- **`commander-macos`** is created if a call needs it (the Trash with Put Back support, `clonefile` for an instant
  copy on APFS, keeping extended attributes and ACLs); every call behind a port, `unsafe` only in its `ffi`.

### How an operation runs

1. The user runs an action (F5, F6, F7, F8 or ⌘ keys; the keymap of plan 002 until the hotkeys module).
2. The module builds the `Operation`; the engine **plans** it: walks the sources (links not followed), sums the items
   and bytes, finds conflicts at the destination, checks free space and permissions — nothing written yet.
3. The UI shows the confirmation with the plan's summary (plan 006); for a copy or a move with conflicts, the conflict
   question per item or for all.
4. `commander-operations` executes it item by item: each act checked again right before it (the path is still what the
   plan saw); a copy is written to a temporary name and renamed into place, so a cancelled copy leaves no half file
   under the real name; a move within a volume is a rename, across volumes a copy then a delete of the source only
   after the copy is verified.
5. Progress events; cancel stops between items (inside a big file at the next block) and reports what was done.

### Safety, checked by tests

- A delete acts only on the entries the plan listed and the user confirmed; an entry that appeared since is not part
  of it.
- Never through a link out of the selection; never into the source itself (copying a folder into its own child is
  refused).
- In a development build only inside a sandbox (plan 004).

### Repository

The commit scope `operations` is added to `.commitlintrc.cjs` and `docs/quality.md`.

## Open questions

1. **One module or one per operation?** Recommended: one module `file-operations` with four actions — they share the
   planning, the progress and the report; a module per action would repeat them.
2. **Build plan 006 first?** Plan 005 cannot ship a delete or an overwrite without the confirmation and the conflict
   question. Recommended: build 006 before 005 (or the two in one branch), so 005 never has a temporary dialog.
3. **Instant copies on APFS** (`clonefile`, the copy shares blocks until changed): recommended yes, as Finder does.

## Decisions

None yet: the draft waits for the user's answers.

## Agent's calls (to check)

1. Rename is a move within a folder (Shift+F6 in the classic layout), in this plan.
2. A permanent delete is offered only with an explicit modifier (Shift+Delete or Shift+F8) and its own confirmation.
3. The report after an operation lists what failed and why, with the core's texts; nothing is retried silently.
