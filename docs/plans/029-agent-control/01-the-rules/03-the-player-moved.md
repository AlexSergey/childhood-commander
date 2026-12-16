# 029/01/03 — The player moved

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** control, e2e, scripts, docs

The sandbox runner's way of driving the engine — find an entry by its name, call the engine as the UI would, wait for
the step's end, list the touched panels again, close with the barrier — moves out of the test into a new crate,
`commander-control`, as `Player`. The runner keeps what is its own (its lines, its phones and disks, the JSON of the
UI's cases) and plays through the moved player, told every event through a `Witness`. Every golden stays byte for byte:
that is the proof that the player the agent will use is the one the tests prove. The design:
[`../00-design.md`](../00-design.md), "The e2e tests' way, reused", "Implementation", "Where the code lives", "The
control crate" (the player), "Tests by plan" 1, "Risks" (the player's move); agent's calls 9, 18, 19, 25.

**This step touches the runner every golden rests on** (`crates/e2e/tests/it/sandboxes/run.rs`, 1 452 lines). It moves
mechanics and keeps the lines. A golden that changes stops the step.

**After this step** `commander-control` is a library with `Player`; nothing but the e2e tests uses it; no protocol yet.

## Consumes

- 01/02: `Engine::rows`, `Answerer`, `Engine::answer_as`, `Engine::subscribe`, `MAX_WINDOW`,
  `Engine::{set_agent_listening, agent_connected, agent_disconnected}` and `Event::AgentDisconnected` (the session's
  end, ruling C7). 01/01: `AgentSessionId`.
- As built, in `crates/e2e/tests/it/sandboxes/run.rs`: `CoreCall`, `core_call`, `End` and `End::reached`, `settled`,
  `Player` (`finish`, `barrier`, `record`, `next`, `write`, `listed_again`, `listed_again_from`, `touched_panels`,
  `saved_ends`, `program_ends`, `settled_by`, `make_active`, `entry`, `cursor_entry`, `folder`, the fields `running`,
  `ended`, `acted`, `acting`, `own_question`, `saving`, `programming`, `settling`); `run/zones.rs` (`Seen`,
  `open_zone`, `zone_act`, `cable`, `places_settle`, `settle_places`); `answer.rs` (`typed`); `support::GUARD`.
- As built: `scripts/check-crate-deps.ts` (`TABLE`, `findViolations`) and its tests; `.commitlintrc.cjs`.

## Files

- `crates/control/Cargo.toml` (new): `commander-control`, "The control of the running app by an agent: the player of
  the engine's commands, the protocol and the tools.", the workspace's `version`, `edition`, `rust-version`, `publish`,
  `license`, `[lints] workspace = true`; dependencies `commander-core`, `commander-engine`, `thiserror` only (`serde`
  and `serde_json` come with their first use in 02/01 and 02/02, else `cargo machete` fails).
- `crates/control/src/lib.rs` (new): `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, the crate's doc, `mod
  player;` and its `pub use`.
- `crates/control/src/player.rs` (new): `Player`, `Call`, `Played`, `PlayError`, `Until`, `Witness`, `Silent`.
- `crates/control/src/player/end.rs` (new): `End`, `settled` (moved), their tests in `player/end/tests.rs`.
- `crates/control/src/player/calls.rs` (new): what a `KeyCommand` calls (`core_call`, moved, private), `plays`;
  `player/calls/tests.rs` (new).
- `crates/control/src/player/values.rs` (new): `Given`, `typed` (moved from `answer.rs`).
- `Cargo.lock`; `.commitlintrc.cjs` (`control` among the scopes).
- `scripts/check-crate-deps.ts`, `scripts/check-crate-deps.test.ts`.
- `crates/e2e/Cargo.toml`: the dev-dependency `commander-control`.
- `crates/e2e/tests/it/sandboxes/run.rs`, `run/zones.rs`, `answer.rs`: the runner on the moved player.
- `crates/e2e/tests/it/agent/mod.rs`, `agent/player.rs` (new); `crates/e2e/tests/it/main.rs` (`mod agent;`);
  `crates/e2e/tests/it/support/mod.rs` (an engine over a `FakeFolderSource`, for `agent/player.rs`).
- `docs/architecture/README.md`, `docs/testing.md`, `docs/dependencies.md`, `docs/quality.md`.

## Produces

```rust
// crates/control/src/player.rs
/// Plays commands on the engine as a person would and waits for each to end.
pub struct Player<'e> {
    engine: &'e Engine, events: Receiver<Event>, guard: Duration,
    /// The panel of the last action or saved list: what an operation it starts touches.
    acting: Option<PanelId>,
    /// The panels the running operation touches, from its `OperationStarted` on.
    running: Option<Vec<PanelId>>,
    /// The panels the operation that just ended touched, until they are listed again; none when it changed nothing.
    ended: Option<Vec<PanelId>>,
    acted: bool, own_question: bool, saving: Option<PanelId>, programming: bool,
    /// The last `OperationFinished` seen.
    last_report: Option<Event>,
    /// The agent's session it plays for, if any: its `AgentDisconnected` ends every wait (`Disconnected`).
    session: Option<AgentSessionId>,
}

/// Told every event the player receives; `true` when it says something a step may wait for. The runner writes its
/// golden lines in one; the session's is `Silent`.
pub trait Witness {
    fn saw(&mut self, event: &Event) -> bool;
    /// A command was refused: told before the barrier, so its line comes before the barrier's events.
    fn refused(&mut self, _refusal: &Refusal) {}
    /// A sizing or a count of `panel` is waited for (`Some`) or no longer (`None`).
    fn settling(&mut self, _panel: Option<PanelId>) {}
    /// `panel` was listed again after an operation ended: the view that ended the wait.
    fn listed_again(&mut self, _panel: PanelId, _view: &PanelView) {}
    /// Asked once a step's end came: `true` hands the rest of the step to the caller, the panels not listed again
    /// and no barrier (the runner's places settle after a phone failed).
    fn takes_over(&mut self) -> bool { false }
}
/// Writes nothing; every event may end a wait.
#[derive(Clone, Copy, Debug, Default)]
pub struct Silent;

pub enum Call<'a> {
    Open { panel: PanelId, entry: EntryId }, Parent { panel: PanelId }, Cursor { panel: PanelId, entry: EntryId },
    Toggle { panel: PanelId, entry: EntryId }, Activate { panel: PanelId },
    /// What the UI calls for `command` on `panel`; the panel is not made active first.
    Command { panel: PanelId, command: &'a KeyCommand }, OpenZone { panel: PanelId, zone: ZoneId },
    ZoneAct { zone: ZoneId, act: ZoneAct },
    Answer { by: Answerer, question: QuestionId, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer> },
    Cancel { operation: OperationId },
    // The runner's alone, never a tool's:
    Setting(SettingUpdate), Keymap(KeymapEdit), UserCommands(UserCommandsEdit),
    RunUserCommand { panel: PanelId, command: UserCommandId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Played { Done, Refused(Refusal), Running }

#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    #[error("`{name}` is not in the {panel:?} panel's rows")] NotListed { panel: PanelId, name: String },
    #[error("`{name}` is shown in {} rows of the {panel:?} panel", rows.len())]
    AmbiguousName { panel: PanelId, name: String, rows: Vec<u32> },
    #[error("there is no zone `{name}`")] NoSuchZone { name: String },
    #[error("two tabs are named `{name}`")] AmbiguousZone { name: String },
    #[error("{command:?} is the window's own")] NotACommand { command: KeyCommand },
    #[error("`{field}` is not a field of the question")] NotAField { field: String },
    #[error("`{field}` is given a value of another shape than the field takes")] WrongValue { field: String },
    #[error("no barrier within the guard")] NoBarrier,
    #[error("the engine's events ended, or the session played for ended")] Disconnected,
    #[error(transparent)] Engine(#[from] CommandError),
}

pub enum Until { OperationEnded, QuestionAsked, PanelListed { panel: PanelId }, ZonesChanged }

impl<'e> Player<'e> {
    pub fn new(engine: &'e Engine, events: Receiver<Event>, guard: Duration) -> Self;
    /// The same player, playing for `session`: from here an `AgentDisconnected` of `session` received by any wait
    /// (`play`, `wait`, `next`, `barrier`, 02/02's `catch_up`) ends it with `PlayError::Disconnected`, nothing undone,
    /// and every later `play` or `wait` is `Disconnected` at once (ruling C7). The runner's player plays for none.
    pub fn of_session(self, session: AgentSessionId) -> Self;
    /// The engine it plays on.
    pub fn engine(&self) -> &'e Engine;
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
    /// Receives the next event within the guard and tells `witness`; `NoBarrier` when none comes.
    pub fn next(&mut self, witness: &mut dyn Witness) -> Result<(), PlayError>;
    /// Activates the active panel again and tells `witness` every event before that `ActivePanelChanged`.
    pub fn barrier(&mut self, witness: &mut dyn Witness) -> Result<(), PlayError>;
    /// The panels the operation that just ended touched and that were not listed again yet; empty when none.
    pub fn take_ended(&mut self) -> Vec<PanelId>;
}

// crates/control/src/player/calls.rs
/// Whether `command` calls the core: `core_call` has an arm for it. `false` for every other (as built: `OpenSettings`,
/// `ShowKeys`, `ShowBreakdown`, `UserMenu`, `ShowMenu`, `ContextMenu`, `OpenPalette`, `EjectZone`, `ToggleButtonBar`,
/// `Quit`, `RunUserCommand`; 03/02's and 05/04's toggles too).
pub fn plays(command: &KeyCommand) -> bool;

// crates/control/src/player/values.rs
/// A field's value as a step or a tool gives it, before it is typed by the field's kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Given { Text(String), Check(bool) }
/// The values, each typed by the kind of the shown field it names: a text, a choice's value, a secret, a check.
pub fn typed(values: &BTreeMap<String, Given>, question: &QuestionView) -> Result<Vec<FieldAnswer>, PlayError>;
```

`lib.rs` re-exports `Call`, `Given`, `PlayError`, `Played`, `Player`, `Silent`, `Until`, `Witness`, `plays`, `typed`.
Every public item gets its doc comment.

**What `play` does**, the runner's code moved and nothing else changed:

| `Call` | Engine | `End` |
| --- | --- | --- |
| `Open` | `open_entry` | `Listed { panel, from }` (`from` the folder's segments now) |
| `Parent` | `open_parent` | `Nothing` at a zone's root, else `Listed` |
| `Cursor` | `move_cursor(panel, CursorMove::To { entry })` | `Nothing` |
| `Toggle` | `select(panel, SelectRequest::Toggle { entry })` | `Nothing` |
| `Activate` | `activate_panel` | `Activated { panel }` |
| `Command` | `core_call(command)` as `Player::call` does today (the cursor's entry for `Open`, `ToggleSelect`, `LoadSelection`; nothing when the cursor is on no entry; `SelectByMask` sets `own_question`, `SaveSelection` `saving` and `acting`, `RunAction` `acting`, `ComparePanels` `own_question`; the sizes and counts through `settled_by`, which tells `witness.settling`); `NotACommand` when `plays` is `false` | as today |
| `OpenZone` | `open_zone` | `Entered { panel, zone }` |
| `ZoneAct` | `act_on_zone(zone, act)` | `ZoneActed { zone }` (new): its `ZoneActFailed`, or a `ZonesChanged` in which `zone` is gone or its volume not mounted |
| `Answer` | `answer_as(by, ..)` | the runner's choice as today (`own_question`, `saving`, `running`, `programming`) |
| `Cancel` | `cancel_operation` | `Operation` |
| `Setting` | `update_setting` | `Sorted { panel: Right }` for `FOLDERS_FIRST_SETTING`, else `Nothing` |
| `Keymap`, `UserCommands` | `edit_keymap`, `edit_user_commands` | `Nothing` |
| `RunUserCommand` | `run_user_command` (sets `programming`) | `Program` |

Then `finish`, moved: a refusal is `witness.refused(&refusal)`, the barrier and `Played::Refused`; `Program` and
`Saved` wait as `program_ends` and `saved_ends` do; any other end is awaited, every event told `witness.saw` (a `false`
never ends a wait), then `witness.takes_over()` (`true`: `Played::Done` at once, `ended` kept for `take_ended`), then
the panels of `ended` listed again (`witness.listed_again` for each `Ready` one, then each event told, the left panel's
first, as today), then the barrier → `Played::Done`. An end, a listing again or a user command's end that does not come
within the guard is `Played::Running`; a barrier that does not come is `NoBarrier`; a closed channel, or the
`AgentDisconnected` of the session played for (`of_session`), `Disconnected` (told the witness first, as every event).

- The player tracks what the runner's `write` tracked, before it tells the witness: `OperationStarted` (`running` from
  `touched_panels`, `acted` false), `OperationProgress` in `Phase::Acting` (`acted`), `OperationFinished` (`ended`,
  `last_report`). `MenuChanged` and `ButtonsChanged` are never told the witness and end no wait, as today.
- `entry`: `Engine::rows(panel, first, MAX_WINDOW)` from 0 until the snapshot's `total`, every row whose `name` is
  `name` with its index. One → its id. None, or `row` given and the row there is not `name` → `NotListed`. More than
  one and no `row` → `AmbiguousName { rows }`; with `row` → the one at it.
- `zone`: the snapshot's `zones` by `name`: one → its id; none → `NoSuchZone`; more → `AmbiguousZone`.
- `wait`: already true at once — `QuestionAsked` while a question is shown, `OperationEnded` while none runs,
  `PanelListed` while the panel is `Ready` — then the barrier → `true`; else events until the end (`OperationFinished`
  then the touched panels listed again; `QuestionAsked`; a `Ready` `PanelChanged` of the panel; `ZonesChanged`) or
  `limit` → `false`, then the barrier either way. It changes nothing.
- The guard: what the runner gives (`support::GUARD`, 10 s); the session gives 60 s (02/01).

**The runner** keeps its lines and plays through the player:

- Its `Player` becomes `Recorder` (it implements `Witness`): `names`, `root`, `phones`, `disks`, `lines`, `seen`,
  `folders`, `step_events`, `refusal`, `listed`, and the settling flag of `settling`. Its `write` is `saw`; `refused`
  writes the `refused <code>` line and keeps the refusal; `listed_again` inserts the listing in `listed`;
  `takes_over` is `phones.have_failed()`.
- Its step dispatch `play_step(player: &mut Player<'_>, recorder: &mut Recorder<'_>, step: &Step, question:
  Option<&QuestionView>) -> Result<(), String>` maps each `Step` to a `Call`: `Open` → `entry` then `Open`; `Parent`;
  `Cursor`; `Select` → a `Toggle` for each name; `Activate`; `Run` → `Command { RunAction }`; `Key` → the panel made
  active first when it is not (`Activate`), then, for a bound chord whose command `plays`, `Command`; `Command` → the
  same activation, then `Command` (an id with a dot refused as today); `SelectByMask`, `UnselectByMask` → `Command {
  SelectByMask { mode } }`, no activation (as today); `Setting`, `Bind`, `Unbind`, `ResetKeys`, `SaveCommand`,
  `RunCommand` → their `Call`s, with the order lines and the key editor's warning written by the runner after an
  accepted one, as today; `Answer` → `typed` (each `CaseValue` as a `Given`) then `Answer { by: Answerer::User }`;
  `OpenZone` → `zone` then `OpenZone`.
- The cables (`cable`) and `zone-act` (`zone_act`) stay the runner's: they act on its phones and disks and wait by
  `player.next(recorder)`; a refused act is `recorder.refused` and `player.barrier(recorder)`; `settle_places` takes
  `player.take_ended()`.
- `Played::Running` is the runner's error "the step did not end within the guard", as today; a `PlayError` is its
  words.
- `step_words`' "ui-only" is `!plays(&binding.command)`.

**The crate guard.** `TABLE` gains `['commander-control', ['commander-core', 'commander-engine']]`. A new rule in
`findViolations`: a crate other than `commander-app` and `commander-e2e` that depends on `commander-control` (normal,
dev or build) is a violation, "only the app and the e2e tests depend on commander-control".

## Tests

`crates/control/src/player/end/tests.rs`, `mod negative`: `no_end_is_reached_by_an_event_it_does_not_wait_for` (each
`End` against another panel's event, a `MenuChanged`, an unsettled view); `mod positive`:
`each_end_is_reached_by_its_event` (each `End` and the events that reach it, `ZoneActed` among them).

`crates/control/src/player/calls/tests.rs`, `mod negative`: `the_windows_own_commands_do_not_play` — `plays` is
`false` for each `KeyCommand` with no core call, listed one by one (`OpenSettings`, `ShowKeys`, `ShowBreakdown`,
`UserMenu`, `ShowMenu`, `ContextMenu`, `OpenPalette`, `EjectZone`, `ToggleButtonBar`, `Quit`, `RunUserCommand`): the
table 03/02 and 05/04 each add their toggle's row to (ruling C8); `mod positive`: `the_core_calls_play` (one of each
`core_call` arm). `core_call` keeps its last arm `_ => None`, so a command added later is `NotACommand` until a step
gives it a core call on purpose.

`crates/e2e/tests/it/agent/player.rs`, on an engine whose startup disk lists a `FakeFolderSource` (a new
`support::engine_over_source(source: FakeFolderSource) -> Engine`), `mod negative`:

- `a_name_not_listed_is_not_listed` — `NotListed`; and a `row` at which another name is.
- `a_name_shown_twice_needs_its_row` — two files whose exact names are `b"a\xff"` and `b"a\xfe"`
  (`FakeFolderSource::with_exact`), both shown `a�`: `AmbiguousName { rows }` with both indexes.
- `a_wait_ends_when_its_session_ends` — the engine listening, a session opened by `agent_connected`, the player
  `of_session(id)`; `agent_disconnected(id)`; then `wait(Until::QuestionAsked, GUARD, &mut Silent)` is
  `Err(Disconnected)` at once (the event is already in its receiver: no clock). A player of another session, or of
  none, waits on (`Ok(false)` within a limit of 50 ms, nothing to come).

`mod positive`:

- `a_name_shown_twice_is_found_by_its_row` — each by its row, two different ids.
- `an_entry_past_the_first_window_is_found` — 600 files: `file-0550.txt` is found, and the snapshot's window still
  starts at 0.

`crates/e2e/tests/it/sandboxes.rs`: every `the_<feature>_cases_hold` unchanged, against the goldens unchanged.

`scripts/check-crate-deps.test.ts`, `describe('negative cases')`: `refuses a crate other than the app and e2e depending
on commander-control`, `refuses commander-control depending on the store`; `describe('positive cases')`: `allows
commander-control on the core and the engine`, `allows the app and e2e to depend on commander-control`.

## Checks

- `npm run test:e2e:core` — every golden unchanged; `git diff --stat -- fixtures/` is empty
- `cargo nextest run -p commander-control --locked`
- `npm run test:scripts`, `npm run check:crate-deps`, `npm run check:machete`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/architecture/README.md`: the crate table gains `commander-control` (`crates/control`, built: "the control of the
  running app by an agent: `Player`, which plays the engine's commands as a person would and waits for their end; the
  protocol and the tools come with plan 029/02", may depend on core, engine) and says only the app and the e2e tests
  depend on it; the guard's paragraph names the new rule.
- `docs/testing.md`, "Every case, run": the steps are played by `commander_control::Player`, the runner writing its
  lines as its `Witness`.
- `docs/dependencies.md`: `thiserror`'s row gains `control`.
- `docs/quality.md`, "Layer 4": the scopes gain `control` (and `mtp`, which the list lacks).

## Commit

`refactor(e2e): the sandbox runner plays through commander-control's player`

## Pre-flight

- The runner's `entry` read the snapshot's window alone; the moved one reads the whole listing by `Engine::rows`.
  No case names an entry outside its first window, so no golden changes; a case that does now finds it.
- `Call::Command` does not make the panel active: the runner's `key` and `command` steps make it active first, as
  `make_active` did, and `run`, `select-by-mask` and `unselect-by-mask` do not, as today. A tool that needs the active
  panel says so itself (02/03).
- `plays(EjectZone)` is `false`, as `core_call` has no arm for it today: a key bound to it stays "ui-only" in the
  goldens. The session plays `eject-zone` as `Call::ZoneAct` (02/03).
- `answer::typed` took the runner's `CaseValue`; the control crate may not depend on `commander-sandbox`, so it takes
  `Given`, and the runner maps one to the other.
- The `Witness` methods past `saw` and the player's `next`, `barrier`, `take_ended`, `engine` are the least the
  runner needs to keep its lines, its phones and its disks; the design's "The control crate" gains them in this
  commit. Another the implementer finds needed is added there the same way.
- If a golden changes, look first at the order of the lines around a refusal (told before the barrier), the panels
  listed again (the left one first) and the unsettled `panel-changed` lines of a sizing (the witness's flag).
- **Ruling C7**: the session's end reaches a wait in progress through the engine's `AgentDisconnected`, so 03's
  `stop` and Disconnect never wait for the thread `commander-agent`; the design's "The control crate" gains
  `of_session` and the second meaning of `Disconnected` in this commit.
- **Ruling C9**: `control` joins `.commitlintrc.cjs`'s `scope-enum` here, the first step that writes in
  `crates/control`; 02's and 03/03's commits use it.
