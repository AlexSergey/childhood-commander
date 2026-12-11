//! Loading a selection from a list file through the engine's public API: the file is read on a worker and every
//! problem is said in the status line.

#[cfg(test)]
#[expect(dead_code, reason = "a shared test module; this crate uses part of it")]
mod support;

use std::sync::Arc;

use commander_core::{
    AnswerKey, CommandError, ContentError, CursorMove, EntryId, Event, FieldAnswer, FieldId, FieldValue, FieldViewKind,
    LIST_FILE, LIST_LIMIT, ListingState, Operation, OperationKind, PANEL_LIST_LOADED, PANEL_LIST_LOADED_ALL,
    PANEL_LIST_NOT_A_FILE, PANEL_LIST_NOT_TEXT, PANEL_LIST_TOO_LARGE, PANEL_LIST_UNREADABLE, PANEL_SAVE_UNLISTABLE,
    PanelId, PanelView, QUESTION_SAVE_SELECTION_TITLE, QuestionId, SelectRequest, Text, TextArg, core_text,
};
use commander_testing::{FakeContent, MemorySettingsStore, Node, RecordingOperations};
use helpers::*;
use support::{
    Setup, assert_no_event_before_the_barrier, engine_with_content, engine_with_operations, next_event, root,
    wait_both_ready,
};

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/list.txt", 1),
        Node::File("home/a.txt", 1),
        Node::File("home/b.txt", 1),
        Node::File("home/c.txt", 1),
        Node::File("home/docs/a.txt", 1),
        Node::Folder("home/empty"),
        Node::File("home/selection.txt", 0),
        Node::File("home/line\nbreak.txt", 1),
    ];

    /// An engine on `TREE` over `content`, both panels listed at `home`.
    pub(crate) fn listed_over(content: FakeContent) -> Setup {
        let setup = engine_with_content(TREE, content);
        wait_both_ready(&setup);
        setup
    }

    /// `listed_over` an empty content, `list.txt` holding `bytes`.
    pub(crate) fn listed_with(bytes: &[u8]) -> Setup {
        let setup = listed_over(FakeContent::new());
        put_list(&setup, bytes);
        setup
    }

    pub(crate) fn put_list(setup: &Setup, bytes: &[u8]) {
        setup.content.put(&root().join("home/list.txt"), bytes);
    }

    pub(crate) fn left(setup: &Setup) -> PanelView {
        setup.engine.snapshot().unwrap().left
    }

    pub(crate) fn id_of(setup: &Setup, name: &str) -> EntryId {
        left(setup).rows.entries.iter().find(|entry| entry.name == name).unwrap().id
    }

    pub(crate) fn selected_names(view: &PanelView) -> Vec<String> {
        view.rows.entries.iter().filter(|entry| entry.selected).map(|entry| entry.name.clone()).collect()
    }

    pub(crate) fn load(setup: &Setup, name: &str) -> Result<(), CommandError> {
        setup.engine.load_selection(PanelId::Left, id_of(setup, name))
    }

    /// Waits for the left panel to be published with `status`.
    pub(crate) fn wait_status(setup: &Setup, status: &Text) -> PanelView {
        let Event::PanelChanged { view, .. } = next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if &view.status == status),
        ) else {
            unreachable!("only left panels are awaited")
        };
        view
    }

    pub(crate) fn loaded_all(selected: u64) -> Text {
        core_text(PANEL_LIST_LOADED_ALL).with("selected", TextArg::Count(selected))
    }

    pub(crate) fn loaded(count: u64, selected: u64) -> Text {
        core_text(PANEL_LIST_LOADED).with("count", TextArg::Count(count)).with("selected", TextArg::Count(selected))
    }

    /// Opens `docs` in the left panel and waits for it to be listed.
    pub(crate) fn open_docs(setup: &Setup) {
        setup.engine.open_entry(PanelId::Left, id_of(setup, "docs")).unwrap();
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.folder.segments.ends_with(&["docs".to_owned()]) && view.listing == ListingState::Ready),
        );
    }

    /// Opens `empty` in the left panel and waits for it to be listed.
    pub(crate) fn open_empty(setup: &Setup) {
        setup.engine.open_entry(PanelId::Left, id_of(setup, "empty")).unwrap();
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.folder.segments.ends_with(&["empty".to_owned()]) && view.listing == ListingState::Ready),
        );
    }

    /// An engine on `TREE` whose operations run on `operations`, both panels listed at `home`.
    pub(crate) fn saving(operations: &Arc<RecordingOperations>) -> Setup {
        let setup = engine_with_operations(TREE, Vec::new(), MemorySettingsStore::new(), Arc::clone(operations));
        wait_both_ready(&setup);
        setup
    }

    /// Selects `names` in the left panel, in that order.
    pub(crate) fn select_names(setup: &Setup, names: &[&str]) {
        for name in names {
            setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: id_of(setup, name) }).unwrap();
        }
    }

    /// Asks the save form for the left panel and returns the question shown.
    pub(crate) fn ask_save(setup: &Setup) -> commander_core::QuestionView {
        setup.engine.save_selection(PanelId::Left).unwrap();
        let Event::QuestionAsked { question } =
            next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }))
        else {
            unreachable!("only a question is awaited")
        };
        *question
    }

    /// Answers the save form `id` with `file` and `form`.
    pub(crate) fn answer_save(setup: &Setup, id: QuestionId, answer: AnswerKey, file: &str, form: &str) {
        let values = vec![
            FieldAnswer { field: FieldId::new("file").unwrap(), value: FieldValue::Text(file.to_owned()) },
            FieldAnswer { field: FieldId::new("form").unwrap(), value: FieldValue::Choice(form.to_owned()) },
        ];
        setup.engine.answer_question(id, answer, false, values).unwrap();
    }

    /// Asks the save form and answers Save with `LIST_FILE` and `form`.
    pub(crate) fn save_as(setup: &Setup, form: &str) {
        let id = ask_save(setup).id;
        answer_save(setup, id, AnswerKey::Confirm, LIST_FILE, form);
    }

    /// Waits until the operation ends and the left panel is listed again; returns the events from the answer on.
    pub(crate) fn until_saved(setup: &Setup) -> Vec<Event> {
        let mut seen = support::events_until(&setup.events, |event| matches!(event, Event::OperationFinished { .. }));
        seen.push(next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready),
        ));
        seen
    }

    /// The lines of the one `WriteText` the operations recorded, and where and under what name it writes.
    pub(crate) fn written(operations: &RecordingOperations) -> (std::path::PathBuf, String, Vec<String>) {
        let recorded = operations.recorded();
        let [Operation::WriteText { parent, name, lines }] = recorded.as_slice() else {
            unreachable!("one list was written: {recorded:?}");
        };
        (parent.path.clone(), name.clone(), lines.clone())
    }

    pub(crate) fn select_c(setup: &Setup) {
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: id_of(setup, "c.txt") }).unwrap();
    }
}

mod negative {
    use super::*;

    #[test]
    fn loading_a_folder_says_not_a_file_and_selects_nothing() {
        let setup = listed_with(b"a.txt\n");

        load(&setup, "docs").unwrap();

        let view = left(&setup);
        assert_eq!(view.status, core_text(PANEL_LIST_NOT_A_FILE));
        assert_eq!(selected_names(&view), Vec::<String>::new());
        assert_eq!(setup.content.reads(), []);
    }

    #[test]
    fn loading_the_parent_row_says_not_a_file() {
        let setup = listed_with(b"a.txt\n");
        open_docs(&setup);

        load(&setup, "..").unwrap();

        assert_eq!(left(&setup).status, core_text(PANEL_LIST_NOT_A_FILE));
        assert_eq!(setup.content.reads(), []);
    }

    #[test]
    fn a_stale_entry_is_refused() {
        let setup = listed_with(b"a.txt\n");
        let stale = id_of(&setup, "list.txt");
        open_docs(&setup);

        let refused = setup.engine.load_selection(PanelId::Left, stale);

        assert_eq!(refused, Err(CommandError::UnknownEntry { entry: stale }));
        assert_eq!(setup.content.reads(), []);
    }

    #[test]
    fn a_list_over_one_mib_is_refused() {
        let setup = listed_with(&vec![b'a'; usize::try_from(LIST_LIMIT).unwrap() + 1]);
        select_c(&setup);

        load(&setup, "list.txt").unwrap();

        let view = wait_status(&setup, &core_text(PANEL_LIST_TOO_LARGE));
        assert_eq!(selected_names(&view), ["c.txt"]);
    }

    #[test]
    fn a_list_that_is_not_utf8_is_refused() {
        let setup = listed_with(&[0xff, 0xfe, b'\n']);
        select_c(&setup);

        load(&setup, "list.txt").unwrap();

        let view = wait_status(&setup, &core_text(PANEL_LIST_NOT_TEXT));
        assert_eq!(selected_names(&view), ["c.txt"]);
    }

    #[test]
    fn an_unreadable_list_says_so() {
        let setup = listed_with(b"a.txt\n");
        setup.content.fail(&root().join("home/list.txt"), ContentError::PermissionDenied);
        select_c(&setup);

        load(&setup, "list.txt").unwrap();

        let view = wait_status(&setup, &core_text(PANEL_LIST_UNREADABLE));
        assert_eq!(selected_names(&view), ["c.txt"]);
    }

    #[test]
    fn a_list_that_is_not_a_file_for_the_reader_says_so() {
        let setup = listed_with(b"a.txt\n");
        setup.content.fail(&root().join("home/list.txt"), ContentError::NotAFile);

        load(&setup, "list.txt").unwrap();

        wait_status(&setup, &core_text(PANEL_LIST_NOT_A_FILE));
    }

    #[test]
    fn cancel_saves_nothing() {
        let operations = Arc::new(RecordingOperations::new());
        let setup = saving(&operations);
        select_names(&setup, &["a.txt"]);
        let id = ask_save(&setup).id;

        answer_save(&setup, id, AnswerKey::Cancel, LIST_FILE, "names");

        next_event(&setup.events, |event| matches!(event, Event::QuestionClosed { .. }));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(operations.recorded(), []);
    }

    #[test]
    fn a_name_holding_a_line_break_refuses_the_save() {
        let operations = Arc::new(RecordingOperations::new());
        let setup = saving(&operations);
        select_names(&setup, &["line\nbreak.txt"]);

        save_as(&setup, "names");

        let view = wait_status(&setup, &core_text(PANEL_SAVE_UNLISTABLE));
        assert_eq!(selected_names(&view), ["line\nbreak.txt"]);
        assert_eq!(operations.recorded(), []);
    }

    #[test]
    fn an_answer_after_the_panel_moved_saves_nothing() {
        let operations = Arc::new(RecordingOperations::new());
        let setup = saving(&operations);
        select_names(&setup, &["a.txt"]);
        let id = ask_save(&setup).id;
        open_docs(&setup);

        answer_save(&setup, id, AnswerKey::Confirm, LIST_FILE, "names");

        next_event(&setup.events, |event| matches!(event, Event::QuestionClosed { .. }));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(operations.recorded(), []);
    }

    #[test]
    fn nothing_to_save_asks_nothing() {
        let setup = saving(&Arc::new(RecordingOperations::new()));
        open_empty(&setup);

        setup.engine.save_selection(PanelId::Left).unwrap();

        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn shutdown_drops_a_waiting_save_question() {
        let operations = Arc::new(RecordingOperations::new());
        let setup = saving(&operations);
        select_names(&setup, &["a.txt"]);
        let id = ask_save(&setup).id;

        setup.engine.shutdown();

        let answered = setup.engine.answer_question(id, AnswerKey::Confirm, false, Vec::new());
        assert_eq!(answered, Err(CommandError::UnknownQuestion { question: id }));
        assert_eq!(setup.engine.save_selection(PanelId::Left), Ok(()));
        assert_eq!(operations.recorded(), []);
    }

    #[test]
    fn a_load_ended_after_the_panel_moved_changes_nothing() {
        let (content, gate) = FakeContent::new().held();
        let setup = listed_over(content);
        put_list(&setup, b"a.txt\n");
        load(&setup, "list.txt").unwrap();
        open_docs(&setup);

        gate.open();

        assert_no_event_before_the_barrier(&setup);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_list_of_names_replaces_the_selection() {
        let setup = listed_with(b"a.txt\nb.txt\n");
        select_c(&setup);

        load(&setup, "list.txt").unwrap();

        let view = wait_status(&setup, &loaded_all(2));
        assert_eq!(selected_names(&view), ["a.txt", "b.txt"]);
    }

    #[test]
    fn full_paths_in_the_panels_folder_select_their_entries() {
        let setup = listed_with(b"/disk/home/b.txt\r\n/disk/home/docs\r\n");

        load(&setup, "list.txt").unwrap();

        let view = wait_status(&setup, &loaded_all(2));
        assert_eq!(selected_names(&view), ["docs", "b.txt"]);
    }

    #[test]
    fn lines_naming_nothing_are_counted() {
        let setup = listed_with(b"a.txt\nzzz\n/tmp/a.txt\n");

        load(&setup, "list.txt").unwrap();

        let view = wait_status(&setup, &loaded(2, 1));
        assert_eq!(selected_names(&view), ["a.txt"]);
    }

    #[test]
    fn a_list_of_exactly_one_mib_is_loaded() {
        let mut bytes = b"a.txt\n".to_vec();
        bytes.resize(usize::try_from(LIST_LIMIT).unwrap(), b'x');
        let setup = listed_with(&bytes);

        load(&setup, "list.txt").unwrap();

        let view = wait_status(&setup, &loaded(1, 1));
        assert_eq!(selected_names(&view), ["a.txt"]);
    }

    #[test]
    fn reads_once_with_the_limit_plus_one() {
        let setup = listed_with(b"a.txt\n");

        load(&setup, "list.txt").unwrap();

        wait_status(&setup, &loaded_all(1));
        assert_eq!(setup.content.reads(), [(root().join("home/list.txt"), LIST_LIMIT + 1)]);
    }

    #[test]
    fn asks_the_save_form_with_selection_txt() {
        let setup = saving(&Arc::new(RecordingOperations::new()));
        select_names(&setup, &["a.txt"]);

        let question = ask_save(&setup);

        assert_eq!(question.title, core_text(QUESTION_SAVE_SELECTION_TITLE));
        let kinds: Vec<_> = question.fields.iter().map(|field| (field.id.as_str().to_owned(), &field.kind)).collect();
        assert_eq!(kinds.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["file", "form"]);
        let FieldViewKind::Text { value, selection, .. } = kinds[0].1 else { unreachable!("the file is text") };
        assert_eq!((value.as_str(), selection.start, selection.end), ("selection.txt", 0, 9));
    }

    #[test]
    fn names_are_saved_in_the_listings_order() {
        let operations = Arc::new(RecordingOperations::new());
        let setup = saving(&operations);
        select_names(&setup, &["b.txt", "a.txt"]);

        save_as(&setup, "names");

        until_saved(&setup);
        assert_eq!(
            written(&operations),
            (root().join("home"), "selection.txt".to_owned(), vec!["a.txt".to_owned(), "b.txt".to_owned()])
        );
    }

    #[test]
    fn full_paths_are_saved() {
        let operations = Arc::new(RecordingOperations::new());
        let setup = saving(&operations);
        select_names(&setup, &["a.txt"]);

        save_as(&setup, "paths");

        until_saved(&setup);
        assert_eq!(written(&operations).2, ["/disk/home/a.txt"]);
    }

    #[test]
    fn the_cursor_entry_is_saved_when_nothing_is_selected() {
        let operations = Arc::new(RecordingOperations::new());
        let setup = saving(&operations);
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry: id_of(&setup, "c.txt") }).unwrap();

        save_as(&setup, "names");

        until_saved(&setup);
        assert_eq!(written(&operations).2, ["c.txt"]);
    }

    #[test]
    fn the_write_is_the_engines_own_operation() {
        let operations = Arc::new(RecordingOperations::new());
        let setup = saving(&operations);
        select_names(&setup, &["a.txt"]);

        save_as(&setup, "names");

        let seen = until_saved(&setup);
        let started = seen.iter().find_map(|event| match event {
            Event::OperationStarted { kind, title, .. } => Some((*kind, title.key().as_str().to_owned())),
            _ => None,
        });
        assert_eq!(started, Some((OperationKind::WriteText, "core.operation.title.write-text".to_owned())));
        assert!(seen.iter().all(|event| !matches!(event, Event::ActionFailed { .. })));
        let view = left(&setup);
        assert_eq!(selected_names(&view), ["a.txt"]);
    }

    #[test]
    fn a_saved_list_loads_back_to_the_same_entries() {
        for (form, lines) in [("names", ["a.txt", "c.txt"]), ("paths", ["/disk/home/a.txt", "/disk/home/c.txt"])] {
            let operations = Arc::new(RecordingOperations::new());
            let setup = saving(&operations);
            select_names(&setup, &["c.txt", "a.txt"]);
            save_as(&setup, form);
            until_saved(&setup);
            let saved = written(&operations).2;
            assert_eq!(saved, lines);
            let text = format!("{}\n", saved.join("\n"));
            setup.content.put(&root().join("home/selection.txt"), text.as_bytes());
            setup.engine.select(PanelId::Left, SelectRequest::None).unwrap();

            load(&setup, "selection.txt").unwrap();

            let view = wait_status(&setup, &loaded_all(2));
            assert_eq!(selected_names(&view), ["a.txt", "c.txt"]);
        }
    }
}
