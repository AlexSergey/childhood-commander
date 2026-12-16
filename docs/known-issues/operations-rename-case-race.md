# A change of case may replace an item put at the new name in the instant before the rename

**Status:** parked · **Updated:** 2026-12-16

## Symptom

A rename that only changes the case of a name (`a.txt` to `A.txt`) checks that the new name is the item itself, then
renames with a plain `renameat`. On a case-sensitive volume, if another item is put at the new name between the check
and the rename, that item is replaced without a question.

## Cause

`rename_case` (`crates/operations/src/deletion.rs`) cannot use the exclusive rename: on a case-insensitive volume the
new name is the item itself, so `RENAME_EXCL` always refuses. It checks the device and inode at the new name right
before the rename instead, which leaves a window between the check and the act. Reaching it needs a case-sensitive
volume, a hard link of the item under the other case, and another process writing that name in that instant.

On a disk that answers the change done and keeps the old case, the item goes by a hidden name of ours
(`deletion/by_case.rs`), each step exclusive. Between the read-back and the first step another program's item put at
the old name would be the one renamed, to the new case: visible, never replaced or lost.

## What was tried

The identity check right before the rename (anything else at the new name is `Exists`, asked again in the name
question). The window that is left is a few system calls wide.

## Options left

- Rename in two steps through a free temporary name, both with `RENAME_EXCL`: the item is never at risk, and a name
  taken meanwhile fails the second step and is asked about.
- Use `RENAME_SWAP` and check what came back, swapping back when it is not the item itself.
