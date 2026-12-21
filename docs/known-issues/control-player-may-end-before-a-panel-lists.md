# An agent's command that lists a panel may be told done before the panel is listed

**Status:** open · **Updated:** 2026-12-21

## Symptom

An agent runs a command that lists a panel (back, a place, a pick, swap), and very rarely the answer comes before the
panel shows the folder: a read right after it gives the old one. In the sandbox's runner, which uses the same player, it
would be a golden that differs once in many runs: the first thing to suspect then. A person at the window never meets
it.

## Cause

The player learns which panels a call began to list from the events sent before the call returned and from the state
right after it (`Player::arrived`, `crates/control/src/player.rs`). When another thread is sending events at that
instant, the call's own are sent by it a moment later, and when the listing has ended by then, no panel looks begun:
there is nothing to wait for.

## What was tried

The events sent during the call are read before the state, and a panel counts as listed only after its own `Loading`
(step 02/01 of plan 010). What is left needs both things in the same instant; it was not seen.

## Options left

- The way round today: `wait_until("panel-listed")` or a second read.
- An engine call that answers which panels it began to list, so the player need not work it out.
