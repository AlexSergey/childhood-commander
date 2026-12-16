# 029/01 — The rules in the core and the engine

**Status:** 🔨 in progress, waiting for the user's look · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core,
engine, control, e2e, app, ui, scripts, docs

Who may answer a question, the agent's session in the engine, and the e2e runner's way of driving the engine moved into
a crate of its own, so that the tools of plan 02 stand on rules that are already proved. After this plan nothing listens
and no agent can connect: the rules hold in the core and the engine, and the runner plays every sandbox case through
`commander_control::Player` with every golden unchanged. The design: [`../00-design.md`](../00-design.md),
"Implementation": "The core: who answers", "The engine", "The control crate" (the player), "Tests by plan" 1; decisions
4, 7; agent's calls 4, 5, 9, 17, 18, 21 to 25, 29, 36, 38.

**Depends on:** plan [022](../../022-volumes/readme.md) merged (`c4e3c601`).

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [Who answers](./01-who-answers.md) | ✔️ done | — |
| 02 | [The session in the engine](./02-the-session-in-the-engine.md) | ✔️ done | 01/01 |
| 03 | [The player moved](./03-the-player-moved.md) | ✔️ done | 01/02 |

Strictly in this order, one commit each, one implementer at a time.

## What holds in every step

- **The rule lives in one place each**: which answer is the user's is `agent_may_answer` (core, pure), and whether a
  confirmation may be skipped is `EngineQuestions::ask` (engine). No other code decides either; the control crate only
  shows what the rule says (`agentMay`).
- **A refused agent's answer changes nothing**: no event, the question still shown with the same id, the asker still
  waiting; the user's click answers it as before.
- **Nothing of a session is stored**: the engine's switches start off in every new engine; the session's lines live in
  memory.
- **Every golden stays byte for byte**: `fixtures/sandboxes/golden/*.{txt,json}`, `fixtures/golden/*`. A golden that
  changes stops the step: the change is a defect of the step, never a reason to update the golden.
- **No test touches a real disk, the real data folder or the real temporary folder**, and nothing starts the app
  (ruling C1).

## Conclusions

Built in three commits (`f5157d3f`, `f63e8151`, `1ebe8961`), each reviewed clean; every golden byte for byte unchanged.

- **Who answers** is one pure rule, `agent_may_answer` (`crates/core/src/agent.rs`), an arm for every kind of question
  and no catch-all, proved row by row by a table test; the six refusals have their codes and words.
- **The engine** takes every answer through `answer_as`; an agent's is checked under the state's lock against the
  shown question only, and a refused one changes nothing. While a session is open every confirmation is asked
  (`EngineQuestions::ask`); the agent's accepted answers are kept in the state and become "answered by the agent"
  lines of the operation's report, even after the agent left. Proved on the engine (`crates/engine/tests/it/agent.rs`)
  and later on the composed app.
- **The player** moved into `commander-control`; the sandbox runner plays every case through it as its `Witness`.
- Decided while built: a phone move's same-file note stays the agent's Confirm, an accepted answer for all applies to
  the later questions of its kind in the run (agent's calls 59, 60). The engine test
  `a_folder_that_a_run_changed_while_it_was_opened_is_read_from_its_start` failed once under load
  ([`known-issues`](../../../known-issues/engine-run-changed-folder-test-flaked-under-load.md)).
- The final review's fix wave added `Engine::peek`, `Engine::agent_session` and `Engine::activate_panel_again`, so the
  control's reads keep the UI's menus and the player's barrier never undoes a user's switch (agent's calls 72, 75).
