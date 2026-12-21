# 010/05 — Pickers

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, system, testing,
modules, control, sandbox, e2e, app, ui, docs

One overlay of the core lists the panel's history, the recent folders of both panels and the places (the zones and
the Mac's standard folders); typing filters it, a letter picks a place, ⌘ with a letter or ⌘Enter picks for the other
panel. A folder that a look finds gone is shown as such, never removed. The picker is drawn by each theme's kit, and an
agent reads and picks it as the user does. The design: [`../00-design.md`](../00-design.md), "Pickers" (`picker.rs`),
`FolderSource::is_folder`, "The look", `Engine::picker`, the `show-*` commands, the keys, "The agent" (`pick`), "The UI"
(`Picker`, `use-picker.ts`); agent's calls 11 and 12.

**Depends on:** plan 02 (`History`, the recent folders, `Place`, `place_of`), and 04/01 (`field_folder`, the way a
folder is written). The favourites picker is plan 07's
(07/04): this plan makes the picker's whole wire form, the favourites' list in it stays empty until 07/04 fills it, and
`show-favourites` is 07/04's command.

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The picker in the core](./01-the-picker-in-the-core.md) | ✅ approved | 01/01, 02/01, 02/02, 02/03, 04/01 |
| 02 | [The picker on screen](./02-the-picker-on-screen.md) | ✅ approved | 05/01 |
| 03 | [Picked by an agent](./03-picked-by-an-agent.md) | ✅ approved | 05/01, 01/04, 02/01 |

Strictly in this order; each step is one commit. Between 01 and 02 the keys open a picker the window does not draw yet:
02 follows at once.

## What holds in every step

- **Nothing is written, nothing is removed.** A picker reads the history, the recent folders, the zones and the places;
  a folder found gone is marked `missing`, never forgotten by the picker.
- **No look on a phone or a network volume**: `is_folder` keeps its default ("cannot tell") there, so such an item stays
  as it is; on the Mac's own disks a look is one `symlink_metadata`, on a worker, never under the lock.
- **What is listed, its order, its letters and its filter are the core's**: the UI draws the view and sends the keys.
- **No test reads the real home, `/Applications`, `/Volumes` or a real disk**: `FakeFolderSource` answers `is_folder`
  from its tree; `EngineConfig.applications` is a fixture folder.

## Conclusions

Built in three commits (`ba5a2e60`, `05c58a8f`, `597d7e2e`) and three fixes (`1f8bb7a2`, `1bc8f608`, `61abecb7`),
2026-12-18. The user has not looked yet (08/03).

- **Fixed by review**: a place is found by the name it shows, not by its folder's name on the disk, and is marked when
  its folder is shown; two keys typed before the core answered the first lost one, so the text on its way is kept beside
  the core's.
- **Decided**: an agent's pick with no list open is asked of the engine all the same, for the item 0 that nothing holds,
  so its refusal is the engine's ([hacks](../../../hacks/README.md)).
- **As it is**: the places are not looked at when the list opens, so a missing Desktop shows only when it is picked; a
  history or recent item whose disk comes back is not looked at again while the list is open; the names the places are
  filtered by stay in the old language while the list is open.
- **Fixed by the final review** (`c5541cca`): `pick` could not tell two items of one name apart; it takes the detail
  too.
- **Fixed by the final review, in the UI** (`28bfdb7a`): a file command's key the list does not use (`⌘⌫`, `F5` to `F8`)
  went to the native menu and ran on the entries the list covers; `⌘Q` only filtered; closing took the focus back from
  what had it since. Then (`c11a4315`): `⌘⌫` and `↓` before the core answered put the highlight on the first row.
