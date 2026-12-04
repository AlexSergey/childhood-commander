# A real terminal under the panels

**Since:** 2026-12-04

## Problem

The user wants a great terminal built in under the panels, with the user's own shell and its configuration: a zsh
set up with a framework of themes and plugins must look and work there exactly as in the user's terminal app (the user,
2026-12-04).

## Direction

- **A real terminal, not a command line imitation**: a pseudo-terminal in the core running the user's login shell
  (zsh by default on macOS) with the user's own startup files, so prompts, themes, plugins, completion, colours and
  full-screen programs work as they do in a terminal app.
- **Tied to the panels**: the terminal starts in the active panel's folder and follows it; a key sends the entry under
  the cursor or the selection's names to the command line; `cd` in the terminal can move the active panel (an option).
- **Under the panels**, shown and hidden by a key, resizable; a theme draws its frame, the terminal's own colours come
  from the shell's theme (a classic text-mode theme may offer a one-line prompt instead).
- **The architecture** (plan [002](../plans/002-base-architecture/00-design.md)): a module `terminal` drives a `Pty`
  port implemented in `commander-system` (a module never starts a process itself — the crate guard); the web view
  draws the terminal with a terminal emulator component under a permissive licence, fed through one channel per
  session.
- **Safety and privacy**: the shell runs with the user's rights and does what the user types — it is the user's own
  action, outside the app's confirmations; the app reads nothing of the session beyond what it draws, and records
  nothing. A development build's terminal runs inside the sandbox's home (plan [004](../plans/004-sandbox/readme.md)).
- Open: several sessions (tabs) or one; the scrollback size; copying output into a panel's viewer; what happens to a
  running command when the app quits.
