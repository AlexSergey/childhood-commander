# Known issues

A known issue is a defect we live with for now. Each one records the symptom, the cause, what was tried and why it
failed, and the options left, so that nobody repeats the work. A known issue is not deferred work
([`../deferred/`](../deferred/README.md)): deferred work is agreed and waits for its turn, a known issue has no agreed
fix yet.

## Format

One file per issue, named `<part>-<name>.md` (`core-`, `engine-`, `macos-`, `system-`, `store-`, `modules-`, `app-`,
`ui-`, `repo-`). Each opens with a status line and the date it was last updated:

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
| [A name that is not valid UTF-8 gets a lossy name and a wrong path](./system-non-utf8-names.md) | system | open   | the entry's path is built from a lossy name; fix before plan 005 |
| [The free space may be less than the available space macOS shows](./system-free-space-purgeable.md) | system | open | `statfs` does not count the space macOS can purge |
| [A slow volume can delay every panel's listing](./engine-zones-list-delays-listings.md) | engine | open | each ready listing waits for `Zones::list()`, which reads every volume's space under one lock |
| [The volumes watcher holds the engine while it refreshes the zones](./system-watcher-holds-the-engine.md) | system | parked | unreachable today; the fix is a channel an engine worker drains |
| [Two quick Backspaces while an open is pending go up only one level](./engine-quick-backspaces-go-up-one-level.md) | engine | open | `open_parent` counts from the folder on screen, not the one being opened |
| [After `⌘,` and `Escape` the focus goes to the page, not the panel](./ui-focus-after-settings-goes-to-body.md) | ui | open | the panels hold no focusable list; the keys work at once |
| [A click on an action bar button leaves no focus to give back in WebKit](./ui-action-bar-click-gives-no-focus.md) | ui | open | WebKit does not focus a clicked button; a dialog gives the focus to the body |

## Fixed

| Issue    | Part | Fixed by |
| -------- | ---- | -------- |
| None yet |      |          |
