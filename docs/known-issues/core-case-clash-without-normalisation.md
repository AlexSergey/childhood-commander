# Two incoming names that differ only in Unicode normalisation are not found as a case clash

**Status:** open · **Updated:** 2026-12-13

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

## On a phone

A phone's names are listed as it gives them: both forms of a name, and both cases of one, are two rows with two paths,
also where the phone holds them for one file. Before anything is written, renamed or moved there they are compared by a
rule of their own (`same_name`, `crates/mtp/src/names.rs`; plan [023](../plans/023-android-devices/00-design.md),
"Names"): composed, with the case folded and without the characters that are not seen. So two forms of one name are one
name there, and a name that is taken in another form is asked about as a conflict.

The plan of a copy to a phone still finds the clashes among the incoming names by `case_clashes`
(`crates/operations/src/zones/plan/select.rs`), so two of the Mac's names that differ in their form are both taken. The
second one fails at its act, as its name is taken by then; it never replaces the first. Between the Mac's names the
issue stands.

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
