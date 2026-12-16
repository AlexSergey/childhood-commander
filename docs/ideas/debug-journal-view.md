# A view of the debug journal in the app

**Since:** 2026-12-16 · **Proposed by:** the agent

## Problem

The debug journal of the operations (plan [029](../plans/029-agent-control/00-design.md), its plan 05) is a folder of
JSON-lines files in the app's data folder. The user reads it in any text editor, and a connected agent by
`read_trace`; the app itself shows nothing of it, and a run's lines are hard to follow as raw JSON.

## Direction

Open a run's file in plan 013's viewer, its lines shown as the steps they are (the call, its result, the way chosen,
the look taken), with the run's operation and end at the top; perhaps a Help menu item that opens the journal's
folder in a panel. Waits for plan 013's viewer; nothing of it is planned yet.
