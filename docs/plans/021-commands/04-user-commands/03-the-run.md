# 021/04/03 — The run

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, app, ui, e2e, docs

The engine runs a user command: `Engine::run_user_command(command, panel)` checks it at once (known, applicable, the
one action slot free), then a worker thread asks the `Asked` texts, writes the list file, builds the `Invocation`,
asks the program question unless the command's definition is trusted (Run stores the trust), runs it through
`Programs`, empties the list and ends: a failure is `ProgramFailed`, a shown output (or a non-zero exit, or a dry run)
a view of the module that owns the commands, and both panels are listed again. The user commands also join the
keymap (`RunUserCommand` known while the command exists), the key editor (a row each) and the menu bar (the user menu
and Commands › User commands). The commands are read from the provider's `commands.list` setting; this step writes
none (04/04 does). The design: [`../00-design.md`](../00-design.md), "Implementation" ("The engine": the registry, a
user command's run, the merged keymap; "The core: settings, the descriptor, questions, the snapshot and the events":
`ProgramFailed`; "Dictionary keys"); decision 7; agent's calls 10, 12, 13, 19.

## Consumes

- 04/01: `UserCommand` (`applies`, `definition`, `asked_prompts`, `needs_list`), `UserCommandId`, `Definition`,
  `RunPlaces`, `invocation_of`, `decode_commands`, `decode_trusted`, `encode_trusted`, `UserCommands`,
  `ModuleDescriptor::user_commands`, `program_question`, `asked_question`, `asked_field`, `ProgramError::text`,
  `CommandError::CommandNotApplicable`, `FakePrograms`, `MemorySelectionList`, `MEMORY_SELECTION_LIST`.
- 04/02: `Ports.programs`, `Ports.selection_list`.
- 01/01: `ModuleSettings::structured`, `Structured`.
- 01/03: the registry's provider rule (`RegistryError::ProvidedTwice { what: &'static str, module: String }`,
  `what` = `"keymaps"` for the keymap), `State.keys` and the recompute of the merged keymap
  (`crates/engine/src/keys.rs`: `merged_keymap`, `refresh_keys`) with its `known` predicate (`Registry::knows`),
  `KeymapChanged`.
- 01/05: `settings::write(inner, key, value)` (`crates/engine/src/settings.rs`): the engine's own write of a hidden or
  structured setting (the save, then `SettingChanged`; refused `settings-read-only` on a read-only file), which 01/06
  made call `refresh_keys` too.
- 01/06: the key editor's rows (`key_editor_view` in `keys.rs`, `KeyEditorView`, `KeyRow`), the dropped bindings'
  texts, `CommandError::UnknownCommand { command: u32 }` (`unknown-command`, `core.error.unknown-command`).
- 02/01: `MenuItem`, `Availability` (`allows`), and `menu_bar`'s `user` argument (the user menu; Commands › User
  commands is its submenu when it is not empty).
- 02/02: where the engine builds the snapshot's `menu` and the `MenuChanged` / `KeymapChanged` menus
  (`crates/engine/src/menus.rs`), today with an empty user menu.
- The engine as built: `start_action` and `finish` (`actions.rs`: the action slot `State.action`, the worker
  `inner.workers.spawn`, the views `state.view_ids`, `state.views`, `Event::ModuleShows`, the listings
  `prepare_listing` / `spawn_listing`), `Arrival::Refreshed { keep_selection }` (`listing.rs`), `EngineQuestions`,
  `Asker`, `Engine::answer_question` (`questions.rs`, `engine.rs`), `Panel::target` (`panels.rs`), `ERROR_INTERNAL`.

## Files

- `crates/core/src/event.rs` — `Event::ProgramFailed`; its wire test.
- `crates/core/src/user_command.rs` — `user_menu` (pure) and its tests (in `user_command/tests.rs`).
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the keys below.
- `crates/engine/src/registry.rs` — `Registry::user_commands`, the second provider refused; tests.
- `crates/engine/src/programs.rs` (new) — the run.
- `crates/engine/src/questions.rs` — `Asker::Program(UserCommandId)`; `may_ask` answers `true` for it.
- `crates/engine/src/engine.rs` — `Engine::run_user_command`; `answer_question` cancels the run's token on Cancel of a
  `Program` question (as for `Action`).
- `crates/engine/src/state.rs` — `State.recent`, `RECENT_RUNS`, `State::remember_run`; tests.
- `crates/engine/src/actions.rs` — `start_action` remembers `RunAction { action }` once the run has started.
- `crates/engine/src/keys.rs` — `known` holds the defined user commands; `refresh_keys` also merges again when the
  key is the user-commands provider's `list_setting` (04/04's edits write it); the key editor's user-command rows.
- `crates/engine/src/menus.rs` — the bar's user menu from the provider's list.
- `crates/engine/src/lib.rs` — `mod programs;`.
- `crates/engine/src/testing.rs`, `crates/engine/tests/support/mod.rs` — `Setup.programs`, `Setup.list`,
  `commands_provider()`, `store_with_commands`, `engine_running` (below).
- `crates/engine/tests/user_commands.rs` (new) — the integration tests below.
- `crates/e2e/tests/lines/mod.rs` — `program-failed` line.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated (`Event` gains `program-failed`).
- `app/ui/src/state/reduce.ts` — `program-failed` sets the notice; `app/ui/src/state/reduce.test.ts`.

## Produces

```rust
// crates/core/src/event.rs
/// A user command could not run or failed; `reason` in the core's words.
#[serde(rename_all = "camelCase")]
ProgramFailed { command: UserCommandId, reason: Text },   // {"type":"program-failed","command":1,"reason":{…}}

// crates/core/src/user_command.rs
/// The user menu: the commands in the list's order; the commands of a group in one submenu titled by the group
/// (`core.command.user.name` with `name` = the group), placed where the group's first command is. Each item is
/// `MenuItem::Command { command: KeyCommand::RunUserCommand { command: id }, title: core.command.user.name (name),
/// chord: the first chord of `keymap` bound to it, enabled: at.allows(command.applies()), checked: None }`.
pub fn user_menu(commands: &[UserCommand], keymap: &[KeyBinding], at: Availability) -> Vec<MenuItem>;
```

```rust
// crates/engine/src/registry.rs
impl Registry {
    /// The one module that owns the user commands, with its provision; `None` without one.
    pub fn user_commands(&self) -> Option<(&ModuleId, &UserCommands)>;
}
// `register` refuses a second module with `user_commands()`: `RegistryError::ProvidedTwice { what: "user-commands",
// module: <the second module's id> }`.

// crates/engine/src/state.rs
/// How many commands the palette remembers.
pub(crate) const RECENT_RUNS: usize = 20;
pub(crate) struct State { /* …, */
    /// The commands run through `run_action` and `run_user_command`, newest first, at most `RECENT_RUNS`; in memory
    /// only (read by the palette, plan 05).
    pub(crate) recent: Vec<KeyCommand>,
}
impl State {
    /// Puts `command` first, dropping an equal one further down and the oldest past `RECENT_RUNS`.
    pub(crate) fn remember_run(&mut self, command: KeyCommand);
}

// crates/engine/src/questions.rs
pub(crate) enum Asker { Operation(OperationId), Action(ActionId), Mask(MaskAsk), /* 02/05's Quit, then: */
    /// A user command's run: its asked texts and its program question.
    Program(UserCommandId) }

// crates/engine/src/programs.rs
/// The name of every program thread.
const THREAD_NAME: &str = "commander-program";
/// Checks and starts the run; returns once it has started (its questions, failure and output come as events).
pub(crate) fn start_user_command(inner: &Arc<Inner>, command: UserCommandId, panel: PanelId)
    -> Result<(), CommandError>;
/// The provider's user commands as stored now; empty without a provider.
pub(crate) fn user_commands_of(registry: &Registry, state: &State) -> Vec<UserCommand>;

// crates/engine/src/engine.rs
impl Engine {
    /// Runs the user command `command` on what `panel` shows; returns once the run has started. `UnknownCommand` for
    /// an id the list does not hold (or without a provider), `CommandNotApplicable` when the cursor or the selection
    /// it needs is missing, `ActionRunning` while an action or a program runs. Its asked texts and its first-run
    /// confirmation come as questions; its failure as `ProgramFailed`; a shown output as a view.
    pub fn run_user_command(&self, command: UserCommandId, panel: PanelId) -> Result<(), CommandError>;
}
```

`start_user_command`, under the lock: after shutdown `Ok(())`; the provider (`registry.user_commands()`) and the
command by id in `decode_commands` of its `list_setting` (none → `UnknownCommand { command: id.get() }`); the
target `panel.target(panel, other.location())` and `other_cursor` = the other panel's target's `cursor`;
`target.applies(command.applies())` else `CommandNotApplicable { name }`; `state.action.is_some()` →
`ActionRunning`; `trusted` = `decode_trusted(trusted_setting)` holds `command.definition()`; a new `CancelToken` in
`state.action`; `state.remember_run(RunUserCommand { command })`; unlock; spawn `commander-program` (a spawn error frees
the slot, `Internal`). The thread, with `EngineQuestions::new(weak inner, Asker::Program(id), token)`:

1. `asked_prompts` not empty → `ask(asked_question(&name, &prompts))`; an `Err` (Cancel, shutdown) ends the run
   quietly; the answers are `reply.values.text(&asked_field(n))` for `n` in `1..=prompts.len()`.
2. `needs_list` → `selection_list.write(paths)` with the selected entries' paths, or the cursor's alone; an `Err`
   ends the run failed with `core_text(ERROR_INTERNAL)`.
3. `invocation_of(&command, &places, &answers, list)`; an `Err` ends the run failed with `error.text()`.
4. not `trusted` → `ask(program_question(&name, &invocation))`; an `Err` (Cancel, shutdown) ends the run quietly
   after emptying the list; `Ok` → `settings::write(inner, trusted_setting,
   SettingValue::Structured(encode_trusted(trusted +
   definition)?))`, an `Err` of the encode or a refused save ignored (the run goes on; it asks again next time).
5. `programs.run(&invocation)`; then `selection_list.clear()` when a list was written (an error ignored).

The end, under the lenient lock: `state.action = None`; after shutdown nothing more. A quiet end queues nothing. Any
other end: a failure queues `ProgramFailed { command, reason }` (`ProgramError::text(&command.program)` for a
`Programs` error); a `ProgramEnd` with `dry_run` queues a view titled `core.program.dry-run` (`name`) whose body is
`core.program.output.body` with `output` = the program and each argument, one per line; a `ProgramEnd` with
`Output::Shown` or a `code` other than `Some(0)` queues a view titled `core.program.output.title` (`name`, `code` as
text) or, for `code: None`, `core.program.stopped.title` (`name`), its body `core.program.output.body` (`output` or
an empty text); each view is `Event::ModuleShows { view, module: the provider's id, content }` registered in
`state.views` as an action's is. Then both panels are listed again (`Arrival::Refreshed { keep_selection: true }`,
`prepare_listing` under the lock, `spawn_listing` after it): a program may change anything. So every run that does
not end quietly ends with a `Ready` listing of both panels, after its event.

- `answer_question`: `Asker::Program(_)` on Cancel cancels `state.action`'s token, as `Action` does.
- `keys.rs`: `known(RunUserCommand { command })` is whether `user_commands_of` holds `command`; the key editor lists,
  after the described commands, one row per user command in the list's order: `command: RunUserCommand { id }`,
  `context: Panels`, `title: core.command.user.name (name)`, `description: core.command.user.description (program)`.
- `menus.rs`: the bar's `user` argument is `user_menu(&user_commands_of(..), &merged.bindings, availability)`.

## Dictionary keys

| Key                                | English                               |
| ---------------------------------- | ------------------------------------- |
| `core.command.user.name`           | {name}                                |
| `core.command.user.description`    | Runs {program}.                       |
| `core.program.output.title`        | “{name}” ended with code {code}       |
| `core.program.stopped.title`       | “{name}” was stopped                  |
| `core.program.output.body`         | {output}                              |
| `core.program.dry-run`             | Dry run: “{name}” was not started.    |

Constants `COMMAND_USER_NAME`, `COMMAND_USER_DESCRIPTION`, `PROGRAM_OUTPUT_TITLE`, `PROGRAM_STOPPED_TITLE`,
`PROGRAM_OUTPUT_BODY`, `PROGRAM_DRY_RUN` (`ERROR_UNKNOWN_COMMAND` is 01/06's).

## Tests

- `crates/engine/tests/support/mod.rs`: `commands_provider()` — a module `commands` with the four settings of 04/04
  (its English dictionary a string literal) and `with_user_commands`; `store_with_commands(commands: &[UserCommand],
  trusted: &[Definition]) -> MemorySettingsStore`; `engine_running(tree, store, programs: FakePrograms, list:
  MemorySelectionList) -> Setup`; `Setup.programs: Arc<FakePrograms>`, `Setup.list: Arc<MemorySelectionList>`.
- `crates/engine/tests/user_commands.rs` (`TREE`: `home/a.txt`, `home/b.txt`, `home/docs/`, `home/empty/`; both
  panels at `home`; the commands: 1 `Write args` → `/disk/home/bin/write-args.sh` with `CursorPath`, 2 `Note` with
  `Asked { prompt: "Message" }` and a literal `-n`, 3 `List` with `SelectedListFile`, 4 `Show` with `Output::Shown`),
  negative: `an_unknown_command_is_refused` (`UnknownCommand { command: 9 }`),
  `without_a_provider_every_command_is_unknown`, `a_cursor_command_in_an_empty_folder_does_not_apply` (the panel in
  `empty` → `CommandNotApplicable { name: "Write args" }`), `a_second_run_while_one_runs_is_refused` (a held fake →
  `ActionRunning` for `run_user_command` and for `run_action`), `cancel_at_the_first_run_question_runs_nothing`
  (`QuestionAsked` with the `program` body; Cancel → `QuestionClosed`, no invocation, nothing saved, no listing again),
  `cancel_at_the_asked_question_runs_nothing`, `a_program_that_is_gone_fails_with_its_reason` (the fake answers
  `NotFound` → `ProgramFailed` with `core.program.failed.not-found` and `path`, then both panels listed again),
  `a_changed_argument_asks_again` (the trusted definition has another literal → the program question is asked),
  `a_list_that_cannot_be_written_fails_and_runs_nothing`, `shutdown_while_asking_runs_nothing`; positive:
  `the_first_run_asks_and_run_trusts_the_definition` (Confirm → one invocation, its first argument the cursor's path;
  the last save holds `commands.trusted` with the definition), `a_trusted_command_runs_without_asking`,
  `the_asked_answer_is_an_argument_in_its_place` (`["-n", "hello"]` order kept), `the_list_is_written_then_emptied`
  (`list.writes()` is `[[a.txt, b.txt]]` for both selected, `list.current()` empty after, the argument
  `AppFile(MEMORY_SELECTION_LIST)`), `a_shown_output_is_a_view_of_the_commands_module` (`ModuleShows` of `commands`,
  title `core.program.output.title` with `code` `0`, the body the output), `a_non_zero_exit_is_shown_even_when_hidden`,
  `a_signal_is_shown_as_stopped`, `a_dry_run_is_shown_as_a_dry_run`,
  `both_panels_are_listed_again_with_the_selection_kept`, `the_user_menu_lists_the_commands_and_their_group` (command 2
  and 3 in group `Tools` → `snapshot.menu.user` is `[Write args, Tools ▸ [Note, List], Show]`; the Commands menu holds
  the `User commands` submenu), `a_user_menu_item_is_greyed_without_its_cursor` (the panel in `empty` → `Write args`
  disabled), `a_key_change_to_a_user_command_is_kept` (`hotkeys.changes` binding ⌃⌘1 to command 1 → in the snapshot's
  keymap), `a_key_change_to_a_gone_command_is_dropped` (to command 9 → not in the keymap, `core.keys.dropped.unknown` in
  the key editor), `the_key_editor_has_a_row_per_user_command`, `a_run_is_remembered_first`.
- `crates/engine/src/state.rs`, negative `the_recent_list_keeps_twenty`; positive `a_command_run_again_moves_first`.
- `crates/engine/src/registry.rs`, negative `a_second_user_commands_provider_is_refused`; positive
  `the_user_commands_provider_is_found`.
- `crates/core/src/user_command/tests.rs`, negative `a_user_menu_item_needing_a_missing_cursor_is_greyed`; positive
  `a_group_is_one_submenu_where_its_first_command_is`, `a_user_menu_item_shows_its_first_chord`.
- `crates/core/src/event.rs`, positive `program_failed_is_tagged_on_the_wire`.
- `app/ui/src/state/reduce.test.ts`, positive `program-failed sets the notice to its reason`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo nextest run -p commander-e2e --test menu` (the bar's goldens do not change: no module provides user commands
  in the release build yet), `cargo nextest run -p commander-e2e --test sandboxes`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/state` (in `app/ui`), `npm run lint:ts`, `npx knip`

## Docs

- `docs/architecture/README.md`: "Modules and operations" — a user command's run (not an operation: the program is
  the user's own; the confirmation of its first run and after any change; the one action slot; both panels listed
  again; its output as a view of the module that owns the commands); "Events and commands" — `program-failed`; "The
  keymap" — a user command can be bound like an action and is dropped when it is gone; "Menus" — the user menu.

## Commit

`feat(engine): a user command runs after its first confirmation`

## Pre-flight

- `State.recent`, `RECENT_RUNS` and `State::remember_run` are born here with both writers (`start_action` once the
  run holds the slot, `start_user_command`); 05/03 only reads the list.
- `CommandError::UnknownCommand` and its text are 01/06's; this step adds no error variant.
- The engine's write of the trust is 01/05's `settings::write` (no `write_structured`); a read-only file refuses it
  and the run goes on.
- `Asker::Program` answers true in `EngineQuestions::may_ask`: the asked and the program questions are the core's
  own, asked through the run's port.
