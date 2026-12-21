# 010/03 — Both panels

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control,
sandbox, e2e, app, ui

The two panels work together: they swap their folders, one shows the other's folder, the folder under the cursor opens
in the other panel, and linked navigation walks both into and out of folders of the same name until the other has no
such folder. The design: [`../00-design.md`](../00-design.md), "Goals" 5, "Behaviour" (Linked navigation),
"Implementation" ("Commands", "Events and the snapshot" — `LinkedChanged`, `Snapshot.linked` —, "The engine" —
`swap_panels`, `mirror_panel`, `open_in_other`, `toggle_linked`, Linked —, "The agent", "The keys"); agent's calls 10
and 16.

**Depends on:** 02 (its three steps): the arrivals' history, `End::Arrived`, the places (`open_place(Root)`).

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [Swap, mirror, open in the other](./01-swap-mirror-open-in-the-other.md) | ✅ approved | 02/01, 02/03 |
| 02 | [Linked navigation](./02-linked-navigation.md) | ✅ approved | 01/01, 02/01, 02/02, 03/01 |

Strictly in this order; one commit each. 03 may run beside 04 in a worktree of its own (design, "In parallel").

## What holds in every step

- **A panel's folder changes only by a listing** (`start_listing`): a swap is two listings, never an exchange of the
  `Panel`s, whose listings, sizings, sorts and ids belong to their side. Each lands as `Arrival::Opened` (or `Up`,
  `Linked`), so it is history and clears the quick filter as any open does.
- **The other panel is never read on the disk to decide**: linked navigation looks for the folder in the other
  panel's listing (`Panel.all`), never on the disk.
- **A command is a core command** with keys in both presets, dispatched by `use-keymap.ts`, played by the agent's
  `core_call`; a step that adds one does all of it (rulings C2, C4).
- **Nothing here writes a file**; linked navigation is off at every start and never kept (agent's call 16). No text but
  the dictionary's. Tests: no sleep, no wall clock, no real disk; negatives first.

## Conclusions

Built in two commits (`1615b694`, `af8ece21`) and two fixes (`5141e388`, `6afe035d`), 2026-12-18. The user has not
looked yet (08/03).

- **Both folders are prepared under one lock**, then listed, the left first; the opens go through the one
  `prepare_listing`, so history and its restoring needed nothing new.
- **Decided by review**: while the other panel is still going to another folder its rows are not of that folder, so the
  link follows into it blind and turns itself off when nothing is there; looking in the old rows could open the wrong
  folder.
- **Accepted**: a followed folder that may not be read leaves the panels apart and still linked, two levels at most in
  quick opens; a panel on its first listing turns the link off.
