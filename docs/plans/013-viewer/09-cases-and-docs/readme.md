# 013/09 — Cases and docs

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** control, sandbox, e2e, app, ui,
docs

The end of plan 013: what an agent reads of the viewer, the case file `viewer` played by the runner and by an agent, the
proof that nothing of a file reaches the agent or the journal; the docs read against the code; the check with the user
at the Mac. The design: [`../00-design.md`](../00-design.md), "The agent", "Tests by plan" 09, "Docs changed by the
plan", "Risks".

**Depends on:** every step of plans 01 to 08. 03 is the controller's alone, with the user at the Mac; it is never given
to an implementer.

## Steps

| #   | Step                                                                                   | Status      | Consumes        |
| --- | -------------------------------------------------------------------------------------- | ----------- | --------------- |
| 01  | [The cases](./01-the-cases.md)                                                         | ✔️ done     | 01 to 08        |
| 02  | [The docs](./02-the-docs.md)                                                           | ✔️ done     | 01 to 08, 09/01 |
| 03  | [The check with the user](./03-the-check-with-the-user.md) — controller, with the user | ✅ approved | all             |

Strictly in this order; one commit each.

## What holds in every step

- **No content of a file leaves the window**: not to an agent, the journal, a log, an error, a report or a commit.
- No test touches the real home, `/Volumes`, a real disk, the clipboard, a browser or the network.
- 01 and 02 start no app and connect no agent to a running window. Only the controller does, in 03.
- Nothing of the user's goes to the repository: no path, name, address or picture. No product is named.

## Conclusions

Built. They are written with the user's check ([09/03](./03-the-check-with-the-user.md)).
