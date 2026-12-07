# 024 — The terminal and the command line

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, system, store, app, ui,
testing, e2e, docs

## Goal

A real terminal under the panels running the user's own login shell with its own configuration, tied to the active
panel's folder both ways, which folds down to a command line that runs in the current folder; and the app launched
with folders from the command line. The design: [`00-design.md`](./00-design.md).

## Plans

1. **The pseudo-terminal**: the `Pty` port, its adapter, the session in the engine, the output channel, quitting.
2. **The terminal pane**: the emulator in the web view, show and hide, resize, fonts, colours, keys.
3. **Tied to the panels**: the shell integration, the folder both ways, names of the cursor and the selection sent to
   the line, the folded command line.
4. **Launching with folders**: the arguments, one running instance, folders opened on the app.

## Acceptance

- The user's own zsh, with its framework of themes and plugins, looks and works in the pane as in the user's terminal
  app: prompt, colours, completion, a full-screen program.
- `cd` in the terminal moves the active panel, a new folder in the panel moves an idle terminal, both settings on by
  default; a busy terminal is never typed into.
- `open -a "Childhood Commander" --args --left <path> --right <path>` opens the folders, in the running app if there is
  one.
- 100 MB of output streams with the panels responsive; the throughput is measured and written in the conclusions.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
