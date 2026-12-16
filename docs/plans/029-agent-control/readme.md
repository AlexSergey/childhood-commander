# 029 — An agent drives the running app

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core, engine, control, operations,
store, testing, e2e, app, ui, scripts, docs

**Updated:** 2026-12-16 — the eight open questions answered by the user (the recommended answers, decisions 3 to 10 of
the design), the contracts written in the design's "Implementation" and split into plans and steps; approved.

## Goal

A local control interface of the running app through which an AI agent, over a standard protocol through which agents
call tools, runs the same commands as the keymap and the menus and reads what the window shows: the panels, the zone
tabs and their notices, the open question, the last report. Off by default, turned on by the user for one session, local
only, with a visible mark while an agent is connected; never a way round deletion safety. So a check by hand, such as
plan 022's acts on real disks, is clicked through by the agent while the user watches and confirms. The design:
[`00-design.md`](./00-design.md).

**Next after plan [022](../022-volumes/readme.md)** (the user, 2026-12-16): its first use is the kind of check 022's
last step does by hand.

## Plans

Argued in the design's "Implementation" ([`00-design.md`](./00-design.md)). Nineteen steps, one commit each. They are
built one after the other, in the order below, by one implementer at a time; the last one is the controller's with the
user.

| # | Plan | Status | Steps | Depends on | What |
| --- | --- | --- | --- | --- | --- |
| 01 | `01-the-rules` | 🔨 waiting for the user's look | 3 | 022 | who answers, the session in the engine, the player moved |
| 02 | `02-the-tools` | 🔨 waiting for the user's look | 4 | 01 | the protocol, the reads, the acts, the parity |
| 03 | `03-the-connection` | 🔨 waiting for the user's look | 3 | 02 | the socket, the switch, the bridge |
| 04 | `04-the-window` | 🔨 waiting for the user's look | 2 | 03/02 | the mark, the list |
| 05 | `05-the-debug-journal` | 🔨 waiting for the user's look | 4 | 01, 02, 03/02 | the port and the file, the disk's steps, the zones' steps, the switch and the read |
| 06 | `06-checks-an-agent-runs` | 🔨 in progress | 3 | all | the form and 022's acts in it, the docs, the check with the user |

1. **[The rules in the core and the engine](./01-the-rules/readme.md)**
   1. [Who answers](./01-the-rules/01-who-answers.md)
   2. [The session in the engine](./01-the-rules/02-the-session-in-the-engine.md)
   3. [The player moved](./01-the-rules/03-the-player-moved.md)
2. **[The tools](./02-the-tools/readme.md)**
   1. [The protocol](./02-the-tools/01-the-protocol.md)
   2. [The reads](./02-the-tools/02-the-reads.md)
   3. [The acts](./02-the-tools/03-the-acts.md)
   4. [The parity](./02-the-tools/04-the-parity.md)
3. **[The connection](./03-the-connection/readme.md)**
   1. [The socket](./03-the-connection/01-the-socket.md)
   2. [The switch](./03-the-connection/02-the-switch.md)
   3. [The bridge](./03-the-connection/03-the-bridge.md)
4. **[The window](./04-the-window/readme.md)**
   1. [The mark](./04-the-window/01-the-mark.md)
   2. [The list](./04-the-window/02-the-list.md)
5. **[The debug journal](./05-the-debug-journal/readme.md)**
   1. [The port and the file](./05-the-debug-journal/01-the-port-and-the-file.md)
   2. [The disk's steps](./05-the-debug-journal/02-the-disks-steps.md)
   3. [The zones' steps](./05-the-debug-journal/03-the-zones-steps.md)
   4. [The switch and the read](./05-the-debug-journal/04-the-switch-and-the-read.md)
6. **[Checks an agent can run](./06-checks-an-agent-runs/readme.md)**
   1. [The form](./06-checks-an-agent-runs/01-the-form.md)
   2. [The docs](./06-checks-an-agent-runs/02-the-docs.md)
   3. [The check with the user](./06-checks-an-agent-runs/03-the-check-with-the-user.md) (the controller with the user
      at the Mac, never an implementer)

Each step file stands alone: what it consumes, its files, what it produces, its tests (negatives first), its
checks, docs and commit, and its pre-flight notes, which bind.

## Acceptance

- With the interface off (the default, and after every launch) no socket exists and the bridge says so.
- An agent connected to a sandbox build plays a sandbox case through the interface and gets the report the e2e runner
  gets for the same case.
- An agent's Replace on a real disk, its answer to a permanent delete's question and its Resume are refused with
  "the user answers this"; the question stays in the window and the user's click answers it.
- While connected the window shows the mark and every command of the agent; disconnecting ends the session at once and
  leaves any open question to the user.
- A check by hand written in the new form is run by an agent, the user only watching and confirming at its stops.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built; the check with the user (06/03) is pending. Eighteen steps of nineteen in twenty-nine commits on
`feat/029-agent-control` (`f5157d3f` to `f9ba0683`, the bindings regenerated in `145930a5`, and this step's), each
reviewed, then a final review of the whole branch in three parts and a fix wave of three commits.

- **What holds**: an agent answers only where `agent_may_answer` says yes, through the engine's one path `answer_as`;
  every question is asked while it is connected; its accepted answers are lines of the report. It reaches the engine's
  methods only, by names the window shows, and cannot turn on the interface or the journal. The switch is the user's
  for one launch; the mark and Disconnect are in the window. No port: a Unix domain socket the app and the bridge use
  only in a folder its parent vouches for.
- **The proof**: the core's table test, the engine's tests, the tools on the app composed in sandbox mode
  (`crates/e2e/tests/it/agent/`), and the parity: every sandbox case played by an agent's session gives its golden, no
  golden changed by the plan but the Help menu's two new items. The final fix wave ended at 267 core e2e tests and
  3 739 tests of the crates it touched, all passing.
- **Decided while built**: agent's calls 59 to 78 of the design. **Left**: a bound on an idle session's events and the
  journal's cost on a quiet Mac ([`deferred/`](../../deferred/README.md)); the socket removed by macOS's cleaning of
  the temporary folder and an engine test that failed once under load
  ([`known-issues/`](../../known-issues/README.md)); a view of the journal ([`ideas/`](../../ideas/README.md)).
- **Still to see in 06/03**: the bridge placed and signed in the bundle by a release build, and plan 022's acts run by
  an agent with the user at the Mac.
