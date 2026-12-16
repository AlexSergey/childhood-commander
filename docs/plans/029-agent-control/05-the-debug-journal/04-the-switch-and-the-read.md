# 029/05/04 — The switch and the read

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core, engine, testing, control, e2e,
app, ui, docs

The user turns the journal on for this launch by "Write a debug journal of operations" in the Help menu (and the
palette), checked while it is on; the agent reads it by `read_trace` and never turns it on. The design:
[`../00-design.md`](../00-design.md), "The debug journal of operations", "The core" (`KeyCommand::ToggleDebugJournal`),
"The engine" (`set_debug_journal`, `journal`), "The tools" (`read_trace`), "The connection" (the command
`set_debug_journal`), "The window" (the keymap), "Dictionary keys"; decision 10.

**After this step** the whole journal is the user's to use: on from the Help menu, read in any text editor in
`<data folder>/journal/` and by the agent.

## Consumes

- 05/01: `FileJournal`, `JournalRead`, `JournalPage`, `JournalError`, `RecordingTrace` (`new`, `steps`, `runs`); the
  journal composed in `Ports.journal`. 05/02, 05/03: the steps written.
- 01/01: `CommandError::JournalUnreadable { detail }` (`journal-unreadable`) and `core.error.journal-unreadable`.
- 01/02: `State.agent.journal: bool` (off in a new engine; its `#[expect(dead_code)]` removed here, the field read by
  `menu_bar_of`), `Ports.journal`, `NullTrace` (`set_on(true)` refuses `Unreadable { detail: "no journal" }`).
- 01/03: `plays`'s table test `the_windows_own_commands_do_not_play` (`crates/control/src/player/calls/tests.rs`).
- 02/01: the tool `read_trace` listed with its schema (`run?`, `from?` ≥ 0, `limit?` 1–500), answering `not-exposed`
  until this step; `core.agent.tool.read-trace`; the run of a tool (`agent_note` with its outcome).
- 02/02: the reads in `crates/control/src/tools/reads.rs`; a read's `details` are its arguments as given (`read_trace`:
  `run`, `from`, `limit` when given), each cut to 200 characters and `…` since the final fix wave; `NOT_EXPOSED`
  (`crates/control/src/tools.rs`, looked at before any lookup), to which this step adds `toggle-debug-journal` (ruling
  C8); the test `a_tool_not_built_yet_is_refused_and_listed` (`crates/e2e/tests/it/agent/reads.rs`), removed here.
- 02/01: the test `a_tool_not_built_yet_is_not_exposed` (`crates/e2e/tests/it/agent/session.rs`), removed here.
- 02/03: the e2e harness of `crates/e2e/tests/it/agent/support.rs`: `Composed::case(feature, case, place)` (the
  composed sandbox, the session initialized), `Composed::call(tool, arguments) -> (Value, bool)`, `Composed::tree()`;
  the test `a_command_not_exposed_is_refused`, which gains `toggle-debug-journal`.
- 03/02: `KeyCommand::ToggleAgentControl` at `MenuPlace::new(MenuId::Help, 1, 0)`, right after `show-keys`, its check
  in `menu_bar_of`, its case in `use-keymap.ts` (the local `checkedOf(menu, kind)`), the two commands that made the
  handler 42: this step does the same for the journal, right after it, at `(MenuId::Help, 1, 1)`, and the handler
  becomes 43.

## Files

- `crates/core/src/keymap.rs` (`KeyCommand::ToggleDebugJournal`, its test lists), `crates/core/src/commands.rs` (the
  core command, its tests), `crates/core/src/texts.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/engine.rs` (`set_debug_journal`, `journal`), `crates/engine/src/menus.rs` (the check).
- `crates/engine/tests/it/journal.rs` (new), `crates/engine/tests/it/main.rs`.
- `crates/testing/src/recording_trace.rs` — `refusing`.
- `crates/core/src/trace.rs` (`Serialize` on `JournalPage`, camelCase).
- `crates/engine/src/agent.rs` (the attribute on `AgentState.journal` removed).
- `crates/control/src/tools.rs` (`toggle-debug-journal` in `NOT_EXPOSED`), `crates/control/src/tools/reads.rs`
  (`read_trace`), `crates/control/src/player/calls/tests.rs` (its row of `the_windows_own_commands_do_not_play`).
- `crates/e2e/tests/it/agent/trace.rs` (new), `crates/e2e/tests/it/agent/mod.rs`; `agent/session.rs` and
  `agent/reads.rs` (the two tests of a tool not built yet removed); `agent/acts.rs` (`toggle-debug-journal` among the
  commands not exposed).
- `app/tauri/src/commands.rs` (`set_debug_journal` and its test), `app/tauri/src/lib.rs` (`generate_handler!`),
  `app/tauri/build.rs` (`COMMANDS`), `app/tauri/capabilities/default.json` (`allow-set-debug-journal`),
  `app/tauri/tests/config.rs` (the count, 43).
- `app/ui/src/ipc/bindings.generated.ts` (`UPDATE_BINDINGS=1 cargo nextest run -p commander-app bindings`),
  `app/ui/src/ipc/{commands,index}.ts`, `app/ui/src/ipc/index.test.ts`, `app/ui/src/logic/use-keymap.ts`,
  `app/ui/src/logic/use-keymap.test.tsx`; every other exhaustive `switch` on `KeyCommand['kind']` that `tsc` finds
  (`app/ui/e2e/sandbox-cases.ts`).
- Goldens: `fixtures/golden/menu-bar-{classic,mac}.json` and the sandboxes' JSON goldens that hold the menu bar
  (`UPDATE_GOLDEN=1 npm run test:e2e:core`); their diff is the new item and nothing else.
- Docs, below.

## Produces

```rust
// crates/core/src/keymap.rs
pub enum KeyCommand { /* … */ ToggleDebugJournal } // `{"kind":"toggle-debug-journal"}`

// crates/core/src/commands.rs, in `core_commands()` right after `toggle-agent-control`
CoreCommand {
    id: "toggle-debug-journal",
    command: KeyCommand::ToggleDebugJournal,
    name: texts::COMMAND_TOGGLE_DEBUG_JOURNAL_NAME,
    description: texts::COMMAND_TOGGLE_DEBUG_JOURNAL_DESCRIPTION,
    applies: Applies::Anywhere,
    menu: Some(MenuPlace::new(MenuId::Help, 1, 1)),
    context: Vec::new(),
}
```

| Key | English |
| --- | --- |
| `core.command.toggle-debug-journal.name` (`COMMAND_TOGGLE_DEBUG_JOURNAL_NAME`) | Write a debug journal of operations |
| `core.command.toggle-debug-journal.description` (`COMMAND_TOGGLE_DEBUG_JOURNAL_DESCRIPTION`) | Writes every step of each operation to a file in the app's folder until you turn it off or quit. |

No key is bound to it in any preset.

```rust
// crates/engine/src/engine.rs
impl Engine {
    /// The journal's switch (`Ports.journal`): `MenuChanged` when the check changes; `JournalUnreadable` when the
    /// folder cannot be made.
    pub fn set_debug_journal(&self, on: bool) -> Result<(), CommandError>;
    /// A page of the journal.
    pub fn journal(&self, read: JournalRead) -> Result<JournalPage, CommandError>;
}
```

- `set_debug_journal`: `ports.journal.set_on(on)`; an error is `JournalUnreadable { detail }` and nothing changes.
  Then, under the lock, `state.agent.journal = ports.journal.is_on()`; when it changed, `MenuChanged` with
  `menu_bar_of`; `send_events`. The check follows the journal, so a `NullTrace` stays unchecked.
- `journal`: `ports.journal.read(read)`; `Unreadable { detail }` → `JournalUnreadable { detail }`, `NoRun { run }` →
  `JournalUnreadable { detail: "run <run> is not kept" }`.
- `menu_bar_of`'s `checked`: `KeyCommand::ToggleDebugJournal => Some(state.agent.journal)`.
- Nothing turns it on but `set_debug_journal`, and only the app's command calls that; a new engine is off.

```rust
// crates/testing/src/recording_trace.rs
impl RecordingTrace {
    /// The same, whose `set_on(true)` answers `JournalError::Unreadable { detail }` and stays off.
    pub fn refusing(self, detail: &str) -> RecordingTrace;
}
```

**The control** (`crates/control/src/tools/reads.rs`): `read_trace { run?, from?, limit? }` →
`engine.journal(JournalRead { run, from: from.unwrap_or(0), limit: limit.unwrap_or(200) })`; the result's
`structuredContent` is the page as JSON, `{ on, runs, run, lines, next }` (`JournalPage` gains `Serialize` here, its
fields in camelCase); a refusal is `isError` with `{ code: "journal-unreadable", message }`. Its
line: `agent_note(session, core.agent.tool.read-trace, details, outcome)`, the details as 02/02 writes a read's. The
player's `core_call` answers `NotACommand` for `KeyCommand::ToggleDebugJournal`; `list_commands` does not list it;
`run_command { command: "toggle-debug-journal" }` is `not-exposed`.

**The app** (`app/tauri/src/commands.rs`):

```rust
/// Turns the debug journal on or off for this launch.
#[tauri::command(async)]
pub(crate) fn set_debug_journal(engine: State<'_, Engine>, on: bool) -> Result<(), Refusal> {
    engine.set_debug_journal(on).map_err(|error| error.refusal())
}
```

**The window**: `COMMANDS.setDebugJournal = 'set_debug_journal'`; `export const setDebugJournal = (on: boolean):
Promise<void> => call('setDebugJournal', { on });`; `use-keymap.ts`: `case 'toggle-debug-journal'` sends
`setDebugJournal(!checkedOf(menu, 'toggle-debug-journal'))`, as 03/02 reads `toggle-agent-control`'s; a refusal shows
in the notice line as any refusal. It is in `ONCE_PER_PRESS`, as `eject-zone` is.

## Tests

`crates/engine/tests/it/journal.rs`, the engine over `support::ports(..)` with `journal` a `RecordingTrace`. Negative:
`the_journal_is_off_at_every_start` (the Help item unchecked, `is_on` false), `a_journal_that_cannot_be_made_is_refused`
(`refusing("permission-denied")`: `journal-unreadable`, no `MenuChanged`, the item unchecked),
`a_run_not_kept_is_refused`. Positive: `the_help_menu_checks_the_journal_while_on` (on: `MenuChanged` with the item
checked; off: unchecked), `the_journal_is_read_through_the_engine`.

`crates/core/src/commands.rs`: the id list and `the_core_commands_have_the_designs_places` gain
`toggle-debug-journal` at `(MenuId::Help, 1, 1)`. `crates/core/src/keymap.rs`: its wire form.

`crates/e2e/tests/it/agent/trace.rs`, on the composed app of the agent's harness (a sandbox, its own data folder).
Negative:

- `no_tool_turns_the_journal_on` (every tool of `tools/list` called with the arguments its schema takes,
  `run_command { command: "toggle-debug-journal" }` refused `not-exposed`; then the journal is off and
  `<data folder>/journal` does not exist)
- `read_trace_of_a_run_not_kept_is_refused` (`isError`, `journal-unreadable`)

Positive:

- `read_trace_reads_the_last_run` (the journal turned on by `engine.set_debug_journal(true)`, the user's switch; a copy
  run and confirmed by the tools; `read_trace {}`: `on` true, its run, the first line `begin` of `copy`, the last
  `end` `done`, `next` null)
- `read_trace_reads_a_page_from_a_line_on` (`from`, `limit`, `next`)

`app/tauri/src/commands.rs`: `set_debug_journal_turns_the_journal_on_and_off`. Vitest `use-keymap.test.tsx`: `turns
the debug journal on and off by the menu's check`; `ipc/index.test.ts`: `setDebugJournal` sends `set_debug_journal`
with `{ on }`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-control -p commander-testing -p commander-app`,
  `npm run test:e2e:core` (the menus' goldens changed by the new item alone), `npx vitest run
  src/logic/use-keymap.test.tsx src/ipc/index.test.ts` (in `app/ui`), Playwright (no screenshot changes) by the
  scratchpad's config on port 4391, never `npm run test:e2e:ui` on 4173 (ruling C4)
- `npm run lint` (clippy with `-D warnings`, `tsc` of both projects, the code's lint), `cargo fmt --all --check`
- `git diff -- fixtures/` shows only the item `toggle-debug-journal` added

## Docs

- `docs/restrictions/privacy.md`, a section "The debug journal": off by default in every build, turned on by the user
  for one launch, never stored; one file per operation in `<data folder>/journal/`, `0600` in a `0700` folder, at most
  20 files of 4 MiB, the oldest removed; it holds the operation's own paths, the system's answers (errno), the ways and
  looks, a counter and no time, never a file's contents, a size, another name or a secret; read by the user in any text
  editor and by a connected agent (`read_trace`), never sent.
- `docs/restrictions/deletion-safety.md`, "An agent's commands": the agent reads the debug journal and cannot turn it on
  (`toggle-debug-journal` is not exposed).
- `docs/architecture/README.md`, "Events and commands": `set_debug_journal`, `KeyCommand::ToggleDebugJournal`, the Help
  menu's item.
- `docs/testing.md`: how a check reads the journal (`read_trace`, or the file) against what an act must have done.

## Commit

`feat(engine): the debug journal turned on from the Help menu and read by the agent`

## Pre-flight

- **Ruling C8**: `toggle-debug-journal` joins `NOT_EXPOSED` and the table of `plays` in this commit, the commit that
  makes it; before it, its id was `unknown-command` (refused all the same). `no_tool_turns_the_journal_on` proves no
  tool reaches `set_debug_journal`: only the app's command calls it.
- **The agent never turns the journal on** (decision 10): `Engine::set_debug_journal` is called by the command
  `set_debug_journal` alone (`grep -rn set_debug_journal crates/control` finds nothing).
- `read_trace` reads while the journal is off too (the files are the app's own, written while the user had it on):
  `on` says which; privacy.md says it.
