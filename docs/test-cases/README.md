# Test cases by hand

The checks a person runs on a real Mac **before every release**: what the autotests cannot hold (the system's Trash,
Finder, the real window, real volumes, the keyboard on real hardware, quitting). They are kept and grown from release
to release; a walk by hand of a single plan is a one-off, these are run again every time.

A bug found by a run gets its fix and an autotest where one can hold it, and a case here when only a person can see it.
A defect we keep for now goes to [`../known-issues/`](../known-issues/README.md) and its case says so.

## Format

One file per area, `<area>.md`, with its setup, then its cases: an id (a short prefix of the area and a number, such
as `CP-01`), the steps, what must happen.

## Files

| File     | Area |
| -------- | ---- |
| None yet |      |

## Results

The results of each run, one column per release: ✔️ passed · ❌ failed (the link says what was done) · ⚠️ passed with a
known issue · — not run.

| Case     | What |
| -------- | ---- |
| None yet |      |
