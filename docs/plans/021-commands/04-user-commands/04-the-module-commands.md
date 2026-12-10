# 021/04/04 — The module `commands`

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, modules, testing,
sandbox, e2e, app, ui, docs

The module that owns the user commands, `commander-module-commands`, registered in every build after
`file-operations`: no actions, the `UserCommands` provision and four settings (`commands.button-bar` shown;
`commands.list`, `commands.buttons`, `commands.trusted` hidden structured values). The engine edits the list (save,
remove, move: `Engine::edit_user_commands`) and answers its page (`Engine::user_commands`), both still without an IPC
command (04/05). The sandbox gains the steps `save-command` and `run-command` and the feature its first case file,
`commands.toml`, with the fixture script `write-args.sh`. The design: [`../00-design.md`](../00-design.md),
"Implementation" ("The modules", "The core: settings, the descriptor…": `UserCommandsView`, `UserCommandsEdit`; "The
sandbox cases"); decision 13; agent's calls 2, 13.

## Consumes

- 04/01: `UserCommand` (`check`), `UserCommandId`, `Arg`, `Placeholder`, `FolderArg`, `Output`, `Button`,
  `UserCommands`, `ModuleDescriptor::with_user_commands`, `decode_commands`, `encode_commands`, `encode_trusted`,
  `QuestionBody::Program`.
- 04/03: `Registry::user_commands`, `programs::user_commands_of`, `Engine::run_user_command`, the recompute of the
  merged keymap with the user commands known, `Event::ProgramFailed`, the `program-failed` report line; the run's end
  (both panels listed again unless it ended by a Cancel).
- 01/01: `Shape`, `SettingKind::Structured`, `Structured`, the hidden rule of a structured setting.
- 01/03 and 01/06: `KeymapChanged`, the hotkeys provider's `changes_setting` and the decode and encode of
  `Vec<KeyChange>` (01/01's `Shape::KeyChanges`), `CommandError::NotAProvider` (`no-provider`) and
  `CommandError::UnknownCommand` (01/06's).
- 01/05: `settings::write(inner, key, value)`, the engine's own write of a structured setting.
- 01/04: the module `hotkeys` and its place in `compose.rs`'s `registry()`; `check_module`'s exemption from
  `NoActions` for a module with `keymaps()` (`crates/testing/src/harness.rs`); the sandbox's `key` and `setting`
  steps, the runner's tree without the data folder, the UI replay's `CORE_ONLY_STEPS` (`app/ui/e2e/sandbox-cases.ts`).
- 02/02: `crates/e2e/tests/menu.rs` and the goldens `menu-bar-classic.json`, `menu-bar-mac.json`.
- The code as built: the module pattern (`modules/file-operations`: `Cargo.toml`, `lib.rs`, `locales/en.json`),
  `compose.rs`'s `registry()` and `module_ids()`, the sandbox's `Step` (`crates/sandbox/src/case_file.rs`), the
  runner (`crates/e2e/tests/sandboxes/run.rs`: `Player::play`, `End`, `finish`, `listed_again`, `step_words`,
  `step_side`, `SANDBOX_PATH`), `TESTED` and `CORE_FEATURES` (`crates/e2e/tests/sandboxes.rs`), the case files'
  `[[case.file]]` with `mode`.

## Files

- `modules/commands/Cargo.toml` (new; `commander-core` only, `commander-testing` for the tests),
  `modules/commands/src/lib.rs` (new), `modules/commands/locales/en.json` (new).
- `app/tauri/Cargo.toml` — `commander-module-commands`; `app/tauri/src/compose.rs` — registered after
  `file-operations`, before `demo`; `module_ids`'s doc comment.
- `crates/testing/src/harness.rs` — `check_module` does not report `NoActions` for a module with `user_commands()`
  (as 01/04 made it for one with `keymaps()`); a test.
- `crates/core/src/user_command.rs` — `UserCommandDraft`, `UserCommandsEdit` (the three command edits),
  `UserCommandsView { commands, placeholders }`, `PlaceholderView`, `placeholder_views`, `decode_buttons`,
  `encode_buttons`; tests.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the keys below.
- `crates/engine/src/programs.rs` — `user_commands_view`, `edit_user_commands`.
- `crates/engine/src/engine.rs` — `Engine::user_commands`, `Engine::edit_user_commands`.
- `crates/engine/tests/user_commands.rs` — the edits' tests below.
- `crates/sandbox/src/case_file.rs` — `Step::SaveCommand`, `Step::RunCommand`; tests. `crates/sandbox/src/checklist.rs`
  — their lines; a test.
- `crates/e2e/tests/sandboxes/run.rs` — the two steps, `End::Program`, the `programming` flag.
- `crates/e2e/tests/menu.rs` — the registry of the release build's modules gains `CommandsModule`; the two menu-bar
  goldens are checked unchanged (the user menu is empty; "Show the button bar" is `checked: false` either way) or
  rewritten and read; `crates/e2e/Cargo.toml` — the dev-dependency `commander-module-commands`.
- `crates/e2e/tests/lines/mod.rs` — the program question's line writes its body.
- `crates/e2e/tests/sandboxes.rs` — `TESTED` gains `commands`.
- `fixtures/sandboxes/commands.toml` (new), `fixtures/sandboxes/golden/commands.txt`, `commands.json` (new, written by
  `UPDATE_GOLDEN=1`).
- `app/ui/e2e/sandbox-cases.ts` — the two step kinds in `SandboxStep`; `CORE_ONLY_STEPS` gains `save-command` and
  `run-command`, so `sandboxes.spec.ts` skips the `commands` cases with its reason.

## Produces

```rust
// modules/commands/src/lib.rs
pub const BUTTON_BAR_SETTING: &str = "commands.button-bar";
pub const LIST_SETTING: &str = "commands.list";
pub const BUTTONS_SETTING: &str = "commands.buttons";
pub const TRUSTED_SETTING: &str = "commands.trusted";
/// Owns the user commands, the trust and the buttons; runs nothing itself.
#[derive(Debug)]
pub struct CommandsModule { descriptor: ModuleDescriptor }
impl CommandsModule {
    /// The id `commands`, no actions, the four settings (`button-bar` a shown toggle, default off; `list`, `buttons`,
    /// `trusted` hidden `Structured` of `Shape::UserCommands`, `Buttons`, `Trusted`, each defaulting to the empty
    /// list: `Structured::empty()`), the text `commands.module.failed`,
    /// `with_user_commands` of the four keys.
    pub fn new() -> Result<Self, DescriptorError>;
}
impl Module for CommandsModule {
    /// Never called (it declares no action): `ModuleError::Failed { reason: commands.module.failed }`.
    fn run(&self, …) -> Result<(), ModuleError>;
}
```

```rust
// crates/core/src/user_command.rs
/// A command as the editor sends it: `id: None` adds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UserCommandDraft {
    pub id: Option<UserCommandId>, pub name: String, pub program: PathBuf, pub args: Vec<Arg>,
    pub folder: FolderArg, pub output: Output, pub group: Option<String>,
}
impl UserCommandDraft {
    /// The command under `id`; a blank `group` becomes `None`.
    pub fn with_id(self, id: UserCommandId) -> UserCommand;
}

/// A change of the user commands (`edit_user_commands`); 05/01 adds the buttons' three.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum UserCommandsEdit {
    /// `id: None` adds it with a new id; refused `invalid-fields` by `UserCommand::check`.
    SaveCommand { command: UserCommandDraft },
    RemoveCommand { id: UserCommandId },
    /// `to`: the new index, clamped to the list.
    MoveCommand { id: UserCommandId, to: u32 },
}

/// The commands' page (`get_user_commands`); 05/01 adds `buttons` and `runnable`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UserCommandsView {
    pub commands: Vec<UserCommand>,
    /// Every placeholder with its label, in the editor's order.
    pub placeholders: Vec<PlaceholderView>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlaceholderView { pub placeholder: Placeholder, pub label: Text }

/// `cursor-path`, `cursor-name`, `selected-paths`, `selected-list-file`, `active-folder`, `other-folder`,
/// `other-cursor-path`, `asked` (with an empty prompt), each labelled `core.placeholder.<kind>`.
pub fn placeholder_views() -> Vec<PlaceholderView>;
/// The stored `commands.buttons` (the module's default is `Structured::empty()`); a value that does not decode is an
/// empty list. 05/01 reads and writes the buttons with these two.
pub fn decode_buttons(value: &Structured) -> Vec<Button>;
pub fn encode_buttons(buttons: &[Button]) -> Result<Structured, CommandError>;
```

```rust
// crates/engine/src/engine.rs
impl Engine {
    /// The commands' page: the provider's commands as stored and `placeholder_views()`. `NotAProvider` without a
    /// provider.
    pub fn user_commands(&self) -> Result<UserCommandsView, CommandError>;
    /// Changes the list through the settings (one at a time, as every setting update): `NotAProvider` without a
    /// provider; `SettingsReadOnly` for a read-only file; `UnknownCommand` for an id the list does not hold;
    /// `InvalidFields` from `UserCommand::check` (nothing saved); the stored `commands.list` (or, for the keys
    /// dropped with a removed command, `hotkeys.changes`) that did not decode is never written over: the edit is
    /// refused `Setting(problem)` (the schema's problem of the key) and nothing is saved, until the user fixes or
    /// resets the value. An encode that fails is `Internal`. A new command's id is one more than the highest in
    /// the list (1 for the first). Each write is 01/05's `settings::write`. A removed command's key changes are dropped
    /// from the hotkeys' changes setting in the same save as the list (one save under the settings lock,
    /// `settings::write_computed_many`), so a failed save leaves both as they were and a later command given its id
    /// never inherits them. After the save: `SettingChanged`, then the merged keymap again and `KeymapChanged` (its
    /// menu holds the user menu anew).
    pub fn edit_user_commands(&self, edit: UserCommandsEdit) -> Result<(), CommandError>;
}
```

```rust
// crates/sandbox/src/case_file.rs, Step gains
/// Save a user command (`edit_user_commands`, a new one).
SaveCommand {
    name: String,
    /// As given; `{sandbox}/` at its start stands for the sandbox's root (`{sandbox}/home/c1/bin/write-args.sh`).
    program: String,
    /// Each one argument: `{cursor-path}`, `{cursor-name}`, `{selected-paths}`, `{selected-list-file}`,
    /// `{active-folder}`, `{other-folder}`, `{other-cursor-path}`, `{asked:<prompt>}` are placeholders; any other text
    /// is a literal.
    #[serde(default)] args: Vec<String>,
    /// `active-folder` (the default), `other-folder`, or a path (`{sandbox}/` as for `program`).
    #[serde(default = "active_folder")] folder: String,
    /// `hidden` (the default) or `shown`; checked when the file is read.
    #[serde(default = "hidden")] output: String,
    #[serde(default)] group: Option<String>,
},
/// Run the user command named `name` on `panel` (`run_user_command`).
RunCommand { panel: Side, name: String },
```

- The runner: `save-command` builds a `UserCommandDraft` (`id`: the id of the command already saved under that
  name, found in `engine.user_commands()`, else `None`) and calls `edit_user_commands(SaveCommand)`
  (`End::Nothing`: the save publishes before it returns; a refusal is the step's line, as `invalid-fields program …`);
  `run-command` finds the id by name in `engine.user_commands()` (a name it does not hold fails the case) and calls
  `run_user_command(id, panel)`, with `End::Program` and `programming = true`. `End::Program` is reached on a
  `question-asked` (the next step answers it) or, with no question, once both panels have a `Ready` `panel-changed`
  (`listed_again(both)`), the `program-failed` and `module-shows` before them written as lines. An `answer` while
  `programming`: Cancel → `End::Answered { cancel: true }` and `programming = false`; another answer →
  `End::Program` again (the asked question is followed by the program question or the run's end). Step words:
  `save-command <name>`, `run-command left <name>`.
- The program question's line: `question program "<program>" args <a> | <b> folder "<folder>" answers run, cancel*`
  (the fields and the answers as today), each path with the sandbox's root written `/sandbox` (`SANDBOX_PATH`), a
  line break inside an argument written `\n`.
- The UI's replay: the cases of `commands` are played by the Rust runner only: `save-command` and `run-command`
  join 01/04's `CORE_ONLY_STEPS`; the flow on screen is `user-commands.spec.ts` (04/06).
- The checklist's lines: "Open the settings (⌘,), choose “Commands” and add the command `<name>` running `<program>`
  with `<args>`." and "In the left panel, run your command `<name>` (F2, then choose it)."

`fixtures/sandboxes/commands.toml` (each case's script is `[[case.file]] path = "home/<case>/bin/write-args.sh"`,
`mode = 493`, `text = "#!/bin/sh\nfor a; do printf '%s\\n--\\n' \"$a\"; done > \"$(dirname \"$0\")/args.txt\"\n"`;
the command saved with `program = "{sandbox}/home/<case>/bin/write-args.sh"`; 06/01 adds the design's other cases
after these, negatives first):

1. negative `a program that is not absolute is refused at save` — `save-command` with `program =
   "bin/write-args.sh"` → the refusal `invalid-fields` under `program`; `after`: the script only.
2. negative `Cancel at the first run's question runs nothing` — save, `cursor` on `a.txt`, `run-command` → the
   program question; `answer cancel`; `after`: no `args.txt`.
3. positive `a name with spaces and quotes and a text with a line break each arrive as one argument` — a file
   `home/p1/a "b" c.txt`; args `["{cursor-name}", "line one\nline two"]`; run, `answer confirm`; `after`:
   `home/p1/bin/args.txt` with `a "b" c.txt\n--\nline one\nline two\n--\n`.
4. positive `the second run asks nothing` — save, run, `answer confirm`, run again: the report holds one program
   question; `args.txt` as after the first run.

## Dictionary keys

The core's (`texts.rs`, `en.json`):

| Key                                         | English                                   |
| ------------------------------------------- | ----------------------------------------- |
| `core.placeholder.cursor-path`              | The path under the cursor                 |
| `core.placeholder.cursor-name`              | The name under the cursor                 |
| `core.placeholder.selected-paths`           | The selected paths (one argument each)    |
| `core.placeholder.selected-list-file`       | A file listing the selected paths         |
| `core.placeholder.active-folder`            | This panel's folder                       |
| `core.placeholder.other-folder`             | The other panel's folder                  |
| `core.placeholder.other-cursor-path`        | The path under the other panel's cursor   |
| `core.placeholder.asked`                    | Asked when it runs                        |

The module's (`modules/commands/locales/en.json`): `commands.module.name` Commands, `commands.module.description`
Your own commands, the user menu and the button bar., `commands.button-bar.label` Show the button bar,
`commands.button-bar.description` A row of buttons above the panels., `commands.list.label` User commands,
`commands.list.description` The commands you added, in the user menu's order., `commands.buttons.label` Buttons,
`commands.buttons.description` The buttons of the button bar, in order., `commands.trusted.label` Trusted commands,
`commands.trusted.description` The commands whose program and arguments you allowed to run., `commands.module.failed`
The commands module does not run actions.

## Tests

- `modules/commands/src/lib.rs`, negative `run_fails_with_its_own_text`; positive `check_module_finds_no_problem`,
  `it_provides_the_user_commands_of_its_four_settings`, `the_list_settings_are_hidden_and_the_toggle_shown`.
- `crates/core/src/user_command/tests.rs`, negative `an_edit_of_an_unknown_kind_does_not_decode`; positive
  `a_draft_with_a_blank_group_is_at_the_top`, `the_placeholders_are_in_the_editors_order`,
  `the_edits_are_tagged_on_the_wire` (`{"kind":"save-command","command":{…}}`, `{"kind":"move-command","id":2,"to":0}`),
  `buttons_round_trip_through_structured`.
- `crates/engine/tests/user_commands.rs` (the edits; the store from `store_with_commands`), negative:
  `without_a_provider_editing_is_refused` (`NotAProvider`),
  `an_invalid_command_is_refused_under_its_fields_and_nothing_is_saved`, `saving_an_unknown_id_is_refused`,
  `removing_an_unknown_id_is_refused`, `a_read_only_settings_file_refuses_the_edit`,
  `an_edit_over_a_list_that_did_not_decode_is_refused_and_writes_nothing` (a stored `commands.list` that fails its
  shape: each of the three edits is `Setting(WrongType)` and the store saved nothing); positive:
  `a_new_command_gets_the_next_id` (ids 1 and 4 stored → 5), `saving_an_existing_id_replaces_it_in_place`,
  `removing_a_command_drops_its_key_changes`, `moving_a_command_reorders_the_list` (and `to` past the end puts it last),
  `an_edit_sends_setting_changed_then_keymap_changed_with_the_user_menu`,
  `the_page_lists_the_commands_and_the_placeholders`.
- `crates/sandbox/src/case_file.rs`, negative `rejects_an_unknown_output`, `rejects_an_unknown_field_of_save_command`;
  positive `reads_save_command_with_its_defaults`, `reads_run_command`.
- `crates/sandbox/src/checklist.rs`, positive `save_command_and_run_command_say_where_to_go`.
- `crates/testing/src/harness.rs`, positive `a_module_owning_the_user_commands_needs_no_action`.
- `crates/e2e/tests/sandboxes.rs`: `every_registered_module_has_a_case_file` passes with `commands.toml`; the
  `TESTED` list test.
- The goldens: `fixtures/sandboxes/golden/commands.txt` and `commands.json`, read before the commit (the four cases,
  negatives first, the program question's line, `args.txt` as written above).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-module-commands -p commander-testing
  -p commander-sandbox -p commander-app`
- `npm run test:e2e:core` (fails only on the missing `commands` goldens and, if 01's goldens list the modules'
  settings, on those), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read, `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run check:crate-deps`
- `npm run test:e2e:ui` (the replay of the sandboxes)

## Docs

- `docs/architecture/README.md`: the crates table (`commander-module-commands`); "Modules and operations" — the module
  `commands` owns the user commands, the trust and the buttons as structured settings and declares no action; the
  edits go through `edit_user_commands`.
- `docs/architecture/modules.md`: a module may own the user commands (one per app), as the module `hotkeys` owns the
  keymap.
- `docs/testing.md`: the steps `save-command` and `run-command` (the `{sandbox}/` and placeholder tokens) and the
  feature `commands` with its fixture script.

## Commit

`feat(modules): the module commands, its edits and its case file`

## Pre-flight

- The buttons' edits, `ButtonDraft`, `RunnableView` and the page's `buttons` and `runnable` are 05/01's (the
  controller's ruling): this step's `UserCommandsEdit` holds the three command edits and `UserCommandsView` the
  commands and the placeholders; 05/01 reuses `decode_buttons` and `encode_buttons` from here.
- A removed command's key changes are dropped in the same save as the list (controller ruling: one save of several keys,
  `write_computed_many`); 05/01 makes the same save drop
  the buttons that run it (ids are the largest plus one, so a later command may get the id back).
- `refresh_keys` merges again on the list setting (04/03), so `settings::write` of the list sends `KeymapChanged`
  with the new user menu.
- `NotAProvider`, `UnknownCommand` and `core.error.no-provider` are 01/06's; nothing is added to `error.rs` here.
- A second `save-command` of a name changes that command (needed by 06/01's "a changed argument asks again").
- The cases' `save-command` writes `commands.list` and the trust into the data folder, which the runner leaves out
  of the judged tree (01/04), so the negatives stay "tree unchanged".
