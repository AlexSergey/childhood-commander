# 029/03/02 — The switch

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core, engine, control, app, ui,
e2e, docs

"Let an agent control this window" in the Help menu (and the palette) turns the socket of 03/01 on for this launch;
its check says whether it listens. Turning it off, the quit, or the mark's Disconnect (04/01) ends the session. A
connection is served by a session of `commander-control` in the place of the composition: `sandbox` in a sandbox build,
`real-disk` in any other. The design: [`../00-design.md`](../00-design.md), "Turned on by the user, local only, a mark
while connected", "The core: who answers" (`KeyCommand::ToggleAgentControl`), "The connection" (the commands), "The
window" (the keymap), "Dictionary keys"; decisions 5 and 9; agent's calls 7, 10 and 38.

**After this step** a user can let an agent in from the Help menu, and an agent that connects to the socket is served;
the window shows no mark yet (04/01), and the bridge is 03/03.

## Consumes

- 03/01: `AgentControl::{start, disconnect, stop}`, `Serve`, `SocketPlace::of`, `SocketError::command_error`,
  `commander_control::place::SOCKET_FOLDER`; the attribute `expect(dead_code)` on `mod control;`, removed here.
- 01/01: `commander_core::{AgentPlace, AgentSessionId, AgentView}`, `CommandError::{NoAgent, ControlOff,
  ControlUnavailable}`.
- 01/02: `Engine::{set_agent_listening, agent_disconnected, snapshot}`, `Snapshot.agent: Option<AgentView>`,
  `State.agent.listening`; `set_agent_listening` queues `MenuChanged` when the check changes, and its `false` ends an
  open session (`AgentDisconnected`).
- 01/03: `plays` and its table test `the_windows_own_commands_do_not_play` (`crates/control/src/player/calls/tests.rs`;
  `core_call`'s last arm `_ => None` makes the new command `NotACommand`).
- 02/01: `commander_control::serve(engine: &Engine, place: AgentPlace, input: impl BufRead, output: impl Write) ->
  Result<(), ControlError>`, `ControlError::{Refused, Io}`. 02/02: `NOT_EXPOSED` (`crates/control/src/tools.rs`, a
  slice of nine ids, looked at before any lookup) and 02/03's test `a_command_not_exposed_is_refused`.

## Files

- `crates/core/src/keymap.rs` (`KeyCommand::ToggleAgentControl`), `crates/core/src/commands.rs` (its `CoreCommand`
  and tests), `crates/core/src/texts.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/menus.rs` (the check, its tests).
- `crates/control/src/`: `toggle-agent-control` added to `NOT_EXPOSED` (`tools.rs`), and its rows to
  `the_windows_own_commands_do_not_play` (`player/calls/tests.rs`) and to `a_command_not_exposed_is_refused`
  (`crates/e2e/tests/it/agent/acts.rs`) — ruling C8, in this commit.
- `app/tauri/src/control.rs` (`AgentSwitch`, `serve_on`), `app/tauri/src/control/tests.rs`.
- `app/tauri/src/compose.rs` (`Composition.agent_place`, `tell` made `pub(crate)`), `app/tauri/src/compose/tests.rs`.
- `app/tauri/src/commands.rs` (two commands), `app/tauri/src/lib.rs` (the state, the handler, the quit, the attribute
  removed), `app/tauri/build.rs` (`COMMANDS`), `app/tauri/capabilities/default.json`, `app/tauri/tests/config.rs`
  (the count, 42).
- `app/ui/src/ipc/bindings.generated.ts` (regenerated), `app/ui/src/ipc/commands.ts`, `app/ui/src/ipc/index.ts`,
  `app/ui/src/ipc/index.test.ts`, `app/ui/src/logic/use-keymap.ts`, `app/ui/src/logic/use-keymap.test.tsx`,
  `app/ui/e2e/sandbox-cases.ts` (the kinds only the UI runs).
- Goldens: `fixtures/golden/menu-bar-classic.json`, `fixtures/golden/menu-bar-mac.json`, and every
  `fixtures/sandboxes/golden/<feature>.json` that holds the menu bar, the palette or the key rows.
- Docs, below.

## Produces

```rust
// crates/core/src/keymap.rs, KeyCommand (tag `kind`, kebab-case: `{"kind":"toggle-agent-control"}`)
    /// The UI turns "Let an agent control this window" on or off (`set_agent_control`); the engine never receives it.
    ToggleAgentControl,

// crates/core/src/commands.rs, core_commands(), after `show-keys`
CoreCommand {
    id: "toggle-agent-control",
    command: KeyCommand::ToggleAgentControl,
    name: texts::COMMAND_TOGGLE_AGENT_CONTROL_NAME,
    description: texts::COMMAND_TOGGLE_AGENT_CONTROL_DESCRIPTION,
    applies: Applies::Anywhere,
    menu: Some(MenuPlace::new(MenuId::Help, 1, 0)),
    context: Vec::new(),
},

// crates/engine/src/menus.rs, menu_bar_of's `checked`
    KeyCommand::ToggleAgentControl => Some(state.agent.listening),

// app/tauri/src/compose.rs, Composition
    /// Where an agent's session acts: `Sandbox` for `Mode::Sandbox`, `RealDisk` for a dry run and a release build.
    pub agent_place: AgentPlace,

// app/tauri/src/control.rs
/// The Help menu's switch, managed by Tauri: the socket's folder, the composition's place and the listener while on.
pub(crate) struct AgentSwitch { /* folder: PathBuf, place: AgentPlace, on: Mutex<Option<AgentControl>> */ }
impl AgentSwitch {
    /// Off: nothing listens until `turn_on`.
    pub(crate) fn new(folder: PathBuf, place: AgentPlace) -> AgentSwitch;
    /// The composition's place, given to every session.
    pub(crate) fn place(&self) -> AgentPlace;
    /// On while off: `SocketPlace::of(folder, Build::CURRENT)`, `AgentControl::start(place, serve, deaf)`, then
    /// `engine.set_agent_listening(true)`; a refused place or start → `ControlUnavailable { detail }`, nothing
    /// listens and the check stays off; the engine refusing → the control stopped, its error. On while on: `Ok`,
    /// nothing changes; a listener that ended by itself (fix round 1 of 03/01) is stopped and started anew.
    pub(crate) fn turn_on(&self, engine: &Engine, serve: Serve, deaf: Deaf) -> Result<(), CommandError>;
    /// `AgentControl::stop`, then `engine.set_agent_listening(false)` (which ends the session). Off while off: only
    /// `set_agent_listening(false)`.
    pub(crate) fn turn_off(&self, engine: &Engine) -> Result<(), CommandError>;
    /// Ends the open session at once: `AgentControl::disconnect`, then `engine.agent_disconnected(session)` with the
    /// session of `engine.agent_session()?` (as built: read before the switch's lock is taken, no snapshot built);
    /// none open → `NoAgent`. The listener stays on (gap 6).
    pub(crate) fn disconnect(&self, engine: &Engine) -> Result<(), CommandError>;
    /// At the quit, before `shut_down`: `AgentControl::stop` when on (the thread `commander-control` joined, never
    /// `commander-agent`), then `engine.set_agent_listening(false)`, its error ignored, so a wait of the session ends
    /// by `AgentDisconnected` at once (ruling C7).
    pub(crate) fn quit(&self, engine: &Engine);
}

/// One connection served by `commander_control::serve(engine, place, BufReader::new(clone), stream)`. A session the
/// engine refuses (`ControlError::Refused`, as when the switch goes off at that moment) ends quietly; an `Io` error
/// is told on stderr through `compose::tell`.
pub(crate) fn serve_on(engine: &Engine, place: AgentPlace, stream: UnixStream);

// app/tauri/src/commands.rs
/// Turns "Let an agent control this window" on or off for this launch.
#[tauri::command(async)]
pub(crate) fn set_agent_control(app: AppHandle, engine: State<'_, Engine>, switch: State<'_, AgentSwitch>, on: bool)
    -> Result<(), Refusal>;
/// Ends the agent's session; letting an agent in stays on.
#[tauri::command(async)]
pub(crate) fn disconnect_agent(engine: State<'_, Engine>, switch: State<'_, AgentSwitch>) -> Result<(), Refusal>;
```

- **`set_agent_control`'s `serve`**: a clone of `app` moved into the closure, which takes `app.try_state::<Engine>()`
  and runs `serve_on(&engine, switch.place(), stream)`; with no engine (the app ending) it drops the stream.
- **`setup`** (`lib.rs`) manages `AgentSwitch::new(std::env::temp_dir().join(SOCKET_FOLDER),
  composition.agent_place)`; the temporary folder is read there once. **The quit** (`app.run`'s closure): when
  `tells_the_end`, `AgentSwitch::quit` runs before `shut_down`.
- **The handler, the manifest, the capability and the UI's `COMMANDS`** gain `set_agent_control` and
  `disconnect_agent` (`allow-set-agent-control`, `allow-disconnect-agent`), after `breakdown`; `config.rs` counts 42.
- **The UI**: `COMMANDS.setAgentControl = 'set_agent_control'`, `COMMANDS.disconnectAgent = 'disconnect_agent'`;
  `ipc/index.ts`:

  ```ts
  /** Turns "Let an agent control this window" on or off for this launch. */
  export const setAgentControl = (on: boolean): Promise<void> => call('setAgentControl', { on });

  /** Ends the agent's session; letting an agent in stays on. */
  export const disconnectAgent = (): Promise<void> => call('disconnectAgent');
  ```

- **The keymap** (`use-keymap.ts`): `case 'toggle-agent-control'` → `(): Promise<void> => setAgentControl(!on)`,
  `on` the `checked` of the bar's item whose command is `toggle-agent-control` (`snapshot.menu.menus`, searched
  through the submenus; `false` when the bar has none). `'toggle-agent-control'` joins `ONCE_PER_PRESS`. A refusal
  shows in the notice line as any refusal (`send`).
- **The other players**: `core_call(&KeyCommand::ToggleAgentControl)` is `None` (`PlayError::NotACommand`), and
  `toggle-agent-control` is `not-exposed` to `run_command` and left out of `list_commands`. `app/ui/e2e/
  sandbox-cases.ts` lists it with the kinds only the UI runs.

| Key | English |
| --- | --- |
| `core.command.toggle-agent-control.name` (`COMMAND_TOGGLE_AGENT_CONTROL_NAME`) | Let an agent control this window |
| `core.command.toggle-agent-control.description` (`COMMAND_TOGGLE_AGENT_CONTROL_DESCRIPTION`) | Lets an AI agent on this Mac run commands in this window until you turn it off or quit. |

## Tests

`app/tauri/src/control/tests.rs` (03/01's helpers; an engine composed by `compose(…, test_host(…), Mode::DryRun { log:
None })` held in an `Arc` so that `serve` can own it; its events read through `engine.subscribe()`). Negative:

- `control_is_off_at_every_start` (a composed engine: the Help menu's item `checked: Some(false)`, nothing at the
  place, `snapshot().agent` `None`)
- `a_refused_place_leaves_the_check_off` (a folder `0755`: `ControlUnavailable`, no `MenuChanged` with the check on)
- `disconnect_without_an_agent_is_refused` (`NoAgent`)
- `a_session_refused_by_the_engine_closes_its_connection` (the listener started without `set_agent_listening(true)`:
  the client reads the end of its stream; no `AgentConnected`)

Positive:

- `turning_control_off_removes_the_socket_and_ends_the_session` (a client sends `initialize`; then `turn_off`: no
  socket at the place, `AgentDisconnected` of its session, the check off, the client reads the end of its stream)
- `a_connection_is_served_by_a_session` (`initialize` written, its answer read: `serverInfo.name` is
  `childhood-commander`; `AgentConnected` with `place` `real-disk`)
- `disconnect_ends_the_session_and_the_listener_stays` (`AgentDisconnected`; a new client is served)
- `turning_control_on_twice_starts_one_listener`
- `the_quit_removes_the_socket`

`app/tauri/src/compose/tests.rs`, negative: `a_dry_run_is_a_real_disk_for_an_agent`; positive:
`a_sandbox_is_the_agents_sandbox`.

`crates/engine/src/menus.rs`, negative: `agent_control_is_unchecked_while_not_listening`; positive:
`the_help_menu_checks_agent_control_while_listening`.

`crates/core/src/commands.rs`: `toggle-agent-control` in the list of ids after `show-keys`, its place `(MenuId::Help,
1, 0)` in `the_core_commands_have_the_designs_places`; `crates/core/src/keymap.rs`: its wire form
`{"kind":"toggle-agent-control"}`. The control crate: `toggle-agent-control` in the table of the commands not exposed
(02/03's test) and of `NotACommand` (01/03's).

Vitest `app/ui/src/logic/use-keymap.test.tsx`, negative: `turns agent control on when the bar has no check for it`
(`setAgentControl(true)`), `shows a refused switch in the notice line`; positive: `turns agent control on and off by
the menu's check` (`setAgentControl` called with `true` when unchecked, `false` when checked).
`app/ui/src/ipc/index.test.ts`: the two commands with their arguments in the table of calls.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-control -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then the diff: only `KeyCommand`'s new kind
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, then the diff of the goldens: only the Help menu's new group and item, the
  palette's and the key rows' new command; every `<feature>.txt` unchanged; then `npm run test:e2e:core`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`,
  `npm run check:crate-deps`
- `npx vitest run src/logic/use-keymap.test.tsx src/ipc/index.test.ts` (in `app/ui`), `npm run lint:ts`,
  `npm run knip`
- Playwright, `sandboxes.spec.ts` and `menu.spec.ts`, by a config in the scratchpad that imports the repository's and
  changes only the port (4391), the reporter and the output folder: never on 4173 (ruling C4)

## Docs

- `docs/restrictions/privacy.md`: a new paragraph under "The network only for what the user set up": letting an agent
  in is a Unix domain socket of the Mac's own file system, `0600` in a `0700` folder of the user's temporary folder,
  made only while the user has turned it on in the Help menu for this launch; no port, no address, no crate of the
  network, nothing of it stored; a socket of the Mac's own file system is no network, as USB is none.
- `docs/architecture/README.md`, "Events and commands": `set_agent_control`, `disconnect_agent`, the UI's
  `toggle-agent-control`; "Crates": the app's `control/`; `Composition.agent_place`.
- `docs/testing.md`, "Where things live": the switch's tests in `app/tauri/src/control/tests.rs`.

## Commit

`feat(app): "Let an agent control this window" in the Help menu`

## Pre-flight

- `set_agent_listening(true)` comes after the socket listens and `false` after it is gone, so the check never says
  more than is true; a connection accepted between `start` and `set_agent_listening(true)` is refused by the engine
  (`ControlOff`) and closed (the negative test above).
- The menu's native check is set back by `menu::restore_check` after a click, as for the button bar; the engine's
  `MenuChanged` sets it.
- `Build::CURRENT` is `Debug` in every test: the tests' socket is `dev.sock`.
- Nothing of the switch is stored: `AgentSwitch::new` is off, and no setting names it (`control_is_off_at_every_start`).
- **Ruling C7**: Disconnect is `AgentControl::disconnect` (the stream shut) and then `agent_disconnected` of the open
  session, so the mark goes at once even while the session waits; `turn_off` and `quit` join only the accepting
  thread, and the engine's `AgentDisconnected` (from `set_agent_listening(false)`) ends a wait in progress
  (`Player::of_session`, 01/03).
- **Ruling C8**: `toggle-agent-control` sits right after `show-keys` in `core_commands()`; 05/04 puts
  `toggle-debug-journal` right after it. Its id is refused `not-exposed` from this commit, before any lookup.
- **The checked item** in `use-keymap.ts` is read by one local function, `checkedOf(menu: MenuBar, kind:
  KeyCommand['kind']): boolean` (the bar searched through its submenus; `false` when no item has it), which 05/04
  reuses for `toggle-debug-journal`.
- The goldens this step changes are the menus' alone (`fixtures/golden/menu-bar-*.json` and the sandboxes' JSON that
  hold the menu bar, the palette or the key rows), by the new item and nothing else; every `<feature>.txt` stays (the
  parity's ruling C11 is about the agent's lines, which never reach a golden).
