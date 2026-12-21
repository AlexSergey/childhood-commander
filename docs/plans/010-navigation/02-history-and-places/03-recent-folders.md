# 010/02/03 — Recent folders

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, control, sandbox, e2e,
app, ui

Both panels' folders are remembered together, newest first, at most 100, each once: the list the Recent picker of
plan 05 shows. "Clear history" forgets it with both panels' back and forward, in memory (plan 06 does the file). The
design: [`../../00-design.md`](../../00-design.md), "Behaviour" (History), "Safety and privacy", "History"
(`remember_folder`, `RECENT_FOLDERS`), "Commands" (`clear-history`), "The engine" (`clear_history`), "The agent" (not
exposed); decisions 5 and 6; agent's calls 5 and 18.

**After this step** the recent folders are kept in memory and Clear history empties every list. Nothing shows the
recent folders yet (05/01).

## Consumes

- 02/01: `History`, `NavigationState.history`, `history::arrived`, `Arrived`, the IPC's and the agent's layout of a
  command. 02/02: the places as user arrivals.
- As built: `NOT_EXPOSED` (`crates/control/src/tools.rs`) and its copies in `crates/e2e/tests/it/agent/reads.rs`
  (`NOT_EXPOSED: [&str; N]`) and `acts.rs` (`a_command_not_exposed_is_refused`).

## Files

- `crates/core/src/history.rs` (`RECENT_FOLDERS`, `remember_folder`), `crates/core/src/lib.rs`,
  `crates/core/src/keymap.rs`, `crates/core/src/commands.rs`, `crates/core/src/texts.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/navigation.rs`, `crates/engine/src/navigation/history.rs`, `crates/engine/src/engine.rs`.
- `crates/control/src/tools.rs` (`NOT_EXPOSED`), `crates/control/src/player/calls.rs`, `calls/tests.rs`;
  `crates/e2e/tests/it/agent/{reads,acts}.rs`.
- `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/default.json`.
- `app/ui/src/ipc/bindings.generated.ts` (regenerated), `commands.ts`, `index.ts`, `index.test.ts`,
  `app/ui/src/logic/use-keymap.ts`, `use-keymap.test.tsx`, `app/ui/e2e/sandbox-cases.ts`.
- `fixtures/sandboxes/navigation.toml`; the goldens as 02/01 regenerates them.

## Produces

```rust
// crates/core/src/history.rs
/// How many folders the recent folders keep.
pub const RECENT_FOLDERS: usize = 100;
/// Puts `folder` first, dropping an equal one and the oldest past `RECENT_FOLDERS`. Pure.
pub fn remember_folder<T: PartialEq>(recent: &mut Vec<T>, folder: T);

// crates/core/src/keymap.rs, KeyCommand ("clear-history"), after `OpenPlace`
    /// Forgets both panels' back and forward and the recent folders.
    ClearHistory,

// crates/engine/src/navigation.rs, NavigationState gains
/// Both panels' folders, newest first, at most `RECENT_FOLDERS`.
pub(crate) recent: Vec<Location>,

// crates/engine/src/engine.rs
impl Engine {
    /// Both panels' back and forward and the recent folders emptied, in memory (06/02: and in `session.json`). No
    /// event: nothing shown changes.
    pub fn clear_history(&self) -> Result<(), CommandError>;
}
```

- **`history::arrived`** also remembers: for every arrival of the user's (`Opened`, `Up`, `Back`, `Forward`, and the
  later `Linked`, `GoneTo`, `Picked`) into another folder, `remember_folder(&mut recent, arrived.left)`, then
  `remember_folder(&mut recent, new location)`: the folder the panel started in counts too, and the folder landed in
  is first.
- A gone folder that Back forgets stays in the recent folders: the picker shows it `Missing` (05/01).
- `core_commands()`: `clear-history` after `open-root`, `ClearHistory`, `Applies::Anywhere`, Go 1, 4, no key in
  either preset, no context menu.
- **IPC**: `clear_history()` after `open_place`; `COMMANDS.clearHistory: 'clear_history'`; `clearHistory()`;
  `use-keymap.ts`: `'clear-history'` → `clearHistory()`; `effective` → `null`.
- **The agent**: `CoreCall::ClearHistory` → `clear_history()`, `End::Nothing` (the sandbox's runner plays it);
  `"clear-history"` joins `NOT_EXPOSED` (the user's own state: agent's call 18), so `list_commands` leaves it out and
  `run_command` refuses it `not-exposed`; in a case played by the agent the step is left to the user.

| Key | English |
| --- | --- |
| `core.command.clear-history.name` / `.description` | Clear history / Forgets back, forward and the recent folders of both panels. |

## Tests

`crates/core/src/history.rs`, negative: `the_oldest_past_100_recent_folders_is_dropped`,
`a_folder_remembered_twice_is_one_entry`. Positive: `the_newest_folder_is_first`.

`crates/engine/src/navigation/history.rs` (unit tests on `crate::testing`, which read `state.navigation`), negative:
`a_re_read_is_not_a_recent_folder`. Positive: `recent_keeps_100_distinct_newest_first` (both panels, 120 folders),
`clear_history_empties_back_forward_and_recent`.

`crates/engine/tests/it/history.rs`, positive: `back_after_clear_history_does_nothing`.

`crates/e2e/tests/it/agent/acts.rs`: `a_command_not_exposed_is_refused` gains `clear-history`; `reads.rs`'s
`NOT_EXPOSED` (and `a_command_not_exposed_is_not_listed`) gains it. `calls/tests.rs`, commands' tests,
`use-keymap.test.tsx` (`sends clear_history for the command from the menu`), `index.test.ts`: as 02/01.

`fixtures/sandboxes/navigation.toml`, negative: "back after Clear history does nothing" (open `a`, `command`
`clear-history`, `key` `[`: no event).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-control -p commander-app`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, then `npm run test:e2e:core`; the diff holds only the command, its menu
  line and the new case
- `npx vitest run app/ui/src/logic/use-keymap.test.tsx app/ui/src/ipc/index.test.ts`, `npm run lint:ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run knip`

## Docs

`docs/architecture/README.md` (ruling C9): "The panels" — the recent folders of both panels (100, newest first, each
once, in memory until 06/02 keeps them); "Events and commands" — `clear_history`. Privacy's line is 06/02's.

## Commit

`feat(engine): recent folders and Clear history`

## Pre-flight

- `NOT_EXPOSED` holds thirteen ids after this step (`reads.rs`: `[&str; 13]`); 07/03 makes it fifteen.
- In a case played by an agent, the `command clear-history` step is refused `not-exposed` and played as the user's
  (`is_never_the_agents`): the golden is the same.
