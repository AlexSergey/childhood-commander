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

## Fixed

| Issue    | Part | Fixed by |
| -------- | ---- | -------- |
| None yet |      |          |
