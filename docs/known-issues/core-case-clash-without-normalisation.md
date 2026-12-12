# Two incoming names that differ only in Unicode normalisation are not found as a case clash

**Status:** open · **Updated:** 2026-12-12

## Symptom

A copy or a move to a case-insensitive destination lists, before anything is written, the incoming names of one
folder that the destination cannot hold together (`Photo` and `photo`). Two names that differ only in their Unicode
normalisation (`é` written as one character, NFC, and as `e` with a combining accent, NFD) are not listed: the plan
takes both. On a destination that normalises names (APFS, HFS+ and most others), the second one then fails at its act
with a report line, after the first was written; it never replaces the first.

## Cause

`DestinationLimits::case_clashes` (`crates/core/src/volume.rs`) compares the names lowercased, without normalising
them, and the workspace has no normaliser of its own: the only one in the dependency tree comes in through another
crate, not as a dependency the core may use. Both forms of one name can only exist side by side on a source that does
not normalise names, so a clash the plan misses is rare.

## What was tried

Nothing beyond the safety net: plan 005 (the copy's acts, step 03/05) writes every new item under a temporary name and
gives it its real name with the exclusive rename (`rename_new`, `RENAME_EXCL`) of the single deletion point, so a
target the plan did not see as taken fails the item (`core.report.failed.exists`) and nothing is replaced. An incoming
name that matches an existing entry of the destination is found by the system's own lookup, so it is asked as a
conflict whatever its normalisation.

## Options left

- Normalise to NFC before comparing in `case_clashes`, with a normaliser added as a direct dependency (recorded in
  `docs/dependencies.md`, checked by `cargo deny`).
- Ask the destination itself: create the names under temporary names in a scratch folder of the destination and see
  which collide (IO in the plan, and a write before the question).

Not an option: the order of names (plan [007](../plans/007-sorting-tabs/00-design.md)) reads both forms of a letter
alike, by a table of its own (`base_letter`, `crates/core/src/order.rs`). It takes the accents away, so `é` would clash
with `e`; it is not a normaliser and does not fix this.
