//! A user command's run: checked under the lock, then asked, confirmed and run on its own thread, outside the lock.
//! Not an operation: the program is the user's own, so the run holds the one action slot and lists both panels again.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    CancelToken, CommandError, Definition, ERROR_INTERNAL, Event, Invocation, InvocationArg, KeyCommand, ModuleId,
    ModuleView, Output, PROGRAM_DRY_RUN, PROGRAM_FAILED_LINE_BREAK, PROGRAM_OUTPUT_BODY, PROGRAM_OUTPUT_TITLE,
    PROGRAM_STOPPED_TITLE, PanelId, ProgramEnd, Questions, RunPlaces, SettingValue, Structured, Text, TextArg,
    UserCommand, UserCommandId, UserCommandsEdit, UserCommandsView, ViewBody, ViewId, ZoneId, asked_field,
    asked_question, core_text, decode_commands, decode_trusted, encode_buttons, encode_commands, encode_trusted,
    invocation_of, listable, placeholder_views, program_question, runnable_views,
};

use crate::buttons::buttons_in;
use crate::engine::Inner;
use crate::listing::{Keep, Refresh, prepare_refresh, spawn_prepared};
use crate::questions::{Asker, EngineQuestions};
use crate::registry::Registry;
use crate::settings::{self, SettingsState};
use crate::state::State;
use crate::zones::ZoneTable;

/// The name of every program thread.
const THREAD_NAME: &str = "commander-program";

/// What a run's thread needs, resolved under the lock when the run starts.
struct Run {
    command: UserCommand,
    places: RunPlaces,
    /// Whether the trusted definitions hold the command's definition.
    trusted: bool,
    /// The provider's `trusted_setting`.
    trusted_setting: String,
    /// The provider: its views show the output.
    module: ModuleId,
}

/// How a run ended.
enum Ended {
    /// Cancelled or shut down at a question: nothing is reported.
    Quietly,
    /// It could not run, or the program could not start.
    Failed(Text),
    /// The program ran (or a dry run did not start it).
    Ran { end: ProgramEnd, invocation: Invocation },
}

/// The provider's user commands as stored in `settings`; empty without a provider.
pub(crate) fn commands_in(registry: &Registry, settings: &SettingsState) -> Vec<UserCommand> {
    let Some((_, provision)) = registry.user_commands() else {
        return Vec::new();
    };
    match settings.value(provision.list_setting.as_str()) {
        Some(SettingValue::Structured(list)) => decode_commands(list),
        _ => Vec::new(),
    }
}

/// The provider's user commands as stored now; empty without a provider.
pub(crate) fn user_commands_of(registry: &Registry, state: &State) -> Vec<UserCommand> {
    commands_in(registry, &state.settings)
}

/// The commands' page: the provider's commands and buttons as stored, the placeholders and what a button may run;
/// `NotAProvider` without a provider.
pub(crate) fn user_commands_view(registry: &Registry, state: &State) -> Result<UserCommandsView, CommandError> {
    registry.user_commands().ok_or(CommandError::NotAProvider)?;
    let commands = user_commands_of(registry, state);
    Ok(UserCommandsView {
        buttons: buttons_in(registry, &state.settings),
        placeholders: placeholder_views(),
        runnable: runnable_views(&registry.described(), &commands),
        commands,
    })
}

/// The list after `edit`; `UnknownCommand` for an id it does not hold, `InvalidFields` for a command that fails its
/// check.
fn edited(mut commands: Vec<UserCommand>, edit: UserCommandsEdit) -> Result<Vec<UserCommand>, CommandError> {
    let position = |commands: &[UserCommand], id: UserCommandId| {
        commands.iter().position(|command| command.id == id).ok_or(CommandError::UnknownCommand { command: id.get() })
    };
    match edit {
        UserCommandsEdit::SaveCommand { command: draft } => {
            let at = draft.id.map(|id| position(&commands, id)).transpose()?;
            let next = commands.iter().map(|command| command.id.get()).max().unwrap_or(0).saturating_add(1);
            let command = draft.with_id(at.map_or(UserCommandId::new(next), |at| commands[at].id));
            command.check()?;
            match at {
                Some(at) => commands[at] = command,
                None => commands.push(command),
            }
        }
        UserCommandsEdit::RemoveCommand { id } => {
            let at = position(&commands, id)?;
            commands.remove(at);
        }
        UserCommandsEdit::MoveCommand { id, to } => {
            let at = position(&commands, id)?;
            let moved = commands.remove(at);
            commands.insert(usize::try_from(to).map_or(commands.len(), |to| to.min(commands.len())), moved);
        }
        // The engine sends the button edits to `buttons::edit_buttons`.
        UserCommandsEdit::SaveButton { .. }
        | UserCommandsEdit::RemoveButton { .. }
        | UserCommandsEdit::MoveButton { .. } => {
            return Err(CommandError::Internal);
        }
    }
    Ok(commands)
}

/// Changes the list and, for a removal, the removed command's key changes and buttons in one save under the settings'
/// lock, so neither a key nor a button stays on a freed id. A stored list (or, for a removal, key changes or buttons)
/// that failed its shape check is never written over: the edit is refused with the schema's problem and nothing is
/// saved.
pub(crate) fn edit_user_commands(inner: &Arc<Inner>, edit: UserCommandsEdit) -> Result<(), CommandError> {
    let (_, provision) = inner.registry.user_commands().ok_or(CommandError::NotAProvider)?;
    let list_key = provision.list_setting.as_str();
    let removed = match &edit {
        UserCommandsEdit::RemoveCommand { id } => Some(*id),
        _ => None,
    };
    let changes_key = inner.registry.keymaps().map(|(_, keymaps)| keymaps.changes_setting.as_str());
    let buttons_key = provision.buttons_setting.as_str();
    settings::write_computed_many(inner, |state| {
        let on_removal = |key| removed.is_some().then_some(key);
        let refused = [Some(list_key), changes_key.and_then(on_removal), on_removal(buttons_key)]
            .into_iter()
            .flatten()
            .find_map(|key| state.settings.problem(key));
        if let Some(problem) = refused {
            return Err(CommandError::Setting(problem.clone()));
        }
        let commands = edited(commands_in(&inner.registry, &state.settings), edit)?;
        let list = SettingValue::Structured(encode_commands(&commands)?);
        let mut written = vec![(list_key.to_owned(), list)];
        if let (Some(id), Some(key)) = (removed, changes_key) {
            written.extend(without_key_changes(state, key, id)?);
        }
        if let Some(id) = removed {
            let stored = buttons_in(&inner.registry, &state.settings);
            let kept: Vec<_> = stored
                .iter()
                .filter(|button| button.runs != KeyCommand::RunUserCommand { command: id })
                .cloned()
                .collect();
            if kept.len() != stored.len() {
                written.push((buttons_key.to_owned(), SettingValue::Structured(encode_buttons(&kept)?)));
            }
        }
        Ok(written)
    })
}

/// The key changes without those that bind `id`, so a later command given its id never inherits them; `None` when
/// none binds it.
fn without_key_changes(
    state: &State,
    key: &str,
    id: UserCommandId,
) -> Result<Option<(String, SettingValue)>, CommandError> {
    let Some(SettingValue::Structured(stored)) = state.settings.value(key) else {
        return Ok(None);
    };
    let changes = stored.key_changes().ok_or(CommandError::Internal)?;
    let gone = Some(KeyCommand::RunUserCommand { command: id });
    let kept: Vec<_> = changes.iter().filter(|change| change.command != gone).cloned().collect();
    if kept.len() == changes.len() {
        return Ok(None);
    }
    let value = Structured::of_key_changes(&kept).ok_or(CommandError::Internal)?;
    Ok(Some((key.to_owned(), SettingValue::Structured(value))))
}

/// The trusted definitions stored under `key`.
fn trusted_in(settings: &SettingsState, key: &str) -> Vec<Definition> {
    match settings.value(key) {
        Some(SettingValue::Structured(trusted)) => decode_trusted(trusted),
        _ => Vec::new(),
    }
}

/// Refuses `NotOnDisk`, naming the zone, when the active panel's zone is not on the disk, or the other's is not and
/// `command` uses it; `UnknownZone` for a zone that is gone, `Source(Leaving)` for one that is leaving. A program would
/// take the path for one of the Mac's.
fn on_the_disk(zones: &ZoneTable, command: &UserCommand, active: ZoneId, other: ZoneId) -> Result<(), CommandError> {
    let used = std::iter::once(active).chain(command.uses_other_panel().then_some(other));
    for zone in used {
        let info = zones.info(zone).ok_or(CommandError::UnknownZone { zone })?;
        if !info.kind.is_on_disk() {
            return Err(CommandError::NotOnDisk { zone: info.name.clone() });
        }
        if let Some(error) = zones.closed(zone) {
            return Err(CommandError::Source(error));
        }
    }
    Ok(())
}

/// Checks and starts the run; returns once it has started (its questions, failure and output come as events).
pub(crate) fn start_user_command(
    inner: &Arc<Inner>,
    command: UserCommandId,
    panel: PanelId,
) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let unknown = || CommandError::UnknownCommand { command: command.get() };
    let (module, provision) = inner.registry.user_commands().ok_or_else(unknown)?;
    let found = user_commands_of(&inner.registry, &state).into_iter().find(|user| user.id == command);
    let found = found.ok_or_else(unknown)?;
    let shown = state.panels.get(panel);
    let other = state.panels.get(panel.other());
    on_the_disk(&state.zones, &found, shown.location().zone, other.location().zone)?;
    let other_on_disk = state.zones.is_on_disk(other.location().zone);
    let target = shown.target(panel, other.location());
    let other_cursor = other.target(panel.other(), shown.location()).cursor;
    if !target.applies(found.applies()) {
        return Err(CommandError::CommandNotApplicable { name: found.name });
    }
    if state.action.is_some() {
        return Err(CommandError::ActionRunning);
    }
    let trusted_setting = provision.trusted_setting.as_str().to_owned();
    let trusted = trusted_in(&state.settings, &trusted_setting).contains(&found.definition());
    let cancel = CancelToken::new();
    state.action = Some(cancel.clone());
    state.remember_run(KeyCommand::RunUserCommand { command });
    drop(state);

    let run = Run {
        command: found,
        places: RunPlaces { target, other_cursor, other_on_disk },
        trusted,
        trusted_setting,
        module: module.clone(),
    };
    let worker = Arc::clone(inner);
    let spawned = inner.workers.spawn(THREAD_NAME, move || {
        let questions = EngineQuestions::new(Arc::downgrade(&worker), Asker::Program(command), cancel);
        // A run that panics (an adapter, the trust's save) fails alone, as an action does: the slot is freed.
        let ran = catch_unwind(AssertUnwindSafe(|| run_command(&worker, &run, &questions)));
        let ended = ran.unwrap_or_else(|_| Ended::Failed(core_text(ERROR_INTERNAL)));
        if run.command.needs_list() {
            // A list that cannot be emptied is left as it is: the next run writes over it.
            let _ = worker.ports.selection_list.clear();
        }
        finish(&worker, &run, ended);
    });
    spawned.map_err(|_| {
        inner.state.lock_lenient().action = None;
        CommandError::Internal
    })
}

/// The run on its thread: the list's check, the asked texts, the list file, the invocation, the trust, the program.
/// Its caller empties the list file whatever the end, a panic included.
fn run_command(inner: &Arc<Inner>, run: &Run, questions: &dyn Questions) -> Ended {
    let command = &run.command;
    if command.needs_list() && !listable(&listed_paths(&run.places)) {
        return Ended::Failed(core_text(PROGRAM_FAILED_LINE_BREAK));
    }
    let prompts = command.asked_prompts();
    let mut answers = Vec::new();
    if !prompts.is_empty() {
        let Ok(reply) = questions.ask(asked_question(&command.name, &prompts)) else {
            return Ended::Quietly;
        };
        let given: Option<Vec<String>> =
            (1..=prompts.len()).map(|n| reply.values.text(&asked_field(n)).map(str::to_owned)).collect();
        let Some(given) = given else {
            return Ended::Failed(CommandError::BadAnswer.text());
        };
        answers = given;
    }
    if !command.needs_list() {
        return confirm_and_run(inner, run, questions, &answers, None);
    }
    match inner.ports.selection_list.write(&listed_paths(&run.places)) {
        Ok(list) => confirm_and_run(inner, run, questions, &answers, Some(&list)),
        Err(_) => Ended::Failed(core_text(ERROR_INTERNAL)),
    }
}

/// The selected entries' paths, or the cursor's alone when nothing is selected.
fn listed_paths(places: &RunPlaces) -> Vec<PathBuf> {
    places.target.acted_on().iter().map(|entry| entry.location.path.clone()).collect()
}

/// Builds the invocation, asks the program question unless the definition is trusted (Run trusts it), runs it.
fn confirm_and_run(
    inner: &Arc<Inner>,
    run: &Run,
    questions: &dyn Questions,
    answers: &[String],
    list: Option<&Path>,
) -> Ended {
    let command = &run.command;
    let invocation = match invocation_of(command, &run.places, answers, list) {
        Ok(invocation) => invocation,
        Err(error) => return Ended::Failed(error.text()),
    };
    if !run.trusted {
        if questions.ask(program_question(&command.name, &invocation)).is_err() {
            return Ended::Quietly;
        }
        trust(inner, &run.trusted_setting, command.definition());
    }
    match inner.ports.programs.run(&invocation) {
        Ok(end) => Ended::Ran { end, invocation },
        Err(error) => Ended::Failed(error.text(&command.program)),
    }
}

/// Adds `definition` to the trusted ones. A refused save is ignored: the run goes on and asks again next time. A
/// stored list that failed its check is never written over.
fn trust(inner: &Arc<Inner>, key: &str, definition: Definition) {
    let _ = settings::write_computed(inner, key, |state| {
        if state.settings.problem(key).is_some() {
            return Ok(None);
        }
        let mut trusted = trusted_in(&state.settings, key);
        if trusted.contains(&definition) {
            return Ok(None);
        }
        trusted.push(definition);
        encode_trusted(&trusted).map(|value| Some(SettingValue::Structured(value)))
    });
}

/// What the end shows: a dry run's invocation; the output of `Output::Shown`, or of any end but code 0.
fn output_view(command: &UserCommand, end: &ProgramEnd, invocation: &Invocation) -> Option<ModuleView> {
    let name = || TextArg::Text(command.name.clone());
    let body =
        |output: String| ViewBody::Text { text: core_text(PROGRAM_OUTPUT_BODY).with("output", TextArg::Text(output)) };
    if end.dry_run {
        let program = invocation.program.to_string_lossy().into_owned();
        let lines: Vec<String> =
            std::iter::once(program).chain(invocation.args.iter().map(InvocationArg::text)).collect();
        return Some(ModuleView {
            title: core_text(PROGRAM_DRY_RUN).with("name", name()),
            body: body(lines.join("\n")),
        });
    }
    if command.output == Output::Hidden && end.code == Some(0) {
        return None;
    }
    let title = match end.code {
        Some(code) => {
            core_text(PROGRAM_OUTPUT_TITLE).with("name", name()).with("code", TextArg::Text(code.to_string()))
        }
        None => core_text(PROGRAM_STOPPED_TITLE).with("name", name()),
    };
    Some(ModuleView { title, body: body(end.output.clone().unwrap_or_default()) })
}

/// Frees the action slot; unless the run ended quietly or the engine is shut down, reports the end and lists both
/// panels again, keeping their selection: a program may change anything.
fn finish(inner: &Arc<Inner>, run: &Run, ended: Ended) {
    let mut guard = inner.state.lock_lenient();
    let state = &mut *guard;
    state.action = None;
    if state.shut_down {
        return;
    }
    let command = run.command.id;
    match ended {
        Ended::Quietly => return,
        Ended::Failed(reason) => state.queue(Event::ProgramFailed { command, reason }),
        Ended::Ran { end, invocation } => {
            if let Some(content) = output_view(&run.command, &end, &invocation) {
                match state.view_ids.next() {
                    Ok(number) => {
                        let view = ViewId::new(number);
                        state.views.insert(view);
                        state.queue(Event::ModuleShows { view, module: run.module.clone(), content });
                    }
                    Err(_) => state.queue(Event::ProgramFailed { command, reason: core_text(ERROR_INTERNAL) }),
                }
            }
        }
    }
    let mut listings = Vec::new();
    for panel in [PanelId::Left, PanelId::Right] {
        // A program knows the Mac's paths alone, so it changed nothing off the disk.
        let refresh = Refresh { keep: Keep::AllBut(Vec::new()), land_on: None };
        listings.extend(prepare_refresh(state, panel, refresh, &|zones, at| zones.is_on_disk(at.zone)));
    }
    drop(guard);
    inner.send_events();
    for listing in listings {
        spawn_prepared(inner, listing);
    }
}

#[cfg(test)]
mod tests {
    use commander_core::{ActionId, Arg, FolderArg, ListingState, Placeholder, StoredSettings, encode_commands};
    use commander_testing::{MemorySettingsStore, Node};

    use super::*;
    use crate::testing::{TestModule, commands_provider, descriptor, engine_with_settings, next_event};

    fn ready_with_a_command() -> crate::testing::Setup {
        let command = UserCommand {
            id: UserCommandId::new(1),
            name: "Show".to_owned(),
            program: PathBuf::from("/disk/home/bin/show.sh"),
            args: vec![Arg::Placeholder { placeholder: Placeholder::ActiveFolder }],
            folder: FolderArg::ActiveFolder,
            output: Output::Hidden,
            group: None,
        };
        let definition = command.definition();
        let values = [
            ("commands.list".to_owned(), SettingValue::Structured(encode_commands(&[command]).unwrap())),
            ("commands.trusted".to_owned(), SettingValue::Structured(encode_trusted(&[definition]).unwrap())),
        ];
        let store = MemorySettingsStore::with(StoredSettings { values: values.into() });
        let modules: Vec<Box<dyn commander_core::Module>> = vec![
            Box::new(TestModule::new(descriptor("demo", &[("demo.peek", None)]))),
            Box::new(TestModule::new(commands_provider("commands"))),
        ];
        let setup = engine_with_settings(&[Node::Folder("home")], modules, store);
        for _ in 0..2 {
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
            );
        }
        setup
    }

    mod negative {
        use super::*;

        #[test]
        fn a_refused_run_is_not_remembered() {
            let setup = ready_with_a_command();
            assert_eq!(
                setup.engine.run_user_command(UserCommandId::new(9), PanelId::Left),
                Err(CommandError::UnknownCommand { command: 9 })
            );
            assert_eq!(setup.engine.inner().state.lock_lenient().recent, []);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_run_is_remembered_first() {
            let setup = ready_with_a_command();
            let peek = ActionId::parse("demo.peek").unwrap();
            setup.engine.run_action(&peek, PanelId::Left).unwrap();
            assert!(setup.engine.wait_idle(std::time::Duration::from_secs(10)));
            setup.engine.run_user_command(UserCommandId::new(1), PanelId::Left).unwrap();
            assert!(setup.engine.wait_idle(std::time::Duration::from_secs(10)));
            let recent = setup.engine.inner().state.lock_lenient().recent.clone();
            assert_eq!(
                recent,
                [KeyCommand::RunUserCommand { command: UserCommandId::new(1) }, KeyCommand::RunAction { action: peek }]
            );
        }
    }
}
