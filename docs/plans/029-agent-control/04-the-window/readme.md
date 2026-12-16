# 029/04 — The window

**Status:** 🔨 in progress, waiting for the user's look · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** ui,
docs

While an agent is connected the window says so: a mark in the title bar with Disconnect, and under the panels a list
of each command of the agent and its result as it happens. Both come from the core's `agent` of the snapshot and its
three events (01/02); the UI draws them and adds nothing. First the mark, then the list. The design:
[`../00-design.md`](../00-design.md), "Turned on by the user, local only, a mark while connected" (the mark), "The
window", "Dictionary keys", "Testing" (UI); agent's calls 7 and 8.

**Depends on:** 03/02 (`disconnectAgent` in the IPC, the switch that lets an agent in) and 01/02 (`Snapshot.agent`,
`agent-connected`, `agent-command`, `agent-disconnected`, the reducer that keeps `agent`).

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The mark](./01-the-mark.md) | ✔️ done | 01/02, 03/02 |
| 02 | [The list](./02-the-list.md) | ✔️ done | 04/01, 01/02 |

Strictly in this order, one commit each.

## What holds in every step

- **The core's words, the UI's layout.** Every line, outcome and count comes from the core's `AgentView`; the UI
  words its keys and lays it out. No logic of who may answer lives here.
- **Not by colour alone**: the mark has a word and an icon; an outcome has its word.
- **Gone with the session**: nothing of the mark or the list is kept after `agent-disconnected`, nor stored.
- **Both kits**: the modern kit and the tests' plain kit implement every new component of the kit's contract.
- **Playwright never on port 4173** (ruling C4): a config in the scratchpad imports the repository's and changes only
  the port (4391), the reporter and the output folder.

## Conclusions

Built in two commits (`787bd007`, `75ef3ce3`) and one fix round (`0cb3aac2`).

- **The mark** ("An agent controls this window", an icon and Disconnect) sits at the end of the title bar while a
  session is open; the window's title moves to the start meanwhile. Tab is the panel switch and never reaches it; the
  keyboard's way is `toggle-agent-control` (agent's call 66).
- **The list** "What the agent did" sits under the panels, the newest line in view, folded by its header and kept
  mounted while folded (agent's call 67); it mirrors the core's 500 lines.
- Proved by Vitest and by `app/ui/e2e/agent.spec.ts` in WebKit and Chromium, with the screenshots `agent-mark*` and
  `agent-log*`; no other screenshot changed. Four WebKit focus specs (sorting, user commands) fail on the base too.
