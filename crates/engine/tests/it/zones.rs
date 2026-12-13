//! A phone beside the disk through the engine's public API, both with the same root and the same paths: no path of the
//! phone ever reaches the disk's operations, its content port, its source or a program.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::support::{
    PHONE_NAME, PhoneSetup, Requesting, Setup, commands_provider, connect_phone, engine_on, engine_with_phone,
    engine_with_phone_and_settings, home, next_event, phone_key, store_with_commands, until_these_listed_again,
    wait_both_ready,
};
use commander_core::{
    AnswerKey, Arg, CommandError, CopyOptions, CursorMove, Destination, ENV_ACTIVE_FOLDER, ENV_CURSOR, EntryId, Event,
    FieldAnswer, FieldId, FieldValue, FolderArg, InvocationArg, LIST_FILE, ListingState, Location,
    OPERATION_UNAVAILABLE, Operation, OperationOutcome, Output, PANEL_LIST_LOADED_ALL, PANEL_LIST_READING,
    PANEL_LIST_UNREADABLE, PanelId, PanelView, Placeholder, SAVE_FILE_FIELD, SAVE_FORM_FIELD, Target, Text, TextArg,
    UserCommand, UserCommandId, ZoneId, core_text,
};
use commander_testing::{MemoryZoneFiles, Node};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/a.txt", 1),
        Node::File("home/b.txt", 1),
        Node::File("home/list.txt", 1),
        Node::File("home/docs/inner.txt", 1),
    ];

    /// The trap with a module that requests what `build` makes.
    pub(crate) fn requesting(build: fn(&Target) -> Operation) -> PhoneSetup {
        engine_with_phone(TREE, vec![Box::new(Requesting::building(build))])
    }

    /// The trap with the user commands `commands`, every one trusted.
    pub(crate) fn running(commands: &[UserCommand]) -> PhoneSetup {
        let trusted: Vec<_> = commands.iter().map(UserCommand::definition).collect();
        engine_with_phone_and_settings(
            TREE,
            vec![Box::new(commands_provider())],
            store_with_commands(commands, &trusted),
        )
    }

    pub(crate) fn view(setup: &Setup, panel: PanelId) -> PanelView {
        let snapshot = setup.engine.snapshot().unwrap();
        if panel == PanelId::Left { snapshot.left } else { snapshot.right }
    }

    pub(crate) fn id_of(setup: &Setup, panel: PanelId, name: &str) -> EntryId {
        view(setup, panel).rows.entries.iter().find(|entry| entry.name == name).unwrap().id
    }

    pub(crate) fn selected(setup: &Setup, panel: PanelId) -> Vec<String> {
        let rows = view(setup, panel).rows.entries;
        rows.into_iter().filter(|entry| entry.selected).map(|entry| entry.name).collect()
    }

    /// Waits until `panel` is listed with `name` as its folder's own name.
    fn wait_listed(setup: &Setup, panel: PanelId, name: Option<&str>) {
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: at, view } if *at == panel
                && view.listing == ListingState::Ready
                && view.folder.segments.last().map(String::as_str) == name)
        });
    }

    /// Opens the folder `name` of the one `panel` shows.
    pub(crate) fn open(setup: &Setup, panel: PanelId, name: &str) {
        setup.engine.open_entry(panel, id_of(setup, panel, name)).unwrap();
        wait_listed(setup, panel, Some(name));
    }

    /// Opens the phone's `home` in `panel`, the path the disk's home has too, with the cursor on `a.txt`.
    pub(crate) fn open_phone(setup: &Setup, phone: ZoneId, panel: PanelId) {
        setup.engine.open_zone(panel, phone).unwrap();
        wait_listed(setup, panel, None);
        open(setup, panel, "home");
        cursor_on(setup, panel, "a.txt");
        assert_eq!(view(setup, panel).zone, phone);
    }

    pub(crate) fn cursor_on(setup: &Setup, panel: PanelId, name: &str) {
        setup.engine.move_cursor(panel, CursorMove::To { entry: id_of(setup, panel, name) }).unwrap();
    }

    pub(crate) fn copy_to_the_other(target: &Target) -> Operation {
        Operation::Copy {
            items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
            to: Destination::Into(target.other_folder.clone()),
            options: CopyOptions::default(),
        }
    }

    pub(crate) fn run_requested(setup: &Setup) -> OperationOutcome {
        setup.engine.run_action(&Requesting::action(), PanelId::Left).unwrap();
        finished(setup)
    }

    pub(crate) fn finished(setup: &Setup) -> OperationOutcome {
        let Event::OperationFinished { outcome, .. } =
            next_event(&setup.events, |event| matches!(event, Event::OperationFinished { .. }))
        else {
            unreachable!("only finished operations are awaited")
        };
        outcome
    }

    /// The run was accepted, the zones' port got it with the phone among its places, and the disk's port got nothing.
    pub(crate) fn assert_only_on_zones(phone: &PhoneSetup, outcome: &OperationOutcome) {
        assert!(matches!(outcome, OperationOutcome::Done { .. }), "{outcome:?}");
        assert_eq!(phone.on_disk.recorded(), []);
        assert_eq!(phone.on_zones.recorded().len(), 1);
        let places = phone.on_zones.places();
        assert_eq!(places[0].get(phone.phone).map(|place| place.name.as_str()), Some(PHONE_NAME));
        assert!(!places[0].all_on_disk());
    }

    pub(crate) fn load(setup: &Setup, name: &str) {
        setup.engine.load_selection(PanelId::Left, id_of(setup, PanelId::Left, name)).unwrap();
    }

    pub(crate) fn wait_status(setup: &Setup, status: &Text) {
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if &view.status == status),
        );
    }

    pub(crate) fn loaded(count: u64) -> Text {
        core_text(PANEL_LIST_LOADED_ALL).with("selected", TextArg::Count(count))
    }

    /// The phone's files: `list.txt` holding `bytes` at the path the disk has its own at.
    pub(crate) fn phones_list(bytes: &[u8]) -> MemoryZoneFiles {
        MemoryZoneFiles::new(&[("/disk/home/list.txt", bytes)])
    }

    pub(crate) fn command(id: u32, args: Vec<Placeholder>, folder: FolderArg) -> UserCommand {
        UserCommand {
            id: UserCommandId::new(id),
            name: format!("command {id}"),
            program: PathBuf::from("/bin/tool"),
            args: args.into_iter().map(|placeholder| Arg::Placeholder { placeholder }).collect(),
            folder,
            output: Output::Hidden,
            group: None,
        }
    }

    pub(crate) fn run(setup: &Setup, id: u32, panel: PanelId) -> Result<(), CommandError> {
        setup.engine.run_user_command(UserCommandId::new(id), panel)
    }

    pub(crate) fn not_on_disk() -> CommandError {
        CommandError::NotOnDisk { zone: PHONE_NAME.to_owned() }
    }

    pub(crate) fn assert_nothing_ran(setup: &Setup) {
        assert_eq!(setup.programs.invocations(), []);
        assert_eq!(setup.list.writes(), Vec::<Vec<PathBuf>>::new());
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_copy_from_a_phone_never_reaches_the_disks_port() {
        let phone = requesting(copy_to_the_other);
        open_phone(&phone.setup, phone.phone, PanelId::Left);

        let outcome = run_requested(&phone.setup);

        assert_only_on_zones(&phone, &outcome);
        let from = Location { zone: phone.phone, path: home().join("a.txt") };
        assert_eq!(phone.on_zones.recorded()[0].locations()[0], &from);
    }

    #[test]
    fn a_copy_to_a_phone_never_reaches_the_disks_port() {
        let phone = requesting(copy_to_the_other);
        open_phone(&phone.setup, phone.phone, PanelId::Right);
        cursor_on(&phone.setup, PanelId::Left, "a.txt");

        let outcome = run_requested(&phone.setup);

        assert_only_on_zones(&phone, &outcome);
        let to = Location { zone: phone.phone, path: home() };
        assert_eq!(phone.on_zones.recorded()[0].locations()[1], &to);
    }

    #[test]
    fn a_delete_on_a_phone_never_reaches_the_disks_port() {
        let phone = engine_with_phone(TREE, vec![Box::new(Requesting::new())]);
        open_phone(&phone.setup, phone.phone, PanelId::Left);

        let outcome = run_requested(&phone.setup);

        assert_only_on_zones(&phone, &outcome);
    }

    #[test]
    fn a_saved_list_on_a_phone_never_reaches_the_disks_port() {
        let phone = engine_with_phone(TREE, Vec::new());
        open_phone(&phone.setup, phone.phone, PanelId::Left);
        phone.setup.engine.save_selection(PanelId::Left).unwrap();
        let question = phone.setup.engine.snapshot().unwrap().question.unwrap();
        let answer = |field: &str, value| FieldAnswer { field: FieldId::new(field).unwrap(), value };
        let values = vec![
            answer(SAVE_FILE_FIELD, FieldValue::Text(LIST_FILE.to_owned())),
            answer(SAVE_FORM_FIELD, FieldValue::Choice("paths".to_owned())),
        ];

        phone.setup.engine.answer_question(question.id, AnswerKey::Confirm, false, values).unwrap();

        let outcome = finished(&phone.setup);
        assert_only_on_zones(&phone, &outcome);
        assert!(matches!(&phone.on_zones.recorded()[0], Operation::WriteText { parent, .. }
            if *parent == Location { zone: phone.phone, path: home() }));
    }

    #[test]
    fn without_zone_operations_a_run_on_a_phone_is_refused_as_unavailable() {
        let setup = engine_on(TREE, vec![Box::new(Requesting::new())]);
        wait_both_ready(&setup);
        let (phone, _) = connect_phone(&setup, TREE);
        open_phone(&setup, phone, PanelId::Left);

        assert_eq!(run_requested(&setup), OperationOutcome::Refused { reason: core_text(OPERATION_UNAVAILABLE) });
    }

    #[test]
    fn a_listing_of_a_phone_never_asks_the_disks_source() {
        let phone = engine_with_phone(TREE, Vec::new());
        let (disk, phones) = (phone.setup.source.listings(), phone.phones_source.listings());

        open_phone(&phone.setup, phone.phone, PanelId::Left);

        assert_eq!(phone.phones_source.listings(), phones + 2);
        assert_eq!(phone.setup.source.listings(), disk);
    }

    #[test]
    fn a_list_on_a_phone_is_never_read_from_the_disk() {
        let PhoneSetup { setup, phone, .. } = engine_with_phone(TREE, Vec::new());
        let files = Arc::new(phones_list(b"a.txt\n"));
        setup.zones.set_files(&phone_key(), Arc::clone(&files) as _);
        open_phone(&setup, phone, PanelId::Left);

        load(&setup, "list.txt");
        wait_status(&setup, &loaded(1));

        assert_eq!(setup.content.reads(), []);
        assert_eq!(files.reads(), [home().join("list.txt")]);
        // The disk's list of the same path names `b.txt`.
        assert_eq!(selected(&setup, PanelId::Left), ["a.txt"]);
    }

    #[test]
    fn a_list_on_a_phone_without_files_says_unreadable() {
        let PhoneSetup { setup, phone, .. } = engine_with_phone(TREE, Vec::new());
        open_phone(&setup, phone, PanelId::Left);

        load(&setup, "list.txt");
        wait_status(&setup, &core_text(PANEL_LIST_UNREADABLE));

        assert_eq!(setup.content.reads(), []);
        assert_eq!(selected(&setup, PanelId::Left), Vec::<String>::new());
    }

    #[test]
    fn shutdown_ends_a_list_read_that_waits() {
        let PhoneSetup { setup, phone, .. } = engine_with_phone(TREE, Vec::new());
        let (files, gate) = phones_list(b"a.txt\n").held();
        setup.zones.set_files(&phone_key(), Arc::new(files));
        open_phone(&setup, phone, PanelId::Left);
        load(&setup, "list.txt");
        assert!(gate.wait_until_reached());

        setup.engine.shutdown();

        // The gate is closed: only a cancel ends the wait.
        assert!(gate.wait_until_left());
    }

    #[test]
    fn a_newer_load_ends_the_waiting_one() {
        let PhoneSetup { setup, phone, .. } = engine_with_phone(TREE, Vec::new());
        let (files, gate) = phones_list(b"b.txt\n").held();
        setup.zones.set_files(&phone_key(), Arc::new(files));
        open_phone(&setup, phone, PanelId::Left);
        load(&setup, "list.txt");
        assert!(gate.wait_until_reached());

        setup.zones.set_files(&phone_key(), Arc::new(phones_list(b"a.txt\n")));
        load(&setup, "list.txt");
        wait_status(&setup, &loaded(1));

        assert!(gate.wait_until_left());
        setup.engine.shutdown();
        assert_eq!(selected(&setup, PanelId::Left), ["a.txt"]);
        assert!(setup.events.try_iter().all(|event| !matches!(
            event,
            Event::PanelChanged { view, .. } if view.status == core_text(PANEL_LIST_UNREADABLE)
        )));
    }

    #[test]
    fn a_command_on_a_phone_panel_is_refused_and_writes_no_list() {
        let list = command(1, vec![Placeholder::SelectedListFile], FolderArg::ActiveFolder);
        let bare = command(2, vec![], FolderArg::Fixed { path: "/bin".into() });
        let PhoneSetup { setup, phone, .. } = running(&[list, bare]);
        open_phone(&setup, phone, PanelId::Left);

        assert_eq!(run(&setup, 1, PanelId::Left), Err(not_on_disk()));
        // Even one that names no place: its variables would hold the panel's folder and cursor.
        assert_eq!(run(&setup, 2, PanelId::Left), Err(not_on_disk()));

        assert_nothing_ran(&setup);
        // The action slot is free: the disk's panel runs one.
        assert_eq!(run(&setup, 2, PanelId::Right), Ok(()));
    }

    #[test]
    fn a_command_that_uses_the_other_panel_on_a_phone_is_refused() {
        let PhoneSetup { setup, phone, .. } = running(&[
            command(1, vec![Placeholder::OtherFolder], FolderArg::ActiveFolder),
            command(2, vec![Placeholder::OtherCursorPath], FolderArg::ActiveFolder),
            command(3, vec![], FolderArg::OtherFolder),
        ]);
        open_phone(&setup, phone, PanelId::Right);

        for id in 1..=3 {
            assert_eq!(run(&setup, id, PanelId::Left), Err(not_on_disk()), "command {id}");
        }

        assert_nothing_ran(&setup);
    }

    #[test]
    fn a_command_never_gets_a_path_of_a_phone() {
        let every_own = vec![
            Placeholder::CursorPath,
            Placeholder::CursorName,
            Placeholder::SelectedPaths,
            Placeholder::SelectedListFile,
            Placeholder::ActiveFolder,
        ];
        let PhoneSetup { setup, phone, .. } = running(&[command(1, every_own, FolderArg::ActiveFolder)]);
        open_phone(&setup, phone, PanelId::Right);
        // A folder the disk's panel does not show, so its path can only be the phone's.
        open(&setup, PanelId::Right, "docs");
        cursor_on(&setup, PanelId::Right, "inner.txt");
        cursor_on(&setup, PanelId::Left, "a.txt");

        run(&setup, 1, PanelId::Left).unwrap();
        until_these_listed_again(&setup, &[PanelId::Left]);

        let invocations = setup.programs.invocations();
        assert_eq!(invocations.len(), 1);
        let ran = &invocations[0];
        let phones = home().join("docs");
        assert!(ran.args.iter().all(|arg| !arg.text().contains(phones.to_str().unwrap())), "{ran:?}");
        assert!(ran.env.iter().all(|(_, value)| !Path::new(value).starts_with(&phones)), "{ran:?}");
        assert!(!ran.folder.starts_with(&phones), "{ran:?}");
        let names: Vec<&str> = ran.env.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, [ENV_ACTIVE_FOLDER, ENV_CURSOR]);
        assert_eq!(setup.list.writes(), [vec![home().join("a.txt")]]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn while_a_phones_list_is_read_the_panel_says_so() {
        let PhoneSetup { setup, phone, .. } = engine_with_phone(TREE, Vec::new());
        let (files, gate) = phones_list(b"a.txt\n").held();
        setup.zones.set_files(&phone_key(), Arc::new(files));
        open_phone(&setup, phone, PanelId::Left);

        load(&setup, "list.txt");
        wait_status(&setup, &core_text(PANEL_LIST_READING));
        cursor_on(&setup, PanelId::Left, "docs");
        assert_eq!(view(&setup, PanelId::Left).status, core_text(PANEL_LIST_READING), "the read goes on");
        gate.open();
        wait_status(&setup, &loaded(1));
        cursor_on(&setup, PanelId::Left, "a.txt");

        assert_ne!(view(&setup, PanelId::Left).status, core_text(PANEL_LIST_READING), "it is over");
    }

    #[test]
    fn a_folder_opened_while_a_phones_list_is_read_says_its_own() {
        let PhoneSetup { setup, phone, .. } = engine_with_phone(TREE, Vec::new());
        let (files, _gate) = phones_list(b"a.txt\n").held();
        setup.zones.set_files(&phone_key(), Arc::new(files));
        open_phone(&setup, phone, PanelId::Left);
        load(&setup, "list.txt");
        wait_status(&setup, &core_text(PANEL_LIST_READING));

        open(&setup, PanelId::Left, "docs");

        assert_ne!(view(&setup, PanelId::Left).status, core_text(PANEL_LIST_READING));
    }

    #[test]
    fn a_list_on_a_phone_selects_what_it_names() {
        let PhoneSetup { setup, phone, .. } = engine_with_phone(TREE, Vec::new());
        setup.zones.set_files(&phone_key(), Arc::new(phones_list(b"a.txt\n/disk/home/docs\n")));
        open_phone(&setup, phone, PanelId::Left);

        load(&setup, "list.txt");
        wait_status(&setup, &loaded(2));

        assert_eq!(selected(&setup, PanelId::Left), ["docs", "a.txt"]);
        assert_eq!(selected(&setup, PanelId::Right), Vec::<String>::new());
    }

    #[test]
    fn a_command_on_the_disk_runs_beside_a_phone() {
        let PhoneSetup { setup, phone, phones_source, .. } =
            running(&[command(1, vec![Placeholder::CursorPath], FolderArg::ActiveFolder)]);
        open_phone(&setup, phone, PanelId::Right);
        cursor_on(&setup, PanelId::Left, "b.txt");
        let listings = phones_source.listings();

        run(&setup, 1, PanelId::Left).unwrap();
        until_these_listed_again(&setup, &[PanelId::Left]);

        // It can have changed nothing on the phone, which is not listed again.
        assert_eq!(phones_source.listings(), listings);

        let invocations = setup.programs.invocations();
        assert_eq!(invocations.len(), 1);
        assert_eq!(invocations[0].args, [InvocationArg::Path(home().join("b.txt"))]);
        assert_eq!(invocations[0].folder, home());
        assert!(setup.engine.snapshot().unwrap().operation.is_none());
    }
}
