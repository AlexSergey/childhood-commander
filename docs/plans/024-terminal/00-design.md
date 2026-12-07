# 024 — The terminal and the command line: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, system, store, app, ui,
testing, e2e, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits; secondary
things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user, 2026-12-07).

It takes up the idea of 2026-12-04, carried here whole and deleted: the user wants a great terminal built in under the
panels, with the user's own shell and its configuration: a zsh set up with a framework of themes and plugins must look
and work there exactly as in the user's terminal app (the user, 2026-12-04). From the catalogue it takes the command
line under the panels and launching the app with chosen folders.

## Goals

1. **A real terminal, not a command line imitation**: a pseudo-terminal running the user's login shell (zsh by default
   on macOS) with the user's own startup files, so prompts, themes, plugins, completion, colours and full-screen
   programs work as in a terminal app.
2. **Tied to the panels both ways**: the terminal starts in the active panel's folder and follows it; `cd` in the
   terminal moves the active panel; a key sends the cursor's entry or the selection's names to the line.
3. **Under the panels**, shown and hidden by a key, resizable, and folded to a **command line**: its last line, the
   prompt, which runs what is typed in the active panel's folder.
4. **Launching with folders**: `--left`, `--right` and plain paths on the command line, handed to the running app.
5. **Fast**: heavy output never blocks the panels.

## Non-goals

- Buttons, user commands, launching programs with parameters, the menus: plan [021](../021-commands/readme.md).
- Opening files with their app and Finder's services: plan [019](../019-clipboard-and-macos-integration/readme.md).
- Several sessions in tabs, the scrollback opened in the viewer of plan [013](../013-viewer/readme.md): later ideas.
- A path into a tab on launch: plan [011](../011-folder-tabs/readme.md) adds `--tab` when it builds the tabs.

## Design

### The session (`commander-core`, `commander-system`, `commander-engine`)

- A port `Pty { spawn(PtyRequest) -> Result<Box<dyn PtySession>, PtyError> }`; `PtyRequest { shell: PathBuf, args,
  cwd: PathBuf, size: TermSize, env: Vec<(String, String)> }`; `PtySession { write, resize, read, hang_up, busy }`, where
  `busy` says a program other than the shell holds the terminal (its foreground process group). `FakePty` in
  `commander-testing` plays scripted output.
- `SystemPty` (`commander-system`, the `portable-pty` crate) opens the pseudo-terminal. The shell is the user's login
  shell from the account record, read once in the app's setup like the home and injected as an absolute path (the crate
  guard refuses a program started by its bare name), run as a login shell. The environment adds `TERM=xterm-256color`,
  `COLORTERM=truecolor` and the app's `TERM_PROGRAM`; everything else is the user's own.
- **The terminal is the engine's, not a module's**: a module runs and returns outcomes, a terminal is a long-lived
  stream both ways, and a module may not start a process. The engine owns one session per window, started on the first
  show, in the active panel's folder.
- **Output** goes through its own Tauri channel (opened by `terminal_open`), not the `Event` union: bytes batched every
  16 ms or 64 KiB; when the web view falls more than 4 MiB behind, the engine stops reading the pseudo-terminal until it
  catches up, so a flood slows the shell, never the panels. Commands: `terminal_open { cols, rows }`,
  `terminal_input { bytes }`, `terminal_resize`, `terminal_close`, `terminal_send_names { kind }`.
- **Quit**: when the session is busy, quitting asks (a question of plan [006](../006-dialogs/readme.md)) naming the
  running program; otherwise, or after "quit anyway", the session is hung up. Nothing of the session is kept.

### Tied to the panels

- **The shell integration**: the shell is started with a `ZDOTDIR` of the app's own whose startup files first source
  the user's own (`.zshenv`, `.zprofile`, `.zshrc`, `.zlogin` from the user's `ZDOTDIR` or home), unchanged, then add
  two hooks: the folder after every command (the OSC 7 sequence) and the prompt marks (OSC 133). bash gets the same
  through its `--rcfile`; another shell runs without integration, the ties off. A setting turns the integration off.
- **Terminal to panel** (setting "cd moves the panel", on): a reported folder that differs from the active panel's
  opens in it, inside the startup disk or a mounted volume; a folder in no local zone changes nothing.
- **Panel to terminal** (setting "the terminal follows the panel", on): when the active panel opens a local folder and
  the shell is at its prompt with nothing typed since (the prompt mark seen, no input sent after it), the engine sends
  ` cd -- '<folder>'` and a return (the leading space keeps it out of a history that ignores such lines). A busy shell
  or a typed line is never touched: the pane marks "another folder" and the key `⌃⇧C` syncs it by
  hand. A remote zone or a phone is not followed.
- **Names to the line**: `⌃↵` inserts the cursor's name, `⌃⇧↵` its full path, `⌃⌥↵` the selection's names; quoted for
  the shell by the core (`commander-core`, tested on spaces, quotes, newlines, non-UTF-8 names), with a trailing space,
  never followed by a return.

### The pane and the command line (`app/ui`)

- **The emulator** is `@xterm/xterm` (MIT) with its fit, WebGL and Unicode 11 addons, in a kit component the themes
  frame; links in the output are not opened in this plan. Fonts: a setting for the family and the size (default the
  system's monospaced font, 13 px); the user's installed fonts work, nothing is fetched (the CSP stays as it is).
- **Colours** come from the shell's own theme; the 16 base colours, the background and the cursor come from the kit's
  tokens, so a classic theme draws a classic palette.
- **Three heights**: hidden, folded (the command line: one row, the prompt, under the panels) and open (resizable by
  its divider, kept in per mille like the panels' divider). `` ⌃` `` shows and focuses it, again hides it; `` ⌃⌥` `` folds and
  opens it. While the terminal has the focus it gets every key but the app's own ⌘ shortcuts and those two; Option as
  Meta is a setting, off by default.
- **The command line runs in the current folder**: because the folded line is the shell's own prompt following the
  active panel, what is typed there runs in that folder; its output opens the pane when it is longer than the line.
- Scrollback: 10 000 lines by default, a setting; kept in memory only.

### Launching with folders (`app/tauri`)

- Arguments, parsed at the binary's edge: `--left <path>`, `--right <path>`, `--active left|right`, and plain paths
  (the first to the active panel, the second to the other). A relative path is taken from the caller's folder. A path
  that does not exist, or is a file, leaves the panel where it was and the notice says why; a file opens its folder with
  the cursor on it.
- **One instance**: `tauri-plugin-single-instance` hands a second launch's arguments and folder to the running app; a
  development build has its own identifier, so it never takes a release's launch. Folders opened on the app (dropped on
  its Dock icon, `open -a`) go to the active panel, as plan [019](../019-clipboard-and-macos-integration/00-design.md)
  designs.
- Nothing is installed into the system's folders (no administrator rights): the docs show an alias for the user's own
  shell configuration. The arguments are never stored.

### Safety and privacy

The shell runs with the user's rights and does what the user types: the user's own action, outside the app's
confirmations; the app reads of the session only the folder and prompt marks it needs, and records nothing. A
development build's terminal starts in the sandbox's `home` (plan [004](../004-sandbox/readme.md)) with a first line
saying the shell is the user's own and not confined by the sandbox;
[deletion safety](../../restrictions/deletion-safety.md) gets that line when this plan is built.

### Testing

- **Negatives first**: a shell that cannot start, a shell that exits, a folder that disappears, a busy shell never
  typed into, a typed line never cleared, names with quotes and newlines, a flood of output, an argument that does not
  exist, a second launch with a bad path.
- **Core and engine** on `FakePty`: the ties both ways, the batching and the back-pressure, the quoting, quit.
- **The adapter** spawns `/bin/sh` and `zsh -f` with a cleared environment and a temporary `HOME` and `ZDOTDIR`, never
  the user's; the integration's sequences checked from the real zsh.
- **e2e**: the pane in its three heights, the keys, the folder followed both ways on the mocked core; the arguments by
  the shell's tests. Throughput (100 MB through `cat`) measured before and after the back-pressure.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **One session per window** in this plan; several sessions in tabs are a later idea.
2. **Both ties on by default**, each a setting; the panel never types into a busy shell or over a typed line.
3. **The command line is the terminal folded to its prompt**, not a separate field, so it is the user's own shell.
4. **A shell integration of our own**, loaded after the user's own files, which it never changes.
5. **Scrollback 10 000 lines**, a setting, in memory only.
6. **Quitting with a running program asks**; otherwise the session is hung up.
7. **Opening the scrollback in the viewer** is a later idea.

## Agent's calls (to check)

1. The terminal belongs to the engine, not a module, as the idea had proposed: a module may not start a process and a
   terminal is no outcome.
2. `portable-pty` in `commander-system` rather than an `ffi` of our own in `commander-macos`.
3. Keys: `` ⌃` `` show/hide, `` ⌃⌥` `` fold/open, `⌃⇧C` sync the folder, `⌃↵`, `⌃⇧↵`, `⌃⌥↵` names; plan 021 may rebind
   them.
4. Output on its own channel, batched at 16 ms or 64 KiB, reading paused beyond 4 MiB behind.
5. Links in the output are not opened in this plan.
6. No command-line tool installed into the system; an alias in the docs.
