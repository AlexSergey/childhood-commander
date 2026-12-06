# Two quick Backspaces while an open is pending go up only one level

**Status:** open · **Updated:** 2026-12-06

## Symptom

`Backspace` pressed twice quickly (or held, so the key repeats) in a folder two levels below its zone's root goes up
one level, not two, when the first parent folder is still being read as the second press arrives.

## Cause

`open_parent` and `open_ancestor` (`crates/engine/src/engine.rs`) take the depth from `panel.location()`, which is
still the old folder while an open is pending: the old folder stays on screen until the new listing arrives. The
second press therefore asks again for the same parent; the pending listing is replaced by an identical one.

## What was tried

Nothing yet. It is consistent with the rule that the panel shows the old folder until the new one is read, so the
engine's semantics were kept as built for plan 003 (final review of plan 003).

## Options left

- Base `open_parent` and `open_ancestor` on the pending location when one exists, so each press goes one level above
  the folder last asked for; the cursor then lands on the folder left by the last press.
- Keep the semantics and drop a second `open_parent` that asks for the folder already pending, which makes the
  behaviour explicit without changing it.
