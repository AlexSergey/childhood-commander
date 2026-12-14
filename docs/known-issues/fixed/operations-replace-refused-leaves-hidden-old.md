# A reach refused after a Replace swap leaves the old item hidden with no report line

**Status:** fixed ([deletion safety](../../restrictions/deletion-safety.md), "Nothing old goes before its copy is on the
disk") · **Updated:** 2026-12-13

## Symptom

A Replace (a copy's, a move's, or a saved list's written over an existing file) swaps the new item into place; the old
item, now at the temporary name (`.<name>.ccpart-…`), is then removed through the deletion point. When the reach
refuses that temporary path at this moment, the run ends `Refused` and the old item stays hidden at the temporary name.
The line that says where it was kept is written, but the user never sees it: the refused run shows its reason alone.
The old files of a copy wait for their new ones to be on the disk, so this could reach all of one group (at most 128).

## Cause

`put_away_old` (`crates/operations/src/executor/copy/file.rs`) admits the hidden old item before removing it. On a
refusal it writes the `core.report.kept.replaced` line into the run's report and hands the refusal back. The callers
end the run with `OperationError::Refused { reason }`, which carries no report: the copy (`settle`,
`executor/copy/settle.rs`, and `act`, `executor/copy.rs`), the move (`ended` in `executor/transfer.rs`) and the write of a text
file (`ended` in `executor/write.rs`, after the swap). So the line is lost with the report.

The refusal needs the reach to change in the middle of the run: the target was admitted for the swap a moment before,
and the temporary name sits in the same folder, so only a change on the way to that folder (a folder replaced by a
link, the sandbox's own paths moved) between the two admissions refuses it. In a copy the files of its group are copied
between the two, so a folder that the user renamed meanwhile was enough.

## The fix

A copy, a move and a saved list keep the old item with its line and go on, or end `Failed` with the report
(`core.operation.stopped`): once something was changed no run ends `Refused`. Tests:
`a_refusal_while_an_old_file_waits_ends_failed_with_its_line` and `a_refusal_in_the_settle_keeps_all_that_waits`
(`executor/copy/settle/tests.rs`), `a_refusal_after_an_item_moved_ends_failed_with_the_report` and
`a_refusal_after_an_empty_folder_was_merged_ends_failed_with_the_report` (`tests/it/transfer.rs`),
`a_refusal_after_a_resume_that_failed_midway_ends_failed` (`tests/it/conflict.rs`),
`a_refusal_after_the_existing_file_was_renamed_ends_failed` (`tests/it/write_text.rs`).
