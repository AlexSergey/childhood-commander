use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::*;
use crate::entry::EntryKind;
use crate::ids::{ActionId, EntryId, ModuleId, PanelId, ZoneId};
use crate::keymap::{KeyBinding, KeyChord};
use crate::location::Location;
use crate::menu::{Availability, MenuItem};
use crate::text::TextArg;

const AWKWARD: &str = "a b \"c\"\nd.txt";

fn entry(id: u32, name: &str) -> EntryRef {
    EntryRef {
        id: EntryId::new(id),
        location: Location { zone: ZoneId::new(1), path: Path::new("/disk/home").join(name) },
        name: name.to_owned(),
        kind: EntryKind::File,
        size: None,
    }
}

fn places(cursor: Option<EntryRef>, selected: Vec<EntryRef>, other_cursor: Option<EntryRef>) -> RunPlaces {
    let place = |path: &str| Location { zone: ZoneId::new(1), path: PathBuf::from(path) };
    RunPlaces {
        target: Target {
            panel: PanelId::Left,
            folder: place("/disk/home"),
            other_folder: place("/disk/other"),
            cursor,
            selected,
        },
        other_cursor,
        other_on_disk: true,
    }
}

fn full_places() -> RunPlaces {
    places(Some(entry(1, AWKWARD)), vec![entry(2, "one.txt"), entry(3, "two words.txt")], Some(entry(9, "far.txt")))
}

fn literal(text: &str) -> Arg {
    Arg::Literal { text: text.to_owned() }
}

fn holder(placeholder: Placeholder) -> Arg {
    Arg::Placeholder { placeholder }
}

fn asked(prompt: &str) -> Arg {
    holder(Placeholder::Asked { prompt: prompt.to_owned() })
}

fn command(args: Vec<Arg>) -> UserCommand {
    UserCommand {
        id: UserCommandId::new(1),
        name: "Write args".to_owned(),
        program: PathBuf::from("/bin/write-args.sh"),
        args,
        folder: FolderArg::ActiveFolder,
        output: Output::Hidden,
        group: None,
    }
}

fn run(command: &UserCommand, at: &RunPlaces) -> Result<Invocation, CommandError> {
    invocation_of(command, at, &[], Some(Path::new("/app/list.txt")))
}

fn field_of(error: CommandError) -> Vec<(String, String)> {
    let problems = match error {
        CommandError::InvalidFields { problems } => problems,
        _ => Vec::new(),
    };
    problems.into_iter().map(|p| (p.field.as_str().to_owned(), p.text.key().as_str().to_owned())).collect()
}

fn named(id: u32, name: &str, args: Vec<Arg>, group: Option<&str>) -> UserCommand {
    UserCommand { id: UserCommandId::new(id), name: name.to_owned(), group: group.map(str::to_owned), ..command(args) }
}

fn menu_title(item: &MenuItem) -> (String, Option<TextArg>) {
    let title = match item {
        MenuItem::Command { title, .. } | MenuItem::Submenu { title, .. } => title,
        MenuItem::Separator | MenuItem::System { .. } | MenuItem::ZoneAct { .. } | MenuItem::Favourite { .. } => {
            unreachable!("the user menu holds commands and submenus")
        }
    };
    (title.key().as_str().to_owned(), title.args().get("name").cloned())
}

fn button_draft(runs: KeyCommand) -> ButtonDraft {
    ButtonDraft { id: None, label: String::new(), symbol: None, runs }
}

fn runs_problem(result: Result<(), CommandError>) -> (String, String) {
    let Err(CommandError::InvalidFields { problems }) = result else {
        unreachable!("expected invalid fields, got {result:?}");
    };
    assert_eq!(problems.len(), 1);
    (problems[0].field.as_str().to_owned(), problems[0].text.key().as_str().to_owned())
}

fn knows_only(known: KeyCommand) -> impl Fn(&KeyCommand) -> bool {
    move |command| *command == known
}

mod negative {
    use super::*;

    fn only_problem(command: &UserCommand) -> (String, String) {
        let mut problems = field_of(command.check().unwrap_err());
        assert_eq!(problems.len(), 1);
        problems.remove(0)
    }

    fn pair(field: &str, key: &str) -> (String, String) {
        (field.to_owned(), key.to_owned())
    }

    #[test]
    fn a_relative_program_is_refused_under_program() {
        let relative = UserCommand { program: PathBuf::from("bin/tool"), ..command(vec![]) };
        assert_eq!(only_problem(&relative), pair("program", "core.field.program.not-absolute"));
    }

    #[test]
    fn a_blank_name_is_refused_under_name() {
        for name in ["", "   "] {
            let blank = UserCommand { name: name.to_owned(), ..command(vec![]) };
            assert_eq!(only_problem(&blank), pair("name", "core.field.problem.empty"));
        }
    }

    #[test]
    fn an_asked_placeholder_without_a_prompt_is_refused_under_args() {
        let blank = command(vec![asked("  ")]);
        assert_eq!(only_problem(&blank), pair("args", "core.field.prompt.empty"));
    }

    #[test]
    fn a_relative_fixed_folder_is_refused_under_folder() {
        let relative = UserCommand { folder: FolderArg::Fixed { path: PathBuf::from("work") }, ..command(vec![]) };
        assert_eq!(only_problem(&relative), pair("folder", "core.field.folder.not-absolute"));
    }

    #[test]
    fn every_problem_is_reported_at_once() {
        let bad = UserCommand {
            name: String::new(),
            program: PathBuf::from("tool"),
            folder: FolderArg::Fixed { path: PathBuf::from("work") },
            ..command(vec![asked("")])
        };
        assert_eq!(
            field_of(bad.check().unwrap_err()),
            [
                pair("name", "core.field.problem.empty"),
                pair("program", "core.field.program.not-absolute"),
                pair("args", "core.field.prompt.empty"),
                pair("folder", "core.field.folder.not-absolute"),
            ]
        );
    }

    fn not_utf8() -> PathBuf {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(b"/bin/\xff"))
    }

    #[test]
    fn a_path_that_is_not_utf8_is_refused_under_its_field() {
        let program = UserCommand { program: not_utf8(), ..command(vec![]) };
        assert_eq!(only_problem(&program), pair("program", "core.field.path.not-utf8"));
        let folder = UserCommand { folder: FolderArg::Fixed { path: not_utf8() }, ..command(vec![]) };
        assert_eq!(only_problem(&folder), pair("folder", "core.field.path.not-utf8"));
    }

    #[test]
    fn a_list_that_cannot_be_written_is_internal_never_empty() {
        let lost = UserCommand { program: not_utf8(), ..command(vec![]) };
        assert_eq!(encode_commands(&[command(vec![]), lost.clone()]), Err(CommandError::Internal));
        assert_eq!(encode_trusted(&[lost.definition()]), Err(CommandError::Internal));
    }

    #[test]
    fn the_cursor_path_without_a_cursor_does_not_apply() {
        let at = places(None, vec![], None);
        for placeholder in [Placeholder::CursorPath, Placeholder::CursorName, Placeholder::SelectedPaths] {
            let error = run(&command(vec![holder(placeholder)]), &at).unwrap_err();
            assert_eq!(error, CommandError::CommandNotApplicable { name: "Write args".to_owned() });
        }
    }

    #[test]
    fn the_other_cursor_path_without_one_does_not_apply() {
        let at = places(Some(entry(1, "a")), vec![], None);
        let error = run(&command(vec![holder(Placeholder::OtherCursorPath)]), &at).unwrap_err();
        assert_eq!(error, CommandError::CommandNotApplicable { name: "Write args".to_owned() });
    }

    #[test]
    fn the_other_folder_off_the_disk_is_in_no_variable() {
        let at = RunPlaces { other_on_disk: false, ..full_places() };
        let invocation = run(&command(vec![holder(Placeholder::CursorPath)]), &at).unwrap();
        let names: Vec<&str> = invocation.env.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, [ENV_ACTIVE_FOLDER, ENV_CURSOR]);
        assert!(invocation.env.iter().all(|(_, value)| value != "/disk/other"));
    }

    #[test]
    fn a_command_without_the_other_panel_does_not_use_it() {
        let own = command(vec![
            literal("COMMANDER_OTHER_FOLDER"),
            holder(Placeholder::CursorPath),
            holder(Placeholder::CursorName),
            holder(Placeholder::SelectedPaths),
            holder(Placeholder::SelectedListFile),
            holder(Placeholder::ActiveFolder),
            asked("Q"),
        ]);
        assert!(!own.uses_other_panel());
        let fixed = UserCommand { folder: FolderArg::Fixed { path: "/Users/me/bin".into() }, ..command(vec![]) };
        assert!(!fixed.uses_other_panel());
    }

    #[test]
    fn a_missing_asked_answer_is_a_bad_answer() {
        let two = command(vec![asked("One"), asked("Two")]);
        let error = invocation_of(&two, &full_places(), &["only".to_owned()], None).unwrap_err();
        assert_eq!(error, CommandError::BadAnswer);
    }

    #[test]
    fn the_list_placeholder_without_a_list_file_is_internal() {
        let error = invocation_of(&command(vec![holder(Placeholder::SelectedListFile)]), &full_places(), &[], None);
        assert_eq!(error.unwrap_err(), CommandError::Internal);
    }

    #[test]
    fn a_stored_value_with_an_unknown_placeholder_decodes_empty() {
        let stored = serde_json::json!([{
            "id": 1, "name": "x", "program": "/bin/x", "folder": {"kind": "active-folder"}, "output": "hidden",
            "group": null,
            "args": [{"kind": "placeholder", "placeholder": {"kind": "no-such-placeholder"}}]
        }]);
        assert_eq!(decode_commands(&Structured::new(stored)), []);
        assert_eq!(decode_trusted(&Structured::new(serde_json::json!({"not": "a list"}))), []);
    }

    #[test]
    fn a_user_menu_item_needing_a_missing_cursor_is_greyed() {
        let commands =
            [named(1, "Write args", vec![holder(Placeholder::CursorPath)], None), named(2, "Any", vec![], None)];
        let menu = user_menu(&commands, &[], Availability { cursor: false, selection: true });
        let enabled: Vec<bool> =
            menu.iter().map(|item| matches!(item, MenuItem::Command { enabled: true, .. })).collect();
        assert_eq!(enabled, [false, true]);
    }

    #[test]
    fn an_edit_of_an_unknown_kind_does_not_decode() {
        let wire = serde_json::json!({"kind": "erase-command", "id": 1});
        assert!(serde_json::from_value::<UserCommandsEdit>(wire).is_err());
    }

    #[test]
    fn a_draft_running_open_settings_is_refused_under_runs() {
        let draft = button_draft(KeyCommand::OpenSettings);
        let (field, text) = runs_problem(draft.check(&|_| true));
        assert_eq!((field.as_str(), text.as_str()), ("runs", "core.field.runs.invalid"));
    }

    #[test]
    fn a_draft_running_an_unknown_action_is_refused_under_runs() {
        let action = KeyCommand::RunAction { action: ActionId::parse("demo.gone").unwrap() };
        let (_, text) = runs_problem(button_draft(action).check(&|_| false));
        assert_eq!(text, "core.field.runs.invalid");
    }

    #[test]
    fn a_draft_running_a_gone_user_command_is_refused() {
        let gone = KeyCommand::RunUserCommand { command: UserCommandId::new(9) };
        let (_, text) = runs_problem(button_draft(gone).check(&|_| false));
        assert_eq!(text, "core.field.runs.invalid");
    }
}

mod positive {
    use super::*;

    fn path_args(invocation: &Invocation) -> Vec<&Path> {
        invocation
            .args
            .iter()
            .filter_map(|arg| match arg {
                InvocationArg::Path(path) => Some(path.as_path()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_name_with_spaces_quotes_and_a_line_break_is_one_argument() {
        let invocation = run(&command(vec![holder(Placeholder::CursorPath)]), &full_places()).unwrap();
        assert_eq!(invocation.args.len(), 1);
        let paths = path_args(&invocation);
        assert_eq!(paths, [Path::new("/disk/home").join(AWKWARD)]);
        assert_eq!(paths[0].file_name().unwrap(), AWKWARD);
    }

    #[test]
    fn the_cursor_name_is_one_literal() {
        let invocation = run(&command(vec![holder(Placeholder::CursorName)]), &full_places()).unwrap();
        assert_eq!(invocation.args, [InvocationArg::Literal(OsString::from(AWKWARD))]);
    }

    #[test]
    fn selected_paths_give_one_argument_per_item() {
        let invocation = run(&command(vec![holder(Placeholder::SelectedPaths)]), &full_places()).unwrap();
        assert_eq!(path_args(&invocation), [Path::new("/disk/home/one.txt"), Path::new("/disk/home/two words.txt")]);
    }

    #[test]
    fn selected_paths_fall_back_to_the_cursor() {
        let at = places(Some(entry(1, AWKWARD)), vec![], None);
        let invocation = run(&command(vec![holder(Placeholder::SelectedPaths)]), &at).unwrap();
        assert_eq!(path_args(&invocation), [Path::new("/disk/home").join(AWKWARD)]);
    }

    #[test]
    fn the_list_file_is_one_app_file_argument() {
        let invocation = run(&command(vec![holder(Placeholder::SelectedListFile)]), &full_places()).unwrap();
        assert_eq!(invocation.args, [InvocationArg::AppFile(PathBuf::from("/app/list.txt"))]);
    }

    #[test]
    fn literals_placeholders_and_answers_keep_their_order() {
        let mixed = command(vec![
            literal("-n"),
            asked("Message"),
            holder(Placeholder::ActiveFolder),
            holder(Placeholder::OtherFolder),
            holder(Placeholder::OtherCursorPath),
            asked("Again"),
        ]);
        let answers = ["hello world".to_owned(), "it's \"quoted\"\n".to_owned()];
        let invocation = invocation_of(&mixed, &full_places(), &answers, None).unwrap();
        assert_eq!(
            invocation.args,
            [
                InvocationArg::Literal("-n".into()),
                InvocationArg::Literal("hello world".into()),
                InvocationArg::Path("/disk/home".into()),
                InvocationArg::Path("/disk/other".into()),
                InvocationArg::Path("/disk/home/far.txt".into()),
                InvocationArg::Literal("it's \"quoted\"\n".into()),
            ]
        );
    }

    #[test]
    fn the_folder_follows_the_folder_arg() {
        let folder_of =
            |folder: FolderArg| run(&UserCommand { folder, ..command(vec![]) }, &full_places()).unwrap().folder;
        assert_eq!(folder_of(FolderArg::ActiveFolder), Path::new("/disk/home"));
        assert_eq!(folder_of(FolderArg::OtherFolder), Path::new("/disk/other"));
        assert_eq!(folder_of(FolderArg::Fixed { path: "/Users/me/bin".into() }), Path::new("/Users/me/bin"));
    }

    #[test]
    fn the_three_variables_are_set_in_order() {
        let invocation = run(&command(vec![]), &full_places()).unwrap();
        assert_eq!(
            invocation.env,
            [
                (ENV_ACTIVE_FOLDER, OsString::from("/disk/home")),
                (ENV_OTHER_FOLDER, OsString::from("/disk/other")),
                (ENV_CURSOR, OsString::from(Path::new("/disk/home").join(AWKWARD))),
            ]
        );
        let without = run(&command(vec![]), &places(None, vec![], None)).unwrap();
        assert_eq!(
            without.env,
            [(ENV_ACTIVE_FOLDER, OsString::from("/disk/home")), (ENV_OTHER_FOLDER, OsString::from("/disk/other"))]
        );
    }

    #[test]
    fn the_other_folder_its_cursor_and_the_run_folder_use_the_other_panel() {
        assert!(command(vec![literal("x"), holder(Placeholder::OtherFolder)]).uses_other_panel());
        assert!(command(vec![holder(Placeholder::OtherCursorPath)]).uses_other_panel());
        assert!(UserCommand { folder: FolderArg::OtherFolder, ..command(vec![]) }.uses_other_panel());
    }

    #[test]
    fn a_cursor_placeholder_makes_an_entry_command() {
        for placeholder in [Placeholder::CursorPath, Placeholder::CursorName] {
            assert_eq!(command(vec![literal("x"), holder(placeholder)]).applies(), Applies::Entry);
        }
    }

    #[test]
    fn a_selection_placeholder_makes_a_selection_command() {
        for placeholder in [Placeholder::SelectedPaths, Placeholder::SelectedListFile] {
            assert_eq!(command(vec![holder(placeholder)]).applies(), Applies::Selection);
        }
    }

    #[test]
    fn no_item_placeholder_makes_an_anywhere_command() {
        let args =
            vec![literal("x"), holder(Placeholder::ActiveFolder), holder(Placeholder::OtherCursorPath), asked("Q")];
        assert_eq!(command(args).applies(), Applies::Anywhere);
    }

    #[test]
    fn the_definition_leaves_out_the_name_the_output_and_the_group() {
        let a = command(vec![literal("x")]);
        let b =
            UserCommand { name: "Other".to_owned(), output: Output::Shown, group: Some("g".to_owned()), ..a.clone() };
        assert_eq!(a.definition(), b.definition());
        let c = UserCommand { args: vec![literal("y")], ..a.clone() };
        assert_ne!(a.definition(), c.definition());
        assert_eq!(a.definition().program, a.program);
    }

    #[test]
    fn asked_prompts_and_the_list_need_are_read_from_the_arguments() {
        let both = command(vec![asked("One"), literal("x"), asked("Two"), holder(Placeholder::SelectedListFile)]);
        assert_eq!(both.asked_prompts(), ["One", "Two"]);
        assert!(both.needs_list());
        assert!(!command(vec![holder(Placeholder::SelectedPaths)]).needs_list());
    }

    #[test]
    fn the_wire_forms_are_tagged() {
        let wire = UserCommand {
            program: PathBuf::from("/x/write-args.sh"),
            args: vec![literal("-n"), holder(Placeholder::CursorPath), asked("Message")],
            ..command(vec![])
        };
        let expected = serde_json::json!({
            "id": 1, "name": "Write args", "program": "/x/write-args.sh",
            "args": [
                {"kind": "literal", "text": "-n"},
                {"kind": "placeholder", "placeholder": {"kind": "cursor-path"}},
                {"kind": "placeholder", "placeholder": {"kind": "asked", "prompt": "Message"}},
            ],
            "folder": {"kind": "active-folder"}, "output": "hidden", "group": null,
        });
        assert_eq!(serde_json::to_value(&wire).unwrap(), expected);
        let fixed = serde_json::to_value(FolderArg::Fixed { path: "/Users/me/bin".into() }).unwrap();
        assert_eq!(fixed, serde_json::json!({"kind": "fixed", "path": "/Users/me/bin"}));
        assert_eq!(serde_json::to_value(Output::Shown).unwrap(), serde_json::json!("shown"));
    }

    #[test]
    fn commands_and_definitions_round_trip_through_structured() {
        let commands = vec![
            command(vec![literal("-n"), asked("Message"), holder(Placeholder::SelectedListFile)]),
            UserCommand { id: UserCommandId::new(2), group: Some("Tools".to_owned()), ..command(vec![]) },
        ];
        assert_eq!(decode_commands(&encode_commands(&commands).unwrap()), commands);
        let trusted = vec![commands[0].definition()];
        assert_eq!(decode_trusted(&encode_trusted(&trusted).unwrap()), trusted);
        assert_eq!(decode_commands(&Structured::empty()), []);
    }

    #[test]
    fn a_button_round_trips() {
        let module = ModuleId::new("demo").unwrap();
        let button = Button {
            id: ButtonId::new(3),
            label: "Go".to_owned(),
            symbol: Some(ButtonSymbol::Play),
            runs: KeyCommand::RunAction { action: ActionId::new(&module, "peek").unwrap() },
        };
        let json = serde_json::to_value(&button).unwrap();
        assert_eq!(json["symbol"], "play");
        assert_eq!(serde_json::from_value::<Button>(json).unwrap(), button);
        assert_eq!(ButtonId::new(3).get(), 3);
    }

    #[test]
    fn a_valid_command_passes_its_check() {
        assert_eq!(command(vec![asked("Message")]).check(), Ok(()));
    }

    #[test]
    fn a_group_is_one_submenu_where_its_first_command_is() {
        let commands = [
            named(1, "Write args", vec![], None),
            named(2, "Note", vec![], Some("Tools")),
            named(4, "Show", vec![], None),
            named(3, "List", vec![], Some("Tools")),
        ];
        let menu = user_menu(&commands, &[], Availability::default());
        let text = |name: &str| ("core.command.user.name".to_owned(), Some(TextArg::Text(name.to_owned())));
        assert_eq!(menu.iter().map(menu_title).collect::<Vec<_>>(), [text("Write args"), text("Tools"), text("Show")]);
        let MenuItem::Submenu { items, .. } = &menu[1] else { unreachable!("the group is a submenu") };
        assert_eq!(items.iter().map(menu_title).collect::<Vec<_>>(), [text("Note"), text("List")]);
        let MenuItem::Command { command, checked, .. } = &items[1] else { unreachable!("a command") };
        assert_eq!(*command, KeyCommand::RunUserCommand { command: UserCommandId::new(3) });
        assert_eq!(*checked, None);
    }

    #[test]
    fn a_user_menu_item_shows_its_first_chord() {
        let run = |id| KeyCommand::RunUserCommand { command: UserCommandId::new(id) };
        let chord = |key: &str| KeyChord::new(key, &[]).unwrap();
        let keymap = [
            KeyBinding { chord: chord("F5"), command: run(2) },
            KeyBinding { chord: chord("F6"), command: run(1) },
            KeyBinding { chord: chord("F7"), command: run(1) },
        ];
        let menu = user_menu(&[named(1, "Write args", vec![], None)], &keymap, Availability::default());
        assert!(
            matches!(&menu[..], [MenuItem::Command { chord: Some(first), enabled: true, .. }] if *first == chord("F6"))
        );
    }

    fn draft(group: Option<&str>) -> UserCommandDraft {
        UserCommandDraft {
            id: None,
            name: "Write args".to_owned(),
            program: PathBuf::from("/x/write-args.sh"),
            args: vec![holder(Placeholder::CursorPath)],
            folder: FolderArg::OtherFolder,
            output: Output::Shown,
            group: group.map(str::to_owned),
        }
    }

    #[test]
    fn a_draft_with_a_blank_group_is_at_the_top() {
        let blank = draft(Some("  ")).with_id(UserCommandId::new(4));
        assert_eq!((blank.id, blank.group), (UserCommandId::new(4), None));
        let tools = draft(Some("Tools")).with_id(UserCommandId::new(5));
        assert_eq!(tools.group.as_deref(), Some("Tools"));
        assert_eq!(
            (tools.name.as_str(), tools.folder, tools.output),
            ("Write args", FolderArg::OtherFolder, Output::Shown)
        );
    }

    #[test]
    fn the_placeholders_are_in_the_editors_order() {
        let views = placeholder_views();
        let kinds: Vec<_> = views.iter().map(|view| view.label.key().as_str().to_owned()).collect();
        assert_eq!(
            kinds,
            [
                "core.placeholder.cursor-path",
                "core.placeholder.cursor-name",
                "core.placeholder.selected-paths",
                "core.placeholder.selected-list-file",
                "core.placeholder.active-folder",
                "core.placeholder.other-folder",
                "core.placeholder.other-cursor-path",
                "core.placeholder.asked",
            ]
        );
        assert_eq!(views[7].placeholder, Placeholder::Asked { prompt: String::new() });
        assert_eq!(views[0].placeholder, Placeholder::CursorPath);
    }

    #[test]
    fn the_edits_are_tagged_on_the_wire() {
        let save = serde_json::json!({"kind": "save-command", "command": {
            "id": null, "name": "Write args", "program": "/x/write-args.sh",
            "args": [{"kind": "placeholder", "placeholder": {"kind": "cursor-path"}}],
            "folder": {"kind": "other-folder"}, "output": "shown", "group": null,
        }});
        assert_eq!(
            serde_json::from_value::<UserCommandsEdit>(save).unwrap(),
            UserCommandsEdit::SaveCommand { command: draft(None) }
        );
        let remove = serde_json::json!({"kind": "remove-command", "id": 2});
        assert_eq!(
            serde_json::from_value::<UserCommandsEdit>(remove).unwrap(),
            UserCommandsEdit::RemoveCommand { id: UserCommandId::new(2) }
        );
        let moved = serde_json::json!({"kind": "move-command", "id": 2, "to": 0});
        assert_eq!(
            serde_json::from_value::<UserCommandsEdit>(moved).unwrap(),
            UserCommandsEdit::MoveCommand { id: UserCommandId::new(2), to: 0 }
        );
    }

    #[test]
    fn buttons_round_trip_through_structured() {
        let button = Button {
            id: ButtonId::new(1),
            label: "Go".to_owned(),
            symbol: None,
            runs: KeyCommand::RunUserCommand { command: UserCommandId::new(2) },
        };
        assert_eq!(decode_buttons(&encode_buttons(std::slice::from_ref(&button)).unwrap()), [button]);
        assert_eq!(decode_buttons(&Structured::empty()), []);
        assert_eq!(decode_buttons(&Structured::new(serde_json::json!({"not": "a list"}))), []);
    }

    #[test]
    fn a_draft_running_an_action_a_user_command_or_the_user_menu_passes() {
        let action = KeyCommand::RunAction { action: ActionId::parse("demo.peek").unwrap() };
        let user = KeyCommand::RunUserCommand { command: UserCommandId::new(2) };
        for runs in [action, user, KeyCommand::UserMenu] {
            assert_eq!(button_draft(runs.clone()).check(&knows_only(runs)), Ok(()));
        }
    }

    #[test]
    fn a_draft_becomes_the_button_under_its_id() {
        let draft = ButtonDraft {
            id: None,
            label: "Go".to_owned(),
            symbol: Some(ButtonSymbol::Folder),
            runs: KeyCommand::UserMenu,
        };
        let button = draft.into_button(ButtonId::new(4));
        assert_eq!(
            (button.id, button.label.as_str(), button.symbol),
            (ButtonId::new(4), "Go", Some(ButtonSymbol::Folder))
        );
    }

    #[test]
    fn save_button_is_tagged_on_the_wire() {
        let wire = serde_json::json!({"kind": "save-button", "button": {
            "id": null, "label": "", "symbol": "folder",
            "runs": {"kind": "run-action", "action": "file-operations.make-folder"},
        }});
        let runs = KeyCommand::RunAction { action: ActionId::parse("file-operations.make-folder").unwrap() };
        let button = ButtonDraft { id: None, label: String::new(), symbol: Some(ButtonSymbol::Folder), runs };
        assert_eq!(serde_json::from_value::<UserCommandsEdit>(wire).unwrap(), UserCommandsEdit::SaveButton { button });
        let remove = serde_json::json!({"kind": "remove-button", "id": 2});
        assert_eq!(
            serde_json::from_value::<UserCommandsEdit>(remove).unwrap(),
            UserCommandsEdit::RemoveButton { id: ButtonId::new(2) }
        );
        let moved = serde_json::json!({"kind": "move-button", "id": 2, "to": 0});
        assert_eq!(
            serde_json::from_value::<UserCommandsEdit>(moved).unwrap(),
            UserCommandsEdit::MoveButton { id: ButtonId::new(2), to: 0 }
        );
    }
}
