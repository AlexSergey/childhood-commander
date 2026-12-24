# Known issues

A known issue is a defect we live with for now. Each one records the symptom, the cause, what was tried and why it
failed, and the options left, so that nobody repeats the work. A known issue is not deferred work
([`../deferred/`](../deferred/README.md)): deferred work is agreed and waits for its turn, a known issue has no agreed
fix yet.

## Format

One file per issue, named `<part>-<name>.md` (`core-`, `engine-`, `macos-`, `operations-`, `system-`, `store-`,
`modules-`, `control-`, `app-`, `ui-`, `repo-`). Each opens with a status line and the date it was last updated:

```markdown
# <Issue>

**Status:** open | parked | fixed (<link to the change>) · **Updated:** YYYY-MM-DD

## Symptom

## Cause

## What was tried

## Options left
```

When an issue is fixed, its file takes the status `fixed` with a link to the change and moves to `fixed/`; its row
moves to the table of fixed issues below. Links to it are updated in the same change.

## Open

| Issue                                                                                  | Part   | Status | What                                                                    |
| -------------------------------------------------------------------------------------- | ------ | ------ | ----------------------------------------------------------------------- |
| [After `⌘,` and `Escape` the focus goes to the page, not the panel](./ui-focus-after-settings-goes-to-body.md) | ui | open | the panels hold no focusable list; the keys work at once |
| [A click on an action bar button leaves no focus to give back in WebKit](./ui-action-bar-click-gives-no-focus.md) | ui | open | WebKit does not focus a clicked button; a dialog gives the focus to the body |
| [Two incoming names that differ only in Unicode normalisation are not found as a case clash](./core-case-clash-without-normalisation.md) | core | open | `case_clashes` lowercases without NFC/NFD; the exclusive rename fails the second item, never replaces |
| [The sandbox's program guard and the program's start leave a window](./operations-program-guard-race.md) | operations | parked | `std::process` reopens the checked paths; closing it needs `fexecve` in `ffi`, for a debug-only guard |
| [A change of case may replace an item put at the new name in the instant before the rename](./operations-rename-case-race.md) | operations | parked | `rename_case` checks the identity, then `renameat`; needs a case-sensitive volume, a hard link and a race |
| [On the real disk, paths under `/tmp`, `/var` and `/etc` are refused](./operations-real-disk-refuses-system-links.md) | operations | parked | the reach walks from `/` and those are links into `/private`; safe, release builds only |
| [A folder emptied by the destination's limits is still made](./operations-nested-entry-refused-leaves-empty-folder.md) | operations | open | a copy whose nested entry the limits refuse (`x:y.txt` to FAT) leaves that entry's folder made and empty |
| [Nothing may be copied to a network disk](./operations-nothing-is-copied-to-network-disks.md) | operations | open | the ways round the missing renames follow an `ENOTSUP` alone; what a share answers is not measured; loses nothing |
| [A disk of an unknown kind may hang in the kernel after a refused swap](./operations-unknown-disk-may-hang-after-a-refused-swap.md) | operations | parked | every disk but FAT, exFAT and HFS+ is asked for the swap; FAT hangs on the next one; the user's accepted risk |
| [Copying the ACL carries the quarantine mark too](./macos-acl-copy-carries-quarantine.md) | macos | open | `fcopyfile` copies the mark whatever its flags; the app always keeps the mark, so nothing is lost or misreported |
| [A HEIF of several pictures may show its primary one smaller than it is](./macos-heif-picture-no-longer-than-the-first.md) | macos | open | `ImageIO` keeps a reduced picture within the longer side of frame 0; the viewer says the real size |
| [A double click in the space breakdown may open another folder while it counts](./ui-breakdown-double-click-on-moving-lines.md) | ui | open | the lines move as they are counted; `dblclick` goes to the line under the second click |
| [A right-to-left line wider than the viewer begins out of sight when lines are not wrapped](./ui-long-right-to-left-line-not-wrapped.md) | ui | open | the rows scroll to the right from their numbers, and such a line grows to the left |
| [Some goldens hold the length of the machine's temp path](./repo-goldens-hold-the-length-of-the-temp-path.md) | repo | open | the cursor's place in a destination is counted in the real path, its value written as `/sandbox` |
| [A dead share reached through the startup disk has no limit](./system-dead-share-through-the-startup-disk.md) | system | open | the 5 s, the refusals and the readers of an eject go by the zone, not the path: `/Volumes/SHARE`, a link or a mount point met by a walk is read without a limit; read in the code, not reproduced |
| [A run inside the system on a network disk that died cannot be cancelled](./operations-run-hangs-on-a-dead-network-disk.md) | operations | open | the token is heard between calls, never inside one; the window goes on; read in the code |
| [A lock that cannot be set back after a Replace stopped is not said](./operations-lock-not-set-back-is-silent.md) | operations | open | `relock` and the zones' `lock` of an old file aside do not answer; the file is whole where the report says |
| [A file `._x` alone on a FAT or exFAT disk is lost when `x` is made](./operations-lone-sidecar-is-lost-on-fat-and-exfat.md) | operations | parked | macOS removes it or takes it for the marks of `x`, as with Finder; the user's decision 13 of plan 022 |
| [The agent's socket may be removed by macOS's cleaning of the temporary folder](./app-agent-socket-removed-by-the-temp-cleaning.md) | app | open | a socket unused for days is removed while the switch is on: no agent connects; turn the switch off and on |
| [An engine test of an eject under an open question ran out of its time once](./engine-run-changed-folder-test-flaked-under-load.md) | engine | open | once in many runs under load; its three siblings that counted listings are fixed; watch |
| [A favourite is not carried by a move answered Keep both or Rename the existing](./engine-favourite-not-carried-by-a-conflicts-answer.md) | engine | open | the kept-both folder's favourite looks available and fails with "not found" until the next look removes it; the report does not say the new name |
| [A favourite of a folder that is gone may stay until the next start](./engine-favourite-of-a-gone-folder-may-stay.md) | engine | open | the look removes nothing while an operation runs, nor on a zone that comes not ready, and is not made again |
| [After nine broken files kept aside, the next broken one stops the saves](./store-nine-broken-files-kept-aside-stop-the-saves.md) | store | open | no name is free, so nothing is written over: the session fails quietly, the favourites with a refusal |
| [Two quick Backs over a folder that is gone go back one folder too few](./engine-second-back-over-a-gone-folder-lands-short.md) | engine | open | the skip counts from the folder shown; nothing is lost, one more press goes there |
| [A network volume shown from its last listing is not in the history](./engine-last-listing-writes-no-history.md) | engine | open | `show_last` moves the panel without an arrival, so Back does not return to the folder left |
| [An open in a panel without rows is not an arrival](./engine-open-in-a-panel-without-rows-is-no-arrival.md) | engine | open | after a start in a folder that may not be read, a wrong Go to folder path fails the panel, and the first open is in no history |
| [A volume's folders leave the history when it is away](./engine-history-of-a-volume-ends-with-its-absence.md) | engine | open | one start without a stick, or an eject and a plug-in, drops its folders from back, forward and recent |
| [Go to folder: a corrected text may count from another folder, a link to a file may get no cursor](./engine-go-to-folder-two-rare-misses.md) | engine | open | a mistyped relative path while a folder is opening; a link to a file typed in another case |
| [An agent's command that lists a panel may be told done before the panel is listed](./control-player-may-end-before-a-panel-lists.md) | control | open | when another thread sends the events at that instant and the listing has ended; not seen |
| [Page Up may pass over a few rows in a view higher than its window](./ui-page-up-passes-over-rows-in-a-high-view.md) | ui | open | long and short rows mixed, the wrap off, a view over about 1 150 px: up to 8 rows a press were never on screen |
| [A page or a drawing that is dear to draw stops the window while it is shown](./ui-dear-drawing-stops-the-window.md) | ui | open | copies and most markers are counted; a marker on many points, a page's own sheet, selectors and filters are not: some KB gave no answer in 10 s |
| [An Enter held after it closed an outcome opens the folder under the cursor](./ui-held-enter-goes-on-from-the-outcome.md) | ui | open | the outcome dialog does not take its key as a question does; read in the code |
| [A press at the start of a right-to-left line may fall after its first spaces](./ui-press-before-a-tab-in-a-right-to-left-line.md) | ui | open | WebKit's own answer for one to three spaces and a tab |
| [A volume mounted below the shown file's folder is read as a part of that folder's disk](./engine-viewer-reads-another-volume-as-the-roots.md) | engine | open | an eject of that volume does not wait for the read and may be told that it is in use |
| [A viewer that hangs may use up the time a quit has for the phones and the disks](./app-quit-shares-its-five-seconds.md) | app | open | one limit of 5 s for all; the phone is left without a goodbye |

## Fixed

| Issue    | Part | Fixed by |
| -------- | ---- | -------- |
| [The size of a folder counts a volume mounted inside it](./fixed/engine-sizing-walks-into-mounted-volumes.md) | engine | a fix outside any plan, 2026-12-18: the engine's walk counts a folder on another volume as itself |
| [Two quick Backspaces while an open is pending go up only one level](./fixed/engine-quick-backspaces-go-up-one-level.md) | engine | a fix outside any plan, 2026-12-18: `open_parent` goes up from the folder being opened |
| [A walk goes on into a volume mounted inside a folder](./fixed/operations-walk-crosses-mount-points.md) | operations | [plan 022, step 04/05](../plans/022-volumes/04-files-on-other-disks/05-never-into-another-disk.md) |
| [The free space may be less than the available space macOS shows](./fixed/system-free-space-purgeable.md) | system | [plan 022, step 02/03](../plans/022-volumes/02-volumes-as-zones/03-the-space.md) |
| [A name that is not valid UTF-8 gets a lossy name and a wrong path](./fixed/system-non-utf8-names.md) | system | [plan 005, step 01/02](../plans/005-first-operations/01-contracts/02-exact-names.md) |
| [A stored list that fails its check is lost on any other settings write](./fixed/engine-bad-structured-list-lost-on-save.md) | engine | [plan 021, final review](../plans/021-commands/00-design.md) |
| [A reach refused after a Replace swap leaves the old item hidden with no report line](./fixed/operations-replace-refused-leaves-hidden-old.md) | operations | the second fix right after plan 023 ([deletion safety](../restrictions/deletion-safety.md)) |
| [Folder watches answer slowly when many are asked at once, and the app's start waits for one](./fixed/system-folder-watches-answer-slowly.md) | system | [plan 022, step 02/01](../plans/022-volumes/02-volumes-as-zones/01-the-list.md): no folder is watched |
| [The volumes watcher holds the engine while it refreshes the zones](./fixed/system-watcher-holds-the-engine.md) | system | [plan 022, step 03/01](../plans/022-volumes/03-slow-volumes/01-the-zones-worker.md) |
| [A slow volume can delay the news of every zone](./fixed/engine-zones-list-delays-listings.md) | engine | [plan 022, step 03/02](../plans/022-volumes/03-slow-volumes/02-the-space-beside-it.md) |
| [An open that fails during the refresh after a run leaves the panel with its old rows](./fixed/engine-failed-open-loses-the-refresh-after-a-run.md) | engine | right after [plan 022, step 03/04](../plans/022-volumes/03-slow-volumes/04-the-last-listing.md) |
