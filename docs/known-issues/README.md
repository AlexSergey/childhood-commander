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
| [The free space may be less than the available space macOS shows](./system-free-space-purgeable.md) | system | open | `statfs` does not count the space macOS can purge |
| [A slow volume can delay every panel's listing](./engine-zones-list-delays-listings.md) | engine | open | each ready listing waits for `Zones::list()`, which reads every volume's space under one lock |
| [The volumes watcher holds the engine while it refreshes the zones](./system-watcher-holds-the-engine.md) | system | parked | unreachable today; the fix is a channel an engine worker drains |
| [Folder watches answer slowly when many are asked at once, and the app's start waits for one](./system-folder-watches-answer-slowly.md) | system | open | `Engine::new` waits for the system's file events service; seen in tests, not measured in the app |
| [Two quick Backspaces while an open is pending go up only one level](./engine-quick-backspaces-go-up-one-level.md) | engine | open | `open_parent` counts from the folder on screen, not the one being opened |
| [An open that fails during the refresh after a run leaves the panel with its old rows](./engine-failed-open-loses-the-refresh-after-a-run.md) | engine | open | the open cancels the refresh under way, and none is put off; read in the code, not reproduced |
| [After `⌘,` and `Escape` the focus goes to the page, not the panel](./ui-focus-after-settings-goes-to-body.md) | ui | open | the panels hold no focusable list; the keys work at once |
| [A click on an action bar button leaves no focus to give back in WebKit](./ui-action-bar-click-gives-no-focus.md) | ui | open | WebKit does not focus a clicked button; a dialog gives the focus to the body |
| [Two incoming names that differ only in Unicode normalisation are not found as a case clash](./core-case-clash-without-normalisation.md) | core | open | `case_clashes` lowercases without NFC/NFD; the exclusive rename fails the second item, never replaces |
| [The sandbox's program guard and the program's start leave a window](./operations-program-guard-race.md) | operations | parked | `std::process` reopens the checked paths; closing it needs `fexecve` in `ffi`, for a debug-only guard |
| [A walk goes on into a volume mounted inside a folder](./operations-walk-crosses-mount-points.md) | operations | parked | the walk does not compare devices; a delete or a move of the folder reaches the mounted volume's files |
| [A change of case may replace an item put at the new name in the instant before the rename](./operations-rename-case-race.md) | operations | parked | `rename_case` checks the identity, then `renameat`; needs a case-sensitive volume, a hard link and a race |
| [On the real disk, paths under `/tmp`, `/var` and `/etc` are refused](./operations-real-disk-refuses-system-links.md) | operations | parked | the reach walks from `/` and those are links into `/private`; safe, release builds only |
| [A folder emptied by the destination's limits is still made](./operations-nested-entry-refused-leaves-empty-folder.md) | operations | open | a copy whose nested entry the limits refuse (`x:y.txt` to FAT) leaves that entry's folder made and empty |
| [A reach refused after a Replace swap leaves the old item hidden with no report line](./operations-replace-refused-leaves-hidden-old.md) | operations | open | `put_away_old`'s line is lost with the report of a `Refused` end; needs the reach to change mid-run |
| [An existing item renamed in a run can be replaced by a later "Replace for all" of that run](./operations-replace-for-all-reaches-a-renamed-item.md) | operations | open | the disk's executor remembers what it placed, not what it gave another name; the executor of the zones does; to be fixed right after plan 023 |
| [Nothing can be copied to FAT, exFAT or SMB volumes](./operations-nothing-is-copied-to-fat-exfat-smb.md) | operations | open | no way round the exclusive rename and the swap; expected from the code, loses nothing; plan 022 is to solve it |
| [The old file goes before its copy is on the disk for good](./operations-old-file-goes-before-the-copy-is-synced.md) | operations | open | without the verify a move to another volume and a Replace check the size alone; to be fixed right after plan 023 |
| [Copying the ACL carries the quarantine mark too](./macos-acl-copy-carries-quarantine.md) | macos | open | `fcopyfile` copies the mark whatever its flags; the app always keeps the mark, so nothing is lost or misreported |
| [A double click in the space breakdown may open another folder while it counts](./ui-breakdown-double-click-on-moving-lines.md) | ui | open | the lines move as they are counted; `dblclick` goes to the line under the second click |
| [Some goldens hold the length of the machine's temp path](./repo-goldens-hold-the-length-of-the-temp-path.md) | repo | open | the cursor's place in a destination is counted in the real path, its value written as `/sandbox` |

## Fixed

| Issue    | Part | Fixed by |
| -------- | ---- | -------- |
| [A name that is not valid UTF-8 gets a lossy name and a wrong path](./fixed/system-non-utf8-names.md) | system | [plan 005, step 01/02](../plans/005-first-operations/01-contracts/02-exact-names.md) |
| [A stored list that fails its check is lost on any other settings write](./fixed/engine-bad-structured-list-lost-on-save.md) | engine | [plan 021, final review](../plans/021-commands/00-design.md) |
