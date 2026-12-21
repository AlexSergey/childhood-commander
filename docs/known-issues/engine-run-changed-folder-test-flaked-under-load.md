# An engine test of an eject under an open question ran out of its time once

**Status:** open · **Updated:** 2026-12-21

## Symptom

`zone_acts::positive::an_eject_while_a_run_only_asks_its_question_goes_and_closes_the_question`
(`crates/engine/tests/it/zone_acts.rs`) ran out of its time once on 2026-12-18, in one of 45 runs in a row.

## Cause

Not found. The test waits for events; which one did not come was not kept.

## What was tried

Run again in full runs: every run passed.

## Options left

- Watch: when it fails again, keep the event it waited for and those it saw.

## The three siblings, fixed

`the_folder_the_user_is_opening_is_not_dropped_by_the_end_of_a_run`,
`the_folder_shown_is_listed_again_when_that_open_fails` and
`a_folder_that_a_run_changed_while_it_was_opened_is_read_from_its_start` (`crates/engine/src/operations.rs`) each failed
once or twice under load on a count of listings. `opening_while_a_run_ends` read the count, or ended the run, before the
listing's thread had begun to read, so that listing was counted later than the test thought. It waits now until the
listing stands at its gate. With the fake's listing held back 30 ms before its count, two of the three failed every time
without that wait, and none with it.
