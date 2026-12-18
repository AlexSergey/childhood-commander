# Known issues

A known issue is a defect we live with for now. Each one records the symptom, the cause, what was tried and why it
failed, and the options left, so that nobody repeats the work. A known issue is not deferred work
([`../deferred/`](../deferred/README.md)): deferred work is agreed and waits for its turn, a known issue has no agreed
fix yet.

## Format

One file per issue, named `<part>-<name>.md` (`core-`, `engine-`, `macos-`, `operations-`, `system-`, `store-`,
`modules-`, `app-`, `ui-`, `repo-`). Each opens with a status line and the date it was last updated:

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
| [A double click in the space breakdown may open another folder while it counts](./ui-breakdown-double-click-on-moving-lines.md) | ui | open | the lines move as they are counted; `dblclick` goes to the line under the second click |
| [Some goldens hold the length of the machine's temp path](./repo-goldens-hold-the-length-of-the-temp-path.md) | repo | open | the cursor's place in a destination is counted in the real path, its value written as `/sandbox` |
| [A dead share reached through the startup disk has no limit](./system-dead-share-through-the-startup-disk.md) | system | open | the 5 s, the refusals and the readers of an eject go by the zone, not the path: `/Volumes/SHARE`, a link or a mount point met by a walk is read without a limit; read in the code, not reproduced |
| [A run inside the system on a network disk that died cannot be cancelled](./operations-run-hangs-on-a-dead-network-disk.md) | operations | open | the token is heard between calls, never inside one; the window goes on; read in the code |
| [The size of a folder counts a volume mounted inside it](./engine-sizing-walks-into-mounted-volumes.md) | engine | open | the engine's walk does not look at the device; it only reads; the operations' walk stops at a mount point |
| [A lock that cannot be set back after a Replace stopped is not said](./operations-lock-not-set-back-is-silent.md) | operations | open | `relock` and the zones' `lock` of an old file aside do not answer; the file is whole where the report says |
| [A file `._x` alone on a FAT or exFAT disk is lost when `x` is made](./operations-lone-sidecar-is-lost-on-fat-and-exfat.md) | operations | parked | macOS removes it or takes it for the marks of `x`, as with Finder; the user's decision 13 of plan 022 |
| [The agent's socket may be removed by macOS's cleaning of the temporary folder](./app-agent-socket-removed-by-the-temp-cleaning.md) | app | open | a socket unused for days is removed while the switch is on: no agent connects; turn the switch off and on |
| [An engine test of a folder a run changed while it was opened failed once under load](./engine-run-changed-folder-test-flaked-under-load.md) | engine | open | `a_folder_that_a_run_changed_while_it_was_opened_is_read_from_its_start` failed once under parallel load; watch |

## Fixed

| Issue    | Part | Fixed by |
| -------- | ---- | -------- |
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
