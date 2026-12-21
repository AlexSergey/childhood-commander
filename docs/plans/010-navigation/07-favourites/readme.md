# 010/07 — Favourites

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, store, system,
macos, operations, modules, control, testing, e2e, app, ui, docs

The user's favourite folders: a list kept in `favourites.json`, drawn as tabs after the zones in each panel's tab row
and as the favourites picker, named in a small dialog, grouped one level deep, and carried along when the app renames,
moves or deletes their folder. A volume is told by its UUID, so a favourite on one stick is never taken for a folder of
another stick of the same name. The design: [`../00-design.md`](../00-design.md), "Favourites as tabs", "A favourite
follows its folder", "Favourites" (`favourites.rs`), "The store" (`favourites.json`), "The agent", "The UI"; decisions
1, 8, 9, 10, 14 and 15; agent's calls 6, 7, 9, 12, 13 and 18.

**Depends on:** 06 (`KeptFolder`, `NavigationStore`, `FileNavigationStore`, `MemoryNavigation`, `kept_of`,
`location_of`), 05 (the picker, `FolderSource::is_folder`, `PickTarget`), 02 (history, the Go menu's groups).

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [A volume's identity](./01-a-volumes-identity.md) | ✅ approved | 06/01, 06/02 |
| 02 | [The list and its file](./02-the-list-and-its-file.md) | ✅ approved | 06/01, 07/01 |
| 03 | [The tabs](./03-the-tabs.md) | ✅ approved | 07/01, 07/02, 06/02, 05/01 |
| 04 | [The favourites picker](./04-the-favourites-picker.md) | ✅ approved | 07/02, 07/03, 05/01, 05/02, 05/03 |
| 05 | [A favourite follows its folder](./05-a-favourite-follows-its-folder.md) | ✅ approved | 07/01, 07/02, 07/03, 05/01 |

Strictly in this order; one commit each. The design's note that 07/01 could run beside 05 holds for its macOS half
alone (gap 07-1): as written here 07/01 extends 06's `kept_of` and `location_of`, so it comes after 06.

## What holds in every step

- **Editing favourites changes only `favourites.json`** (ruling C3): removing a favourite asks nothing and touches no
  folder. The file is written atomically by the store, one save at a time; a broken file is kept aside before the next
  save, never written over; a newer one is never written and the list is read-only.
- **A favourite is removed by the app only when its folder is surely gone**: deleted by the app's own operation, or not
  there on its own mounted volume (told by the UUID, else by the mount point). A volume that is not mounted keeps its
  favourites, greyed. A look that fails keeps the favourite.
- **An agent never edits favourites** (ruling C4, agent's call 18): `add-favourite` and `add-favourite-both` are not
  exposed, and an agent may only cancel the favourite's name dialog. It reads the tabs and the picker, and opens a
  favourite as the user's click does.
- **DiskArbitration stays behind the `Disks` port** (ruling C5): the UUID is read in `commander-macos`'s `ffi` module
  alone, by safe calls of the bindings; every test runs on `FakeDisks`, `FakeZones` and `MemoryNavigation`.
- **No path is logged** in the debug journal (ruling C6).

## Conclusions

Built in five commits (`1de64538`, `35a0b335`, `dc1f5081`, `0d460b9a`, `20939cee`) and six fixes (`bc132865`,
`4e45d0dc`, `81c06b05`, `1cd79c26`, `7ec28861`, `167be60d`), 2026-12-18 to 20; two more came with the cases of 08/01
(`a99112f4`, `0b33dac9`). The user has not looked yet (08/03).

- **The race at launch is accepted** (the controller, 2026-12-18): the start reads the zones once, and a volume's UUID
  usually comes in later. A panel left on a stick is therefore found by its mount point: a stick mounted elsewhere this
  time opens the home folder, and another stick of the same name at the same place is taken for it. Showing a folder
  there does no harm, and no favourite is removed by it: a removal asks for the same UUID. To be looked at with a real
  stick in 08/03. A way to close it: look at a restored panel again when its zone's UUID comes in, as the favourites
  are.
- **What the follow carries** is read from the operation's report. A move answered Keep both first carried the favourite
  onto the item already there, then carried nothing of the whole run; the report now names each item kept beside another
  (`OperationReport.kept_both`), and those alone are left.
- **Nothing is removed while an operation runs** or its follow is not saved: beyond the design, and safer, as the folder
  found gone may be the one just moved.
- **Fixed by review**: a favourite's refusal is found as its folder is; `+` has a column of its own, so a crowded row
  never hides it; a row of the picker can be dragged in WebKit; the edit chords of the picker are edits always, so a
  favourite lettered `r` opens in the other panel by `⌘Enter`, not `⌘R`.
- **Left**: [a favourite not carried by a conflict's
  answer](../../../known-issues/engine-favourite-not-carried-by-a-conflicts-answer.md), [one of a gone folder that may
  stay](../../../known-issues/engine-favourite-of-a-gone-folder-may-stay.md), [nine broken files kept
  aside](../../../known-issues/store-nine-broken-files-kept-aside-stop-the-saves.md).
- **Fixed by the final review** (`477521a2`): a place without a UUID touched the favourites of a volume that has one; a
  folder moved inside a merge that did not finish, and what was moved before a quit, lost its favourite; a look that met
  an unmount removed those of the volume.
- **Fixed by the final review, in the UI** (`28bfdb7a`, `a15148b4`): `⌘⌫` held removed the whole list; a crowded row cut
  the names to two letters and the last eject button away. The names stay whole and the tabs scroll now, the free space
  and `+` stay in sight. The one row is decision 9 (the user, 2026-12-08); favourites on a line of their own stay
  possible.
