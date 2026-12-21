# 010/04 — Go to folder

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control,
sandbox, e2e, app, ui, docs

A path typed or pasted opens its folder: `~`, `~/…`, a path relative to the panel's folder, `.` and `..` are
understood; a path that names a file opens its folder with the cursor on the file; a path that names nothing brings the
dialog back with its text and "No folder at this path", as Finder does. The dialog is a question of the engine's own,
so a refused text stays in it, the agent answers it with `answer` and the sandbox plays it with `answer`. Then the
field completes as typed from the folder's listing, on a worker. The design: [`../00-design.md`](../00-design.md),
"Behaviour" (Go to folder…), "Implementation" (`go_to.rs`, `TextRule::Folder`, `go_to_folder`, `complete_folder`,
`Arrival::GoneTo`, `FolderCompletions`, the keys, the dictionary, the limits); agent's call 4.

**Depends on:** plan 02 (the history and the recent folders: a landing of `GoneTo` is recorded as an `Opened` one is,
the recent folders are the field's suggestions). Plan 01 is in (the shown rows, `navigation.toml`, `navigation` in
`CORE_FEATURES`). Plans 03 and 04 may run side by side in worktrees of their own.

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The path and the dialog](./01-the-path-and-the-dialog.md) | ✅ approved | 01/01, 01/04, 02/01, 02/03 |
| 02 | [Completion](./02-completion.md) | ✅ approved | 04/01 |

Strictly in this order; each step is one commit.

## What holds in every step

- **Nothing is written.** Go to folder lists a folder, as any open does; a refused or missing path changes no panel.
- **The dialog never touches the disk.** `expand_path` and `TextRule::Folder` are pure; the disk is read only by the
  listing the answer begins and by the completion's worker, both off the lock.
- **Only the Mac's disks.** A path is taken only below a root of a disk zone (`ZoneTable::zone_at`): in a sandbox that
  is the sandbox's own folder, so a path outside it is refused in the dialog. A phone's storage is never a target.
- **No test reads the real home, `/Volumes` or a real disk**: the engine's tests run on `FakeFolderSource`, the
  sandbox's on its temporary tree.

## Conclusions

Built in two commits (`a35289d0`, `9cb8e20c`) and one fix (`1c9d66bd`), 2026-12-18. The user has not looked yet (08/03).

- **As designed**: the path's rules are pure and the disk is read by the answer's listing and the completion's worker
  alone. A linked panel does not follow a typed path.
- **Fixed by review**: a completion that came after its dialog closed put a refusal in the notice line; it says nothing
  now, and closing the question cancels it.
- **Fixed by the final review** (`9c974837`): a path typed in another case or through a link stayed as typed, so one
  folder had two paths and a volume's folder counted as the startup disk's. The disk is asked for the real path
  (`commander-real-path`) before the listing, and by the completion.
- **Fixed by the final review, in the UI** (`76100d0c`): Tab pressed before the folders came left the field; the field
  took the keys of an input method.
