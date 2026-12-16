# 029/02/04 — The parity

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** control, e2e, docs

Every sandbox case is played once more, its steps that have a tool sent as an agent's messages through
`Session::answer_with`, the others on the same session's player: the report and the UI's JSON are the goldens of
`fixtures/sandboxes/golden/`, unchanged. So an agent playing a sandbox case gets the report the runner gets, and the
tools are the runner's mechanics, not a second copy of them. The design: [`../00-design.md`](../00-design.md), "The e2e
tests' way, reused", "Testing" (parity), "Tests by plan" 2, "Acceptance" (the second point); agent's calls 9, 25, 26.

**After this step** `every_sandbox_case_played_by_an_agent_gives_its_golden` holds for every feature of the runner.

## Consumes

- 02/03: every act, `compose_case`, `Composed`. 02/02: the note of every call, `Session::answer_with`. 02/01:
  `Session::open`, the protocol (`initialize`, `tools/call`).
- 01/03: `Player`, `Witness`, `Call`, `Recorder`, `play_step`, `Given`, `typed`. 01/02: `set_agent_listening`,
  `Engine::agent_may`, `REPORT_ANSWERED_BY_AGENT`. 01/01: `AgentPlace::Sandbox`.
- As built: `run_feature`, `run_case`, `run_with`, `CORE_FEATURES` and the `the_<feature>_cases_hold` tests of
  `crates/e2e/tests/it/sandboxes.rs`, `assert_golden`.

## Files

- `crates/control/src/session.rs`: `Session::player`, `Session::open_on` (`open` calls it with a new subscription).
- `crates/e2e/tests/it/sandboxes/run.rs`: `Driver`, `run_feature_with`; the agent's steps; `Recorder` in agent mode.
- `crates/e2e/tests/it/sandboxes/run/agent.rs` (new): the steps as tool calls (`tool_of`), the answers left to the user.
- `crates/e2e/tests/it/agent/parity.rs` (new), `agent/mod.rs`.
- `docs/testing.md`.

## Produces

```rust
// crates/control/src/session.rs
impl<'e> Session<'e> {
    /// The session's own player: a step with no tool is played on it, so one stream of events serves both (the
    /// parity's runner).
    pub fn player(&mut self) -> &mut Player<'e>;
    /// `open` on a receiver subscribed before: the parity's runner settles both panels on it first, so no event
    /// between its settling and the session is lost.
    pub fn open_on(engine: &'e Engine, place: AgentPlace, events: Receiver<Event>) -> Result<Self, ControlError>;
}

// crates/e2e/tests/it/sandboxes/run.rs
/// Who plays a case's steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Driver {
    /// The runner on its own player, as built.
    Direct,
    /// An agent's session in the sandbox: each step with a tool as a `tools/call`, the others on the session's player.
    Agent,
}
/// `run_feature` with `driver`. `Agent` never writes a golden, whatever `UPDATE_GOLDEN` says.
pub(crate) fn run_feature_with(feature: &str, driver: Driver) -> Result<FeatureRun, String>;

// crates/e2e/tests/it/sandboxes/run/agent.rs
/// The `tools/call` line a step is played by, or `None` for a step with no tool (its own player plays it).
pub(super) fn tool_of(step: &Step, snapshot: &Snapshot, question: Option<&QuestionView>, id: u64)
    -> Result<Option<Vec<u8>>, String>;
```

`run_feature` is `run_feature_with(feature, Driver::Direct)`; `run_case` and `run_with` take the driver.

**A case in agent mode.** `run_with` composes and settles as before on its receiver, then
`engine.set_agent_listening(true)`, `Session::open_on(engine, AgentPlace::Sandbox, events)` with that same receiver, and
`initialize` through `answer_with`. Each step is played by `tool_of`'s line through `session.answer_with(line, &mut
recorder)`, or by `play_step(session.player(), &mut recorder, ..)` when it has none. A tool's result with `isError`
whose code the engine gave was already written by `recorder.refused` (the player told it); one of the control's own
codes is the step's error, as the runner's "`x` is not in the left panel's rows" is.

| Step | Played by |
| --- | --- |
| `open`, `cursor` | `open`, `put_cursor` (`panel`, `name`) |
| `parent`, `activate` | `open_parent`, `activate_panel` |
| `select` | `select` (`names`): a toggle each, as the step |
| `run` | `run_command` (`command` the action's id) |
| `command` | the panel made active first when it is not (`activate_panel`), as the step does; then `run_command` (`command` the core id) |
| `select-by-mask`, `unselect-by-mask` | `run_command` (`select-by-mask`, `unselect-by-mask`), no activation, as the step |
| `open-zone` | `open_zone` |
| `answer` | `answer` (`question` the shown one's id, `answer`, `forAll`, `values` as the case gives them), when `Engine::agent_may` says the agent may give it; else, and for the program's and the quit's questions, the step on the session's player as the user's (`Answerer::User`), as a check by hand leaves it to the user |
| `key`, `setting`, `bind`, `unbind`, `reset-keys`, `save-command`, `run-command`, `zone-act`, the cables | the session's player, as the runner plays them |

**The recorder in agent mode** writes what the direct run writes, so the goldens hold:

- `AgentConnected`, `AgentCommand` and `AgentDisconnected` are no line, no event of the JSON, and end no wait (`saw`
  answers `false`).
- An `OperationFinished` whose report holds `core.report.answered-by-agent` lines: each is checked to be one of the
  agent's accepted `answer` calls during that operation, in order (the recorder counts them; a line without its call, or
  a call without its line, fails the case), then taken out of the report before its line and its JSON are written.
- The step's words (`  step N …`), the refusals, the listings, the order lines are written as in the direct run.

## Tests

`crates/e2e/tests/it/agent/parity.rs`, `mod negative`:

- `an_answer_only_the_user_may_give_is_never_sent_as_the_agents` — `file-operations` "a locked item is never replaced
  without its own answer" in agent mode: its yes is played as the user's (the run's record of the steps left to the user
  holds it) and the session's `read_log` holds no `answer` with `replace`; the report is its golden's lines for the
  case.
- `an_answered_by_agent_line_without_its_answer_fails_the_case` — the recorder's check on a made-up `OperationFinished`
  holding one such line and no answer counted: an error naming the case.

`mod positive`:

- `every_sandbox_case_played_by_an_agent_gives_its_golden` — for every feature of `CORE_FEATURES`
  (`crates/e2e/tests/it/sandboxes.rs`), `run_feature_with(feature, Driver::Agent)`: its report equals
  `fixtures/sandboxes/golden/<feature>.txt` and its answers equal `<feature>.json`, byte for byte.

`crates/e2e/tests/it/sandboxes.rs`: every `the_<feature>_cases_hold` unchanged.

## Checks

- `cargo nextest run -p commander-e2e --locked`; `git diff --stat -- fixtures/` empty, also after a run with
  `UPDATE_GOLDEN=1` (the agent's run writes nothing)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run
  check:crate-deps`
- `npm run test:cov:rust` (the control crate's lines are counted by the e2e tests in the workspace's run)

## Docs

- `docs/testing.md`, "Every case, run": every case is played a second time by an agent's session
  (`Driver::Agent`), the steps with a tool as the protocol's messages, the answers only the user may give as the user's;
  the report and the JSON are the same goldens. The table of the kinds of tests: "Sandbox cases" gains the parity
  (`crates/e2e/tests/it/agent/parity.rs`).

## Commit

`test(e2e): every sandbox case played by an agent gives its golden`

## Pre-flight

- **No case turns a confirmation off** (checked at `c4e3c601`: no `core.confirm.*` in `fixtures/sandboxes/*.toml`).
  While a session is open every confirmation is asked, so a future case that turns one off is asked a question the
  direct run is not: such a case is left out of the agent's run by name, with that reason, and 01/02's
  `a_confirmation_turned_off_is_asked_while_an_agent_is_connected` covers it.
- The agent's answers add `answered-by-agent` lines to the report: the recorder checks and takes them out, never
  ignores them, so the parity proves both the lines and the rest of the report.
- Every step runs on the session's one player and one receiver; a second subscription would see the same events in
  another order between the two panels' listings.
- The run is about twice the sandbox runner's time; `test:e2e:core` runs both.
