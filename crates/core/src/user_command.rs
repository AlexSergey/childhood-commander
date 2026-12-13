//! The user's own commands: a program with an argument vector, resolved into an invocation from the panels' places.
//! Nothing here starts a program, and no shell is ever involved: each placeholder becomes whole arguments.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::commands::Described;
use crate::error::CommandError;
use crate::form::{FieldId, FieldProblem};
use crate::keymap::{KeyBinding, KeyCommand};
use crate::menu::{Availability, MenuItem};
use crate::module::Applies;
use crate::settings::{SettingKey, Structured};
use crate::target::{EntryRef, Target};
use crate::text::{Text, TextArg};
use crate::texts::{
    COMMAND_USER_MENU_NAME, COMMAND_USER_NAME, FIELD_FOLDER_NOT_ABSOLUTE, FIELD_PATH_NOT_UTF8, FIELD_PROBLEM_EMPTY,
    FIELD_PROGRAM_NOT_ABSOLUTE, FIELD_PROMPT_EMPTY, FIELD_RUNS_INVALID, PLACEHOLDER_ACTIVE_FOLDER, PLACEHOLDER_ASKED,
    PLACEHOLDER_CURSOR_NAME, PLACEHOLDER_CURSOR_PATH, PLACEHOLDER_OTHER_CURSOR_PATH, PLACEHOLDER_OTHER_FOLDER,
    PLACEHOLDER_SELECTED_LIST_FILE, PLACEHOLDER_SELECTED_PATHS, core_text,
};

#[cfg(test)]
mod tests;

/// The environment variable holding the active panel's folder.
pub const ENV_ACTIVE_FOLDER: &str = "COMMANDER_ACTIVE_FOLDER";
/// The environment variable holding the other panel's folder.
pub const ENV_OTHER_FOLDER: &str = "COMMANDER_OTHER_FOLDER";
/// The environment variable holding the path under the cursor, set when there is a cursor.
pub const ENV_CURSOR: &str = "COMMANDER_CURSOR";

/// A user command's id: numbered by the engine when it is saved, stable in the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct UserCommandId(u32);

impl UserCommandId {
    /// The id with this number.
    pub fn new(value: u32) -> Self {
        Self(value)
    }

    /// The number.
    pub fn get(self) -> u32 {
        self.0
    }
}

/// A command the user wrote: a program, its arguments, the folder it runs in and what is done with its output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UserCommand {
    /// The command's id.
    pub id: UserCommandId,
    /// The user's name, shown as typed.
    pub name: String,
    /// An absolute path; checked when it is saved and again when it runs.
    pub program: PathBuf,
    /// The arguments, in order.
    pub args: Vec<Arg>,
    /// The folder the program runs in.
    pub folder: FolderArg,
    /// What is done with the program's output.
    pub output: Output,
    /// The user menu's submenu it sits in; `None` at the menu's top. One level.
    pub group: Option<String>,
}

/// One argument of a command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Arg {
    /// Text passed as it is.
    Literal {
        /// The text.
        text: String,
    },
    /// Filled in from the panels or asked when the command runs.
    Placeholder {
        /// What fills it.
        placeholder: Placeholder,
    },
}

/// What fills an argument when the command runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Placeholder {
    /// The path of the entry under the cursor.
    CursorPath,
    /// The name of the entry under the cursor.
    CursorName,
    /// One argument per selected item (the cursor's entry when nothing is selected).
    SelectedPaths,
    /// One argument: the path of a file listing the selected paths, one per line.
    SelectedListFile,
    /// The active panel's folder.
    ActiveFolder,
    /// The other panel's folder.
    OtherFolder,
    /// The path of the entry under the other panel's cursor.
    OtherCursorPath,
    /// Asked in a dialog at run time.
    Asked {
        /// The question, in the user's own words.
        prompt: String,
    },
}

/// The folder a command runs in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum FolderArg {
    /// The active panel's folder.
    ActiveFolder,
    /// The other panel's folder.
    OtherFolder,
    /// A folder of the user's choice.
    Fixed {
        /// An absolute path.
        path: PathBuf,
    },
}

/// What is done with a program's output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Output {
    /// Dropped.
    Hidden,
    /// Shown when the program ends.
    Shown,
}

/// The part of a command the user trusted; compared whole, so any change asks again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Definition {
    /// The program.
    pub program: PathBuf,
    /// The arguments.
    pub args: Vec<Arg>,
    /// The folder it runs in.
    pub folder: FolderArg,
}

fn has_placeholder(args: &[Arg], is: impl Fn(&Placeholder) -> bool) -> bool {
    args.iter().any(|arg| matches!(arg, Arg::Placeholder { placeholder } if is(placeholder)))
}

impl UserCommand {
    /// `Entry` when an argument is `CursorPath` or `CursorName`; else `Selection` when one is `SelectedPaths` or
    /// `SelectedListFile`; else `Anywhere`. (`OtherCursorPath` is checked when it runs.)
    pub fn applies(&self) -> Applies {
        if has_placeholder(&self.args, |p| matches!(p, Placeholder::CursorPath | Placeholder::CursorName)) {
            Applies::Entry
        } else if has_placeholder(&self.args, |p| {
            matches!(p, Placeholder::SelectedPaths | Placeholder::SelectedListFile)
        }) {
            Applies::Selection
        } else {
            Applies::Anywhere
        }
    }

    /// The program, the arguments and the folder (not the name, the output or the group).
    pub fn definition(&self) -> Definition {
        Definition { program: self.program.clone(), args: self.args.clone(), folder: self.folder.clone() }
    }

    /// The prompts of its `Asked` placeholders, in order.
    pub fn asked_prompts(&self) -> Vec<&str> {
        self.args
            .iter()
            .filter_map(|arg| match arg {
                Arg::Placeholder { placeholder: Placeholder::Asked { prompt } } => Some(prompt.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Whether an argument is `SelectedListFile`.
    pub fn needs_list(&self) -> bool {
        has_placeholder(&self.args, |p| matches!(p, Placeholder::SelectedListFile))
    }

    /// Whether an argument or the folder is the other panel's (`OtherFolder`, `OtherCursorPath`).
    pub fn uses_other_panel(&self) -> bool {
        self.folder == FolderArg::OtherFolder
            || has_placeholder(&self.args, |p| matches!(p, Placeholder::OtherFolder | Placeholder::OtherCursorPath))
    }

    /// Every problem at once, in the order name, program, args, folder: an empty or blank name (`name`,
    /// `core.field.problem.empty`); a program that is not absolute (`program`, `core.field.program.not-absolute`); an
    /// `Asked` whose prompt is blank (`args`, `core.field.prompt.empty`); a `Fixed` folder that is not absolute
    /// (`folder`, `core.field.folder.not-absolute`). A program or a fixed folder that is absolute but not UTF-8 is
    /// refused under its field with `core.field.path.not-utf8`, so a checked command always encodes.
    pub fn check(&self) -> Result<(), CommandError> {
        let problem = |field: &'static str, key| FieldProblem { field: FieldId::core(field), text: core_text(key) };
        let mut problems = Vec::new();
        if self.name.trim().is_empty() {
            problems.push(problem("name", FIELD_PROBLEM_EMPTY));
        }
        if !self.program.is_absolute() {
            problems.push(problem("program", FIELD_PROGRAM_NOT_ABSOLUTE));
        } else if self.program.to_str().is_none() {
            problems.push(problem("program", FIELD_PATH_NOT_UTF8));
        }
        if self.asked_prompts().iter().any(|prompt| prompt.trim().is_empty()) {
            problems.push(problem("args", FIELD_PROMPT_EMPTY));
        }
        if let FolderArg::Fixed { path } = &self.folder {
            if !path.is_absolute() {
                problems.push(problem("folder", FIELD_FOLDER_NOT_ABSOLUTE));
            } else if path.to_str().is_none() {
                problems.push(problem("folder", FIELD_PATH_NOT_UTF8));
            }
        }
        if problems.is_empty() { Ok(()) } else { Err(CommandError::InvalidFields { problems }) }
    }
}

/// What a run is resolved from, taken from the panels by the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunPlaces {
    /// The active panel's target.
    pub target: Target,
    /// The entry under the other panel's cursor, if any.
    pub other_cursor: Option<EntryRef>,
    /// Whether the other panel's folder is on the disk; else its variable is not set.
    pub other_on_disk: bool,
}

/// One argument of an invocation: a path of the user's is checked by the reach, the list file is the app's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InvocationArg {
    /// Text passed as it is.
    Literal(OsString),
    /// A path of the user's.
    Path(PathBuf),
    /// A file of the app's own (the selection list).
    AppFile(PathBuf),
}

impl InvocationArg {
    /// The argument as text: a path or a literal, lossy.
    pub fn text(&self) -> String {
        match self {
            Self::Literal(text) => text.to_string_lossy().into_owned(),
            Self::Path(path) | Self::AppFile(path) => path.to_string_lossy().into_owned(),
        }
    }
}

/// A program to run, no shell involved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    /// The program, an absolute path.
    pub program: PathBuf,
    /// The arguments, each one whole.
    pub args: Vec<InvocationArg>,
    /// The folder it runs in.
    pub folder: PathBuf,
    /// `ENV_ACTIVE_FOLDER`, `ENV_OTHER_FOLDER` when the other panel's folder is on the disk (a program would take any
    /// other path for one of the Mac's), then `ENV_CURSOR` when there is a cursor, in this order.
    pub env: Vec<(&'static str, OsString)>,
    /// What is done with the output.
    pub output: Output,
}

/// Pure. `CursorPath` → `Path(cursor.location.path)`; `CursorName` → `Literal(cursor.name)`; `SelectedPaths` → one
/// `Path` per selected entry, in the target's order, or the cursor's entry alone when nothing is selected;
/// `SelectedListFile` → `AppFile(list_file)`; `ActiveFolder` → `Path(target.folder.path)`; `OtherFolder` →
/// `Path(target.other_folder.path)`; `OtherCursorPath` → `Path(other_cursor.location.path)`; `Asked` → the next of
/// `asked` as a `Literal`; `Literal { text }` → `Literal(text)`. The folder: the active or the other panel's folder, or
/// the fixed path. The other panel's folder is in a variable only when `other_on_disk`. The caller has refused a
/// command whose own places are off the disk. Refuses `CommandNotApplicable { name }` when the cursor (or, for
/// `SelectedPaths`, any item) or the other panel's cursor it needs is missing; `BadAnswer` when `asked` holds fewer
/// answers than the `Asked` placeholders; `Internal` when it needs the list and `list_file` is `None`.
pub fn invocation_of(
    command: &UserCommand,
    at: &RunPlaces,
    asked: &[String],
    list_file: Option<&Path>,
) -> Result<Invocation, CommandError> {
    let not_applicable = || CommandError::CommandNotApplicable { name: command.name.clone() };
    let cursor = at.target.cursor.as_ref();
    let mut answers = asked.iter();
    let mut args = Vec::new();
    for arg in &command.args {
        let placeholder = match arg {
            Arg::Literal { text } => {
                args.push(InvocationArg::Literal(OsString::from(text)));
                continue;
            }
            Arg::Placeholder { placeholder } => placeholder,
        };
        match placeholder {
            Placeholder::CursorPath => {
                args.push(InvocationArg::Path(cursor.ok_or_else(not_applicable)?.location.path.clone()));
            }
            Placeholder::CursorName => {
                args.push(InvocationArg::Literal(OsString::from(&cursor.ok_or_else(not_applicable)?.name)));
            }
            Placeholder::SelectedPaths => {
                let acted_on = at.target.acted_on();
                if acted_on.is_empty() {
                    return Err(not_applicable());
                }
                args.extend(acted_on.iter().map(|entry| InvocationArg::Path(entry.location.path.clone())));
            }
            Placeholder::SelectedListFile => {
                args.push(InvocationArg::AppFile(list_file.ok_or(CommandError::Internal)?.to_path_buf()));
            }
            Placeholder::ActiveFolder => args.push(InvocationArg::Path(at.target.folder.path.clone())),
            Placeholder::OtherFolder => args.push(InvocationArg::Path(at.target.other_folder.path.clone())),
            Placeholder::OtherCursorPath => {
                args.push(InvocationArg::Path(
                    at.other_cursor.as_ref().ok_or_else(not_applicable)?.location.path.clone(),
                ));
            }
            Placeholder::Asked { .. } => {
                args.push(InvocationArg::Literal(OsString::from(answers.next().ok_or(CommandError::BadAnswer)?)));
            }
        }
    }
    let folder = match &command.folder {
        FolderArg::ActiveFolder => at.target.folder.path.clone(),
        FolderArg::OtherFolder => at.target.other_folder.path.clone(),
        FolderArg::Fixed { path } => path.clone(),
    };
    let mut env = vec![(ENV_ACTIVE_FOLDER, at.target.folder.path.clone().into_os_string())];
    if at.other_on_disk {
        env.push((ENV_OTHER_FOLDER, at.target.other_folder.path.clone().into_os_string()));
    }
    if let Some(cursor) = cursor {
        env.push((ENV_CURSOR, cursor.location.path.clone().into_os_string()));
    }
    Ok(Invocation { program: command.program.clone(), args, folder, env, output: command.output })
}

/// The stored list of `commands.list`: a value that does not decode is an empty list.
pub fn decode_commands(value: &Structured) -> Vec<UserCommand> {
    serde_json::from_value(value.value().clone()).unwrap_or_default()
}

/// The stored form of a list of commands; `Internal` when it cannot be written (a path that is not UTF-8, which
/// `UserCommand::check` refuses), so a save never writes a list that lost commands.
pub fn encode_commands(commands: &[UserCommand]) -> Result<Structured, CommandError> {
    encode(commands)
}

/// The stored list of `commands.trusted`: a value that does not decode is an empty list.
pub fn decode_trusted(value: &Structured) -> Vec<Definition> {
    serde_json::from_value(value.value().clone()).unwrap_or_default()
}

/// The stored form of the trusted definitions; `Internal` when it cannot be written.
pub fn encode_trusted(trusted: &[Definition]) -> Result<Structured, CommandError> {
    encode(trusted)
}

fn encode<T: Serialize>(items: &[T]) -> Result<Structured, CommandError> {
    serde_json::to_value(items).map(Structured::new).map_err(|_| CommandError::Internal)
}

/// The user menu: the commands in the list's order; the commands of a group in one submenu titled by the group
/// (`core.command.user.name` with `name` = the group), placed where the group's first command is. Each item is
/// `MenuItem::Command { command: KeyCommand::RunUserCommand { command: id }, title: core.command.user.name (name),
/// chord: the first chord of `keymap` bound to it, enabled: at.allows(command.applies()), checked: None }`.
pub fn user_menu(commands: &[UserCommand], keymap: &[KeyBinding], at: Availability) -> Vec<MenuItem> {
    let titled = |name: &str| core_text(COMMAND_USER_NAME).with("name", TextArg::Text(name.to_owned()));
    let item = |command: &UserCommand| {
        let run = KeyCommand::RunUserCommand { command: command.id };
        MenuItem::Command {
            chord: keymap.iter().find(|binding| binding.command == run).map(|binding| binding.chord.clone()),
            command: run,
            title: titled(&command.name),
            enabled: at.allows(command.applies()),
            checked: None,
        }
    };
    let mut menu: Vec<MenuItem> = Vec::new();
    let mut groups: Vec<(&str, usize)> = Vec::new();
    for command in commands {
        let Some(group) = command.group.as_deref() else {
            menu.push(item(command));
            continue;
        };
        let placed = groups.iter().find(|(name, _)| *name == group).map(|(_, at)| *at);
        if let Some(MenuItem::Submenu { items, .. }) = placed.and_then(|at| menu.get_mut(at)) {
            items.push(item(command));
        } else {
            groups.push((group, menu.len()));
            menu.push(MenuItem::Submenu { title: titled(group), items: vec![item(command)] });
        }
    }
    menu
}

/// A button of the button bar (plan 05 saves and draws it).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Button {
    /// The button's id.
    pub id: ButtonId,
    /// What it says.
    pub label: String,
    /// The icon it shows, if any.
    pub symbol: Option<ButtonSymbol>,
    /// `RunAction`, `RunUserCommand` or `UserMenu`; any other is refused when saved.
    pub runs: KeyCommand,
}

/// A button's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct ButtonId(u32);

impl ButtonId {
    /// The id with this number.
    pub fn new(id: u32) -> Self {
        Self(id)
    }

    /// The number.
    pub fn get(self) -> u32 {
        self.0
    }
}

/// The kit's icons a button may show; every kit draws each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ButtonSymbol {
    /// A folder.
    Folder,
    /// A copy.
    Copy,
    /// A move.
    Move,
    /// The Trash.
    Trash,
    /// A terminal.
    Terminal,
    /// A star.
    Star,
    /// A gear.
    Gear,
    /// A play triangle.
    Play,
}

/// What the one module that owns the user commands declares.
#[expect(clippy::struct_field_names, reason = "each field names the setting it holds")]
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

/// A command as the editor sends it: `id: None` adds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UserCommandDraft {
    /// The id of the command it changes; `None` adds a new one.
    pub id: Option<UserCommandId>,
    /// The user's name.
    pub name: String,
    /// An absolute path.
    pub program: PathBuf,
    /// The arguments, in order.
    pub args: Vec<Arg>,
    /// The folder the program runs in.
    pub folder: FolderArg,
    /// What is done with the output.
    pub output: Output,
    /// The user menu's submenu; blank or `None` is the menu's top.
    pub group: Option<String>,
}

impl UserCommandDraft {
    /// The command under `id`; a blank `group` becomes `None`.
    pub fn with_id(self, id: UserCommandId) -> UserCommand {
        let group = self.group.filter(|group| !group.trim().is_empty());
        UserCommand {
            id,
            name: self.name,
            program: self.program,
            args: self.args,
            folder: self.folder,
            output: self.output,
            group,
        }
    }
}

/// A change of the user commands (`Engine::edit_user_commands`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum UserCommandsEdit {
    /// `id: None` adds it with a new id; refused `invalid-fields` by `UserCommand::check`.
    SaveCommand {
        /// The command.
        command: UserCommandDraft,
    },
    /// Removes a command, with the key changes bound to it.
    RemoveCommand {
        /// The command.
        id: UserCommandId,
    },
    /// Moves a command in the list.
    MoveCommand {
        /// The command.
        id: UserCommandId,
        /// The new index, clamped to the list.
        to: u32,
    },
    /// `button.id: None` adds it last with the next id (the largest stored + 1, from 1); `Some` replaces it in place.
    SaveButton {
        /// The button.
        button: ButtonDraft,
    },
    /// Removes a button.
    RemoveButton {
        /// The button.
        id: ButtonId,
    },
    /// Moves a button in the bar.
    MoveButton {
        /// The button.
        id: ButtonId,
        /// The new index; past the end puts it last.
        to: u32,
    },
}

/// A button as the editor sends it: `id: None` adds it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ButtonDraft {
    /// The id of the button it changes; `None` adds a new one.
    pub id: Option<ButtonId>,
    /// What it says.
    pub label: String,
    /// The icon it shows, if any.
    pub symbol: Option<ButtonSymbol>,
    /// What it runs.
    pub runs: KeyCommand,
}

impl ButtonDraft {
    /// Refuses `runs` that is not `RunAction`, `RunUserCommand` or `UserMenu`, or names an action or a user command
    /// `known` does not know: `CommandError::InvalidFields` with one problem under the field `runs`
    /// (`core.field.runs.invalid`).
    pub fn check(&self, known: &dyn Fn(&KeyCommand) -> bool) -> Result<(), CommandError> {
        let runnable = match self.runs {
            KeyCommand::UserMenu => true,
            KeyCommand::RunAction { .. } | KeyCommand::RunUserCommand { .. } => known(&self.runs),
            _ => false,
        };
        if runnable {
            return Ok(());
        }
        let problem = FieldProblem { field: FieldId::core("runs"), text: core_text(FIELD_RUNS_INVALID) };
        Err(CommandError::InvalidFields { problems: vec![problem] })
    }

    /// The button to store, with its id.
    pub fn into_button(self, id: ButtonId) -> Button {
        Button { id, label: self.label, symbol: self.symbol, runs: self.runs }
    }
}

/// What a button may run, with its title.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunnableView {
    /// The command.
    pub command: KeyCommand,
    /// Its title, as in `ButtonView::title`.
    pub title: Text,
}

/// The title and `applies` of a command a button may run: an action's, a user command's
/// (`core.command.user.name`), the user menu's (always `Anywhere`); `None` for a gone action or user command and
/// for any other command.
pub(crate) fn runnable_title(
    runs: &KeyCommand,
    commands: &[Described],
    user: &[UserCommand],
) -> Option<(Text, Applies)> {
    match runs {
        KeyCommand::RunAction { .. } => commands
            .iter()
            .find(|described| described.command == *runs)
            .map(|described| (described.title.clone(), described.applies)),
        KeyCommand::RunUserCommand { command } => user.iter().find(|found| found.id == *command).map(|found| {
            (core_text(COMMAND_USER_NAME).with("name", TextArg::Text(found.name.clone())), found.applies())
        }),
        KeyCommand::UserMenu => Some((core_text(COMMAND_USER_MENU_NAME), Applies::Anywhere)),
        _ => None,
    }
}

/// What a button may run: every action (in the order of `commands`), every user command (the user's order), then
/// the user menu; each with its title.
pub fn runnable_views(commands: &[Described], user: &[UserCommand]) -> Vec<RunnableView> {
    let actions = commands.iter().filter(|described| matches!(described.command, KeyCommand::RunAction { .. }));
    let users = user.iter().map(|found| KeyCommand::RunUserCommand { command: found.id });
    actions
        .map(|described| described.command.clone())
        .chain(users)
        .chain(std::iter::once(KeyCommand::UserMenu))
        .filter_map(|command| {
            runnable_title(&command, commands, user).map(|(title, _)| RunnableView { command, title })
        })
        .collect()
}

/// A placeholder with its label, for the editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlaceholderView {
    /// The placeholder (`Asked` with an empty prompt).
    pub placeholder: Placeholder,
    /// What it stands for.
    pub label: Text,
}

/// The commands' page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UserCommandsView {
    /// The commands as stored, in the user menu's order.
    pub commands: Vec<UserCommand>,
    /// The stored buttons, in order.
    pub buttons: Vec<Button>,
    /// Every placeholder with its label, in the editor's order.
    pub placeholders: Vec<PlaceholderView>,
    /// What a button may run: every action, every user command, then the user menu.
    pub runnable: Vec<RunnableView>,
}

/// Every placeholder in the editor's order, each labelled `core.placeholder.<kind>`; `Asked` has an empty prompt.
pub fn placeholder_views() -> Vec<PlaceholderView> {
    let view = |placeholder, label| PlaceholderView { placeholder, label: core_text(label) };
    vec![
        view(Placeholder::CursorPath, PLACEHOLDER_CURSOR_PATH),
        view(Placeholder::CursorName, PLACEHOLDER_CURSOR_NAME),
        view(Placeholder::SelectedPaths, PLACEHOLDER_SELECTED_PATHS),
        view(Placeholder::SelectedListFile, PLACEHOLDER_SELECTED_LIST_FILE),
        view(Placeholder::ActiveFolder, PLACEHOLDER_ACTIVE_FOLDER),
        view(Placeholder::OtherFolder, PLACEHOLDER_OTHER_FOLDER),
        view(Placeholder::OtherCursorPath, PLACEHOLDER_OTHER_CURSOR_PATH),
        view(Placeholder::Asked { prompt: String::new() }, PLACEHOLDER_ASKED),
    ]
}

/// The stored `commands.buttons`; a value that does not decode is an empty list.
pub fn decode_buttons(value: &Structured) -> Vec<Button> {
    serde_json::from_value(value.value().clone()).unwrap_or_default()
}

/// The stored form of the buttons; `Internal` when it cannot be written.
pub fn encode_buttons(buttons: &[Button]) -> Result<Structured, CommandError> {
    encode(buttons)
}
