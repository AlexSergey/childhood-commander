# A favourite is not carried by a move answered Keep both or Rename the existing

**Status:** open · **Updated:** 2026-12-21

## Symptom

A folder with a favourite is moved, something of its name is at the destination, and the user answers Keep both: the
folder lies there under a free name (`x (2)`), but its favourite still names the old place. Its tab and its item in the
lists still look available, and an open of it fails with "The folder does not exist.". The next look (at the start, or
when its volume comes) removes it with the notice that names it. The other items of the same move are carried.

After Rename the existing, the moved folder's favourite is carried, but one on the folder that was already there still
names its old path, which is now the folder just moved: it opens another folder than the one the user chose. When a file
was moved onto a folder that is a favourite, the favourite names that file: it does nothing, and stays.

Two rarer cases are not carried either. A favourite whose name dialog was open while its folder was moved: the dialog
holds the place from when it was opened, and the next look removes it. And one kept without its volume's UUID, added
before macOS told it: it is found by the mount point alone, and once the UUID is known no move carries it and no look
removes it.

## Cause

The favourites follow the operation's report. It names the sources done, and for a Keep both the sources kept beside
another (`OperationReport.kept_both`), but not the free name, nor what the existing item was renamed to. `followed`
(`crates/engine/src/navigation/favourites.rs`) therefore leaves a favourite at or below such a source alone, as the path
it could work out is the other item's. "Available" says that the zone is mounted, not that the folder is there: the disk
is read by the look alone.

## What was tried

At first the favourite was carried to the destination's path, which is the item that was already there: a silent change
to another folder. Then nothing of a run with a Keep both was carried, and the favourites of the items moved cleanly
were lost. The source of each item kept beside is now named, and those alone are left (plan
[010](../plans/010-navigation/00-design.md), step 07/05). The design accepts the rest ("Risks"). The sandbox case "a
move answered Keep both carries only the favourite of the item moved cleanly" holds it.

## Options left

- The way round today: remove the favourite and add the folder again.
- The report names what each item kept beside, and each existing item renamed, is called in the end; `followed` then
  carries both.
