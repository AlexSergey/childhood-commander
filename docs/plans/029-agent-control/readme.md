# 029 — An agent drives the running app

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core, engine, control, operations,
testing, e2e, app, ui, scripts, docs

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

1. **The rules in the core and the engine**: who answers a question, what an agent may answer, every question asked
   while an agent is connected; the step player shared with the e2e tests.
2. **The control crate**: the tools, the reads, the waits, on the composed engine; its tests.
3. **The connection**: the local socket, the bridge the agent starts, turning it on and off, the session.
4. **The window**: the mark, the list of what the agent did, the question the user answers, disconnect.
5. **The debug journal**: every operation's steps, the system's answers and the way chosen, written when turned on;
   read by the agent and the user.
6. **Checks an agent can run**: the form of a hand check, one real check written in it and run, the docs.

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

Not built yet.
