# Two quick Backspaces while an open is pending go up only one level

**Status:** fixed (a fix outside any plan, 2026-12-18: [`Engine::open_parent`](../../../crates/engine/src/engine.rs)) ·
**Updated:** 2026-12-18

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

None: the first option was built.

## The fix

`open_parent` goes one level above the folder the panel is heading to: the pending open's folder, counted by its own
zone's root, when an open is pending, else the folder shown (`Panel::parent_of_heading`, which shares the ancestor rule
with `Panel::ancestor`). Each press goes one level above the folder last asked for and the cursor lands on the folder
left by the last press; at the root of the zone heading to, it does nothing. A pending listing of the folder shown
again (a refresh) heads to the folder shown, so nothing changes there. `open_ancestor` still counts its depth in the
folder shown, since the path the UI draws, and the depth a click on it sends, are of that folder.

The options considered before the fix:

- Base `open_parent` and `open_ancestor` on the pending location when one exists, so each press goes one level above
  the folder last asked for; the cursor then lands on the folder left by the last press.
- Keep the semantics and drop a second `open_parent` that asks for the folder already pending, which makes the
  behaviour explicit without changing it.
