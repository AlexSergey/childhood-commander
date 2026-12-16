# A bound on the events an idle agent's session holds

**Agreed:** 2026-12-16, the final review of plan [029](../plans/029-agent-control/00-design.md), carried by the plan's
controller · **Due at:** when an agent's session is next changed, or before agents are let in for long sessions

## What is postponed

An agent's session subscribes to the engine's events when it opens (`Session::open`, `crates/control/src/session.rs`)
and reads them only when the agent calls a tool. While a connected agent stays idle, every event of the user's own
work (each cursor move, each listing, each progress of an operation) waits in the session's channel, which has no
bound: the memory it takes grows until the agent calls a tool, disconnects or the user turns the switch off.

## Why

A bound that drops the oldest events is not safe: the session's player keeps its state from them (the running
operation, the last report, the panels an act touched, a zone gone, the reasons of the opens that failed). A dropped
`OperationFinished` would leave an operation running forever in the player's eyes and the report stale. The growth is
bounded in practice by the user's own pace and by the session's end, so the plan left it.

## What doing it needs

- A bounded subscription in the engine's event bus, which tells its reader that events were dropped.
- After such an overflow, the player and the session made again from the engine's state (a resync through
  `Engine::peek`) before the next act, or the events drained on the session's own thread while the agent is idle.
- Tests on a composed app: an idle session past the bound, then a tool call that reads the window and the report
  right.
