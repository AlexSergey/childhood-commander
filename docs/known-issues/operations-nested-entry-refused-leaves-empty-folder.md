# A folder emptied by the destination's limits is still made

**Status:** open · **Updated:** 2026-12-10

## Symptom

A copy whose nested entry the destination refuses (for example `x:y.txt` to a FAT volume, whose names may not hold a
colon) reports the entry as refused and goes on, but the folder that would have held it is already made at the
destination, and stays empty.

## Cause

The copy makes each folder of the tree before it copies the entries inside, and the destination's limits are checked
per entry. A folder whose only entries are refused is therefore made and left empty. The behaviour is pinned by
`a_nested_entry_the_limits_refuse_leaves_its_folder_made_empty` in `crates/operations/tests/copy.rs`.

## What was tried

Nothing yet. Before plan 026 the folder was skipped only under the copy's own mask (a folder with no matching entry
was not made); the mask was removed with that copy option, and the case of a refusal by the limits never had its own
rule.

## Options left

- Make a folder lazily, when its first entry is copied, and remove the empty ones a refusal leaves.
- Check the limits of the whole subtree while planning, and refuse or skip a folder whose entries are all refused.
- Leave it: the empty folder is harmless and the refusal is reported in the result.
