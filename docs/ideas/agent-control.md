# An agent drives the running app

**Since:** 2026-12-16

## Problem

The checks by hand on real disks (plan 022, step 06/03) need the user at the Mac for every click: the agent can run
probes and read the disk afterwards, but cannot press a key in the app, open a tab's menu or read a report on screen.
Every act waits for a person (the user, 2026-12-16).

## Direction

- **A control interface of the running app for AI agents**, over a standard protocol through which agents call tools:
  the same commands the keymap and the menus run (open, select, copy, Replace, rename, eject…), and reads of what the
  UI shows — the panels, the zone tabs and their notices, the open question, the report of the last run.
- **Off by default**, turned on per session by the user, local only (a socket of the user's, never the network), with
  a visible mark in the window while an agent is connected.
- **Never a way round the safety rules**: an agent answers a destructive question only through the same question the
  user would see, and the user's own yes stays required for a permanent delete or a Replace on a real disk (the rules
  of [`../restrictions/deletion-safety.md`](../restrictions/deletion-safety.md)); everything it does is in the report.
- It reuses the e2e tests' way of driving the app by commands, not pixels: the core does the work, the UI renders it.
- Open: which commands are exposed first; whether reads come as the core's state or as the screen's words; how a hand
  check (like 06/03's acts) is written so that an agent can run it and the user only watches and confirms.
