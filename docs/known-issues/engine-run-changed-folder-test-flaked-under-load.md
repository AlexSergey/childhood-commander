# An engine test of a folder a run changed while it was opened failed once under load

**Status:** open · **Updated:** 2026-12-18

## Symptom

`operations::tests::negative::a_folder_that_a_run_changed_while_it_was_opened_is_read_from_its_start`
(`crates/engine/src/operations.rs`) failed once on a count of listings, in a full run of six crates at once. It passed
again alone and in the full run that followed; seen twice in plan 029 (its step 01/02 and the final fix wave), each
time under heavy parallel load, never alone.

Its sibling `the_folder_the_user_is_opening_is_not_dropped_by_the_end_of_a_run`, built on the same
`opening_while_a_run_ends`, failed once on 2026-12-18 in a run of five crates (fail-fast, so its message was not kept);
it passed five times alone and in three full runs after it. Both count listings against a run's end.

## Cause

Not found. The test touches nothing of plan 029 (no snapshot, no menu, no agent); a count of listings that depends on
when the listing's worker runs against the run's end is the likely place.

## What was tried

Run alone six times and in full runs again: every run passed. Not chased further in plan 029.

## Options left

- Watch: when it fails again, keep the failing assert's message and the count it saw.
- Make the test wait for the listing it counts by an event or a barrier, never by the order the workers happen to run
  in.
