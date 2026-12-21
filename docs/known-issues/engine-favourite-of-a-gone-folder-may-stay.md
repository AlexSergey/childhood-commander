# A favourite of a folder that is gone may stay until the next start

**Status:** open · **Updated:** 2026-12-21

## Symptom

A favourite whose folder was deleted outside the app is removed by a look at the start or when its volume comes.
Sometimes that look removes nothing, and nothing says so: the favourite stays, looks available and fails when it is
opened, until the next start or the next time its volume comes.

## Cause

The look is made once and never repeated (`crates/engine/src/navigation/favourites.rs`), and it leaves out two things:

- While an operation runs, or its follow is not saved yet, a folder found gone is not removed (`removed_unless_moving`):
  it may be one the operation has just moved, and the follow must carry the favourite first. An open of a phone's folder
  has the same guard.
- A zone that comes while it is not ready (`ZoneTable::is_ready`: something is being done to it, or it does not answer)
  is not looked at. Getting ready later is not "coming" (`Refreshed.came` holds the zones new to the table and those
  whose volume's UUID came in), so no look follows.

## What was tried

Read in the code by the review of step 07/05 of plan 010, not seen in use. The guard was chosen over a removal that
could be wrong: a favourite kept too long costs a failed open, one removed wrongly is the user's own list lost.

## Options left

- The way round today: remove the favourite by hand, or start the app again.
- Look again at the end of an operation when a look was held back by it, and when a zone becomes ready.
