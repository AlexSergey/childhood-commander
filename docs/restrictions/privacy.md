# Privacy

A file manager sees every folder the user opens. These rules keep what it sees on the Mac.

## The network only for what the user set up

- **Rule:** the app never goes to the network on its own: no telemetry, no analytics, no crash upload, no update
  check, no remote configuration, fonts or images. It connects only to a place the user set up and opened — a server
  zone such as FTP (plan [022](../plans/022-connections/00-design.md)) — only while the user works with it, never in
  the background.
- **Why:** the user's decision of 2026-12-04: "the app does not go to the network by itself, only if the user set it
  up". A file manager sees every folder the user opens; nothing of it leaves the Mac unless the user sends it to a
  place of the user's own.
- **Enforced by:** until the first plan with a server zone, nothing connects at all: no HTTP, TLS, websocket or socket
  crate in the macOS dependency tree (`deny.toml` `[bans]`, by name). That plan replaces the bans with a narrower
  guard: the network crates allowed only in the crate of the remote sources, which connects only to a connection the
  user saved. The window's capability (`app/tauri/capabilities/default.json`) grants only the app's own commands and two permissions of Tauri's own,
  `core:window:allow-start-dragging` and `core:window:allow-internal-toggle-maximize`, for the drag region — no network, no shell, no file system plugin — and the Content Security Policy in `app/tauri/tauri.conf.json` allows no
  remote origin (`default-src 'self'`, `connect-src` only the IPC): the web view itself never connects, whatever the
  core does. The webview's own network is held by the CSP alone: no Rust check can see it.

## No telemetry

- **Rule:** the app counts nothing about its use and keeps no record of what the user opened, beyond what a feature
  the user sees needs (such as the folders shown in the panels when the app is next opened).
- **Why:** paths alone reveal a lot about a person; carried over from the reference project's setup (plan 001), to be
  confirmed by the user.
- **Enforced by:** review; the network rule above leaves nowhere to send it.

## Local data only

- **Rule:** the app's own data (settings, panel state, the masks the user typed in `recent.json`) is stored only in
  its own folder under `~/Library/Application Support/`, on the Mac only, never sent. Logs never contain file
  contents. A selection list file is read only on the user's command (load a selection) and never sent.
- **Why:** the user's data stays on the user's Mac, in one place the user can find and remove.
- **Enforced by:** review today; the `commander-store` crate is the only one that touches the app's data folder.
- **Lists the user loads:** a list that selects entries is read only on the user's command, from the file the user
  points at (at most 1 MiB, never through a link), and its content stays on the Mac: only the names it matches are
  used, nothing is stored or sent.

## The dry run's log

- **Rule:** a development build in a dry run writes one JSON line per operation or user command it was asked for to
  `NO_COMMIT/dev-runs/<run>.jsonl` at the repository's root: the operation (or the program, its arguments and its
  folder), the real paths it named and the reach's answer, never a file's contents. A release build writes no such log.
- **Why:** the log shows a developer what the build would have done; real paths are what it is for, so it stays on
  the developer's Mac.
- **Enforced by:** the log folder is given only by a debug build (`dev_runs_folder` in `app/tauri/src/lib.rs` is
  `None` in a release build, so no build machine's path is compiled into the release binary); `NO_COMMIT/` is
  git-ignored, so a log is never committed; the records (`DryRunRecord` and `ProgramRecord` in
  `commander-operations`) have no field for contents.

## Programs only the user set

- **Rule:** the app starts no program of its own. A user command runs only the program the user set, by its absolute
  path, with its arguments as a vector, never through a shell, so no argument is read as shell code and no program is
  looked up in `PATH`. Its first run, and its first after any change of the program, the arguments or the folder, asks
  first, naming the program, each argument and the folder (`program_question`). The list file of the selection
  (`selection.txt`) lives in the app's own data folder and is emptied after the run, whatever its end.
- **Why:** a file manager that starts programs on its own, or lets a file's name turn into a command, could send the
  user's data anywhere or act on it unseen; a list of the user's paths left behind would keep them after the run.
- **Enforced by:** in the app, only `SystemPrograms` (`crates/system/src/programs.rs`) starts a program: `Command::new`
  of the absolute path it is handed, checked again before the start (the sandboxes' generator and the tests start fixed
  system tools by their absolute paths, and the sandbox cases run the case file's own `#!/bin/sh` scripts, written
  inside the sandbox's `home`, through `SystemPrograms` behind `GuardedPrograms`); the crate guard
  (`scripts/check-crate-deps.ts`) refuses `std::process` in a module and a program started by its bare name; the
  programs' port of every composition is `GuardedPrograms` (`commander-operations`), so a sandbox runs only a program
  inside its `home` and a dry run starts nothing; the engine asks unless the command's definition is in the trusted
  setting (`commands.trusted`), and empties the list through `SelectionList::clear` on every end of a run
  (`crates/engine/src/programs.rs`); only `FileSelectionList` (`commander-store`) writes the list.

## Secrets typed in a dialog

- **Rule:** a value typed in a secret field (a password) is never logged, journaled, put in an event, a view, a
  refusal, a golden file or a panic message, and the app keeps it only while the asker uses it.
- **Why:** a password on disk or in a log outlives the moment it was typed for.
- **Enforced by:** `Secret` (`crates/core/src/secret.rs`: no `Serialize`, no `Display`, a `Debug` that hides it,
  `expose` the one reader), a secret field's view with no value, the canary tests of `secret.rs` and the engine's test
  `no_event_carries_a_secret` (`crates/engine/tests/questions.rs`: no event, refusal or snapshot carries the typed
  secret), the sandboxes' runner (`crates/e2e/tests/sandboxes.rs`: an `answer` step writes a secret `<secret>`, and a
  golden file or report that holds a value the case typed into a secret field fails the case:
  `a_secret_that_reaches_a_golden_fails_the_case`), the demo's form, whose result never shows the password nor its
  length, and the UI, which drops what was typed once its question closes and never writes a secret into a DOM
  attribute (`app/ui/src/themes/modern/question.test.tsx`). It is not zeroed in memory when dropped
  (no new dependency, design call 14).
