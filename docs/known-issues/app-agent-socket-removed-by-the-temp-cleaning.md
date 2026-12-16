# The agent's socket may be removed by macOS's cleaning of the temporary folder

**Status:** open · **Updated:** 2026-12-16

## Symptom

With "Let an agent control this window" on for a long time (days), an agent may no longer connect: the bridge says the
app does not let an agent in, though the Help menu's item is checked.

## Cause

The socket lies in the user's own temporary folder of macOS (`<temporary folder>/childhood-commander/release.sock`,
plan [029](../plans/029-agent-control/00-design.md), "The connection"), which macOS cleans of files not used for some
days. A socket that no agent has used for that long can be removed while the app still listens on it: the listener
lives on, but no path reaches it. When the switch is then turned off, `stop` finds no socket of its own at the path,
removes nothing and cannot wake its accepting thread by a connection, so that thread is left waiting (one thread, until
the quit).

## What was tried

Read in the code and in macOS's cleaning rules during plan 029's review of step 03/01; not reproduced. The data folder
cannot hold the socket: its path passes the 103 bytes of a socket's path.

## Options left

- The way round today: turn the switch off and on again, which binds a new socket at the path.
- Check the path's socket now and then while on (its device and inode against those bound) and turn the switch off
  with a notice when it is gone.
- Wake the accepting thread by another means than a connection (a listener in non-blocking mode polled with a
  timeout), so `stop` always ends it.
