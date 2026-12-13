# An existing item renamed in a run can be replaced by a later "Replace for all" of that run

**Status:** open, to be fixed right after plan 023 (the user, 2026-12-13) · **Updated:** 2026-12-13

## Symptom

A file of the user's that was to be kept is replaced without a question and without a line in the report. It takes three
items in one copy or move on the disk:

1. The destination has `notes` and `todo`; `notes`, `todo` and `notes (2)` come in, in this order.
2. For `notes` the user answers Rename the existing: the old `notes` becomes `notes (2)`.
3. For `todo` the user answers Replace, for all.
4. The incoming `notes (2)` meets the old `notes` under that name. The answer for all decides: the old one is swapped
   out and removed.

The same holds for an old file that a Replace could not remove and that was given a visible free name: the report says
where it was kept, and a later item of that name replaces it there.

## Cause

`Acting::placed` (`crates/operations/src/executor/copy.rs`) holds what the run itself placed or made, and an item in it
is never replaced. What the run only gave another name is not put there: `rename_existing` (`executor/copy.rs`, called
from `executor/copy/file.rs` too) and `put_away_old` (`executor/copy/file.rs`) return no item. A move within one volume
(`executor/transfer.rs`) renames the existing item through the same function.

## What was tried

Nothing on the disk's executor: plan 023 leaves its code as it is. The executor of the zones had the same defect and was
fixed in plan 023, step 04/04: the renamed item is remembered as a placed one is (`make_room`, `make_visible`), so the
later item fails with `core.report.failed.exists`. The table `crates/operations/tests/it/zones/parity.rs` has a row that
shows the difference (`an item that lands on one this run renamed`).

## Options left

- The same fix: after the exclusive rename in `rename_existing` and in `put_away_old`, the device and the inode of the
  item go into `Acting::placed`, and into what a move within one volume keeps for it. The row of the parity table then
  moves to the rows that are alike.
