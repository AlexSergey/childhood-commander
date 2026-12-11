//! A user command's run through the engine's public API: its checks, its questions, the trust, the program's end,
//! the listings after it, and the user commands in the keymap, the key editor and the menus.

#[cfg(test)]
#[expect(dead_code, reason = "a shared test module; this crate uses part of it")]
mod support;

use std::path::PathBuf;

use commander_core::{
    ActionId, AnswerKey, Arg, CommandError, CursorMove, Definition, EntryId, Event, FieldAnswer, FieldId, FieldValue,
    FolderArg, InvocationArg, KeyBinding, KeyChange, KeyChord, KeyCommand, KeyContext, KeymapEdit, ListingState,
    MenuId, MenuItem, Modifier, ModuleId, ModuleView, Output, PanelId, Placeholder, ProgramEnd, ProgramError,
    QuestionBody, QuestionView, SectionEditor, SelectRequest, SettingProblem, SettingUpdate, SettingValue, StoreError,
    StoredSettings, Structured, THEME_SETTING, Text, TextArg, UserCommand, UserCommandDraft, UserCommandId,
    UserCommandsEdit, ViewBody, decode_commands, decode_trusted,
};
use commander_testing::{FakePrograms, MEMORY_SELECTION_LIST, MemorySelectionList, MemorySettingsStore, Node};
use helpers::*;
use support::{
    Setup, assert_no_event_before_the_barrier, engine_on, engine_running, events_until, next_event,
    store_with_commands, stored_commands, wait_both_ready,
};

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/a.txt", 1),
        Node::File("home/b.txt", 1),
        Node::Folder("home/docs"),
        Node::Folder("home/empty"),
    ];

    pub(crate) const PROGRAM: &str = "/disk/home/bin/write-args.sh";

    pub(crate) fn literal(text: &str) -> Arg {
        Arg::Literal { text: text.to_owned() }
    }

    pub(crate) fn holder(placeholder: Placeholder) -> Arg {
        Arg::Placeholder { placeholder }
    }

    pub(crate) fn command(id: u32, name: &str, args: Vec<Arg>, output: Output, group: Option<&str>) -> UserCommand {
        UserCommand {
            id: UserCommandId::new(id),
            name: name.to_owned(),
            program: PathBuf::from(PROGRAM),
            args,
            folder: FolderArg::ActiveFolder,
            output,
            group: group.map(str::to_owned),
        }
    }

    /// 1 `Write args` (the cursor's path), 2 `Note` (`-n` and an asked message), 3 `List` (the list file), 4 `Show`
    /// (no argument, its output shown); groups as given for 2 and 3.
    pub(crate) fn commands_grouped(group: Option<&str>) -> Vec<UserCommand> {
        vec![
            command(1, "Write args", vec![holder(Placeholder::CursorPath)], Output::Hidden, None),
            command(
                2,
                "Note",
                vec![literal("-n"), holder(Placeholder::Asked { prompt: "Message".to_owned() })],
                Output::Hidden,
                group,
            ),
            command(3, "List", vec![holder(Placeholder::SelectedListFile)], Output::Hidden, group),
            command(4, "Show", vec![], Output::Shown, None),
        ]
    }

    pub(crate) fn commands() -> Vec<UserCommand> {
        commands_grouped(None)
    }

    pub(crate) fn definition(id: u32) -> Definition {
        commands()[usize::try_from(id - 1).unwrap()].definition()
    }

    pub(crate) fn id(number: u32) -> UserCommandId {
        UserCommandId::new(number)
    }

    /// The engine with the commands and `trusted`, both panels listed, the left cursor on `a.txt`.
    pub(crate) fn running_with(trusted: &[Definition], programs: FakePrograms, list: MemorySelectionList) -> Setup {
        started(store_with_commands(&commands(), trusted), programs, list)
    }

    pub(crate) fn started(store: MemorySettingsStore, programs: FakePrograms, list: MemorySelectionList) -> Setup {
        let setup = engine_running(TREE, store, programs, list);
        wait_both_ready(&setup);
        let a = entry(&setup, PanelId::Left, "a.txt");
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry: a }).unwrap();
        setup
    }

    pub(crate) fn running(trusted: &[Definition]) -> Setup {
        running_with(trusted, FakePrograms::new(), MemorySelectionList::new())
    }

    pub(crate) fn answering(end: Result<ProgramEnd, ProgramError>) -> Setup {
        running_with(&[definition(1), definition(4)], FakePrograms::new().answering(end), MemorySelectionList::new())
    }

    pub(crate) fn entry(setup: &Setup, panel: PanelId, name: &str) -> EntryId {
        let view = setup.engine.snapshot().unwrap();
        let shown = if panel == PanelId::Left { view.left } else { view.right };
        shown.rows.entries.iter().find(|entry| entry.name == name).unwrap().id
    }

    pub(crate) fn open_empty(setup: &Setup) {
        let empty = entry(setup, PanelId::Left, "empty");
        setup.engine.open_entry(PanelId::Left, empty).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.listing == ListingState::Ready && view.folder.segments.ends_with(&["empty".to_owned()]))
        });
    }

    pub(crate) fn next_question(setup: &Setup) -> QuestionView {
        let Event::QuestionAsked { question } =
            next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }))
        else {
            unreachable!("only questions are awaited")
        };
        *question
    }

    pub(crate) fn cancel(setup: &Setup, question: &QuestionView) {
        setup.engine.answer_question(question.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        let closed = next_event(&setup.events, |event| matches!(event, Event::QuestionClosed { .. }));
        assert_eq!(closed, Event::QuestionClosed { question: question.id });
    }

    /// Every event until both panels were shown loading and then ready again: the end of a run that did not end
    /// quietly.
    pub(crate) fn until_listed_again(setup: &Setup) -> Vec<Event> {
        let mut loading = [false, false];
        let mut ready = [false, false];
        let mut seen = Vec::new();
        while ready != [true, true] {
            let event = next_event(&setup.events, |_| true);
            if let Event::PanelChanged { panel, view } = &event {
                let at = usize::from(*panel == PanelId::Right);
                match view.listing {
                    ListingState::Loading => loading[at] = true,
                    ListingState::Ready if loading[at] => ready[at] = true,
                    _ => {}
                }
            }
            seen.push(event);
        }
        seen
    }

    pub(crate) fn failure_of(events: &[Event]) -> Option<(UserCommandId, Text)> {
        events.iter().find_map(|event| match event {
            Event::ProgramFailed { command, reason } => Some((*command, reason.clone())),
            _ => None,
        })
    }

    pub(crate) fn shown_of(events: &[Event]) -> Option<(ModuleId, ModuleView)> {
        events.iter().find_map(|event| match event {
            Event::ModuleShows { module, content, .. } => Some((module.clone(), content.clone())),
            _ => None,
        })
    }

    pub(crate) fn text_arg(text: &Text, name: &str) -> Option<TextArg> {
        text.args().get(name).cloned()
    }

    pub(crate) fn plain(text: &str) -> TextArg {
        TextArg::Text(text.to_owned())
    }

    pub(crate) fn body_output(view: &ModuleView) -> Option<TextArg> {
        let ViewBody::Text { text } = &view.body else { unreachable!("an output is a text") };
        assert_eq!(text.key().as_str(), "core.program.output.body");
        text_arg(text, "output")
    }

    pub(crate) fn stored_changes(changes: &[KeyChange]) -> MemorySettingsStore {
        let mut stored = stored_commands(&commands(), &[]);
        let value = SettingValue::Structured(Structured::of_key_changes(changes).unwrap());
        stored.values.insert("keys.changes".to_owned(), value);
        MemorySettingsStore::with(stored)
    }

    pub(crate) fn control_command_1() -> KeyChord {
        KeyChord::new("1", &[Modifier::Control, Modifier::Command]).unwrap()
    }

    pub(crate) fn binding_to(command: u32) -> KeyChange {
        KeyChange {
            context: KeyContext::Panels,
            chord: control_command_1(),
            command: Some(KeyCommand::RunUserCommand { command: id(command) }),
        }
    }

    /// A draft of a new command (`id: None`) that runs `PROGRAM` with no argument.
    pub(crate) fn draft(name: &str) -> UserCommandDraft {
        UserCommandDraft {
            id: None,
            name: name.to_owned(),
            program: PathBuf::from(PROGRAM),
            args: Vec::new(),
            folder: FolderArg::ActiveFolder,
            output: Output::Hidden,
            group: None,
        }
    }

    pub(crate) fn save(draft: UserCommandDraft) -> UserCommandsEdit {
        UserCommandsEdit::SaveCommand { command: draft }
    }

    pub(crate) fn stored_ids(setup: &Setup) -> Vec<u32> {
        setup.engine.user_commands().unwrap().commands.iter().map(|command| command.id.get()).collect()
    }

    /// The value of `key` in the last save.
    pub(crate) fn last_saved(setup: &Setup, key: &str) -> SettingValue {
        setup.store.saved().last().and_then(|stored| stored.values.get(key)).cloned().unwrap()
    }

    pub(crate) fn wrong_type(key: &str) -> CommandError {
        CommandError::Setting(SettingProblem::WrongType { key: key.to_owned() })
    }

    pub(crate) fn menu_titles(items: &[MenuItem]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item {
                MenuItem::Command { title, .. } | MenuItem::Submenu { title, .. } => match text_arg(title, "name") {
                    Some(TextArg::Text(name)) => name,
                    _ => title.key().as_str().to_owned(),
                },
                MenuItem::Separator | MenuItem::System { .. } => "-".to_owned(),
            })
            .collect()
    }
}

mod negative {
    use super::*;

    #[test]
    fn an_unknown_command_is_refused() {
        let setup = running(&[]);
        assert_eq!(
            setup.engine.run_user_command(id(9), PanelId::Left),
            Err(CommandError::UnknownCommand { command: 9 })
        );
    }

    #[test]
    fn without_a_provider_every_command_is_unknown() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        assert_eq!(
            setup.engine.run_user_command(id(1), PanelId::Left),
            Err(CommandError::UnknownCommand { command: 1 })
        );
    }

    #[test]
    fn a_cursor_command_in_an_empty_folder_does_not_apply() {
        let setup = running(&[definition(1)]);
        open_empty(&setup);
        assert_eq!(
            setup.engine.run_user_command(id(1), PanelId::Left),
            Err(CommandError::CommandNotApplicable { name: "Write args".to_owned() })
        );
        assert_eq!(setup.programs.invocations(), []);
    }

    #[test]
    fn a_second_run_while_one_runs_is_refused() {
        let (programs, gate) = FakePrograms::new().held();
        let setup = running_with(&[definition(4)], programs, MemorySelectionList::new());
        setup.engine.run_user_command(id(4), PanelId::Left).unwrap();
        assert_eq!(setup.engine.run_user_command(id(4), PanelId::Right), Err(CommandError::ActionRunning));
        let peek = ActionId::parse("keys.peek").unwrap();
        assert_eq!(setup.engine.run_action(&peek, PanelId::Left), Err(CommandError::ActionRunning));
        gate.open();
        until_listed_again(&setup);
        assert_eq!(setup.programs.invocations().len(), 1);
    }

    #[test]
    fn cancel_at_the_first_run_question_runs_nothing() {
        let setup = running(&[]);
        setup.engine.run_user_command(id(1), PanelId::Left).unwrap();
        let question = next_question(&setup);
        let QuestionBody::Program { name, program, args, folder, .. } = &question.body else {
            unreachable!("the first run asks the program question: {:?}", question.body)
        };
        assert_eq!((name.as_str(), program.as_str(), folder.as_str()), ("Write args", PROGRAM, "/disk/home"));
        assert_eq!(args, &["/disk/home/a.txt".to_owned()]);

        cancel(&setup, &question);
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.programs.invocations(), []);
        assert_eq!(setup.store.saved(), []);
        assert_eq!(setup.list.writes(), Vec::<Vec<PathBuf>>::new());
    }

    #[test]
    fn cancel_at_the_first_run_question_empties_the_list() {
        let setup = running(&[]);
        setup.engine.run_user_command(id(3), PanelId::Left).unwrap();
        let question = next_question(&setup);
        cancel(&setup, &question);
        // The shutdown joins the run's thread: what it did is done.
        setup.engine.shutdown();
        assert_eq!(setup.list.writes().len(), 1);
        assert_eq!(setup.list.current(), Vec::<PathBuf>::new());
        assert_eq!(setup.programs.invocations(), []);
    }

    #[test]
    fn cancel_at_the_asked_question_runs_nothing() {
        let setup = running(&[definition(2)]);
        setup.engine.run_user_command(id(2), PanelId::Left).unwrap();
        let question = next_question(&setup);
        assert_eq!(question.body, QuestionBody::Form);
        cancel(&setup, &question);
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.programs.invocations(), []);
    }

    #[test]
    fn a_program_that_is_gone_fails_with_its_reason() {
        let setup = answering(Err(ProgramError::NotFound));
        setup.engine.run_user_command(id(1), PanelId::Left).unwrap();
        let events = until_listed_again(&setup);
        let (command, reason) = failure_of(&events).unwrap();
        assert_eq!(command, id(1));
        assert_eq!(reason.key().as_str(), "core.program.failed.not-found");
        assert_eq!(text_arg(&reason, "path"), Some(TextArg::Path(PROGRAM.to_owned())));
        let failed_at = events.iter().position(|event| matches!(event, Event::ProgramFailed { .. })).unwrap();
        let first_loading = events
            .iter()
            .position(
                |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Loading),
            )
            .unwrap();
        assert!(failed_at < first_loading);
    }

    #[test]
    fn a_changed_argument_asks_again() {
        let changed = Definition { args: vec![literal("-v"), holder(Placeholder::CursorPath)], ..definition(1) };
        let setup = running(&[changed]);
        setup.engine.run_user_command(id(1), PanelId::Left).unwrap();
        let question = next_question(&setup);
        assert!(matches!(question.body, QuestionBody::Program { .. }), "{:?}", question.body);
        cancel(&setup, &question);
        assert_eq!(setup.programs.invocations(), []);
    }

    #[test]
    fn a_list_that_cannot_be_written_fails_and_runs_nothing() {
        let list = MemorySelectionList::failing(StoreError::Broken);
        let setup = running_with(&[definition(3)], FakePrograms::new(), list);
        setup.engine.run_user_command(id(3), PanelId::Left).unwrap();
        let events = until_listed_again(&setup);
        let (command, reason) = failure_of(&events).unwrap();
        assert_eq!((command, reason.key().as_str()), (id(3), "core.error.internal"));
        assert_eq!(setup.programs.invocations(), []);
    }

    #[test]
    fn a_listed_name_with_a_line_break_refuses_the_run_and_writes_nothing() {
        let tree = [Node::File("home/x\ny.txt", 1), Node::File("home/b.txt", 1)];
        let store = store_with_commands(&commands(), &[definition(3)]);
        let setup = engine_running(&tree, store, FakePrograms::new(), MemorySelectionList::new());
        wait_both_ready(&setup);
        let broken = entry(&setup, PanelId::Left, "x\ny.txt");
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry: broken }).unwrap();
        setup.engine.run_user_command(id(3), PanelId::Left).unwrap();
        let events = until_listed_again(&setup);
        let (command, reason) = failure_of(&events).unwrap();
        assert_eq!((command, reason.key().as_str()), (id(3), "core.program.failed.line-break"));
        assert_eq!(setup.list.writes(), Vec::<Vec<PathBuf>>::new());
        assert_eq!(setup.programs.invocations(), []);
    }

    #[test]
    fn shutdown_while_asking_runs_nothing() {
        let setup = running(&[]);
        setup.engine.run_user_command(id(3), PanelId::Left).unwrap();
        next_question(&setup);
        setup.engine.shutdown();
        assert_eq!(setup.programs.invocations(), []);
        assert_eq!(setup.list.writes().len(), 1);
        assert_eq!(setup.list.current(), Vec::<PathBuf>::new());
        assert!(!setup.events.try_iter().any(|event| matches!(event, Event::ProgramFailed { .. })));
    }

    #[test]
    fn a_panicking_runner_fails_the_run_and_frees_the_slot() {
        let programs = FakePrograms::new().panicking();
        let setup = running_with(&[definition(3), definition(4)], programs, MemorySelectionList::new());
        setup.engine.run_user_command(id(3), PanelId::Left).unwrap();
        let events = until_listed_again(&setup);
        let (command, reason) = failure_of(&events).unwrap();
        assert_eq!((command, reason.key().as_str()), (id(3), "core.error.internal"));
        assert_eq!(setup.list.writes().len(), 1);
        assert_eq!(setup.list.current(), Vec::<PathBuf>::new());

        setup.engine.run_user_command(id(4), PanelId::Left).unwrap();
        let (command, _) = failure_of(&until_listed_again(&setup)).unwrap();
        assert_eq!(command, id(4));
    }

    #[test]
    fn a_chord_of_a_user_command_is_taken_by_its_name() {
        let setup = running(&[]);
        let bind = |command| KeymapEdit::Bind {
            context: KeyContext::Panels,
            chord: control_command_1(),
            command: KeyCommand::RunUserCommand { command: id(command) },
        };
        setup.engine.edit_keymap(bind(1)).unwrap();
        let refused = setup.engine.edit_keymap(bind(2)).unwrap_err();
        let CommandError::KeyTaken { chord, command } = refused else { unreachable!("{refused:?}") };
        assert_eq!(chord, control_command_1());
        assert_eq!(
            (command.key().as_str(), text_arg(&command, "name")),
            ("core.command.user.name", Some(plain("Write args")))
        );
    }

    #[test]
    fn without_a_provider_editing_is_refused() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        assert_eq!(setup.engine.edit_user_commands(save(draft("New"))), Err(CommandError::NotAProvider));
        assert_eq!(setup.engine.user_commands(), Err(CommandError::NotAProvider));
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn an_invalid_command_is_refused_under_its_fields_and_nothing_is_saved() {
        let setup = running(&[]);
        let relative = UserCommandDraft { program: PathBuf::from("bin/write-args.sh"), ..draft(" ") };
        let Err(CommandError::InvalidFields { problems }) = setup.engine.edit_user_commands(save(relative)) else {
            unreachable!("a refusal under the fields")
        };
        let fields: Vec<&str> = problems.iter().map(|problem| problem.field.as_str()).collect();
        assert_eq!(fields, ["name", "program"]);
        assert_eq!(setup.store.saved(), []);
        assert_eq!(stored_ids(&setup), [1, 2, 3, 4]);
    }

    #[test]
    fn saving_an_unknown_id_is_refused() {
        let setup = running(&[]);
        let unknown = UserCommandDraft { id: Some(id(9)), ..draft("Gone") };
        assert_eq!(setup.engine.edit_user_commands(save(unknown)), Err(CommandError::UnknownCommand { command: 9 }));
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn removing_an_unknown_id_is_refused() {
        let setup = running(&[]);
        let edit = UserCommandsEdit::RemoveCommand { id: id(9) };
        assert_eq!(setup.engine.edit_user_commands(edit), Err(CommandError::UnknownCommand { command: 9 }));
        let edit = UserCommandsEdit::MoveCommand { id: id(9), to: 0 };
        assert_eq!(setup.engine.edit_user_commands(edit), Err(CommandError::UnknownCommand { command: 9 }));
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn a_read_only_settings_file_refuses_the_edit() {
        let store = MemorySettingsStore::failing_load(StoreError::NewerVersion { found: 9 });
        let setup = started(store, FakePrograms::new(), MemorySelectionList::new());
        assert_eq!(setup.engine.edit_user_commands(save(draft("New"))), Err(CommandError::SettingsReadOnly));
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn an_edit_over_a_list_that_did_not_decode_is_refused_and_writes_nothing() {
        let bad = Structured::new(serde_json::json!({"not": "a list"}));
        let mut stored = StoredSettings::default();
        stored.values.insert("commands.list".to_owned(), SettingValue::Structured(bad));
        let setup = started(MemorySettingsStore::with(stored), FakePrograms::new(), MemorySelectionList::new());
        let edits = [
            save(draft("New")),
            UserCommandsEdit::RemoveCommand { id: id(1) },
            UserCommandsEdit::MoveCommand { id: id(1), to: 0 },
        ];
        for edit in edits {
            assert_eq!(setup.engine.edit_user_commands(edit), Err(wrong_type("commands.list")));
        }
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn a_removal_whose_save_fails_leaves_the_list_and_the_key_changes_as_they_were() {
        let store = stored_changes(&[binding_to(1)]).with_failing_save(StoreError::Broken);
        let setup = started(store, FakePrograms::new(), MemorySelectionList::new());
        let edit = UserCommandsEdit::RemoveCommand { id: id(1) };
        assert_eq!(setup.engine.edit_user_commands(edit), Err(CommandError::Internal));
        assert_eq!(stored_ids(&setup), [1, 2, 3, 4]);
        let rows = setup.engine.key_editor().unwrap().rows;
        let row = rows.iter().find(|row| row.command == KeyCommand::RunUserCommand { command: id(1) }).unwrap();
        assert!(row.changed);
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn an_unrelated_write_keeps_a_damaged_list_as_it_was() {
        let bad = SettingValue::Structured(Structured::new(serde_json::json!({"not": "a list"})));
        let mut stored = StoredSettings::default();
        stored.values.insert("commands.list".to_owned(), bad.clone());
        let setup = started(MemorySettingsStore::with(stored), FakePrograms::new(), MemorySelectionList::new());
        let theme = SettingUpdate { key: THEME_SETTING.to_owned(), value: SettingValue::Text("modern".to_owned()) };
        setup.engine.update_setting(theme).unwrap();
        assert_eq!(setup.store.saved().last().unwrap().values.get("commands.list"), Some(&bad));
    }

    #[test]
    fn the_trust_s_automatic_write_keeps_damaged_buttons_as_they_were() {
        let bad = SettingValue::Structured(Structured::new(serde_json::json!([{"runs": 7}])));
        let mut stored = stored_commands(&commands(), &[]);
        stored.values.insert("commands.buttons".to_owned(), bad.clone());
        let setup = started(MemorySettingsStore::with(stored), FakePrograms::new(), MemorySelectionList::new());
        setup.engine.run_user_command(id(1), PanelId::Left).unwrap();
        let question = next_question(&setup);
        setup.engine.answer_question(question.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
        until_listed_again(&setup);
        let saved = setup.store.saved();
        assert!(saved.last().unwrap().values.contains_key("commands.trusted"));
        assert_eq!(saved.last().unwrap().values.get("commands.buttons"), Some(&bad));
    }

    #[test]
    fn a_removal_over_key_changes_that_did_not_decode_is_refused_and_writes_nothing() {
        let bad = Structured::new(serde_json::json!([{"context": "panels", "chord": 7}]));
        let mut stored = stored_commands(&commands(), &[]);
        stored.values.insert("keys.changes".to_owned(), SettingValue::Structured(bad));
        let setup = started(MemorySettingsStore::with(stored), FakePrograms::new(), MemorySelectionList::new());
        let edit = UserCommandsEdit::RemoveCommand { id: id(1) };
        assert_eq!(setup.engine.edit_user_commands(edit), Err(wrong_type("keys.changes")));
        assert_eq!(setup.store.saved(), []);
        assert_eq!(stored_ids(&setup), [1, 2, 3, 4]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_first_run_asks_and_run_trusts_the_definition() {
        let setup = running(&[]);
        setup.engine.run_user_command(id(1), PanelId::Left).unwrap();
        let question = next_question(&setup);
        setup.engine.answer_question(question.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
        until_listed_again(&setup);

        let invocations = setup.programs.invocations();
        assert_eq!(invocations.len(), 1);
        assert_eq!(invocations[0].args[0], InvocationArg::Path(PathBuf::from("/disk/home/a.txt")));
        let saved = setup.store.saved();
        let Some(SettingValue::Structured(trusted)) = saved.last().unwrap().values.get("commands.trusted") else {
            unreachable!("the trust is saved")
        };
        assert_eq!(decode_trusted(trusted), [definition(1)]);
    }

    #[test]
    fn a_trusted_command_runs_without_asking() {
        let setup = running(&[definition(1)]);
        setup.engine.run_user_command(id(1), PanelId::Left).unwrap();
        let events = until_listed_again(&setup);
        assert!(!events.iter().any(|event| matches!(event, Event::QuestionAsked { .. })));
        assert_eq!(setup.programs.invocations().len(), 1);
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn the_asked_answer_is_an_argument_in_its_place() {
        let setup = running(&[definition(2)]);
        setup.engine.run_user_command(id(2), PanelId::Left).unwrap();
        let question = next_question(&setup);
        let hello =
            FieldAnswer { field: FieldId::new("asked-1").unwrap(), value: FieldValue::Text("hello".to_owned()) };
        setup.engine.answer_question(question.id, AnswerKey::Confirm, false, vec![hello]).unwrap();
        until_listed_again(&setup);
        let args = setup.programs.invocations().remove(0).args;
        assert_eq!(args, [InvocationArg::Literal("-n".into()), InvocationArg::Literal("hello".into())]);
    }

    #[test]
    fn the_list_is_written_then_emptied() {
        let setup = running(&[definition(3)]);
        for name in ["a.txt", "b.txt"] {
            setup
                .engine
                .select(PanelId::Left, SelectRequest::Toggle { entry: entry(&setup, PanelId::Left, name) })
                .unwrap();
        }
        setup.engine.run_user_command(id(3), PanelId::Left).unwrap();
        until_listed_again(&setup);
        let listed = vec![PathBuf::from("/disk/home/a.txt"), PathBuf::from("/disk/home/b.txt")];
        assert_eq!(setup.list.writes(), [listed]);
        assert_eq!(setup.list.current(), Vec::<PathBuf>::new());
        let args = setup.programs.invocations().remove(0).args;
        assert_eq!(args, [InvocationArg::AppFile(PathBuf::from(MEMORY_SELECTION_LIST))]);
    }

    #[test]
    fn the_list_is_emptied_after_a_failed_run() {
        let setup = running_with(
            &[definition(3)],
            FakePrograms::new().answering(Err(ProgramError::NotExecutable)),
            MemorySelectionList::new(),
        );
        setup.engine.run_user_command(id(3), PanelId::Left).unwrap();
        let events = until_listed_again(&setup);
        assert!(failure_of(&events).is_some());
        assert_eq!(setup.list.writes().len(), 1);
        assert_eq!(setup.list.current(), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_shown_output_is_a_view_of_the_commands_module() {
        let setup = answering(Ok(ProgramEnd { code: Some(0), output: Some("hi\n".to_owned()), dry_run: false }));
        setup.engine.run_user_command(id(4), PanelId::Left).unwrap();
        let (module, view) = shown_of(&until_listed_again(&setup)).unwrap();
        assert_eq!(module.as_str(), "commands");
        assert_eq!(view.title.key().as_str(), "core.program.output.title");
        assert_eq!(
            (text_arg(&view.title, "name"), text_arg(&view.title, "code")),
            (Some(plain("Show")), Some(plain("0")))
        );
        assert_eq!(body_output(&view), Some(plain("hi\n")));
    }

    #[test]
    fn a_non_zero_exit_is_shown_even_when_hidden() {
        let setup = answering(Ok(ProgramEnd { code: Some(2), output: None, dry_run: false }));
        setup.engine.run_user_command(id(1), PanelId::Left).unwrap();
        let (_, view) = shown_of(&until_listed_again(&setup)).unwrap();
        assert_eq!(view.title.key().as_str(), "core.program.output.title");
        assert_eq!(
            (text_arg(&view.title, "name"), text_arg(&view.title, "code")),
            (Some(plain("Write args")), Some(plain("2")))
        );
        assert_eq!(body_output(&view), Some(plain("")));
    }

    #[test]
    fn a_hidden_output_that_ends_well_shows_nothing() {
        let setup = answering(Ok(ProgramEnd { code: Some(0), output: None, dry_run: false }));
        setup.engine.run_user_command(id(1), PanelId::Left).unwrap();
        assert_eq!(shown_of(&until_listed_again(&setup)), None);
    }

    #[test]
    fn a_signal_is_shown_as_stopped() {
        let setup = answering(Ok(ProgramEnd { code: None, output: None, dry_run: false }));
        setup.engine.run_user_command(id(1), PanelId::Left).unwrap();
        let (_, view) = shown_of(&until_listed_again(&setup)).unwrap();
        assert_eq!(view.title.key().as_str(), "core.program.stopped.title");
        assert_eq!(text_arg(&view.title, "name"), Some(plain("Write args")));
    }

    #[test]
    fn a_dry_run_is_shown_as_a_dry_run() {
        let setup = answering(Ok(ProgramEnd { code: None, output: None, dry_run: true }));
        setup.engine.run_user_command(id(1), PanelId::Left).unwrap();
        let (_, view) = shown_of(&until_listed_again(&setup)).unwrap();
        assert_eq!(view.title.key().as_str(), "core.program.dry-run");
        assert_eq!(text_arg(&view.title, "name"), Some(plain("Write args")));
        assert_eq!(body_output(&view), Some(plain(&format!("{PROGRAM}\n/disk/home/a.txt"))));
    }

    #[test]
    fn both_panels_are_listed_again_with_the_selection_kept() {
        let setup = running(&[definition(4)]);
        for name in ["a.txt", "b.txt"] {
            setup
                .engine
                .select(PanelId::Left, SelectRequest::Toggle { entry: entry(&setup, PanelId::Left, name) })
                .unwrap();
        }
        setup.engine.run_user_command(id(4), PanelId::Left).unwrap();
        until_listed_again(&setup);
        let snapshot = setup.engine.snapshot().unwrap();
        assert_eq!(snapshot.left.selected, 2);
        assert_eq!(snapshot.left.cursor.map(|cursor| cursor.entry), Some(entry(&setup, PanelId::Left, "a.txt")));
    }

    #[test]
    fn the_user_menu_lists_the_commands_and_their_group() {
        let store = store_with_commands(&commands_grouped(Some("Tools")), &[]);
        let setup = started(store, FakePrograms::new(), MemorySelectionList::new());
        let menu = setup.engine.snapshot().unwrap().menu;
        assert_eq!(menu_titles(&menu.user), ["Write args", "Tools", "Show"]);
        let MenuItem::Submenu { items, .. } = &menu.user[1] else { unreachable!("the group is a submenu") };
        assert_eq!(menu_titles(items), ["Note", "List"]);
        let commands = menu.menus.iter().find(|shown| shown.id == MenuId::Commands).unwrap();
        let user = commands.items.iter().find_map(|item| match item {
            MenuItem::Submenu { title, items } if title.key().as_str() == "core.menu.user-commands" => Some(items),
            _ => None,
        });
        assert_eq!(user, Some(&menu.user));
    }

    #[test]
    fn a_user_menu_item_is_greyed_without_its_cursor() {
        let setup = running(&[]);
        open_empty(&setup);
        let menu = setup.engine.snapshot().unwrap().menu;
        let enabled: Vec<bool> =
            menu.user.iter().map(|item| matches!(item, MenuItem::Command { enabled: true, .. })).collect();
        assert_eq!(enabled, [false, true, false, true]);
    }

    #[test]
    fn a_key_change_to_a_user_command_is_kept() {
        let setup = started(stored_changes(&[binding_to(1)]), FakePrograms::new(), MemorySelectionList::new());
        let snapshot = setup.engine.snapshot().unwrap();
        let bound = KeyBinding { chord: control_command_1(), command: KeyCommand::RunUserCommand { command: id(1) } };
        assert!(snapshot.keymap.contains(&bound));
        let MenuItem::Command { chord, .. } = &snapshot.menu.user[0] else { unreachable!("a command") };
        assert_eq!(chord.as_ref(), Some(&control_command_1()));
    }

    #[test]
    fn a_bind_to_a_user_command_is_in_the_keymap_and_its_row() {
        let setup = running(&[]);
        let command = KeyCommand::RunUserCommand { command: id(1) };
        let edit =
            KeymapEdit::Bind { context: KeyContext::Panels, chord: control_command_1(), command: command.clone() };
        setup.engine.edit_keymap(edit).unwrap();
        let bound = KeyBinding { chord: control_command_1(), command: command.clone() };
        assert!(setup.engine.snapshot().unwrap().keymap.contains(&bound));
        let rows = setup.engine.key_editor().unwrap().rows;
        let row = rows.iter().find(|row| row.command == command).unwrap();
        assert_eq!(row.chords.iter().map(|view| view.chord.clone()).collect::<Vec<_>>(), [control_command_1()]);
        assert!(row.changed);
    }

    #[test]
    fn a_key_change_to_a_gone_command_is_dropped() {
        let setup = started(stored_changes(&[binding_to(9)]), FakePrograms::new(), MemorySelectionList::new());
        let snapshot = setup.engine.snapshot().unwrap();
        assert!(!snapshot.keymap.iter().any(|binding| binding.chord == control_command_1()));
        let dropped = setup.engine.key_editor().unwrap().dropped;
        assert_eq!(dropped.iter().map(|text| text.key().as_str()).collect::<Vec<_>>(), ["core.keys.dropped.unknown"]);
    }

    #[test]
    fn the_key_editor_has_a_row_per_user_command() {
        let setup = running(&[]);
        let rows = setup.engine.key_editor().unwrap().rows;
        let users: Vec<_> =
            rows.iter().filter(|row| matches!(row.command, KeyCommand::RunUserCommand { .. })).collect();
        assert_eq!(
            users.iter().map(|row| row.command.clone()).collect::<Vec<_>>(),
            (1..=4).map(|number| KeyCommand::RunUserCommand { command: id(number) }).collect::<Vec<_>>()
        );
        let last = rows.last().unwrap();
        assert_eq!(last.context, KeyContext::Panels);
        assert_eq!(
            (last.title.key().as_str(), text_arg(&last.title, "name")),
            ("core.command.user.name", Some(plain("Show")))
        );
        assert_eq!(last.description.key().as_str(), "core.command.user.description");
        assert_eq!(text_arg(&last.description, "program"), Some(TextArg::Path(PROGRAM.to_owned())));
    }

    #[test]
    fn a_new_command_gets_the_next_id() {
        let two = [command(1, "One", vec![], Output::Hidden, None), command(4, "Four", vec![], Output::Hidden, None)];
        let setup = started(store_with_commands(&two, &[]), FakePrograms::new(), MemorySelectionList::new());
        setup.engine.edit_user_commands(save(draft("Five"))).unwrap();
        assert_eq!(stored_ids(&setup), [1, 4, 5]);
        let SettingValue::Structured(list) = last_saved(&setup, "commands.list") else { unreachable!("a list") };
        assert_eq!(decode_commands(&list).last().map(|command| command.name.as_str()), Some("Five"));
    }

    #[test]
    fn the_first_command_gets_the_id_one() {
        let setup = started(MemorySettingsStore::new(), FakePrograms::new(), MemorySelectionList::new());
        setup.engine.edit_user_commands(save(draft("First"))).unwrap();
        assert_eq!(stored_ids(&setup), [1]);
    }

    #[test]
    fn saving_an_existing_id_replaces_it_in_place() {
        let setup = running(&[]);
        let changed = UserCommandDraft { id: Some(id(2)), group: Some(" ".to_owned()), ..draft("Renamed") };
        setup.engine.edit_user_commands(save(changed)).unwrap();
        let page = setup.engine.user_commands().unwrap();
        let names: Vec<&str> = page.commands.iter().map(|command| command.name.as_str()).collect();
        assert_eq!(names, ["Write args", "Renamed", "List", "Show"]);
        assert_eq!(page.commands[1].group, None);
    }

    #[test]
    fn removing_a_command_drops_its_key_changes() {
        let kept = KeyChange {
            context: KeyContext::Panels,
            chord: KeyChord::new("F9", &[]).unwrap(),
            command: Some(KeyCommand::Quit),
        };
        let store = stored_changes(&[binding_to(1), kept.clone()]);
        let setup = started(store, FakePrograms::new(), MemorySelectionList::new());
        setup.engine.edit_user_commands(UserCommandsEdit::RemoveCommand { id: id(1) }).unwrap();
        assert_eq!(stored_ids(&setup), [2, 3, 4]);
        let SettingValue::Structured(changes) = last_saved(&setup, "keys.changes") else { unreachable!("changes") };
        assert_eq!(changes.key_changes(), Some(vec![kept]));
        assert_eq!(setup.store.saved().len(), 1, "the list and the key changes are one save");
    }

    #[test]
    fn removing_a_command_nobody_bound_writes_the_list_only() {
        let setup = running(&[]);
        setup.engine.edit_user_commands(UserCommandsEdit::RemoveCommand { id: id(3) }).unwrap();
        assert_eq!(stored_ids(&setup), [1, 2, 4]);
        assert_eq!(setup.store.saved().len(), 1);
    }

    #[test]
    fn moving_a_command_reorders_the_list() {
        let setup = running(&[]);
        setup.engine.edit_user_commands(UserCommandsEdit::MoveCommand { id: id(4), to: 0 }).unwrap();
        assert_eq!(stored_ids(&setup), [4, 1, 2, 3]);
        setup.engine.edit_user_commands(UserCommandsEdit::MoveCommand { id: id(4), to: 99 }).unwrap();
        assert_eq!(stored_ids(&setup), [1, 2, 3, 4]);
        setup.engine.edit_user_commands(UserCommandsEdit::MoveCommand { id: id(2), to: 2 }).unwrap();
        assert_eq!(stored_ids(&setup), [1, 3, 2, 4]);
    }

    #[test]
    fn an_edit_sends_setting_changed_then_keymap_changed_with_the_user_menu() {
        let setup = running(&[]);
        setup.engine.edit_user_commands(save(draft("Fifth"))).unwrap();
        let events = events_until(&setup.events, |event| matches!(event, Event::KeymapChanged { .. }));
        let kinds: Vec<&str> = events
            .iter()
            .filter_map(|event| match event {
                Event::SettingChanged { key, .. } => Some(key.as_str()),
                Event::KeymapChanged { .. } => Some("keymap-changed"),
                _ => None,
            })
            .collect();
        assert_eq!(kinds, ["commands.list", "keymap-changed"]);
        let Some(Event::KeymapChanged { menu, .. }) = events.last() else { unreachable!("the last event") };
        assert_eq!(menu_titles(&menu.user), ["Write args", "Note", "List", "Show", "Fifth"]);
    }

    #[test]
    fn the_page_lists_the_commands_and_the_placeholders() {
        let setup = running(&[]);
        let page = setup.engine.user_commands().unwrap();
        assert_eq!(page.commands, commands());
        assert_eq!(page.placeholders, commander_core::placeholder_views());
    }

    #[test]
    fn the_commands_section_shows_the_commands_editor() {
        let setup = running(&[]);
        let editors: Vec<(String, Option<SectionEditor>)> =
            setup.engine.settings().unwrap().sections.into_iter().map(|section| (section.id, section.editor)).collect();
        assert!(editors.contains(&("module.commands".to_owned(), Some(SectionEditor::Commands))));
        assert_eq!(editors.iter().filter(|(_, editor)| *editor == Some(SectionEditor::Commands)).count(), 1);
    }
}
