# 010/02 — History and places

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, operations, modules,
control, testing, sandbox, e2e, app, ui

Getting back to a folder becomes quick: each panel goes back and forward along the folders it came through, the disk's
root and the Mac's standard folders (Home, Desktop, Documents, Downloads, Applications) open by one command each, and
the folders of both panels are remembered as the recent folders, which Clear history forgets. A folder found gone is
skipped and forgotten, never shown as if it were there. The design: [`../00-design.md`](../00-design.md), "Behaviour"
(History), "Implementation" ("History", "Places", "Commands", "The engine" — `go_back`, `go_forward`, `open_place`,
`clear_history`, the new arrivals, State —, "The keys", "Dictionary keys", "Limits", "Test doubles and fixtures");
decisions 5 and 6; agent's calls 5, 10 and 14.

**Depends on:** 01 (its four steps): `NavigationState` and `Panel.all` as 01/01 makes them, `navigation.toml` and the
`navigation` feature as 01/04 makes them.

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [Back and forward](./01-back-and-forward.md) | ✅ approved | 01/01, 01/02, 01/04 |
| 02 | [The root and the Mac's folders](./02-the-root-and-the-macs-folders.md) | ✅ approved | 02/01 |
| 03 | [Recent folders](./03-recent-folders.md) | ✅ approved | 02/01, 02/02 |

Strictly in this order; one commit each.

## What holds in every step

- **History moves only by the user's command.** A folder is written to a panel's history when the panel lands in
  another folder by a command of the user's (open, up, a place, later a pick, Go to folder, a linked open); never by a
  re-read, a run's refresh, a zone that answers again or a zone that went (`Arrival::Refreshed`, `AnswersAgain`,
  `AnswersAsked`, `AskedAgain`, `ZoneGone`). Back and forward move along it and never write it.
- **Nothing reads the disk to decide.** A folder of the history is known gone only when its listing says so
  (`NotFound`, `NotAFolder`, `Gone`) or its zone is not listed; the listing runs on its thread as every open does.
- **Nothing is kept yet**: the history and the recent folders live in memory; plan 06 keeps them in `session.json`.
- **A command is a core command** (`KeyCommand`, a row of `core_commands()`, its keys in both presets) dispatched by
  `use-keymap.ts` and played by the agent's `core_call`; a step that adds one does all of it: core, engine, app,
  bindings, the UI's `ipc` and dispatch, the replay's `effective`, the shell's accelerator table, the goldens (rulings
  C2, C4).
- **Nothing here writes a file.** No text but the dictionary's. Tests: no sleep, no wall clock, no real home, no real
  disk, no `/Applications`; negatives first.

## Conclusions

Built in three commits (`477af6ae`, `89ee44eb`, `db4f7d12`) and four fixes (`12f87687`, `f37f0a73`, `466f9da7`,
`4e9523fd`), 2026-12-18. The user has not looked yet (08/03).

- **A press that is replaced was the hard part**: three rounds of review found folders lost when another open came while
  a Back was pending. Undoing the presses one by one was wrong each time; the history is now copied whole at the first
  press and put back whole.
- **Left**: [two quick Backs over a gone folder go back one too
  few](../../../known-issues/engine-second-back-over-a-gone-folder-lands-short.md), [a network volume's last listing
  writes no history](../../../known-issues/engine-last-listing-writes-no-history.md), and [the agent's player may end a
  listing's wait too early](../../../known-issues/control-player-may-end-before-a-panel-lists.md).
- **By the final review**: Clear history closes an open list of it (`e6a3b5c5`). Written down: [the folders of a volume
  that is away](../../../known-issues/engine-history-of-a-volume-ends-with-its-absence.md) and [an open in a panel
  without rows](../../../known-issues/engine-open-in-a-panel-without-rows-is-no-arrival.md).
