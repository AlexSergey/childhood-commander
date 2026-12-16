# 029 — An agent drives the running app: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core, engine, control, operations,
testing, e2e, app, ui, scripts, docs

## Intent

The user's task (translated): during a check by hand, such as plan 022's step 06/03 on real disks, the agent should
click through the cases itself, through a local control interface of the running app; the user only watches and
confirms. "Let us write down the idea so that you can work like that, for example through" a standard protocol through
which agents call tools, "so that you can click through such cases yourself"; then "turn the idea into a draft plan,
to be taken next after this plan" (the user, 2026-12-16).

It takes up the idea of the same day, carried here whole and deleted:

- **The problem.** The checks by hand on real disks need the user at the Mac for every click: the agent can run probes
  and read the disk afterwards, but cannot press a key in the app, open a tab's menu or read a report on screen. Every
  act waits for a person.
- **The direction.** A control interface of the running app for AI agents over a standard protocol through which agents
  call tools: the same commands the keymap and the menus run (open, select, copy, Replace, rename, eject…), and reads of
  what the UI shows — the panels, the zone tabs and their notices, the open question, the report of the last run. Off
  by default, turned on per session by the user, local only (a socket of the user's, never the network), with a visible
  mark in the window while an agent is connected. Never a way round the safety rules: an agent answers a destructive
  question only through the same question the user would see, and the user's own yes stays required for a permanent
  delete or a Replace on a real disk ([`../../restrictions/deletion-safety.md`](../../restrictions/deletion-safety.md));
  everything it does is in the report. It reuses the e2e tests' way of driving the app by commands, not pixels: the
  core does the work, the UI renders it.
- **Left open by the idea**: which commands come first; whether reads are the core's state or the screen's words; how a
  hand check is written so that an agent can run it and the user only watches and confirms. Answered below or asked at
  the end.

## Goals

1. **The agent does what a person does with the keyboard and the menus**: the same commands, through the engine's own
   methods, so what it runs is what a key runs, checked by the same checks.
2. **The agent reads what the window says**: the panels, the tabs, the notices, the question, the report, in the words
   the window shows, without a screenshot.
3. **The user stays in charge**: the interface is off until the user turns it on for this launch; a mark says an agent
   is connected and what it did; one click ends it; the destructive answers stay the user's.
4. **A check by hand in a form an agent can run**: the acts as commands and reads, the stops where the user's yes is
   needed in the chat, what only the user's eyes or hands can do marked as such.

## Non-goals

- Pixels: no screenshot, no pointer, no synthetic key presses. The interface drives the engine, not the web view.
- What lies outside the app: macOS's own prompts (the access to a disk), System Settings, Finder, a cable pulled. Those
  stay the user's acts in a check, said so in its form.
- Changing the settings, the keymap, the user commands, or running a user command (a program of the user's): not
  exposed in this plan (decision 3 below).
- Any network: no listener on a port, not even the loopback one; no remote agent.
- An agent that runs in the background or on its own: it acts only while the user has the interface on and only on the
  agent's calls during that session (rule 8 of [`../../rules.md`](../../rules.md)).

## Design

### What the agent can do: the tools

The tools are few and generic, so a new action of a module needs no new tool:

- **`run_action { action, panel }`**: any action the keymap, the menu bar or the context menu runs, by its `ActionId`
  (`Engine::run_action`), never by its key, so a key the user rebound changes nothing for the agent. The list comes from
  the same source as the command palette (`Engine::find_commands`): `list_actions` gives every action with its words and
  whether it applies now. Eject, unmount and mount (plan 022) are actions like the others.
- **Navigation**: `open_zone { panel, zone }`, `open { panel, name }`, `open_parent`, `activate_panel`, `sort_by`.
- **The cursor and the selection by name**: `put_cursor { panel, name }`, `select { panel, names }`,
  `select_by_mask`. An entry is named as the panel lists it, never by a path: the interface finds the `EntryId` in the
  panel's current rows (as the e2e runner does), and a name the panel does not list is refused `not-listed` before the
  engine is asked. An exact name that is not UTF-8 is given as its bytes, as the core keeps it (`Entry.exact`).
- **The question**: `answer { question, answer, for_all, values }` (`Engine::answer_question`) under the rules of
  "Safety" below; `cancel_operation`.
- **Waiting**: `wait_until { what, limit }`, where `what` is one of: the operation ended, a question is asked, the
  panel listed its folder, the zones changed. The limit is at most 60 s; a wait that ends by it says so and changes
  nothing. Waits replace sleeps: the e2e runner's barrier (the active panel activated again, every event before it seen)
  closes every command, so a read after a command sees its effect.

### What the agent can read

- **`read_window`**: the core's own state, with every text already worded in the user's language by the dictionary the
  window uses: per panel its zone, folder, rows (name, kind, size, date, marks), cursor, selection and notice; which is
  active; the zone tabs with their kind, name (`ZoneParts`), space, state and notice; the open question with its words,
  its items, its notes and the answers it offers; the progress of a running operation; the view of a module.
- **`read_report`**: the last `OperationFinished`, its summary and lines, worded.
- **`read_log`**: what this session did, the agent's commands and their results, as the window's list shows them.
- **`read_trace`**: the debug journal of the operations (below), from a given run on.

### The debug journal of operations

A run that ends without a line says nothing of how it went: during 022's check on a real disk the user could only say
"no error seen" after two Replaces, while what mattered was which way the core took (the system's swap or the three
renames), what each call of the disk answered and what was looked at again. So every operation can write a **debug
journal**: for each item its steps in order (the call, its arguments as paths of the run, the system's answer or
errno, the way round chosen and why, each identity look and its result, the syncs), with a monotonic counter, never the
wall clock, and the run's id.

- **Off by default**; turned on by the user per session, by the same switch as the agent or one of its own, in every
  build (open question 8). It writes a file in the app's own log folder, one per run, rotated by count and size; never
  a file's contents, never the user's names outside the paths of the run itself; the privacy rule
  ([`../../restrictions/README.md`](../../restrictions/README.md)) is checked against it.
- **One writer**: a `Trace` port of the core, passed to the executor and the zones' engine as the clock and the Trash
  are; the null trace when off, so the operations' code has no branch of its own and the tests use a recording fake.
- **Read** by the agent (`read_trace`), by the user in the viewer, and by a hand check, which holds the journal
  against what the act must have done ("on msdos: three renames, no swap asked").
- It is not the report: the report stays the user's words; the journal is for checking the core.


The window draws only what the core gives (rule of [`../../../CLAUDE.md`](../../../CLAUDE.md), "No business logic in
the UI"), so the core's state worded is what the screen says. What only the web view holds (the scroll, the focus ring,
a notice shown on hover, an icon) is not read: a check that needs it says "the user looks". Rows are given in windows
of at most 500 (`first`, `count`), as the panel asks the engine for them (`show_rows`).

### Turned on by the user, local only, a mark while connected

- **Off by default, per launch**: "Let an agent control this window" in the Help menu (an action of the app, in the
  palette too) turns it on; it is never stored, so every launch starts with it off. Turning it off, quitting, or the
  mark's Disconnect ends it.
- **Local only**: the app listens on a Unix domain socket of the standard library, mode `0600`, in a folder of its own
  of mode `0700` in the app's data folder; nothing else. No port, no loopback address, no crate of the network: the
  privacy rule's bans hold as they are, and [`../../restrictions/privacy.md`](../../restrictions/privacy.md) gains a
  line, as for USB: a socket of the Mac's own file system is no network. The socket is removed when the session ends and
  a stale one is replaced at the next start.
- **The bridge**: an agent starts its tools as a program speaking the protocol on its standard input and output.
  `commander-control-bridge`, a small binary shipped in the app's bundle, is that program: it connects to the socket
  and relays the messages both ways, nothing more. With the interface off it ends at once with one line saying where to
  turn it on. The docs give the line to add to an agent's configuration.
- **One agent at a time**: a second connection is refused while one is open.
- **The mark**: while an agent is connected a mark in the window's title bar says so, with Disconnect; under the
  panels a list shows each command of the agent and its result as it happens, in memory only, gone with the session.
  A question an agent answered says so in the report ("answered by the agent").

### Safety

The interface is a second keyboard, not a second door: every command goes through the engine's own method, so the
listed check, the reach, the guard, the executor's questions and the single deletion point hold as for a key.
On top of them:

- **Who answers** is said with every answer: `Answerer::User` from the window, `Answerer::Agent` from the interface. The
  engine refuses an agent's answer that the core's pure rule `agent_may_answer(question, answer, place)`
  (`commander-core`, no IO) does not allow, with `needs-the-user`; the question stays shown in the window, unchanged,
  for the user to answer.
- **The user's own yes stays required** for: Replace (and Replace if older, Replace if the size differs) on a real
  disk; Resume, which writes into an existing file; the Confirm of a permanent delete; the Delete of the no-Trash
  question; any answer of the protected question that clears a lock. "A real disk" is every place outside a sandbox's
  `home` (plan [004](../004-sandbox/readme.md)): in a sandbox an agent may answer Replace, never a permanent delete
  (question 2).
- **Every question is asked while an agent is connected**, whatever the settings: the confirmations a user may turn
  off (the Trash's, a copy's, a move's, a drop's) are asked anyway, so the user sees every operation the agent starts
  and the agent cannot ask the engine to skip one.
- **What is not exposed** cannot be reached: the settings (among them the questions that may be turned off), the keymap,
  the user commands and their trust, the programs, `update_setting`, quitting the app.
- **Everything is reported**: the window's list, the report's "answered by the agent" lines, and `read_log` for the
  agent. Nothing of it is written to the disk.
- **The message limits**: a message over 1 MiB, one that does not parse, or a tool the interface does not know is
  refused without reaching the engine; a name, a mask, a value of a field are checked by the same checks as the
  window's.
- [`../../restrictions/deletion-safety.md`](../../restrictions/deletion-safety.md) gains "An agent's commands" with
  these rules and what enforces them, when this plan is built.

### The e2e tests' way, reused

The sandbox runner of `commander-e2e` (`crates/e2e/tests/it/sandboxes.rs`) already plays steps through the engine's
commands: it finds an entry by its name in the panel's rows, runs the step, waits for its end and for the barrier, and
turns the events into report lines. That player moves out of the tests into `commander-control` (`Player`: find by name,
play, wait, the barrier, the lines), and both use it: the sandbox runner and the interface. So the tests prove the
player that the agent uses, and an agent playing a sandbox case gets the report the runner gets.

### Where it sits

```
agent ──stdio── commander-control-bridge ──Unix socket (0600)── app/tauri: the listener, on only when the user says
                                                                       │
                                                         commander-control: the protocol's messages, the tools, the
                                                         reads, the Player, the session's log
                                                                       │  Engine's methods, Answerer::Agent
                                                         commander-engine: refuses what agent_may_answer refuses,
                                                         asks every question while an agent is connected
                                                                       │
                                                         commander-core: Answerer, agent_may_answer (pure)
```

- **`commander-control`** (`crates/control`, new): depends on core and engine. It parses and writes the protocol's
  messages, maps each tool to the engine, holds the `Player` and the session's log. It knows nothing of Tauri and owns
  no socket: it reads and writes a stream it is given, so its tests drive it on memory pipes over an engine composed
  with the fakes of `commander-testing`. It has a crate of its own because it brings a protocol and a suite of tests of
  its own (the rule of [`../../architecture/README.md`](../../architecture/README.md)).
- **The bridge** is a binary of `commander-control` (or a crate of its own, question 4): only the standard library and
  the relay.
- **`commander-app`** owns the listener: the menu action starts it on a thread with the engine's handle, the mark's
  events go through the one `Event` union (`AgentConnected`, `AgentCommand`, `AgentDisconnected`). The path of the
  socket comes from `commander-store`, the only crate that touches the data folder.
- **`commander-core`** gets `Answerer` and `agent_may_answer`; **`commander-engine`** gets the answerer on
  `answer_question`, the refusal and "every question while connected"; the crate guard
  (`scripts/check-crate-deps.ts`) gets the row of `commander-control` and a rule that only it and the app depend on it.

### How a hand check is written so an agent can run it

A check by hand keeps its table of acts (as 022's step 06/03 has), each row in a fixed form:

| Column | What it holds |
| --- | --- |
| # | the act's number |
| Stop | the stop that must have the user's yes in the chat before it (S1…), or none |
| Who | `agent`, `user` (a cable, a macOS prompt, Finder, System Settings) or `both` (the agent acts, the user looks) |
| Do | the tools and their arguments: actions by id, entries by name; a `user` act in words |
| Read and expect | what `read_window` or `read_report` must show, in the window's words |
| The user looks | what only eyes can tell (an icon, the hover, macOS's own words), or none |

- **The stops are the controller's in the chat**, as 022 defines them: the agent asks, waits for the user's own words,
  and a yes to one stop is not a yes to the next. The interface does not know the stops; the check does.
- **An act's destructive answer** is written as such: the agent runs the act up to the question, says so in the chat,
  and the user clicks it in the window; the agent then waits and reads the report.
- **Something else seen stops the list**, as now: the agent writes what it read, beside what was expected.
- The form is written in [`../../testing.md`](../../testing.md) ("Checks by hand"); its first use is the next check by
  hand on real files, or a re-run of 022's acts if the user wants them again (question 6).

### Testing

- **Negatives first**: the interface off (no socket, the bridge ends with its line); a second connection; a message too
  large, not parsed, of an unknown tool; a name not listed; a not-UTF-8 name; a wait that ends by its limit; an agent's
  Replace on the disk, a permanent delete's Confirm, a Resume, a no-Trash Delete and a lock cleared, each refused
  `needs-the-user` with the question still shown and nothing on the disk changed (`TreeSnapshot`); a confirmation
  turned off in the settings asked anyway while connected; the agent disconnecting while a question is open (the
  question stays the user's); the session ended while an operation runs (it runs on, as the user started it through
  the agent; question 5).
- **Core**: `agent_may_answer` on every question kind, answer and place, as a table.
- **Control**: the tools on an engine composed by `commander_app::compose` in sandbox mode with the fakes, as the
  sandbox runner composes it; **parity**: every sandbox case played through the interface gives the golden report of
  `fixtures/sandboxes/golden/` unchanged.
- **The connection**: the listener and the bridge on a socket in a temporary folder, its mode checked, a stale socket
  replaced, never the real data folder.
- **UI**: the mark, the list and Disconnect on the mocked core (Playwright), negatives first; a screenshot of the mark
  in each theme.

### Plans, roughly

1. **The rules**: `Answerer` and `agent_may_answer` in the core; the engine's refusal and "every question while
   connected"; the `Player` moved out of the e2e tests into `commander-control`, the sandbox runner on it, goldens
   unchanged.
2. **The tools**: the protocol's messages, the tools and reads above, the waits; the parity test.
3. **The connection**: the socket, the bridge, the menu action, one session, the docs' line for an agent's
   configuration; the bundle carries the bridge.
4. **The window**: the mark, the list, Disconnect, "answered by the agent" in the report; the dictionaries.
5. **The debug journal**: the `Trace` port, the null and the file trace, the executor's and the zones' steps written
   to it, the switch, the rotation, `read_trace`; its tests by a recording fake.
6. **Checks an agent can run**: the form in `docs/testing.md`, one check written in it and run by an agent with the
   user watching, the journal held against each act; the docs (architecture, privacy, deletion safety, dependencies,
   testing).

## Open questions

1. **The protocol's implementation**: our own, on `serde_json` (MIT OR Apache-2.0, already in the tree) and the
   standard library, for the few message kinds the tools need; or the protocol's official Rust library (its licence
   and its runtime read before it is proposed; it is expected to bring an async runtime, which the core avoids). The
   agent recommends our own: no new dependency, no runtime, and a message set small enough to test whole.
2. **Replace in a sandbox**: may the agent answer Replace inside a sandbox's `home`, where nothing of the user's is
   (recommended), or is every Replace the user's?
3. **What is exposed first**: the actions, navigation, selection, the question and the reads (recommended); or also the
   settings, behind their own yes?
4. **The bridge**: a binary in the app's bundle (recommended: one install, one version), or the app's own binary started
   with an argument (then plan 024's single instance must let it through).
5. **When the agent disconnects during an operation**: the operation runs on and its questions wait for the user
   (recommended), or it is cancelled?
6. **The first check in the new form**: 022's acts again on the disks, or the next plan's check by hand?
7. **In which builds**: every build, off by default (recommended, as 022's check runs a release build), or development
   builds only?
8. **The debug journal's switch**: its own, or the agent's; and whether a development build has it on by default.

## Decisions

1. **The request** (the user, 2026-12-16): a local control interface of the running app through which the agent clicks
   through the checks by hand itself, over a standard protocol through which agents call tools; the user watches and
   confirms. Planned as a draft, to be taken next after plan 022.
2. **The debug journal** (the user, 2026-12-16): every operation's steps written to a journal the agent can read to
   check what the core did, as a plan of 029 (not a plan of its own).

## Agent's calls (to check)

1. Drive the engine, not the web view: no screenshots, no pointer, no synthetic keys; the reads are the core's state in
   the window's words.
2. Actions by their `ActionId`, never by keys, so the user's rebinding changes nothing.
3. Entries by name in the panel's current rows, never by path; not listed is refused before the engine.
4. The answerer passed to the engine and the rule in the core, so the control crate cannot be the only guard.
5. While an agent is connected every question is asked, whatever the settings.
6. A Unix domain socket of the standard library in the data folder, `0600` in a `0700` folder; no port, no pairing code
   (the same user's programs could act on the files anyway; the opt-in, the mark and the rules above are the guard).
7. The interface on per launch, never stored; one agent at a time.
8. The session's log in memory only, gone with the session.
9. The e2e runner's player moved into `commander-control` and shared, so the tests prove what the agent uses.
10. A new crate `commander-control` and a bridge binary; Help menu "Let an agent control this window".
11. Waits at most 60 s each; rows read in windows of at most 500.
