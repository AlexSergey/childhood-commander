# 029/02 — The tools

**Status:** 🔨 in progress, waiting for the user's look · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core,
control, e2e, docs

The agent's side of the interface, on a stream it is given: the protocol's messages (the Model Context Protocol, MCP:
JSON-RPC 2.0, one message a line), the reads of the window in its words, the acts through the player of 01/03, and the
proof that an agent playing every sandbox case gets the report the runner gets. Still nothing listens: plan 03 puts a
socket in front of `serve`. The design: [`../00-design.md`](../00-design.md), "What the agent can do: the tools", "What
the agent can read", "Safety", "Implementation": "The control crate" (the protocol, the tools, the session), "Limits",
"Test doubles and fixtures", "Tests by plan" 2; decisions 3, 5; agent's calls 1 to 3, 11, 12, 18 to 20, 26 to 29, 34,
37.

**Depends on:** [01](../01-the-rules/readme.md), all of it.

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The protocol](./01-the-protocol.md) | ✔️ done | 01/01, 01/02, 01/03 |
| 02 | [The reads](./02-the-reads.md) | ✔️ done | 02/01, 01/02 |
| 03 | [The acts](./03-the-acts.md) | ✔️ done | 02/01, 02/02, 01/03 |
| 04 | [The parity](./04-the-parity.md) | ✔️ done | 02/03, 01/03 |

Strictly in this order, one commit each, one implementer at a time.

## What holds in every step

- **The control crate knows nothing of Tauri and owns no socket**: `serve` reads and writes the streams it is given;
  its tests use byte strings and memory pipes.
- **No new dependency**: `serde` and `serde_json` (in the tree), `thiserror`, the standard library. No async runtime, no
  crate of the protocol, no crate of the network.
- **Only a malformed message is a JSON-RPC error**; a tool's refusal is a result with `isError: true` and
  `structuredContent: { code, message }`, its message in the window's words.
- **What the tools reach is the engine's methods through the player**, never a path: an entry by its name in the
  panel's listing, a place by its tab's name, a command by its id.
- **What is not exposed cannot be reached**: the settings, the keymap, the user commands and their trust, the programs,
  quitting, the two switches; `read_trace` answers `not-exposed` until 05/04.
- **Every golden stays byte for byte**; the tools' list has its own golden, `fixtures/control/tools.json`.
- **No test touches a real disk, the real data folder or the real temporary folder**; nothing starts the app.

## Conclusions

Built in four commits (`eee61ed8`, `374828a8`, `d40fde33`, `e168fffb`) and two fix rounds (`0fde821c`, `d25958fd`).

- **The protocol** is our own on `serde_json` and the standard library (decision 3): JSON-RPC 2.0, one message a line,
  three versions answered; its tools' list is a golden (`fixtures/control/tools.json`).
- **The reads** give the window in its own words (`read_window`, `read_report`, `read_log`, `list_commands`), with
  `agentMay` for each answer of the shown question; **the acts** are played through the player, each closed by its end
  and the barrier.
- **The parity**: every sandbox case played a second time by an agent's session gives its golden byte for byte. A
  measure while it was built: 164 cases, 681 tool calls. The parity counts the tool calls and checks that each step
  with a tool was the agent's; it cannot catch a rule too permissive, which the core's table and the per-kind refusals
  of `crates/e2e/tests/it/agent/acts.rs` do.
- Fixed by review: a wait that kept an old end and ran into the 60 s guard; a parity that could pass with no tool call.
  Decided: a refused act still passes the barrier, a barrier inside a wait keeps the guard (agent's calls 61, 62).
- The final fix wave cut every text an agent gives to 200 characters, refused a call of an ended session
  (`disconnected`) and gave `select`'s `row` its maximum in the schema (agent's calls 73, 74).
