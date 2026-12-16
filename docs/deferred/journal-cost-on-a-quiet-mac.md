# The debug journal's cost measured again on a quiet Mac

**Agreed:** 2026-12-16, the review of plan [029](../plans/029-agent-control/00-design.md)'s step 05/02, carried by the
plan's controller · **Due at:** the next time the executor's copy is measured, or before the first release

## What is postponed

The cost of the debug journal while it is off was measured on a Mac under load (other builds running): the copy of
1 000 files of 4 KiB, before and after the journal's steps, gave -2.4 % at best and +1.6 % at the median, within the
5 % the plan allows ([029/05](../plans/029-agent-control/05-the-debug-journal/readme.md), "Conclusions"). Numbers
taken under load are noisy; the same measure on a quiet Mac is what the conclusions should hold.

## Why

The step's limit was met, so the step was not stopped; a quiet Mac was not at hand when it was built.

## What doing it needs

`cargo nextest run --release -p commander-operations --run-ignored only --no-capture measures_a_copy_of_1000_files` on
a quiet Mac (nothing else building or indexing), at the commit before plan 029's step 05/02 and at the latest one, three
rounds each; the numbers written in 029/05's conclusions, and a known issue if the cost passes 5 %.
