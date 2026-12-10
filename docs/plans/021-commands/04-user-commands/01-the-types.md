# 021/04/01 — The types

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, testing, app, ui, docs

The core's data of a user command and its run: `UserCommand` with its typed arguments (`Arg`, `Placeholder`,
`FolderArg`, `Output`), the trusted `Definition`, the pure `invocation_of` that turns a command and the panels'
places into an `Invocation` (each placeholder one or more whole arguments, no shell), the button's data for plan 05,
the module's provision `UserCommands`, the two ports `Programs` and `SelectionList`, the program question and the
asked question, and the fakes. The program question's body enters the bindings here, so the UI's question model and
both kits draw it in this step (its screenshot is 04/06's). Nothing runs a program yet. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core: user commands, buttons and programs", "The core:
settings, the descriptor, questions…": `QuestionBody::Program`, `program_question`, `asked_question`; "Dictionary
keys"); decision 7; agent's calls 2, 10, 18.

## Consumes

- 01/01: `Structured` (`#[serde(transparent)]` over a `serde_json::Value`; `Structured::new(value)`,
  `structured.value()`, `Structured::empty()`), `Shape { KeyChanges, UserCommands, Buttons, Trusted }`,
  `Shape::check(self, key: &str, value: &Structured)` (any JSON list for the three shapes this step makes exact),
  `SettingKind::Structured { shape }`, `ModuleSettings::structured`.
- 01/02: `UserCommandId` (a `u32` newtype, `Ord + Hash`, TS `number`, `new(u32)` and `get()`) alone in
  `crates/core/src/user_command.rs`, which this step fills (the id is not defined again); `DescriptorError::Provision
  { key }` and `with_keymaps`' checks of a provision's settings (the module's own key, the right kind, hidden or
  shown), which `with_user_commands` follows.
- The core as built: `Target`, `EntryRef` (`location.path` is the entry's own path), `Applies`, `Question::built`,
  `QuestionParts`, `QuestionBody`, `Answer`, `cancel_answer`, `CancelShown`, `Field`, `FieldId::core`,
  `FieldKind::Text`, `TextRule::Any`, `Selection::All`, `FieldProblem`,
  `CommandError::{InvalidFields, BadAnswer, Internal}`, `core_text`, `TextArg`, `Tone`, `StoreError`, `SettingKey`
  (`crates/core/src/*`); `Gate` (`crates/testing/src/gate.rs`).

## Files

- `crates/core/src/user_command.rs` — everything of "The core: user commands, buttons and programs" but the ports,
  beside 01/02's `UserCommandId`; its tests in `crates/core/src/user_command/tests.rs` (new).
- `crates/core/src/programs.rs` (new) — `Programs`, `ProgramEnd`, `ProgramError`, `SelectionList`, `OUTPUT_LIMIT`.
- `crates/core/src/question.rs` — `QuestionBody::Program`; `confirmation()` answers `None` for it.
- `crates/core/src/program_question.rs` (new) — `program_question`, `asked_question`, `asked_field`, and their tests.
- `crates/core/src/form.rs` — `FieldId::asked(n)` (`pub(crate)`).
- `crates/core/src/module.rs` — `ModuleDescriptor::with_user_commands`, `user_commands()`, the field and the tests.
- `crates/core/src/settings/mod.rs` — `Shape::check` decodes `Vec<UserCommand>`, `Vec<Button>` and `Vec<Definition>`
  for its three shapes (01/01 accepted any JSON list for them until the types existed); tests
  `user_commands_refuse_a_list_with_one_bad_command`, `buttons_and_trusted_take_their_lists`.
- `crates/core/src/error.rs` — `CommandError::CommandNotApplicable`; `CODES`; `every_error()` in the tests.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the keys below.
- `crates/core/src/lib.rs` — `mod programs; mod program_question;` and the exports.
- `crates/testing/src/fake_programs.rs`, `crates/testing/src/memory_selection_list.rs` (new),
  `crates/testing/src/lib.rs`.
- `crates/e2e/tests/lines/mod.rs` — `question_line`'s match on the body: `QuestionBody::Program { .. } => "program"`
  (the match is exhaustive, so the e2e tests do not build without it); 04/04 writes the body's paths.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated (`QuestionBody` gains `program`).
- `app/ui/src/logic/models.ts` — `QuestionBodyModel` gains `program`; `app/ui/src/logic/question-model.ts` — `bodyOf`;
  `app/ui/src/logic/question-model.test.ts`.
- `app/ui/src/themes/modern/question-body.tsx` — `ProgramBody`; `app/ui/src/themes/modern/question.test.tsx`.
- `app/ui/src/test/plain-kit/index.tsx` — the plain kit's program body.
- `app/ui/src/test/questions.ts` — `programQuestion(id = 1): QuestionView` (the view `program_question` gives for the
  fixture below) and its English words in the dictionary of core words.
- `app/ui/src/locales/en.json` — `ui.question.program` Program, `ui.question.arguments` Arguments,
  `ui.question.folder` In folder.

## Produces

```rust
// crates/core/src/user_command.rs (UserCommandId, new and get: 01/02's)

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UserCommand {
    pub id: UserCommandId,
    /// The user's name, shown as typed.
    pub name: String,
    /// An absolute path; checked when it is saved and again when it runs.
    pub program: PathBuf,
    pub args: Vec<Arg>,
    pub folder: FolderArg,
    pub output: Output,
    /// The user menu's submenu it sits in; `None` at the menu's top. One level.
    pub group: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Arg { Literal { text: String }, Placeholder { placeholder: Placeholder } }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Placeholder {
    CursorPath, CursorName,
    /// One argument per selected item (the cursor's entry when nothing is selected).
    SelectedPaths,
    /// One argument: the path of a file listing the selected paths, one per line.
    SelectedListFile,
    ActiveFolder, OtherFolder, OtherCursorPath,
    /// Asked in a dialog at run time; `prompt` is the user's own words.
    Asked { prompt: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum FolderArg { ActiveFolder, OtherFolder, Fixed { path: PathBuf } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Output { Hidden, Shown }

/// The part of a command the user trusted; compared whole, so any change asks again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Definition { pub program: PathBuf, pub args: Vec<Arg>, pub folder: FolderArg }

impl UserCommand {
    /// `Entry` when an argument is `CursorPath` or `CursorName`; else `Selection` when one is `SelectedPaths` or
    /// `SelectedListFile`; else `Anywhere`. (`OtherCursorPath` is checked when it runs.)
    pub fn applies(&self) -> Applies;
    /// The program, the arguments and the folder (not the name, the output or the group).
    pub fn definition(&self) -> Definition;
    /// The prompts of its `Asked` placeholders, in order.
    pub fn asked_prompts(&self) -> Vec<&str>;
    /// Whether an argument is `SelectedListFile`.
    pub fn needs_list(&self) -> bool;
    /// Every problem at once, in the order name, program, args, folder: an empty or blank name (`name`,
    /// `core.field.problem.empty`); a program that is not absolute (`program`, `core.field.program.not-absolute`); an
    /// `Asked` whose prompt is blank (`args`, `core.field.prompt.empty`); a `Fixed` folder that is not absolute
    /// (`folder`, `core.field.folder.not-absolute`); an absolute program or `Fixed` folder that is not UTF-8 (`program`
    /// or `folder`, `core.field.path.not-utf8`). `CommandError::InvalidFields { problems }`.
    pub fn check(&self) -> Result<(), CommandError>;
}

/// What a run is resolved from, taken from the panels by the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunPlaces { pub target: Target, pub other_cursor: Option<EntryRef> }

/// One argument of an invocation: a path of the user's is checked by the reach, the list file is the app's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InvocationArg { Literal(OsString), Path(PathBuf), AppFile(PathBuf) }

pub const ENV_ACTIVE_FOLDER: &str = "COMMANDER_ACTIVE_FOLDER";
pub const ENV_OTHER_FOLDER: &str = "COMMANDER_OTHER_FOLDER";
pub const ENV_CURSOR: &str = "COMMANDER_CURSOR";

/// A program to run, no shell involved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub program: PathBuf, pub args: Vec<InvocationArg>, pub folder: PathBuf,
    /// `ENV_ACTIVE_FOLDER`, `ENV_OTHER_FOLDER`, then `ENV_CURSOR` when there is a cursor, in this order.
    pub env: Vec<(&'static str, OsString)>,
    pub output: Output,
}

/// Pure. `CursorPath` → `Path(cursor.location.path)`; `CursorName` → `Literal(cursor.name)`; `SelectedPaths` → one
/// `Path` per selected entry, in the target's order, or the cursor's entry alone when nothing is selected;
/// `SelectedListFile` → `AppFile(list_file)`; `ActiveFolder` → `Path(target.folder.path)`; `OtherFolder` →
/// `Path(target.other_folder.path)`; `OtherCursorPath` → `Path(other_cursor.location.path)`; `Asked` → the next of
/// `asked` as a `Literal`; `Literal { text }` → `Literal(text)`. The folder: the active or the other panel's folder, or
/// the fixed path. Refuses `CommandNotApplicable { name }` when the cursor (or, for `SelectedPaths`, any item) or the
/// other panel's cursor it needs is missing; `BadAnswer` when `asked` holds fewer answers than the `Asked`
/// placeholders; `Internal` when it needs the list and `list_file` is `None`.
pub fn invocation_of(command: &UserCommand, at: &RunPlaces, asked: &[String], list_file: Option<&Path>)
    -> Result<Invocation, CommandError>;

/// The stored list of `commands.list` / `commands.trusted`: a value that does not decode is an empty list.
pub fn decode_commands(value: &Structured) -> Vec<UserCommand>;
/// `CommandError::Internal` when a list cannot be written (a path that is not UTF-8): a save never writes a list that
/// lost entries. `UserCommand::check` refuses such a path, so a checked command always encodes.
pub fn encode_commands(commands: &[UserCommand]) -> Result<Structured, CommandError>;
pub fn decode_trusted(value: &Structured) -> Vec<Definition>;
pub fn encode_trusted(trusted: &[Definition]) -> Result<Structured, CommandError>;

/// A button of the button bar (plan 05 saves and draws it).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Button {
    pub id: ButtonId, pub label: String, pub symbol: Option<ButtonSymbol>,
    /// `RunAction`, `RunUserCommand` or `UserMenu`; any other is refused when saved.
    pub runs: KeyCommand,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct ButtonId(u32);
impl ButtonId { pub fn new(id: u32) -> Self; pub fn get(self) -> u32; }
/// The kit's icons a button may show; every kit draws each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ButtonSymbol { Folder, Copy, Move, Trash, Terminal, Star, Gear, Play }

/// What the one module that owns the user commands declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserCommands {
    /// Hidden, `Shape::UserCommands`.
    pub list_setting: SettingKey,
    /// Hidden, `Shape::Buttons`.
    pub buttons_setting: SettingKey,
    /// Hidden, `Shape::Trusted`.
    pub trusted_setting: SettingKey,
    /// A shown toggle.
    pub button_bar_setting: SettingKey,
}
```

```rust
// crates/core/src/programs.rs
/// How much of each stream a shown output keeps.
pub const OUTPUT_LIMIT: usize = 64 * 1024;

/// Runs a program to its end; never through a shell. `commander-system` runs it, `GuardedPrograms` checks it first.
pub trait Programs: Send + Sync {
    fn run(&self, invocation: &Invocation) -> Result<ProgramEnd, ProgramError>;
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramEnd {
    /// The exit code; `None` when a signal ended it (or for a dry run).
    pub code: Option<i32>,
    /// With `Output::Shown`: standard output then standard error, the first `OUTPUT_LIMIT` bytes of each, lossy UTF-8.
    pub output: Option<String>,
    /// A dry run: nothing was started.
    pub dry_run: bool,
}
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum ProgramError {
    #[error("the program is not there")] NotFound,
    #[error("the program cannot be run")] NotExecutable,
    /// The reach refused the program, a path argument or the folder.
    #[error("refused: {reason:?}")] Refused { reason: Text },
    #[error("the program could not be started: {kind}")] Io { kind: std::io::ErrorKind },
}
impl ProgramError {
    /// `core.program.failed.not-found`, `.not-executable`, `.io` with `path` = `TextArg::Path(program)` (so a
    /// report can write it relative to a sandbox, as the reach's refusals are); `Refused` its reason.
    pub fn text(&self, program: &Path) -> Text;
}

/// The file of `SelectedListFile`: written in the app's data folder (`commander-store`), emptied after the run.
pub trait SelectionList: Send + Sync {
    /// Writes one path per line (the exact bytes, `\n` after each) and answers the file's path.
    fn write(&self, paths: &[PathBuf]) -> Result<PathBuf, StoreError>;
    /// Empties the file; it is never removed.
    fn clear(&self) -> Result<(), StoreError>;
}
```

```rust
// crates/core/src/question.rs
pub enum QuestionBody { /* … as today, then: */
    /// Before a user command's first run, or its first after a change.
    Program { name: String, program: String, args: Vec<String>, folder: String, note: Text },
}
// confirmation(): `Program` → None, so no setting skips it.

// crates/core/src/program_question.rs
/// Title `core.question.program.title` (`name`); the body: the program, each argument as text (a path or a literal,
/// lossy), the folder, the note `core.question.program.note`; Run (`AnswerKey::Confirm`, `core.answer.run.label`,
/// letter `core.answer.run.key`, `Tone::Danger`) and Cancel as a button; the default Cancel.
pub fn program_question(name: &str, invocation: &Invocation) -> Question;
/// Title `core.question.asked.title` (`name`), a `Form` with one text field per prompt: id `asked-<n>` from 1, label
/// `core.field.asked.label` (`prompt`), empty, `TextRule::Any`; Run (`Confirm`, `core.answer.run.label`, no letter)
/// and Cancel as a button; the default Run.
pub fn asked_question(name: &str, prompts: &[&str]) -> Question;
/// The id of the asked question's `n`-th field, from 1: `asked-<n>`.
pub fn asked_field(n: usize) -> String;

// crates/core/src/module.rs
impl ModuleDescriptor {
    /// The user commands the module owns; `DescriptorError::Provision { key }` (the failing key) when a
    /// setting it names is not the module's own, `list_setting`, `buttons_setting` or `trusted_setting` is not a
    /// hidden `Structured` of `Shape::UserCommands`, `Buttons`, `Trusted`, or `button_bar_setting` is not a shown
    /// `Toggle`.
    pub fn with_user_commands(self, commands: UserCommands) -> Result<Self, DescriptorError>;
    pub fn user_commands(&self) -> Option<&UserCommands>;
}

// crates/core/src/error.rs
/// A user command's run needs an item that is not there (the cursor, a selection, the other panel's cursor).
#[error("the command `{name}` does not apply here")]
CommandNotApplicable { name: String },   // code "command-not-applicable", text core.error.command-not-applicable (name)
```

```rust
// crates/testing/src/fake_programs.rs
/// Records each invocation and answers a scripted end; by default `ProgramEnd { code: Some(0), output: None,
/// dry_run: false }`.
pub struct FakePrograms { /* … */ }
impl FakePrograms {
    pub fn new() -> Self;
    pub fn answering(self, end: Result<ProgramEnd, ProgramError>) -> Self;
    /// Each run waits on the gate before it answers.
    pub fn held(self) -> (Self, Arc<Gate>);
    pub fn invocations(&self) -> Vec<Invocation>;
}

// crates/testing/src/memory_selection_list.rs
/// The path `MemorySelectionList::write` answers.
pub const MEMORY_SELECTION_LIST: &str = "/memory/selection.txt";
pub struct MemorySelectionList { /* … */ }
impl MemorySelectionList {
    pub fn new() -> Self;
    /// Every `write` fails with `error`.
    pub fn failing(error: StoreError) -> Self;
    /// The paths of every write, in order.
    pub fn writes(&self) -> Vec<Vec<PathBuf>>;
    /// The paths in the list now: the last write's, empty after a `clear`.
    pub fn current(&self) -> Vec<PathBuf>;
}
```

```ts
// app/ui/src/logic/models.ts, QuestionBodyModel gains
| {
    readonly args: readonly string[];
    readonly folder: string;
    readonly kind: 'program';
    readonly name: string;
    /** The core's note, resolved. */
    readonly note: string;
    readonly program: string;
  }
```

Wire forms: an argument `{"kind":"literal","text":"-n"}` or
`{"kind":"placeholder","placeholder":{"kind":"cursor-path"}}`, an asked one
`{"kind":"placeholder","placeholder":{"kind":"asked","prompt":"Message"}}`; a folder `{"kind":"active-folder"}` or
`{"kind":"fixed","path":"/Users/me/bin"}`; an output `"hidden"`; a command
`{"id":1,"name":"Write args","program":
"/…/write-args.sh","args":[…],"folder":{"kind":"active-folder"},"output":"hidden","group":null}`; the question's body
`{"kind":"program","name":…,"program":…,"args":[…],"folder":…,"note":{…}}`.

The kits draw the program body as the program's path on its own line (`ui.question.program`), the arguments one per
line in a list (`ui.question.arguments`; a line break inside an argument is shown as `↵` so each argument stays one
line), and the folder (`ui.question.folder`), then the note; Run is drawn as the dangerous answer (its tone).

## Dictionary keys

| Key                                      | English                                                                                  |
| ---------------------------------------- | ---------------------------------------------------------------------------------------- |
| `core.question.program.title`            | Run “{name}”?                                                                            |
| `core.question.program.note`             | The app cannot see what the program changes. It asks again whenever the command changes. |
| `core.answer.run.label`                  | Run                                                                                      |
| `core.answer.run.key`                    | R                                                                                        |
| `core.question.asked.title`              | “{name}” needs                                                                           |
| `core.field.asked.label`                 | {prompt}                                                                                 |
| `core.program.failed.not-found`          | The program {path} is not there.                                                         |
| `core.program.failed.not-executable`     | The program {path} cannot be run.                                                        |
| `core.program.failed.io`                 | The program {path} could not be started.                                                 |
| `core.error.command-not-applicable`      | “{name}” needs an item that is not here.                                                 |
| `core.field.program.not-absolute`        | Give the program's full path, starting with /.                                           |
| `core.field.folder.not-absolute`         | Give the folder's full path, starting with /.                                            |
| `core.field.path.not-utf8`               | Use a path that is plain text (UTF-8).                                                   |
| `core.field.prompt.empty`                | Say what to ask.                                                                         |

The catalog constants: `QUESTION_PROGRAM_TITLE`, `QUESTION_PROGRAM_NOTE`, `ANSWER_RUN_LABEL`, `ANSWER_RUN_KEY`,
`QUESTION_ASKED_TITLE`, `FIELD_ASKED_LABEL`, `PROGRAM_FAILED_NOT_FOUND`, `PROGRAM_FAILED_NOT_EXECUTABLE`,
`PROGRAM_FAILED_IO`, `ERROR_COMMAND_NOT_APPLICABLE`, `FIELD_PROGRAM_NOT_ABSOLUTE`, `FIELD_FOLDER_NOT_ABSOLUTE`,
`FIELD_PATH_NOT_UTF8`, `FIELD_PROMPT_EMPTY`; the empty name reuses `FIELD_PROBLEM_EMPTY` (`core.field.problem.empty`).
The UI's three labels are the UI's own keys (`ui.question.program`, `.arguments`, `.folder`), as the conflict's headings
are.

## Tests

- `crates/core/src/user_command/tests.rs` (a target in `/disk/home` with the cursor on `a b "c"\nd.txt`, two selected
  files, the other panel's folder `/disk/other`), negative: `a_relative_program_is_refused_under_program`,
  `a_blank_name_is_refused_under_name`, `an_asked_placeholder_without_a_prompt_is_refused_under_args`,
  `a_relative_fixed_folder_is_refused_under_folder`, `a_path_that_is_not_utf8_is_refused_under_its_field`,
  `a_list_that_cannot_be_written_is_internal_never_empty`, `every_problem_is_reported_at_once` (four problems, in the
  field order), `the_cursor_path_without_a_cursor_does_not_apply` (`CommandNotApplicable { name }`),
  `the_other_cursor_path_without_one_does_not_apply`, `a_missing_asked_answer_is_a_bad_answer`,
  `the_list_placeholder_without_a_list_file_is_internal`, `a_stored_value_with_an_unknown_placeholder_decodes_empty`;
  positive: `a_name_with_spaces_quotes_and_a_line_break_is_one_argument` (`CursorPath` → exactly one `Path` whose last
  component is `a b "c"\nd.txt`), `the_cursor_name_is_one_literal`, `selected_paths_give_one_argument_per_item`,
  `selected_paths_fall_back_to_the_cursor`, `the_list_file_is_one_app_file_argument`,
  `literals_placeholders_and_answers_keep_their_order`, `the_folder_follows_the_folder_arg` (each of the three),
  `the_three_variables_are_set_in_order` (and two without a cursor), `a_cursor_placeholder_makes_an_entry_command`,
  `a_selection_placeholder_makes_a_selection_command`, `no_item_placeholder_makes_an_anywhere_command`,
  `the_definition_leaves_out_the_name_the_output_and_the_group`, `the_wire_forms_are_tagged` (the JSON above),
  `commands_and_definitions_round_trip_through_structured`, `a_button_round_trips`.
- `crates/core/src/programs.rs`, positive: `each_failure_names_the_program`, `a_refusal_keeps_the_reach_s_reason`.
- `crates/core/src/program_question.rs`, negative: `cancel_is_the_default_and_run_is_dangerous`,
  `no_setting_skips_the_program_question` (`confirmation()` is `None`); positive:
  `the_body_lists_the_program_each_argument_and_the_folder`, `run_answers_confirm_with_r`,
  `the_asked_question_has_one_text_field_per_prompt` (`asked-1`, `asked-2`, labelled by the prompts; Confirm with the
  two values gives them back).
- `crates/core/src/module.rs`, negative: `a_provision_naming_another_modules_setting_is_refused`,
  `a_list_setting_of_the_wrong_shape_is_refused`, `a_shown_list_setting_is_refused`,
  `a_hidden_button_bar_toggle_is_refused`; positive: `a_module_keeps_its_user_commands`.
- `crates/core/src/error.rs`: the existing every-code tests cover `command-not-applicable` (added to `every_error()`).
- `crates/testing/src/fake_programs.rs`, negative `a_scripted_failure_is_answered`; positive
  `each_invocation_is_recorded`, `a_held_run_answers_after_the_gate_opens`.
- `crates/testing/src/memory_selection_list.rs`, negative `a_failing_list_refuses_the_write`; positive
  `the_last_write_is_current_until_cleared`.
- `app/ui/src/logic/question-model.test.ts`, positive `the program body lists the program, its arguments and the
  folder` (`programQuestion()` → the model's `program` body, the note resolved).
- `app/ui/src/themes/modern/question.test.tsx`, negative `the program question's default is Cancel` (Enter answers
  Cancel); positive `the program question shows each argument on its own line` (an argument with a line break shown
  with `↵`), `R runs the program` (`answer_question` with `confirm`).

## Checks

- `cargo nextest run -p commander-core -p commander-testing`, `cargo nextest run -p commander-e2e --no-run`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/logic src/themes/modern src/i18n` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`

## Docs

- `docs/architecture/README.md`: "Questions" — the program question (always asked, default Cancel, Run dangerous)
  and the asked question; "Ports" — `Programs` (no shell, an absolute program, the argument vector) and
  `SelectionList`, declared in the core, their adapters to come.
- `docs/architecture/modules.md`: the `UserCommands` provision and its four settings.

## Commit

`feat(core): user commands, their invocation and the program question`

## Pre-flight

- `CommandNotApplicable { name }` (code `command-not-applicable`) is added because `NotApplicable` holds an action
  id; `ProgramError::text` takes the program's path to fill `{path}`. Both are in the design's "Implementation".
- `QuestionBody::Program` breaks the exhaustive `question_line` of `crates/e2e/tests/lines/mod.rs` and the UI's
  `bodyOf` and kits: all are changed here (a step changing an IPC contract does the whole change). `event_line` has a
  catch-all, so new events never break it.
- No new dependency: `invocation_of` and the questions use std and the core's own types; no shell anywhere.
