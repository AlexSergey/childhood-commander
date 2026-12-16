# A run inside the system on a network disk that died cannot be cancelled

**Status:** open · **Updated:** 2026-12-15

## Symptom

Read in the code; no network disk was measured. A copy, a move or a delete that is inside a call of the system on a
network volume when its server goes away (a read, a write, a sync, a rename) stays in that call until macOS gives up,
which may take minutes. Its Cancel is taken, but heard only when the call comes back. The window, the panels and every
other zone go on; the operation's strip shows the run as running, and no other operation can start meanwhile.

Nothing is lost: what the run does after the call answers is what it does after any failure of the disk.

## Cause

A run's token is looked at between acts and between blocks of a file, never inside a call of the system, and no call
of a file system can be broken off from outside. A listing of a network volume has a limit (`LimitedSource`, 5 s, on a
thread of its own that is left to itself), as nothing waits for it but a panel; an operation has none, as a write that
is merely slow must never be given up half way (plan 022, the agent's call 16 of its design).

## What was tried

Nothing: it was so before plan 022 and was written down by it.

## Options left

- Run each act of an operation on a network volume on a thread of its own and let the run end without it, as a listing
  does. What that act does after the run ended is then said by nobody, so it needs the looks of a disk that went before
  the next run may touch those files.
- Say on the strip that the run waits for the disk, once a call took longer than a few seconds.
