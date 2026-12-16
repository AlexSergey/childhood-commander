# 029 — An agent drives the running app: design

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core, engine, control, operations,
store, testing, e2e, app, ui, scripts, docs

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
  hand check is written so that an agent can run it and the user only watches and confirms. Answered below.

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
  exposed in this plan (decision 5 below).
- Any network: no listener on a port, not even the loopback one; no remote agent.
- An agent that runs in the background or on its own: it acts only while the user has the interface on and only on the
  agent's calls during that session (rule 8 of [`../../rules.md`](../../rules.md)).

## Design

### What the agent can do: the tools

The tools are few and generic, so a new action of a module needs no new tool:

- **`run_command { panel, command }`**: any command the keymap, the menu bar or the context menu runs, by its id (a
  module's `ActionId` such as `file-operations.copy`, or a core command's id such as `select-all`, `sort-by-size` or
  `eject-zone`), never by its key, so a key the user rebound changes nothing for the agent. The list comes from the
  same source as the command palette (`Engine::find_commands`): `list_commands` gives every command the agent may run
  with its words and whether it applies now. Eject (plan 022), select by mask and the sorts are commands like the
  others.
- **Navigation**: `open_zone { panel, zone }`, `open { panel, name }`, `open_parent`, `activate_panel`.
- **The cursor and the selection by name**: `put_cursor { panel, name }`, `select { panel, names }`. An entry is named
  as the panel lists it, never by a path: the interface finds the `EntryId` in the panel's whole listing, and a name
  the panel does not list is refused `not-listed` before the engine is asked. A name the panel shows twice (two names
  that are not UTF-8 may be shown alike) takes the row's index too, else it is refused `ambiguous-name`.
- **The question**: `answer { question, answer, forAll, values }` under the rules of "Safety" below;
  `cancel_operation`.
- **Waiting**: `wait_until { what, limit }`, where `what` is one of: the operation ended, a question is asked, the
  panel listed its folder, the zones changed. The limit is at most 60 s; a wait that ends by it says so and changes
  nothing. Waits replace sleeps: the e2e runner's barrier (the active panel activated again, every event before it seen)
  closes every command, so a read after a command sees its effect. The barrier is the engine's
  `activate_panel_again`, which tells the panel active under the engine's lock and changes nothing, so a user's switch
  of the panels between the player's read and the barrier is never undone.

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

- **Off by default** in every build; turned on by the user for one launch by a switch of its own, never stored, in the
  Help menu (decision 10); an agent reads it but never turns it on. It writes a file in the app's own data folder, one
  per run, rotated by count and size; never
  a file's contents, never the user's names outside the paths of the run itself; the privacy rule
  ([`../../restrictions/README.md`](../../restrictions/README.md)) is checked against it.
- **One writer**: a `Trace` port of the core, passed to the executor and the zones' engine as the clock and the Trash
  are; the null trace when off, so the operations' code has no branch of its own and the tests use a recording fake.
- **Read** by the agent (`read_trace`), by the user in any text editor (the viewer is plan 013's), and by a hand
  check, which holds the journal against what the act must have done ("on msdos: three renames, no swap asked").
- It is not the report: the report stays the user's words; the journal is for checking the core.


The window draws only what the core gives (rule of [`../../../CLAUDE.md`](../../../CLAUDE.md), "No business logic in
the UI"), so the core's state worded is what the screen says. What only the web view holds (the scroll, the focus ring,
a notice shown on hover, an icon) is not read: a check that needs it says "the user looks". Rows are given in windows
of at most 256 (`first`, `count`, the engine's `MAX_WINDOW`), read without moving the window the panel shows.

### Turned on by the user, local only, a mark while connected

- **Off by default, per launch**: "Let an agent control this window" in the Help menu (an action of the app, in the
  palette too) turns it on; it is never stored, so every launch starts with it off. Turning it off, quitting, or the
  mark's Disconnect ends it.
- **Local only**: the app listens on a Unix domain socket of the standard library, mode `0600`, in a folder of its own
  of mode `0700` in the user's own temporary folder of macOS (the data folder's path is too long for a socket's);
  nothing else. No port, no loopback address, no crate of the network: the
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
  disk; Resume, which writes into an existing file, on a real disk; the Confirm of a delete to the Trash on a real
  disk; the Confirm of a permanent delete; the Delete of the no-Trash question; any answer of the protected question
  but Skip and Cancel; any answer but Cancel to the quit question and to a user command's question. "A real disk" is
  every place outside a sandbox's `home` (plan [004](../004-sandbox/readme.md)): in a sandbox an agent may answer
  Replace and its kin and confirm a delete to the Trash, never a permanent delete, a no-Trash Delete or a lock cleared
  (decision 4).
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
play, wait, the barrier; the report lines stay the runner's), and both use it: the sandbox runner and the interface. So
the tests prove the player that the agent uses, and an agent playing a sandbox case gets the report the runner gets.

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
  messages, maps each tool to the engine, holds the `Player` and notes each call in the engine's session. It knows
  nothing of Tauri and owns no socket: it reads and writes a stream it is given, so the tests drive it on memory pipes
  over an app composed in sandbox mode with the fakes (in `commander-e2e`). It has a crate of its own because it brings
  a protocol and a suite of tests of its own (the rule of
  [`../../architecture/README.md`](../../architecture/README.md)).
- **The bridge** is a binary of `commander-control`, shipped in the app's bundle (decision 6): only the standard library
  and the relay.
- **`commander-app`** owns the listener: the menu action starts it on a thread with the engine's handle, the mark's
  events go through the one `Event` union (`AgentConnected`, `AgentCommand`, `AgentDisconnected`). The socket is in
  the user's temporary folder, not the data folder (agent's call 13).
- **`commander-core`** gets `Answerer` and `agent_may_answer`; **`commander-engine`** gets the answerer on
  `answer_question`, the refusal and "every question while connected"; the crate guard
  (`scripts/check-crate-deps.ts`) gets the row of `commander-control` and a rule that only the app and the e2e tests
  depend on it.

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
  hand on real files: plan 022's acts left for later, written in it and run as this plan's last step (decision 8).

### Testing

- **Negatives first**: the interface off (no socket, the bridge ends with its line); a second connection; a message too
  large, not parsed, of an unknown tool; a name not listed; a not-UTF-8 name; a wait that ends by its limit; an agent's
  Replace on the disk, a permanent delete's Confirm, a Resume, a no-Trash Delete and a lock cleared, each refused
  `needs-the-user` with the question still shown and nothing on the disk changed (`TreeSnapshot`); a confirmation
  turned off in the settings asked anyway while connected; the agent disconnecting while a question is open (the
  question stays the user's); the session ended while an operation runs (it runs on, as the user started it through
  the agent; decision 7).
- **Core**: `agent_may_answer` on every question kind, answer and place, as a table.
- **Control**: the tools on an engine composed by `commander_app::compose` in sandbox mode with the fakes, as the
  sandbox runner composes it; **parity**: every sandbox case played through the interface gives the golden report of
  `fixtures/sandboxes/golden/` unchanged.
- **The connection**: the listener and the bridge on a socket in a temporary folder, its mode checked, a stale socket
  replaced, never the real data folder.
- **UI**: the mark, the list and Disconnect on the mocked core (Playwright), negatives first; a screenshot of the mark
  in each theme.

### Plans, roughly

Six plans, split into their steps in "Implementation", "Plans" below.

## Implementation

Written on 2026-12-16 from the code at `c4e3c601` (plan 022 merged), after the user's decisions 3 to 10 below. Every
contract here is exact: a step that needs a change to it changes it here first, in the same commit, and names it in its
plan's conclusions. A step reads the files it changes again. The protocol is the Model Context Protocol (MCP): its
messages are JSON-RPC 2.0, one per line on a stream (its transport over a program's standard input and output); only
what the tools need of it is built.

### What exists and this plan changes

- **Every command the UI sends is a method of `Engine`** (`crates/engine/src/engine.rs`) that returns at once; long
  work reports through the one `Event` union. The e2e runner (`crates/e2e/tests/it/sandboxes/run.rs`) already drives
  the engine as the agent will: it finds an entry by name in the panel's rows, calls the method, waits for the step's
  end (`End`), lists the touched panels again, and closes with the barrier (the active panel activated again). Its
  `Player` holds that and the lines of the goldens together, in a test.
- **`answer_question`** does not know who answers. `EngineQuestions::ask` (`crates/engine/src/questions.rs`) answers a
  confirmation the settings turned off (`Confirmation::setting`, `SettingsState::confirms`) with Confirm, unasked.
- **`show_rows`** moves the window of rows the UI asked for (its viewport); `MAX_WINDOW` is 256. An agent must read rows
  without moving it.
- **No operation says how it went** but by its report. `Executor` and `ZoneExecutor` get their ports in `DiskPorts {
  trash, copier, volumes }` (`crates/operations/src/executor.rs`), built once by `compose`.
- **The app opens nothing but the window**; nothing in the tree listens. A Unix socket's path holds 104 bytes on macOS,
  and the data folder's path alone is about 100.

### Where the code lives

| Crate | What |
| --- | --- |
| `commander-core` | `agent.rs` (`Answerer`, `AgentPlace`, `AskedBy`, `agent_may_answer`, `AgentSessionId`, `AgentLine`, `AgentOutcome`, `AgentView`), `trace.rs` (`Trace`, `TraceRun`, `RunTrace`, `TraceStep`, `TraceAct`, `TraceResult`, `TraceEnd`, `NullTrace`, `Journal`, `JournalRead`, `JournalPage`, `JournalError`), `event.rs`, `command.rs` (`Snapshot.agent`), `keymap.rs`, `commands.rs`, `error.rs`, texts |
| `commander-engine` | `agent.rs` (the session, the refusal, the log, the switches), `questions.rs`, `operations.rs` (the report's line), `menus.rs` (the two checks), `engine.rs` (the methods) |
| `commander-control` (new, `crates/control`) | `player.rs` and `player/` (`Player`, `Call`, `End`, `Witness`, `Given`, `plays`), `protocol.rs` (JSON-RPC), `session.rs` (`Session`, `serve`), `tools.rs` and `tools/` (one file per group: reads, acts, answer, wait, refused), `words.rs` (the reads worded), `place.rs` (the socket's names, shared with the bridge), `src/bin/bridge.rs` |
| `commander-operations` | `RunTrace` in `Run` and `ZoneRun`; `DiskPorts.trace`; the steps written in `deletion.rs`, `executor/` and `zones/` |
| `commander-store` | `journal.rs` and `journal/` (`FileJournal`: the files, the rotation, the reads) |
| `commander-testing` | `RecordingTrace` |
| `commander-app` | `control.rs` and `control/` (`SocketPlace`, `SocketError`, `AgentControl`: the listener and the session's thread, `AgentSwitch`: the Help menu's switch), `compose.rs` (`Composition.agent_place`; the journal given to both ports, no field of its own), three commands |
| `commander-e2e` | the runner on `commander_control::Player`; `tests/it/agent/` (the tools on a composed app, the parity) |
| `app/ui` | `ipc` (three commands), `state` (the agent), `logic/use-agent.ts`, the kit's `AgentMark` and `AgentLog`, `en.json` |
| `scripts` | `check-crate-deps.ts` (the row, the allowlist), `build-bridge.ts` |

**Dependencies.** None new. `commander-control` uses `commander-core`, `commander-engine`, `serde` and `serde_json`
(MIT OR Apache-2.0, in the tree), `thiserror` and the standard library's `std::os::unix::net`; its dev dependency is
`commander-testing`. The bridge is the standard library alone. No async runtime, no crate of the protocol, no crate of
the network: `deny.toml`'s bans stay as they are. [Dependencies](../../dependencies.md) gains the crate's row and the
binary in the step that makes each.

**Guards.** `scripts/check-crate-deps.ts`: the row `['commander-control', ['commander-core', 'commander-engine']]`, and
a rule that only `commander-app` and `commander-e2e` depend on `commander-control`. `DELETION_POINT_ALLOWLIST` gains
`app/tauri/src/control/socket.rs` 1 (removes only a socket of this user in our own `0700` folder) and
`crates/store/src/journal/rotate.rs` 1 (removes only a `NNNNNN.jsonl` of the journal's folder), as
`crates/store/src/atomic.rs` has its row for the app's own files. `clippy.toml` gains `disallowed-types` for
`std::net::TcpListener`, `std::net::TcpStream` and `std::net::UdpSocket` ("no port, not even the loopback one"), proved
by a line the lint refuses.

### The core: who answers (`commander-core`, `agent.rs`)

```rust
/// Who answers a question: the window's user, or the agent of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answerer { User, Agent { session: AgentSessionId } }

/// Where an agent's session acts. `Sandbox` only for a sandbox build (`Mode::Sandbox`): every write is in its `home`.
/// A dry run and a release build are `RealDisk`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum AgentPlace { Sandbox, RealDisk }

/// Who asked, as the rule needs it: the engine maps its `Asker` to it (`Mask`, `Compare`, `SaveList` → `Dialog`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskedBy { Operation, Action, Dialog, Program, Quit }

/// Pure: whether an agent may give `answer` to `question`, asked by `asked_by`, in `place`. It does not check that
/// the answer is offered: `Question::check` does, after it.
pub fn agent_may_answer(question: &Question, asked_by: AskedBy, answer: AnswerKey, place: AgentPlace) -> bool;
```

| Asked by, question | Answer | Sandbox | Real disk |
| --- | --- | --- | --- |
| any | Cancel | yes | yes |
| `Program`, `Quit` | any other | no | no |
| `Delete { mode: Permanent }` (the no-Trash question too) | Confirm | no | no |
| `Delete { mode: Trash }` | Confirm | yes | no |
| `Protected` (locked, read only, another user's) | Skip, SkipAll | yes | yes |
| `Protected` | any other | no | no |
| `Conflict` (the phone's "delete the old one first" too) | Replace, ReplaceIfOlder, ReplaceIfSizeDiffers, Resume (`writes_over`) | yes | no |
| `Conflict` | Skip, SkipAll, KeepBoth, RenameExisting, Compare | yes | yes |
| `Error` | Retry, Skip, SkipAll | yes | yes |
| `Transfer` (copy, move, drop), `Form`, `Notes` | Confirm | yes | yes |

The session and what the window lists of it:

```rust
/// The number of an agent's session in this launch, from 1.
#[serde(transparent)] #[ts(type = "number")]
pub struct AgentSessionId(u32);

/// One command of the agent as the window lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentLine {
    /// From 1 in the session.
    pub number: u32,
    /// `core.agent.tool.<tool>`.
    pub tool: Text,
    /// Its arguments as the agent gave them: a panel's word, names, an id; a secret field's value never.
    pub details: Vec<String>,
    pub outcome: AgentOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum AgentOutcome { Done, Refused { reason: Text }, Running, NotReached }

/// The session the window shows: its lines, the newest last, at most `AGENT_LINES`; `dropped` older ones not kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentView { pub session: AgentSessionId, pub place: AgentPlace, pub lines: Vec<AgentLine>, pub dropped: u32 }

pub const AGENT_LINES: usize = 500;
```

- **`Snapshot.agent: Option<AgentView>`**, `None` with no session.
- **Events**, in the one union, with their wire forms:
  - `Event::AgentConnected { agent: AgentView }` → `{"type":"agent-connected","agent":{"session":1,"place":"real-disk",
    "lines":[],"dropped":0}}`;
  - `Event::AgentCommand { line: AgentLine }` → `{"type":"agent-command","line":{"number":3,"tool":{"key":
    "core.agent.tool.open","args":{}},"details":["left","docs"],"outcome":{"kind":"done"}}}`;
  - `Event::AgentDisconnected { session: AgentSessionId }` → `{"type":"agent-disconnected","session":1}`.
- **`KeyCommand::ToggleAgentControl`** (`toggle-agent-control`) and **`KeyCommand::ToggleDebugJournal`**
  (`toggle-debug-journal`): the UI's, as `EjectZone` is; `Applies::Anywhere`; in the Help menu, group 1, places 0 and 1
  (`MenuPlace::new(MenuId::Help, 1, 0)` and `(…, 1, 1)`), in the palette, no key. Their items are checked
  (`menu_bar_of`'s `checked`) from the engine's switches.
- **`CommandError`** gains `NeedsTheUser { question: QuestionId }` (`needs-the-user`), `AgentConnected`
  (`agent-connected`), `NoAgent` (`no-agent`), `ControlOff` (`control-off`), `ControlUnavailable { detail: String }`
  (`control-unavailable`) and
  `JournalUnreadable { detail: String }` (`journal-unreadable`), each with its `core.error.*` text.

### The engine (`commander-engine`)

```rust
impl Engine {
    /// The menu's check of "Let an agent control this window": the app calls it once its socket listens (`true`) or is
    /// gone (`false`). Off ends a session (`AgentDisconnected`). `MenuChanged` when the check changes.
    pub fn set_agent_listening(&self, on: bool) -> Result<(), CommandError>;
    /// A session begins: `AgentConnected` with its view. `ControlOff` while not listening, `AgentConnected` (the error)
    /// while one is open.
    pub fn agent_connected(&self, place: AgentPlace) -> Result<AgentSessionId, CommandError>;
    /// The session ends, whoever ends it (the agent, Disconnect, the switch, the quit): `AgentDisconnected`; a session
    /// already ended does nothing. Its open question stays shown, for the user; a running operation runs on.
    pub fn agent_disconnected(&self, session: AgentSessionId);
    /// Lists one command of `session` in the window: numbered, `AgentCommand`; the oldest line goes past
    /// `AGENT_LINES`. `NoAgent` for a session that is not the open one.
    pub fn agent_note(&self, session: AgentSessionId, tool: Text, details: Vec<String>, outcome: AgentOutcome)
        -> Result<(), CommandError>;
    /// `answer_question` for `by`. An agent's answer: `NoAgent` for a session not open; then, the question being the
    /// shown one, `NeedsTheUser` when `agent_may_answer` refuses (nothing changes, no event); then as the user's.
    pub fn answer_as(&self, by: Answerer, id: QuestionId, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer>)
        -> Result<(), CommandError>;
    /// `count` rows of `panel`'s listing from `first`, `count` clamped to `1..=MAX_WINDOW`; a `first` past the listing
    /// gives no row. The panel's window, its cursor and its events do not change.
    pub fn rows(&self, panel: PanelId, first: u32, count: u32) -> Result<RowWindow, CommandError>;
    /// Whether the agent may give `answer` to the shown question `id` in `place` (`agent_may_answer` with the
    /// question's asker): a read, no event. `UnknownQuestion` when `id` is not shown. (02/02: `agentMay`.)
    pub fn agent_may(&self, id: QuestionId, answer: AnswerKey, place: AgentPlace) -> Result<bool, CommandError>;
    /// The journal's switch (`Ports.journal`): `MenuChanged` when the check changes; `JournalUnreadable` when the
    /// folder cannot be made.
    pub fn set_debug_journal(&self, on: bool) -> Result<(), CommandError>;
    /// A page of the journal.
    pub fn journal(&self, read: JournalRead) -> Result<JournalPage, CommandError>;
    /// (Final fix wave.) The snapshot without recording the menus and the button bar sent: the reads of every reader
    /// but the UI (the session, the player, the words). `snapshot` stays the UI's (`hello`), which records them.
    pub fn peek(&self) -> Result<Snapshot, CommandError>;
    /// (Final fix wave.) The open session's id, a cheap read: `Session::is_open` and `AgentSwitch::disconnect`.
    pub fn agent_session(&self) -> Result<Option<AgentSessionId>, CommandError>;
    /// (Final fix wave.) The player's barrier: `ActivePanelChanged` for the panel active under the lock; nothing
    /// changes.
    pub fn activate_panel_again(&self) -> Result<(), CommandError>;
}
```

- **Two readers of the state**: `Engine::snapshot` records the availability and the button bar it gives, so the next
  change is told against them (`MenuChanged`, `ButtonsChanged`); a read of the control between a change and its
  sending would eat those events, so every reader but the UI reads by `peek`.

- `answer_question` keeps its signature (the IPC's) and calls `answer_as(Answerer::User, …)`: one path.
- **Every question is asked while a session is open**: in `EngineQuestions::ask` the settings' skip applies only when
  `state.agent.session` is `None`. The rule lives there alone.
- **The report says it**: an agent's accepted answer to a question of `Asker::Operation(id)` is kept in the session's
  state; when that operation ends, the engine adds to its report, before `Event::operation_finished`, one
  `ReportLine { kind: LineKind::Note, text: core.report.answered-by-agent { question: List([title]), answer:
  List([label]) } }` per answer, in order. A Cancel by the agent is such a line too.
- `State.agent: AgentState { listening: bool, journal: bool, next: u32, session: Option<Session>, answered:
  Vec<(OperationId, Text, Text)> }`; `Session { id, place, lines: VecDeque<AgentLine>, dropped: u32 }`. `answered`
  is the state's, not the session's: an operation that runs on after the agent left still says who answered
  (decision 7). Nothing of it is stored; a new engine starts with both switches off. `journal` is made with the
  session (01/02, ruling C6) and read first by 05/04's check, so it carries `#[expect(dead_code)]` until then.
- `Ports` gains `journal: Arc<dyn Journal>`; the engine's tests give it `NullTrace` (always off, empty pages;
  `set_on(true)` refuses `Unreadable { detail: "no journal" }`). `crates/core/src/trace.rs` is made by 01/02 with the
  reader's half (`Journal`, `JournalRead`, `JournalPage`, `JournalError`, `NullTrace`); 05/01 adds the writer's half.

### The control crate (`commander-control`)

`#![forbid(unsafe_code)]`; it knows nothing of Tauri and owns no socket: `serve` reads and writes the streams it is
given.

**The player** (moved from the runner in 01/03, the runner's lines and goldens left where they are):

```rust
/// Plays commands on the engine as a person would and waits for each to end.
pub struct Player<'e> { /* engine, events: Receiver<Event>, guard: Duration, the running operation's panels, … */ }

/// Told every event the player receives; `true` when it says something a step may wait for. The runner writes its
/// golden lines in one; the session's is `Silent`.
pub trait Witness {
    fn saw(&mut self, event: &Event) -> bool;
    /// The runner's needs, each with an empty default (01/03): a refusal told before the barrier, a sizing waited
    /// for, a panel listed again after an operation, and whether the caller takes over a step's end (its phones).
    fn refused(&mut self, _refusal: &Refusal) {}
    fn settling(&mut self, _panel: Option<PanelId>) {}
    fn listed_again(&mut self, _panel: PanelId, _view: &PanelView) {}
    fn takes_over(&mut self) -> bool { false }
}
pub struct Silent;

pub enum Call<'a> {
    Open { panel: PanelId, entry: EntryId }, Parent { panel: PanelId }, Cursor { panel: PanelId, entry: EntryId },
    Toggle { panel: PanelId, entry: EntryId }, Activate { panel: PanelId },
    Command { panel: PanelId, command: &'a KeyCommand }, OpenZone { panel: PanelId, zone: ZoneId },
    ZoneAct { zone: ZoneId, act: ZoneAct },
    Answer { by: Answerer, question: QuestionId, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer> },
    Cancel { operation: OperationId },
    // The runner's alone, never a tool's:
    Setting(SettingUpdate), Keymap(KeymapEdit), UserCommands(UserCommandsEdit),
    RunUserCommand { panel: PanelId, command: UserCommandId },
}

pub enum Played { Done, Refused(Refusal), Running }

#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    NotListed { panel: PanelId, name: String }, AmbiguousName { panel: PanelId, name: String, rows: Vec<u32> },
    NoSuchZone { name: String }, AmbiguousZone { name: String }, NotACommand { command: KeyCommand },
    NotAField { field: String }, WrongValue { field: String }, NoBarrier,
    /// The engine's events ended, or the session played for (`of_session`) ended.
    Disconnected, Engine(CommandError),
}

/// A field's value as a step or a tool gives it; `typed` types it by the shown field's kind.
pub enum Given { Text(String), Check(bool) }
pub fn typed(values: &BTreeMap<String, Given>, question: &QuestionView) -> Result<Vec<FieldAnswer>, PlayError>;
/// Whether a `KeyCommand` calls the core; `core_call` keeps `_ => None`, so a new command is `NotACommand`.
pub fn plays(command: &KeyCommand) -> bool;
/// Whether a panel's view shows no sizing, count or list read under way: what ends the wait for a sizing (01/03: the
/// runner's witness writes only the first unsettled view of one, by the same rule).
pub fn settled(view: &PanelView) -> bool;

impl<'e> Player<'e> {
    pub fn new(engine: &'e Engine, events: Receiver<Event>, guard: Duration) -> Self;
    /// Plays for `session`: its `AgentDisconnected`, seen by any wait or `catch_up`, ends the wait with
    /// `Disconnected`, and every later call too (ruling C7).
    pub fn of_session(self, session: AgentSessionId) -> Self;
    pub fn engine(&self) -> &'e Engine;
    /// The runner's own steps (its cables, its zone acts) wait by these: the next event, the barrier, the panels of
    /// the operation that just ended.
    pub fn next(&mut self, witness: &mut dyn Witness) -> Result<(), PlayError>;
    pub fn barrier(&mut self, witness: &mut dyn Witness) -> Result<(), PlayError>;
    pub fn take_ended(&mut self) -> Vec<PanelId>;
    /// Every event already received told `witness`, waiting for none (02/02: a read sees what ended before it).
    pub fn catch_up(&mut self, witness: &mut dyn Witness);
    /// The entry `name` (and `row`, its index in the listing, when two rows show it) in `panel`'s whole listing,
    /// read by `Engine::rows` a window at a time.
    pub fn entry(&self, panel: PanelId, name: &str, row: Option<u32>) -> Result<EntryId, PlayError>;
    /// The zone whose tab shows `name`.
    pub fn zone(&self, name: &str) -> Result<ZoneId, PlayError>;
    /// Runs `call`, waits for its `End`, the touched panels listed again and the barrier. `Running` when the end has
    /// not come within the guard: nothing is undone, the caller waits again.
    pub fn play(&mut self, call: Call<'_>, witness: &mut dyn Witness) -> Result<Played, PlayError>;
    /// Waits for `until` at most `limit`, then the barrier; `false` when the limit came first.
    pub fn wait(&mut self, until: Until, limit: Duration, witness: &mut dyn Witness) -> Result<bool, PlayError>;
    /// The last `OperationFinished` seen, if any.
    pub fn last_report(&self) -> Option<&Event>;
}

pub enum Until { OperationEnded, QuestionAsked, PanelListed { panel: PanelId }, ZonesChanged }
```

`End`, `settled`, `core_call` and the waits for a list saved, a user command and a sort move with it; the runner's
`Player` keeps its lines, its phones, its disks and the JSON of the UI's cases and plays through this one with its
`Witness`. A `KeyCommand` with no core call (`OpenSettings`, `ShowKeys`, `UserMenu`, `ShowMenu`, `ContextMenu`,
`OpenPalette`, the two toggles) is `NotACommand`. The guard: 10 s in the runner (as `GUARD` today), 60 s in a session.

**The protocol** (`protocol.rs`): one JSON object per line, UTF-8, `\n` ended.

| Method | Params | Result |
| --- | --- | --- |
| `initialize` | `{ protocolVersion, capabilities, clientInfo }` | `{ protocolVersion, capabilities: { tools: { listChanged: false } }, serverInfo: { name: "childhood-commander", version }, instructions }` |
| `notifications/initialized` | — | none (a notification) |
| `ping` | — | `{}` |
| `tools/list` | `{ cursor? }` | `{ tools: [{ name, description, inputSchema }] }`, one page |
| `tools/call` | `{ name, arguments }` | `{ content: [{ type: "text", text }], structuredContent, isError }` |

- **Versions**: `2025-06-18`, `2025-03-26`, `2024-11-05`; the one asked when known, else `2025-06-18`. `text` is the
  structured result written as JSON, for a client that reads only text. `instructions` says in two sentences what the
  window is and that a destructive answer may be the user's.
- **Refused before the engine**, as JSON-RPC errors: not JSON `-32700` (`id` null); not an object, an array (a batch),
  no `"jsonrpc":"2.0"`, a line over 1 MiB (read up to its `\n`, never kept) `-32600`; a request but `initialize` and
  `ping` before `initialize` `-32600`; an unknown method `-32601`; `tools/call` with an unknown tool, or arguments that
  do not fit the tool's schema (a missing field, another type, a field the schema lacks) `-32602`. A second connection
  is answered `-32001` "Another agent is connected to this window." and closed. The session goes on after each.
- **A call of an ended session**: a `tools/call` on a session the engine no longer holds open (the switch turned off,
  Disconnect, the quit) is refused `disconnected` before anything is read or played, and no line is noted (the engine
  has no session to note it in).
- **A tool's refusal** is a result with `isError: true` and `structuredContent: { code, message }`: the engine's
  `Refusal` code and its words (`needs-the-user`, `not-applicable`, `busy`, …), or the control's own: `not-listed`,
  `ambiguous-name`, `no-such-zone`, `ambiguous-zone`, `not-exposed`, `unknown-command`, `no-question`,
  `no-operation`, `disconnected`. Every call, refused or not, is an `agent_note` with its outcome.

**The tools** (`tools/list` in this order; `panel` is `"left"` or `"right"`; every schema has
`additionalProperties: false`):

| Tool | Arguments | Result (`structuredContent`) |
| --- | --- | --- |
| `read_window` | `panel?`, `first?` (≥ 0, 0), `count?` (1–256, 100) | `{ active, panels: { left, right }, zones, question, operation, agent }` (below) |
| `read_report` | — | `{ operation, outcome, summary, lines: [{ kind, text }], reason? }` or `{ none: true }` |
| `read_log` | `from?` (≥ 1) | `{ lines: [{ number, tool, details, outcome }], dropped }` |
| `read_trace` | `run?`, `from?` (≥ 0; lines count from 1, and 0 reads from the first too), `limit?` (1–500, 200) | `{ on, runs, run, lines: [string], next }` |
| `list_commands` | `query?` | `{ commands: [{ id, title, keys, menu: [string], enabled }] }` |
| `run_command` | `panel`, `command` (an action's or a core command's id) | the acted result |
| `open_zone` | `panel`, `zone` (the tab's name) | the acted result |
| `open` | `panel`, `name`, `row?` | the acted result |
| `open_parent` | `panel` | the acted result |
| `activate_panel` | `panel` | the acted result |
| `put_cursor` | `panel`, `name`, `row?` | the acted result |
| `select` | `panel`, `names`: 1–1000 of `string` or `{ name, row }` (`row` 0–4294967295, `protocol::ROW`) | the acted result |
| `answer` | `question`, `answer` (an `AnswerKey`), `forAll?`, `values?` (`{ field: string or boolean }`) | the acted result |
| `cancel_operation` | — | the acted result |
| `wait_until` | `what` (`operation-ended`, `question-asked`, `panel-listed`, `zones-changed`), `panel?`, `limitMs?` (1–60 000, 10 000) | `{ reached }` |

- **The acted result**: `{ outcome: "done" | "running", question?, report? }`: the question shown after it and the
  report of an operation that ended during it, both as `read_window` and `read_report` give them. `running`: the
  command's end did not come within 60 s; nothing was undone.
- **`read_window`'s words**: every `Text` worded by `Dictionary::words` in the window's locale; sizes in bytes and
  dates in seconds since 1970, as numbers (the UI formats those in the user's locale). A panel: `{ zone, folder:
  [segment], rows: { first, total, entries: [{ name, row, kind, size, modified, selected, hidden }] }, cursor:
  { name, row } | null, selected, status, notice, stale }` (`notice`: the reason of the panel's last `OpenFailed` the
  session saw, until it lists another folder; with `panel` given, the other panel is `null`). A zone: `{ name, kind,
  space, notice, readOnly, mounted }` (`ZoneView` has no state: its `notice` says why it cannot be used).
  The question: `{ id, title, message, danger, body, answers: [{ key, label, agentMay }], forAll, fields: [{ id, kind,
  label, value }], problems }` (`agentMay` is `agent_may_answer`'s, so the agent knows before it asks; a secret's
  value is never given). The operation: `{ id, title, phase, items, bytes }`. `agent`: `{ session, place }`.
- **`run_command`'s ids**: an id with a dot is a module's action (`ActionId::parse`); another is a core command's
  (`core_commands()`). **Not exposed** (`not-exposed`): `open-settings`, `show-keys`, `user-menu`, `show-menu`,
  `context-menu`, `open-palette`, `toggle-button-bar`, `toggle-folders-first` (stored settings), `quit`,
  `toggle-agent-control`, `toggle-debug-journal` (each added to the list by the step that makes it, 03/02 and 05/04;
  the list is looked at before any lookup, ruling C8); a user command is never one (`unknown-command`).
  `list_commands` lists only what may run: an action, a core command that `plays` and is not in the list, and
  `eject-zone`, which is played as `Call::ZoneAct` on the panel's zone (`End::ZoneActed`).
- **`answer`'s values** are typed by the shown field's kind (the runner's `answer::typed`, moved): a text, a choice's
  value, a secret, a check's boolean.

**The session** (`session.rs`):

```rust
/// One agent's session on `engine`: `agent_connected` first, `agent_disconnected` when the input ends, the output
/// fails, or the engine says the session ended (Disconnect, the switch).
pub fn serve(engine: &Engine, place: AgentPlace, input: impl BufRead, output: impl Write) -> Result<(), ControlError>;

/// The answer to one line: `None` for a notification. `serve` loops it; the tests call it.
pub struct Session<'e> { /* engine, id, place, player, protocol (initialized), notices */ }
impl<'e> Session<'e> {
    pub fn open(engine: &'e Engine, place: AgentPlace) -> Result<Self, ControlError>;
    /// 02/03: another guard than `SESSION_GUARD` (60 s), for a test's held run.
    pub fn open_with_guard(engine: &'e Engine, place: AgentPlace, guard: Duration) -> Result<Self, ControlError>;
    /// 02/04: on a receiver subscribed before, so the parity's runner settles the panels on the same stream.
    pub fn open_on(engine: &'e Engine, place: AgentPlace, events: Receiver<Event>) -> Result<Self, ControlError>;
    pub fn id(&self) -> AgentSessionId;
    /// Whether the engine still has this session open; `serve` ends when it has not.
    pub fn is_open(&self) -> bool;
    pub fn answer(&mut self, line: &[u8]) -> Option<Vec<u8>>;
    /// 02/02: `answer`, every event told `witness` too (the parity's runner).
    pub fn answer_with(&mut self, line: &[u8], witness: &mut dyn Witness) -> Option<Vec<u8>>;
    /// 02/04: the session's own player, for a step with no tool.
    pub fn player(&mut self) -> &mut Player<'e>;
}
/// Dropping a session ends it (`agent_disconnected`; nothing when the engine ended it already).
impl Drop for Session<'_> { fn drop(&mut self); }
/// The one line a second connection gets: `-32001`, "Another agent is connected to this window.", `id` null.
pub fn another_agent() -> Vec<u8>;

#[derive(Debug, thiserror::Error)]
pub enum ControlError { Refused(Refusal), Io(#[from] std::io::Error) }
```

### The connection (`commander-app`, `control/`)

- **The place**: the folder `childhood-commander` of `std::env::temp_dir()` (the user's own temporary folder of macOS,
  itself `0700`), made `0700` when missing; the socket `release.sock` in a release build, `dev.sock` in a development
  build (the names in `commander_control::place`, which the bridge uses too). `SocketPlace::of(folder: &Path, build:
  Build) -> Result<SocketPlace, SocketError>` refuses a path over 103 bytes, a parent the group or others may write
  (`SharedParent`, "<parent> may be changed by others", nothing made), a folder that is a link, not a folder, not ours
  (`commander_macos::effective_uid`), not `0700` or of another owner than its parent's (`SharedParent` too); the
  parent's rule is `commander_control::place::vouched_by_parent`, the bridge's too. With `TMPDIR=/tmp` the switch is
  refused and stays off. `SocketError` is the app's own (`thiserror`), told to the user as
  `CommandError::ControlUnavailable { detail }`.
- **`AgentControl`**: `start(place: SocketPlace, serve: Arc<dyn Fn(UnixStream) + Send + Sync>, deaf: Box<dyn FnOnce() +
  Send>) -> Result<AgentControl, SocketError>`, `listening(&self) -> bool`, `disconnect(&self) -> bool` (the open stream
  shut both ways) and `stop(self)`; held while on by **`AgentSwitch`** (managed by Tauri: the temporary folder read once
  at `setup`, the composition's place, `turn_on`, `turn_off`, `disconnect`, `quit`). At start: a path that exists is
  looked at without following it; a socket of this user that refuses a connection is stale and removed; one that answers
  is another copy of the app (`ControlUnavailable`, "another copy of the app lets an agent in"); anything else is never
  removed and refuses. Then `UnixListener::bind`, the socket set to `0600`, the thread `commander-control` accepts: one
  connection at a time on the thread `commander-agent`; a second gets its `-32001` line. The socket's device and inode
  are kept right after the bind. `stop`: the flag, the open stream shut down both ways; while the path still holds that
  socket, one connection of its own to wake the accept and the thread `commander-control` joined once it tells its end
  within 2 s (`STOP_WAIT`, before the engine's 5 s of `shut_down`, so a stuck thread makes the quit 2 s longer; else it
  is left; never `commander-agent`: a wait of its session ends by the engine's `AgentDisconnected`, ruling C7); the
  socket removed only while the path still holds it. Both threads run inside `catch_unwind`; the second connection's
  line is written with a write timeout of 1 s. 16 errors of `accept` in a row (`ACCEPT_ERRORS`; a connection taken
  counts again from 0), or a panic of its loop, end the listening, shut the agent's open stream, and then tell `deaf`:
  the command's `deaf` calls `set_agent_listening(false)`, so the menu's check goes off, and the next `turn_on` puts the
  ended listener away and starts anew.
- **Commands** (`app/tauri/src/commands.rs`): `set_agent_control { on: bool }` (on: `AgentControl::start` with the
  place of the composition (`Composition.agent_place`, from its mode), then `set_agent_listening(true)`; off: `stop`,
  then `set_agent_listening(false)`; on while on and off while off change nothing); `disconnect_agent {}` (shuts the
  open stream, then `agent_disconnected` of the open session, so the mark goes at once; `NoAgent` with none; the
  listener stays on), both 03/02 (the handler 40 → 42); and `set_debug_journal { on: bool }`, 05/04 (→ 43). Each
  `Result<(), Refusal>`. At the quit `AgentSwitch::quit` (`stop`, then `set_agent_listening(false)`) runs before
  `shut_down`.
- **The bridge** (`crates/control/src/bin/bridge.rs`, `commander-control-bridge`): `[--development] [--socket <path>]`
  (the second for the tests). It connects to the place's socket and copies lines both ways, flushing each, until either
  side ends; exit 0 when the app ends the stream. With nothing listening (no socket, refused), it writes one line to its
  standard error and exits 2: "Childhood Commander does not let an agent in now. Turn it on in its Help menu: Let an
  agent control this window. Looked at <path>." It connects only through a folder of mode `0700` that is not a link and
  that its parent vouches for (`vouched_by_parent`, the app's rule; else its own line, exit 2), so it never talks to
  another user's socket; bad arguments exit 64 with the usage line; a break of the socket's side ("The connection to
  Childhood Commander broke: <error>.") or a thread that cannot start ("The bridge cannot start its thread.") exits 2
  with its line. It copies in chunks of at most 64 KiB, each flushed. It reads no environment variable but the temporary
  folder's, writes no file, starts no program.
- **Shipped**: `npm run build` runs `scripts/build-bridge.ts` first, with the same `RUSTFLAGS` (the home folder
  remapped) as `tauri build` (`cargo build --release --locked -p
  commander-control --bin commander-control-bridge`, copied to `app/tauri/binaries/commander-control-bridge-<triple>`,
  ignored by git) and `tauri build --config app/tauri/tauri.bundle.conf.json`, whose `bundle.externalBin` is
  `binaries/commander-control-bridge`. Tauri puts it beside the app's binary in `Contents/MacOS` and signs it with it.
  The overlay keeps `cargo build` and the tests free of it: tauri-build fails on an `externalBin` that is missing.
- **An agent's configuration** names the program `/Applications/Childhood Commander.app/Contents/MacOS/
  commander-control-bridge`, no argument (in a development build `target/debug/commander-control-bridge
  --development`); [testing](../../testing.md) gives the line.

### The window (`app/ui`)

- **IPC**: `setAgentControl(on)`, `disconnectAgent()`, `setDebugJournal(on)` in `ipc/index.ts` and `COMMANDS`;
  the mock answers them; the state keeps `agent: AgentView | null` from the snapshot, `agent-connected`,
  `agent-command` and `agent-disconnected`.
- **The keymap**: `toggle-agent-control` calls `setAgentControl(!checked)` and `toggle-debug-journal`
  `setDebugJournal(!checked)`, `checked` read from the menu bar; a refusal shows in the notice line as any refusal.
- **The mark**: in the title bar, after the build banner, while `agent` is set: `role="status"`, "An agent controls
  this window", and the button "Disconnect" (`disconnectAgent`). In the document after the panels; Tab is the
  keymap's panel switch and never reaches it: the keyboard's way to end a session is the Help menu's and the
  palette's "Let an agent control this window" (`toggle-agent-control`, which the user may bind). Not by colour alone
  (a word and an icon).
- **The list**: under the panels, above the button bar, while `agent` is set: "What the agent did", the last lines
  (scrolled to the newest), each its number, its tool's words, its details joined by " · " (each at most 200
  characters and `…`, cut by the engine with the core's `agent_text`) and its outcome; collapsed to one line by its
  header, the list kept mounted and hidden. Gone with the session.
- **The kit's contract** gains `AgentMarkProps { onDisconnect }`, `AgentLogProps { lines: readonly AgentLineModel[];
  dropped: number }` and `FrameProps.agent`; `logic/use-agent.ts` builds the models.

### The debug journal (`commander-core` `trace.rs`, `commander-store` `journal/`, the executors)

```rust
/// The journal's writer. `begin` is `None` when it is off: nothing of that run is ever written.
pub trait Trace: Send + Sync {
    fn begin(&self, kind: OperationKind, items: u64) -> Option<TraceRun>;
    fn step(&self, run: TraceRun, step: TraceStep);
    fn end(&self, run: TraceRun, end: TraceEnd);
}
/// The journal's switch and reader.
pub trait Journal: Send + Sync {
    fn set_on(&self, on: bool) -> Result<(), JournalError>;
    fn is_on(&self) -> bool;
    fn read(&self, read: JournalRead) -> Result<JournalPage, JournalError>;
}

/// One run's handle, held by the run: it builds no step while the journal is off.
pub struct RunTrace { /* Option<(Arc<dyn Trace>, TraceRun)> */ }
impl RunTrace {
    pub fn begin(trace: &Arc<dyn Trace>, kind: OperationKind, items: u64) -> RunTrace;
    pub fn off() -> RunTrace;
    pub fn step(&self, step: impl FnOnce() -> TraceStep);
    pub fn end(self, end: TraceEnd);
}

#[serde(transparent)] pub struct TraceRun(u64);
#[derive(Serialize)] #[serde(rename_all = "camelCase")]
pub struct TraceStep { pub item: Option<u64>, pub act: TraceAct, pub paths: Vec<PathBuf>, pub result: TraceResult }
#[derive(Serialize)] #[serde(rename_all = "kebab-case")]
pub enum TraceAct { Call(&'static str), Way(&'static str), Look(&'static str), Sync(&'static str) }
#[derive(Serialize)] #[serde(tag = "kind", rename_all = "kebab-case")]
pub enum TraceResult {
    Ok, Errno { errno: i32 },
    /// An error without a number: its kind in kebab case, never a message or a path (05/01).
    Failed { error: String },
    Chose { way: &'static str, why: &'static str }, Same { same: bool },
}
#[derive(Serialize)] #[serde(rename_all = "kebab-case")]
pub enum TraceEnd { Done, Failed, Cancelled, Refused }

pub struct JournalRead { pub run: Option<u64>, pub from: u64, pub limit: u32 }
pub struct JournalPage {
    pub on: bool, pub runs: Vec<u64>, pub run: Option<u64>, pub lines: Vec<String>, pub next: Option<u64>,
}
pub enum JournalError { Unreadable { detail: String }, NoRun { run: u64 } }
pub struct NullTrace; // `Trace` and `Journal`: always off, empty pages
```

- **The file**: `<data folder>/journal/`, `0700`, never through a link; one file per run, `NNNNNN.jsonl` (six digits,
  one more than the highest there), made with `create_new`, `0600`. One JSON object per line, `n` counting from 1 in
  the file, never a time:
  `{"n":1,"kind":"begin","run":12,"operation":"copy","items":2}`,
  `{"n":2,"kind":"step","item":1,"act":{"call":"rename-swap"},"paths":["…/a.txt","…/.a.txt.ccpart-1-1"],"result":
  {"kind":"errno","errno":45}}`,
  `{"n":3,"kind":"step","item":1,"act":{"way":"three-renames"},"paths":[],"result":{"kind":"chose","way":
  "three-renames","why":"swap-unsupported"}}`, `{"n":9,"kind":"end","outcome":"done"}`.
- **Rotation**: before a run's file is made, the oldest files go until 19 are left (so at most 20); a file stops at
  4 MiB with `{"n":…,"kind":"cut"}` and its run writes nothing more. At most 80 MiB in all.
- **Never written**: a file's contents, a size or a name not of the run's own paths, a secret, the wall clock. The
  paths are the run's own (`Admitted`), as the report's.
- **Written** (05/02, 05/03): in `deletion.rs` each rename (exclusive, the swap, the plain one, the case's), each
  removal and each Trash call with its errno; each way chosen (the system's swap or the three renames, the plain
  rename for a disk without the exclusive one, a copy by clone or by bytes) and why; each identity look of `became.rs`
  and `ours.rs` with its answer; each sync (`F_FULLFSYNC` of a file and of its folder); the room asked of the disk;
  and on a zone (`zones/`) each request with its answer. `RunTrace` sits in `Run` and `ZoneRun`, made by
  `Executor::run` and `ZoneExecutor::run` from `DiskPorts.trace`; the functions of `deletion.rs` take `&RunTrace`.
- **Settled with the steps** (05/01 to 05/04): `TraceRun` is its file's number (`new`, `get`; past `999999` nothing more
  is written); `TraceStep::new(act, paths, result)`, its `item` set by `RunTrace` (`next_item()` at the top of each
  item's loop; `RunTrace` is `Clone`, its clones the same run) and its paths written lossily; `TraceEnd::of(&result)`
  and `items_of(operation)` for `begin`; the deletion point's functions take `trace: &RunTrace` (after `renames`, else
  first), callers outside a run pass `RunTrace::off()`; the syncs and the lock's calls are written by a `Traced` system
  around the run's, a synced file's path only when it lies within the run's own places (`Within`), else none and
  `Look("elsewhere")`; an identity look of `Ours` is written with the temporary path it looked at, never where the held
  file is now; the room is a `Look("room")` (`fits` or `too-little`), no size; a zone's reads are not written, only the
  requests that change it, the route, the ways and the proof; the words of `way` and `why` are the tables of 05/02 and
  05/03 (on `msdos`, `exfat` and `hfs` the three renames' why is `file-system-without-swap`, and no
  `Call("rename-swap")` is written); `set_on(false)` drops the open runs at once; a line that would pass 4 MiB is not
  written, the `cut` line is; the journal is read on or off; `NoRun` is `JournalUnreadable { detail: "run <n> is not
  kept" }`. The journal's cost is measured on the 1 000 files' copy before and after 05/02: over 5 % stops it.
- **Settled in the final fix wave**: a run whose file cannot be made (the folder gone, the disk full, past run 999999,
  a rotation that failed) is not written at all, and nothing tells it (a run without a file has nowhere to hold a
  failed step, and the app writes nothing to its standard error). The run's places are resolved once, at its first
  sync written (each folder made canonical, its own name kept, an item that is a link never followed), so a run under
  `/tmp` or `/var` journals its syncs with their paths. A sibling of a target, such as the hidden temporary file beside
  a copy made under a new name, is written `elsewhere`, without its path. `JournalRead.from` counts the lines from 1; 0
  reads from the first line too.
- **Composed**: `FileJournal::new(DataFolder)` (`Trace` and `Journal`) in `compose`, given to `DiskPorts.trace` and
  `Ports.journal`; a sandbox's journal is in the sandbox's data folder. Off at every start.

### Settled when the steps were written

The step files (2026-12-16) settle what the sections above leave open; each is an agent's call below (40 to 58).

- **The protocol** (02/01): a blank line is silent; a second `initialize` is answered the same; a `tools/call` refused
  `-32602` never reaches a tool and is no line of the session's list; `wait_until panel-listed` without `panel` is
  `-32602` ("panel: needed by panel-listed"), the one rule beyond the schemas; the JSON-RPC messages, the tools'
  descriptions and `instructions` are English in the binary, like the bridge's line; a tool's refusal is the window's
  words.
- **The reads** (02/02): `Words::text` picks a plural key's form by its `count` (`.one` for 1, else `.other`), as the
  UI does; a question's `body` is the IPC's with every `Text` worded; a choice field carries `options`, `forAll` is its
  label or null, `operation.phase` null before the first progress, a secret's value always null.
- **The acts** (02/03): `select` toggles each name, as a click and the runner's step do (the agent reads `selected`
  first); `wait_until` answers at once when its condition already holds (`zones-changed` always waits for a change);
  `Call::Command` never makes the panel active (every core call takes its panel; only `switch-panel` changes the
  active one); the control's refusals are the nine `core.agent.refused.*` keys.
- **The parity** (02/04, ruling C11): every sandbox case is played a second time through `Session::answer_with`, the
  steps with no tool on the session's player; an answer `Engine::agent_may` refuses (and every program's and quit's
  question) is played as the user's; the recorder in agent mode checks each `answered-by-agent` line against the
  agent's accepted answers of that operation, in order, and takes it out, so the goldens never change; the agent's
  three events are no line. A future case that turns a confirmation off is left out of the agent's run by name.
- **The window** (04): the list is a grid row of its own right under the panels (the button bar is above them); the mark
  is drawn after the panels in the DOM and laid in the title bar by CSS (Tab is the panel switch; the keyboard's way is
  `toggle-agent-control`, agent's call 66); `FrameProps.agent: AgentSlots | null` (`{ mark, log }`), the kit's
  `AgentMark` and `AgentLog`, the plain kit implements both; the UI mirrors the core's 500 lines (`AGENT_LINES` in
  `core-state.ts`); the reducer of `agent` is 01/02's; Playwright's mock answers the two commands in each spec, no
  default.
- **The switches' places** (ruling C8): both Help items right after `show-keys` in `core_commands()`, the agent's
  first; each `KeyCommand` added with its row in the table of `plays` and its id in `NOT_EXPOSED`.

### Limits

| What | Limit |
| --- | --- |
| a message | 1 MiB |
| rows read at once | 256 (`MAX_WINDOW`), 100 unless asked |
| names in one `select` | 1 000 |
| a wait (`wait_until`) | 60 s, 10 s unless asked |
| a command's own end in a session | 60 s, then `running` |
| the session's lines | 500 (`AGENT_LINES`) |
| agents at once | 1 |
| the journal | 20 files, 4 MiB each; 500 lines a read |
| the socket's path | 103 bytes |

### Dictionary keys

| Key | English |
| --- | --- |
| `core.command.toggle-agent-control.name` | Let an agent control this window |
| `core.command.toggle-agent-control.description` | Lets an AI agent on this Mac run commands in this window until you turn it off or quit. |
| `core.command.toggle-debug-journal.name` | Write a debug journal of operations |
| `core.command.toggle-debug-journal.description` | Writes every step of each operation to a file in the app's folder until you turn it off or quit. |
| `core.error.needs-the-user` | Only you can answer this. The question stays in the window for you. |
| `core.error.agent-connected` | An agent is connected to this window already. |
| `core.error.no-agent` | No agent is connected to this window. |
| `core.error.control-off` | Letting an agent in is off. Turn it on in the Help menu. |
| `core.error.control-unavailable` | An agent cannot be let in: {detail} |
| `core.error.journal-unreadable` | The debug journal cannot be used: {detail} |
| `core.report.answered-by-agent` | The agent answered “{question}” with “{answer}”. |
| `core.agent.tool.read-window` / `.read-report` / `.read-log` / `.read-trace` / `.list-commands` | Read the window / Read the report / Read its list / Read the debug journal / Listed the commands |
| `core.agent.tool.run-command` / `.open-zone` / `.open` / `.open-parent` / `.activate-panel` | Ran a command / Opened a place / Opened a folder / Went up / Switched to a panel |
| `core.agent.tool.put-cursor` / `.select` / `.answer` / `.cancel-operation` / `.wait-until` | Moved the cursor / Selected / Answered the question / Cancelled the operation / Waited |
| `ui.agent.mark` | An agent controls this window |
| `ui.agent.disconnect` | Disconnect |
| `ui.agent.log` | What the agent did |
| `ui.agent.done` | Done |
| `ui.agent.refused` | Refused: {reason} |
| `ui.agent.running` | Still running |
| `ui.agent.not-reached` | Not reached in time |
| `ui.agent.dropped.one` / `.other` | {count} earlier line is not shown / {count} earlier lines are not shown |
| `core.agent.refused.not-listed` | “{name}” is not listed in that panel. |
| `core.agent.refused.ambiguous-name` | Two or more rows show “{name}”: give its row. |
| `core.agent.refused.no-such-zone` | No tab shows “{name}”. |
| `core.agent.refused.ambiguous-zone` | Two or more tabs show “{name}”. |
| `core.agent.refused.not-exposed` | An agent cannot run this. You can, in the window. |
| `core.agent.refused.unknown-command` | There is no command “{command}”. |
| `core.agent.refused.no-question` | No question is shown. |
| `core.agent.refused.no-operation` | No operation is running. |
| `core.agent.refused.disconnected` | The agent's session has ended. |

The bridge's line on its standard error is no text of the window: it is English, written in the binary.

### Test doubles and fixtures

- **`RecordingTrace`** (`commander-testing`): a `Trace` and a `Journal`, on or off, `steps() -> Vec<(TraceRun,
  TraceStep)>`; with it the executors' tests hold each step written, and a canary of a file's contents is never among
  them.
- **The tools on a composed app** run in `crates/e2e/tests/it/agent/` (the runner's way: a temporary folder, the app
  composed by `commander_app::compose` in sandbox mode on the fakes, `TreeSnapshot` before and after); a real disk's
  place is given as `AgentPlace::RealDisk` to the same sandbox, so "on a real disk" is proved without one.
- **The control's own tests** (`crates/control`) hold what needs no engine: the protocol on byte strings
  (`protocol.rs` is pure: `read_line(reader, limit)`, parse, check against a schema, write), `End::reached` on events,
  the bridge on a socket of a temporary folder. What needs an engine (`Session`, `serve` on memory pipes, the tools,
  the player's names) is tested in `crates/e2e/tests/it/agent/`, which counts for the crate's coverage in the
  workspace's run. The connection's tests (`app/tauri/src/control/tests.rs`) bind in a
  `tempfile::TempDir`, never the real temporary folder's `childhood-commander`, and never start the app.
- `fixtures/control/tools.json`: the `tools/list` answer, a golden (`UPDATE_GOLDEN=1`).
- No test opens a port, reads the real data folder or the real temporary folder, or starts the app (ruling C1).

### Tests by plan, negatives first

1. `commander-core` `agent.rs`: `an_agent_never_confirms_a_permanent_delete`,
   `an_agent_never_confirms_the_no_trash_delete`, `an_agent_never_clears_a_lock`,
   `an_agent_never_writes_over_a_file_on_a_real_disk`, `an_agent_never_confirms_a_trash_delete_on_a_real_disk`,
   `an_agent_never_answers_the_quit_or_a_program_question`; then `an_agent_may_cancel_any_question`,
   `an_agent_may_write_over_in_a_sandbox`, `an_agent_may_confirm_a_copy_a_move_and_a_form`,
   `an_agent_may_skip_keep_both_and_rename_the_existing`, `the_rule_holds_its_table_for_every_body_answer_and_place`;
   `event.rs` `agent_events_are_tagged_with_their_fields`. `commander-engine` `agent.rs`:
   `a_session_is_refused_while_control_is_off`, `a_second_session_is_refused`,
   `an_answer_of_an_ended_session_is_refused`, `an_agents_replace_on_a_real_disk_needs_the_user_and_the_question_stays`,
   `a_confirmation_turned_off_is_asked_while_an_agent_is_connected`,
   `a_question_open_when_the_agent_leaves_stays_the_users`, `an_operation_runs_on_when_the_agent_leaves`; then
   `the_user_answers_what_the_agent_may_not`, `an_agents_answer_is_a_line_of_the_report`,
   `the_confirmations_are_skipped_again_after_the_session`, `the_session_keeps_its_last_500_lines`,
   `rows_are_read_without_moving_the_window`. The player: every `the_<feature>_cases_hold` unchanged;
   `commander-control` `player/end.rs`: `each_end_is_reached_by_its_event`; `commander-e2e` `agent/player.rs`:
   `a_name_not_listed_is_not_listed`, `a_name_shown_twice_needs_its_row`, `an_entry_past_the_first_window_is_found`.
2. `commander-control` `protocol.rs`: `a_line_that_is_not_json_is_a_parse_error`,
   `a_batch_is_refused`, `a_line_over_one_mebibyte_is_refused_and_the_session_goes_on`,
   `a_request_before_initialize_is_refused`, `an_unknown_method_is_not_found`, `an_unknown_tool_is_invalid_params`,
   `arguments_outside_the_schema_are_refused`, `a_notification_gets_no_answer`; then
   `initialize_answers_the_version_asked_when_known`, `initialize_answers_the_newest_version_otherwise`,
   `tools_list_is_its_golden`, `ping_answers_an_empty_result`, `a_result_has_its_text_and_its_structured_content`.
   `commander-e2e` `agent/`: `a_name_not_listed_is_refused_before_the_engine`, `a_zone_name_not_shown_is_refused`,
   `a_command_not_exposed_is_refused`, `an_agents_replace_on_a_real_disk_is_refused_and_nothing_changes`,
   `an_agents_permanent_delete_resume_no_trash_and_lock_are_refused`, `a_wait_ends_by_its_limit_and_changes_nothing`,
   `an_answer_without_a_question_is_refused`, `a_row_window_past_the_listing_is_empty`; then
   `the_window_is_read_in_the_windows_words`, `the_question_says_what_the_agent_may_answer`,
   `a_copy_is_run_answered_and_reported`, `a_long_run_is_running_then_waited_for`, `every_call_is_a_line_of_the_log`,
   `every_sandbox_case_played_by_an_agent_gives_its_golden`.
3. `commander-app` `control/tests.rs`: `no_socket_exists_while_control_is_off`,
   `a_second_connection_gets_its_error_and_is_closed`, `a_path_that_is_not_a_socket_is_never_removed`,
   `a_socket_of_a_live_app_is_left_alone`, `a_folder_not_0700_is_refused`, `a_path_over_103_bytes_is_refused`; then
   `a_stale_socket_is_replaced`, `the_socket_is_0600_in_a_0700_folder`,
   `turning_control_off_removes_the_socket_and_ends_the_session`, `a_connection_is_served_by_a_session`,
   `control_is_off_at_every_start`; `commander-engine`: `the_help_menu_checks_agent_control_while_listening`.
   `commander-control` `tests/bridge.rs` (the built binary on a socket of a temporary
   folder): `the_bridge_says_where_to_turn_control_on_when_it_is_off`, `the_bridge_ends_when_the_app_closes`; then
   `the_bridge_relays_both_ways_line_by_line`. `scripts/build-bridge.test.ts`: `names the binary with the host's
   triple`. Vitest `use-keymap.test.tsx`: `turns agent control on and off by the menu's check`.
4. Vitest `use-agent.test.tsx`, `reduce.test.ts`; Playwright `agent.spec.ts`: `shows no mark without an agent`; then
   `shows the mark while an agent is connected`, `disconnects from the mark`, `lists each command with its outcome`,
   `says a refused answer was the user's`; screenshots of the mark and the list.
5. `commander-core` `trace.rs`: `a_run_trace_that_is_off_builds_no_step`. `commander-store` `journal/tests.rs`:
   `nothing_is_written_while_off`, `a_journal_folder_that_is_a_link_is_refused`,
   `a_file_over_4_mib_is_cut_with_its_line`, `rotation_removes_nothing_but_journal_files`; then
   `each_run_is_a_file_numbered_after_the_last`, `the_newest_20_files_are_kept`, `a_run_is_read_from_a_line_on`,
   `a_line_holds_a_counter_and_no_time`. `commander-operations` (with `RecordingTrace`):
   `a_run_with_the_journal_off_writes_nothing`, `no_contents_are_ever_written`; then
   `a_replace_on_a_disk_without_the_swap_writes_the_three_renames_and_why`, `a_replace_writes_the_systems_swap`,
   `each_identity_look_is_written_with_its_answer`, `each_sync_is_written`, `a_copy_to_a_phone_writes_its_requests`.
   `commander-engine`: `the_journal_is_off_at_every_start`, `the_help_menu_checks_the_journal_while_on`.
   `commander-e2e` `agent/`: `read_trace_reads_the_last_run`, `no_tool_turns_the_journal_on`.

### Docs changed by the plan

[Architecture](../../architecture/README.md) (the crate, the layers, the threads `commander-control` and
`commander-agent`, the events and commands, the journal in the data folder), [deletion
safety](../../restrictions/deletion-safety.md) ("An agent's commands": the table above and what enforces it; the two
rows of the allowlist), [privacy](../../restrictions/privacy.md) (a socket of the Mac's own file system is no network,
as USB; the journal: what it holds, where, off by default), [dependencies](../../dependencies.md) (the crate, the
binary, `scripts/build-bridge.ts`), [testing](../../testing.md) (the player in `commander-control`, "Checks by hand"
in the new form, the line of an agent's configuration), [the test cases](../../test-cases/README.md) (the form, and
`volumes.md`), [quality](../../quality.md) (the guard's new rule), [signing](../../deferred/signing-and-notarization.md)
(a second binary in the bundle). Added by 06/02: two entries of [deferred](../../deferred/README.md) (an idle
session's events, the journal's cost on a quiet Mac), two of [known issues](../../known-issues/README.md) (the socket
removed by the temporary folder's cleaning, an engine test that failed once under load) and an
[idea](../../ideas/README.md) (a view of the journal, agent's call 33).

### Plans

| # | Plan | Steps | After | What |
| --- | --- | --- | --- | --- |
| 01 | `01-the-rules` | 3 | 022 | who answers, the session in the engine, the player moved |
| 02 | `02-the-tools` | 4 | 01 | the protocol, the reads, the acts, the parity |
| 03 | `03-the-connection` | 3 | 02 | the socket, the switch, the bridge |
| 04 | `04-the-window` | 2 | 03/02 | the mark, the list |
| 05 | `05-the-debug-journal` | 4 | 01, 02, 03/02 | the port and the file, the disk's steps, the zones' steps, the switch and the read |
| 06 | `06-checks-an-agent-runs` | 3 | all | the form and 022's acts in it, the docs, the check with the user |

Nineteen steps, one commit each; each commit builds and passes alone. A step that changes the IPC does all of it (core,
engine, app, bindings, the UI's `ipc`, the mock, the goldens).

1. **`01-the-rules`**
   1. *Who answers*: `agent.rs` of the core (the types, `agent_may_answer` and its table's tests), the `CommandError`
      variants and their texts. No engine change.
   2. *The session in the engine*: `State.agent`, `set_agent_listening`, `agent_connected`, `agent_disconnected`,
      `agent_note`, `answer_as`, `rows`; every question asked while connected; the report's line; the three events and
      `Snapshot.agent` through the IPC (bindings, the reducer keeps `agent`, the mock, the goldens); `Ports.journal`
      with `NullTrace` so the port is there before plan 05.
   3. *The player moved*: `crates/control` made (lib only, the crate guard's row and rule, the architecture's table),
      `Player`, `Call`, `End`, `Witness`, `Until`, `answer::typed`; the runner plays through it; every golden unchanged.
2. **`02-the-tools`**
   1. *The protocol*: `protocol.rs`, `Session::answer`, `serve`, the limits, `tools/list` and its golden, the tools'
      schemas, every tool answering `not-exposed` until its step.
   2. *The reads*: `read_window`, `read_report`, `read_log`, `list_commands`, worded; `agent_note` for each call.
   3. *The acts*: `run_command`, `open_zone`, `open`, `open_parent`, `activate_panel`, `put_cursor`, `select`,
      `answer`, `cancel_operation`, `wait_until`; the refusals; the e2e tests of the tools.
   4. *The parity*: every sandbox case played through `Session::answer` (the runner's other steps on its own player)
      gives its golden unchanged.
3. **`03-the-connection`**
   1. *The socket*: `control/` of the app (`SocketPlace`, `AgentControl`), the allowlist's row, `disallowed-types`,
      its tests on a temporary folder.
   2. *The switch*: `KeyCommand::ToggleAgentControl`, its menu place and check, `set_agent_control` and
      `disconnect_agent`, `Composition.agent_place`, the quit; the IPC, the keymap, the mock, the menu's goldens; the
      privacy line.
   3. *The bridge*: `src/bin/bridge.rs`, its tests, `scripts/build-bridge.ts`, `tauri.bundle.conf.json`, `npm run
      build`, `.gitignore`; the line of an agent's configuration in testing.md.
4. **`04-the-window`**
   1. *The mark*: `AgentMark` in the frame, Disconnect, Playwright and its screenshots.
   2. *The list*: `AgentLog` under the panels, the lines and outcomes, the report's line as the outcome dialog shows it;
      Playwright and screenshots.
5. **`05-the-debug-journal`**
   1. *The port and the file*: `trace.rs`, `FileJournal` (write, rotate, read), `RecordingTrace`, `DiskPorts.trace`,
      `compose`; the allowlist's row; nothing written yet.
   2. *The disk's steps*: `RunTrace` in `Run`, the steps of `deletion.rs`, `became.rs`, `ours.rs`, the copy, the
      syncs, the room.
   3. *The zones' steps*: `RunTrace` in `ZoneRun`, the requests of a zone and the disk files' steps.
   4. *The switch and the read*: `KeyCommand::ToggleDebugJournal`, `set_debug_journal`, `Engine::journal`,
      `read_trace`; the IPC; the privacy and deletion-safety lines.
6. **`06-checks-an-agent-runs`**
   1. *The form*: "Checks by hand" in testing.md, the form in `docs/test-cases/README.md`, and
      `docs/test-cases/volumes.md`: plan 022's acts left for later (19b, 21 to 23 on disk images, 12, 13 and 16 again
      on the FAT stick, the SSD's acts 6 to 16, the speeds) in it, with their stops, who does each and the journal's
      expected steps.
   2. *The docs* listed above, checked against the code; `npm run pre-push`.
   3. *The check with the user* (the controller with the user at the Mac, never an implementer): a release build
      (`npm run build`), the bridge in an agent's configuration, the switch turned on by the user, `volumes.md` run by
      the agent through the tools, the user answering at each stop and each destructive question in the window; the
      conclusions, the user's look.

**In parallel.** One implementer at a time, in the order above. 05/01 needs only 01/02 (the port in `Ports`); its
05/02 and 05/03 touch `commander-operations` alone and could run beside 02 and 03 in a worktree of their own; 05/04
needs 02 (the tool) and 03/02 (the Help menu's pattern). 04 needs 03/02.

### Risks

- **An agent's answer passing where the user's is required, and a question skipped while an agent is connected**, the
  first two: each is held in one function (`agent_may_answer`, `EngineQuestions::ask`), proved by a table test in the
  core and by the e2e tests on a composed app with `TreeSnapshot`; a review of 01/02 reads both again.
- **The player's move** (01/03) touches the 1 452 lines of the runner that every golden rests on. It moves the
  mechanics and keeps the lines; a golden that changes stops the step.
- **The bundle** (03/03): that Tauri puts an `externalBin` in `Contents/MacOS` and signs it under the hardened runtime
  is read in its docs, not yet seen here; 06/03's release build is where it is seen. If not, `bundle.macOS.files` is the
  way round, in that step.
- **The temporary folder**: an agent started with another `TMPDIR` than the app's finds no socket; the bridge's line
  names the path it looked at, and `--socket` is the way round.
- **The journal's cost**: one closure call a step while off; measured on the 1 000 files' copy before and after 05/02
  (rule 3), written in its conclusions.
- **Long runs**: a command whose end comes after 60 s answers `running`; the agent must wait. A check's acts say so.
- **An idle agent's events** (left for later): a connected agent that calls no tool lets the session's channel of events
  grow with the user's own work until it reads, disconnects or the switch goes off. Dropping the oldest would break the
  player's state (a dropped `OperationFinished` leaves an operation running for ever); a bound needs a bounded
  subscription and a resync ([deferred](../../deferred/agent-session-event-queue-bound.md)).
- **The journal between a check and its act**: while the journal is on, a step is written beside each call, so the
  time between a look and the act that follows it grows by one line's write. Every act keeps its own checks; nothing
  relies on that time being short.
- **The journal's cost** was measured on a Mac under load; a quiet run waits
  ([deferred](../../deferred/journal-cost-on-a-quiet-mac.md)).
- **A call read as Disconnect is clicked**: the engine ends the session first and only then is the agent's stream
  shut, and every call checks that its session is still open before it reads or plays; a call whose check came just
  before the click may still play its one act, then the session ends.
- **The temporary folder's cleaning** may remove a socket unused for days while the switch is on: no agent connects
  until the switch is turned off and on ([the known
  issue](../../known-issues/app-agent-socket-removed-by-the-temp-cleaning.md)).

## Open questions

None left: the eight of the draft were answered by the user on 2026-12-16 (decisions 3 to 10).

## Decisions

1. **The request** (the user, 2026-12-16): a local control interface of the running app through which the agent clicks
   through the checks by hand itself, over a standard protocol through which agents call tools; the user watches and
   confirms. Planned as a draft, to be taken next after plan 022.
2. **The debug journal** (the user, 2026-12-16): every operation's steps written to a journal the agent can read to
   check what the core did, as a plan of 029 (not a plan of its own).
3. **The protocol's implementation** (the user, 2026-12-16): our own, on `serde_json` and the standard library: JSON-RPC
   2.0 messages, one per line over the stream, as the protocol's transport over a program's standard input and output
   gives them (`initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call`). No new dependency, no
   async runtime.
4. **Replace in a sandbox** (the user, 2026-12-16): an agent may answer Replace and its kin inside a sandbox's `home`;
   never a permanent delete's Confirm, the no-Trash Delete or a lock cleared, even in a sandbox.
5. **What is exposed first** (the user, 2026-12-16): the actions, navigation, selection, the question and the reads.
   Not the settings, the keymap, the user commands, the programs, `update_setting` or quitting.
6. **The bridge** (the user, 2026-12-16): a binary shipped in the app's bundle: one install, one version.
7. **When the agent disconnects during an operation** (the user, 2026-12-16): the operation runs on; its questions wait
   for the user.
8. **The first check in the new form** (the user, 2026-12-16): plan 022's acts left for later (19b, 21 to 23 on disk
   images, 12, 13 and 16 again on the FAT stick, the SSD's acts 6 to 16, the speeds), written in the form; their run is
   this plan's last step, done by the controller with the user present, the stops in the chat. Everything before it is
   built without the user.
9. **In which builds** (the user, 2026-12-16): every build, off by default, on for one launch.
10. **The debug journal's switch** (the user, 2026-12-16): its own, "Write a debug journal of operations" in the Help
    menu, for one launch, never stored, off by default in every build; the agent reads it (`read_trace`) but never
    turns it on.

## Agent's calls (to check)

1. Drive the engine, not the web view: no screenshots, no pointer, no synthetic keys; the reads are the core's state in
   the window's words.
2. Actions by their `ActionId`, never by keys, so the user's rebinding changes nothing.
3. Entries by name in the panel's current rows, never by path; not listed is refused before the engine.
4. The answerer passed to the engine and the rule in the core, so the control crate cannot be the only guard.
5. While an agent is connected every question is asked, whatever the settings.
6. A Unix domain socket of the standard library, `0600` in a `0700` folder; no port, no pairing code (the same user's
   programs could act on the files anyway; the opt-in, the mark and the rules above are the guard). Its folder: call 13.
7. The interface on per launch, never stored; one agent at a time.
8. The session's log in memory only, gone with the session.
9. The e2e runner's player moved into `commander-control` and shared, so the tests prove what the agent uses.
10. A new crate `commander-control` and a bridge binary; Help menu "Let an agent control this window".
11. Waits at most 60 s each; rows read in windows of at most 256, the engine's `MAX_WINDOW` (the draft said 500).
12. The protocol's versions answered: `2025-06-18`, `2025-03-26` and `2024-11-05`, the one asked when known; every
    result carries its JSON as text and as structured content, so an older client reads it too.
13. The socket's folder is `childhood-commander` in the user's own temporary folder of macOS, `release.sock` or
    `dev.sock`: the data folder's path leaves no room under the 104 bytes of a socket's path. A path over 103 bytes is
    refused.
14. Removing the socket (stale, and at the end) is the app's own file, as `atomic.rs`'s: one row of the deletion
    point's allowlist, `app/tauri/src/control/socket.rs`, which removes only a socket of this user in our `0700` folder;
    a socket that answers is another copy of the app and is left alone.
15. The bridge takes `--development` for a development build's socket and `--socket <path>` for its tests; it reads no
    other environment and writes no file.
16. The bridge ships by an overlay config at `npm run build` (`tauri.bundle.conf.json`, `bundle.externalBin`) built
    first by `scripts/build-bridge.ts`, so `cargo build` and the tests never need it.
17. Rows are read by a new `Engine::rows`, which moves neither the UI's window nor the cursor; `show_rows` stays the
    UI's.
18. A name the panel shows twice takes the row's index (`row`), else `ambiguous-name`; no exact bytes cross the
    protocol (the draft gave a name that is not UTF-8 as its bytes).
19. A zone is named by its tab's name; a name two tabs show is refused `ambiguous-zone`.
20. One tool `run_command` for a module's action and a core command, by its id (the draft's `run_action`, `sort_by`
    and `select_by_mask` are commands of it); `list_commands` lists only what may run.
21. Outside a sandbox the Confirm of a delete to the Trash is the user's too (rule 2: a delete only on the user's
    action); in a sandbox the agent may confirm it. A copy's and a move's Confirm are the agent's.
22. The rule knows who asked (`AskedBy`): answers but Cancel to the quit question and to a user command's question are
    the user's.
23. `answer_question` keeps its signature for the IPC and calls `answer_as(Answerer::User, …)`; the agent's answers
    go through `answer_as(Answerer::Agent { session }, …)`: one path.
24. "Answered by the agent" is a `Note` line of the operation's report, added by the engine, the question's title and
    the answer's label as lists of one text; no new `LineKind`.
25. The player's mechanics (`End`, the waits, the barrier, the names) move; the runner's lines, phones, disks and the
    UI's JSON stay in the test, told every event through a `Witness`.
26. The tools are tested on a composed app in `commander-e2e`, not in `commander-control`, which may not depend on the
    app; the parity is one test there.
27. A refusal is a tool result with `isError` and `{ code, message }`, the engine's code or the control's own; only a
    malformed message is a JSON-RPC error.
28. A line over 1 MiB is read to its end without being kept, answered `-32600`, and the session goes on; a second
    connection is answered `-32001` and closed.
29. The session's list keeps its last 500 lines and says how many went before.
30. The journal: one JSON-lines file a run, `NNNNNN.jsonl` in `<data folder>/journal/`, a counter and no clock; at most
    20 files of 4 MiB, the oldest removed, a file cut with its line.
31. Rotating the journal removes the app's own files: one row of the allowlist, `crates/store/src/journal/rotate.rs`,
    which removes only a `NNNNNN.jsonl` of that folder.
32. The trace is a port in `DiskPorts`, as the Trash, and a `RunTrace` handle per run whose step is a closure: off, it
    builds nothing, and the operations' code has no branch of its own.
33. The user reads the journal with any text editor; a view of it waits for plan 013's viewer.
34. Sizes and dates are read as numbers (bytes, seconds since 1970): the window formats them in the user's locale,
    which the core does not.
35. No crate may hold a network socket: `clippy.toml` bans `std::net`'s listener, stream and datagram socket by type.
36. Rule 8 ("Nothing happens without the user") holds as the user's switch for one launch, the mark and Disconnect;
    `docs/rules.md` is left as it is, and deletion-safety's "An agent's commands" says it.
37. A command whose end does not come within 60 s answers `running` and the agent waits with `wait_until`; nothing is
    undone.
38. The place is the build's: `Sandbox` only in a sandbox build; a dry run is `RealDisk`, though it writes nothing.
39. The form of a check by hand lives with the release checks in `docs/test-cases/`, and 022's acts left for later
    become `docs/test-cases/volumes.md`, kept for later releases.
40. `Engine::rows` clamps `count` to `1..=MAX_WINDOW` and not `first`: a window past the listing is empty, one
    function (`Panel::rows_from`) makes every window (01/02).
41. The agent's accepted answers are kept in `AgentState.answered`, not in the session: an operation that runs on
    after the agent left still reports them (01/02).
42. The journal's reader's half (`Journal`, `JournalRead`, `JournalPage`, `JournalError`, `NullTrace`, `Ports.journal`,
    `AgentState.journal`) is made by 01/02, the writer's half by 05/01; `AgentState.journal` waits under
    `#[expect(dead_code)]` until 05/04's check reads it; `NullTrace::set_on(true)` refuses (ruling C6).
43. `Engine::agent_may(id, answer, place)`: the session asks the rule of the shown question through the engine, which
    alone holds the `Question` and its asker; it is advice for `agentMay`, the guard stays `answer_as` (02/02).
44. The player's `Witness` has four more methods with empty defaults (`refused`, `settling`, `listed_again`,
    `takes_over`) and the player `engine`, `next`, `barrier`, `take_ended`, `catch_up`: the least the runner needs to
    keep its goldens byte for byte (01/03).
45. `answer::typed` takes the control's `Given` (text or check), and the runner maps its `CaseValue` to it: the control
    crate may not depend on the sandbox crate (01/03).
46. A session's end ends a wait in progress: the player plays for its session (`of_session`) and an
    `AgentDisconnected` of it is `PlayError::Disconnected`, the tool's refusal `disconnected`; `stop` and the quit
    join only the accepting thread, Disconnect also calls `agent_disconnected` at once (ruling C7).
47. `eject-zone` stays the window's command (`plays` false); the tool plays it as `Call::ZoneAct` on the panel's zone,
    ended by `End::ZoneActed` (01/03, 02/03).
48. A panel's `notice` in `read_window` is the session's (the last `OpenFailed` it saw, until another folder is
    listed); a zone has `mounted` and no `state` (02/02).
49. `run_command` checks `NOT_EXPOSED` before any lookup; each switch's id joins it in the step that makes it; a
    command with no core call is `NotACommand` by `core_call`'s last arm (ruling C8).
50. `SocketError` is the app's own (eight variants) and becomes `ControlUnavailable { detail }`; the owner is compared
    with `commander_macos::effective_uid()`; the socket's names live in `commander_control::place` for the app and the
    bridge (03/01).
51. `#[cfg_attr(not(test), expect(dead_code))]` on the app's `mod control` for one step (03/01 → 03/02): its first
    caller is the IPC command of 03/02 (ruling C10).
52. The bridge connects only through a folder of mode `0700` that is not a link, so it never talks to another user's
    socket (std has no uid of its own); its line names the path it looked at; exits 2 refused, 64 bad arguments, 0 at
    any end of a connection; chunks of 64 KiB (03/03).
53. `AgentSwitch` (managed by Tauri) holds the listener while on; on while on and off while off change nothing; the
    handler counts 42 after 03/02 and 43 after 05/04 (`set_debug_journal` is 05/04's).
54. The accepting and the session's threads run inside `catch_unwind`; a panic ends only its connection. A second
    agent's line is written with a write timeout of 1 s.
55. An agent's Trash on a real disk with `core.confirm.trash` turned off is asked and waits for the user: proved on the
    composed app (02/03) and in the engine (01/02). No tool writes `Answerer::User` (a check of 02/03).
56. The journal: `TraceResult::Failed { error }` (a kind in kebab case), the run's number its file's, `RunTrace` stamps
    `item` itself, the deletion point takes `&RunTrace`, a `Traced` system writes the syncs, a zone's reads are not
    written, `Composition.journal` dropped (the journal goes to both ports), read on or off, a cut file writes nothing
    more, `set_on(false)` drops the open runs (05/01 to 05/04).
57. The journal's cost: a run of the 1 000 files' copy, `#[ignore]`d, measured on 05/01's commit and 05/02's; over 5 %
    stops 05/02.
58. 06/01's form: `Who` is `agent`, `user` or `both` (the controller's shell commands are `agent` with `shell:`); case
    ids `VO-` and 022's act number; `VO-16` of the SSD runs on a 1 GB image; stops S1 to S4; the agent's configuration
    is read by a new session of the agent, so 06/03 begins in one.

Decided while the steps were built (the controller's rulings, 01/01 to 06/01, and the final review's fix wave):

59. A phone move's note that the file is already there stays a note whose Confirm is the agent's: a move loses
    nothing, and the design makes every move's Confirm the agent's. Cost: an agent may move one more entry on a phone
    than a careful user would (01/01).
60. An answer for all that the queue accepted from the agent applies to the later questions of the same kind in the
    same run, unshown, as the user's does: the rule judged that answer in that place. Cost: if a run could ever span
    two places, a later one would pass unjudged (01/02).
61. A refused act still passes the player's barrier: the engine sends nothing for a refusal, and the barrier is the
    player's own, so the act's end is the barrier. Cost: one more event per refusal (02/03).
62. A barrier inside a wait keeps the player's guard (60 s): a timeout there means a stuck engine, and an internal
    error says so. Cost: a wait passes its limit only when the engine is stuck (02/03).
63. Sixteen errors of `accept` in a row end the listening (no sleep may slow a dead loop): the agent's open stream is
    shut, then the engine is told (`set_agent_listening(false)`), so the check goes off. Cost: a burst of errors turns
    the switch off; the user turns it on again (03/01, final fix wave).
64. In the parity's agent run the Help menu's agent switch is checked by the session itself; its check is shown off in
    `KeymapChanged` and `MenuChanged`, as in the direct run, and `set_agent_listening` queues `MenuChanged` itself.
    Cost: the parity cannot catch a wrong check of that one item; 04/01's tests do (02/04, 03/02).
65. The bridge's read of the socket has no limit: an agent may stay idle as long as it likes, and the app's limits
    hold. Cost: a bridge whose app hangs waits until the agent ends it (03/03).
66. Disconnect is not reached by Tab, which is the keymap's panel switch as for every control of the title bar; the
    keyboard's way to end a session is the Help menu's and the palette's `toggle-agent-control`. The window's title
    moves to the start of the title bar while an agent is connected, so it never runs under the mark. Cost: the title
    jumps when an agent connects (04/01).
67. The agent's list folded to its header stays mounted and hidden (`hidden`), so its lines and its scroll are kept;
    the scroll follows the newest line's number, so a list at its 500 lines still scrolls (04/02).
68. A path the system gives back at a sync (`F_GETPATH`) is written only when it lies at or below a place of the run,
    else the step says `elsewhere` without a path: privacy first. The run's places are resolved once, at its first
    sync written, so a run under `/tmp` or `/var` keeps its paths. Cost: a sync of a file another program moved away,
    or of a sibling such as the hidden temporary file beside a copy made under a new name, loses its path (05/02,
    final fix wave).
69. The journal's cost while off, -2.4 % at best and +1.6 % at the median of the 1 000 files' copy on a Mac under load,
    passes the 5 %; a run on a quiet Mac is deferred (05/02).
70. A run whose items failed but which itself ended ends `done` in the journal: `TraceEnd::of` maps only the run's
    error (`failed`, `cancelled`, `refused`); the item's failure is its step's result. 05/03's step text said `failed`;
    the code and its test (`a_failed_request_writes_its_error`) say `done`. In a zone's move the proof is written
    after the rename, the order in which they run (05/03).
71. The app and the bridge share one rule of the socket's folder, `commander_control::place::vouched_by_parent`: the
    folder has its parent's owner, and neither the group nor others may write the parent. A folder it does not vouch
    for is refused by the app (`SharedParent`, nothing made) and by the bridge. Cost: with `TMPDIR=/tmp` no agent can
    be let in (03/01, 03/03, final fix wave).
72. Every reader but the UI reads the state by `Engine::peek`, which records nothing; `Engine::snapshot` stays the
    UI's and records the menus and the button bar it gave, so no read of the control eats a `MenuChanged` or a
    `ButtonsChanged`. `Engine::agent_session` is the cheap read of the open session (final fix wave).
73. Every text an agent gives is kept to its first 200 characters and `…` (`AGENT_TEXT_CHARS`, `agent_text` in the
    core): each detail of its line, when the engine builds it, and the name or command in a refusal of the control.
    One rule, so every snapshot and every `AgentCommand` stays small (final fix wave).
74. A tool call on a session the engine no longer holds open is refused `disconnected` before anything is read or
    played, whatever the events the player has seen; a listening that ends by itself shuts the agent's stream before
    the check goes off (final fix wave).
75. The player's barrier is the engine's `activate_panel_again`: the panel active under the engine's lock is told again
    and nothing changes, so a user's switch of the panels between the player's read and its barrier is never undone
    (final fix wave).
76. A journal's run whose file cannot be made writes nothing and tells nothing: a run without a file has nowhere to
    hold a failed step, and the app writes nothing to its standard error (final fix wave).
77. `JournalRead.from` counts the lines from 1, and 0 reads from the first line too, as the schema of `read_trace`
    allows (`from` ≥ 0); `read_log`'s `from` is ≥ 1. The two are left as they are; the doc comment says it (06/02).
78. An idle agent's channel of events has no bound for now: a bound that drops events would break the player's state.
    Cost: an idle connected agent's queue grows with the user's events until it reads or disconnects; deferred (final
    fix wave).
