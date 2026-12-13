# A reach refused after a Replace swap leaves the old item hidden with no report line

**Status:** open · **Updated:** 2026-12-13

## Symptom

A Replace (a copy's, a move's, or a saved list's written over an existing file) swaps the new item into place; the old
item, now at the temporary name (`.<name>.ccpart-…`), is then removed through the deletion point. When the reach
refuses that temporary path at this moment, the run ends `Refused` and the old item stays hidden at the temporary name.
The line that says where it was kept is written, but the user never sees it: the refused run shows its reason alone.
The old files of a copy wait for their new ones to be on the disk, so this may reach all of one group (at most 128).

## Cause

`put_away_old` (`crates/operations/src/executor/copy/file.rs`) admits the hidden old item before removing it. On a
refusal it writes the `core.report.kept.replaced` line into the run's report and hands the refusal back. The callers
end the run with `OperationError::Refused { reason }`, which carries no report: the copy (`settle`,
`executor/copy/settle.rs`, and `act`, `executor/copy.rs`), the move (`ended` in `executor/transfer.rs`) and the write of a text
file (`ended` in `executor/write.rs`, after the swap). So the line is lost with the report.

The refusal needs the reach to change in the middle of the run: the target was admitted for the swap a moment before,
and the temporary name sits in the same folder, so only a change on the way to that folder (a folder replaced by a
link, the sandbox's own paths moved) between the two admissions refuses it. In a copy the files of its group are copied
between the two. No test or case reaches it today.

## What was tried

Nothing yet.

## Options left

- Let a refusal inside a run carry the report so far (as `Failed` does), so the line is shown with the reason.
- Turn a refusal of the old item's removal into a `Failed` end with the report, since the swap was already done and the
  run is no longer "never started".
