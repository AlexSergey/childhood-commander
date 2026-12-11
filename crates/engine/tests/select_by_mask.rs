//! The mask dialog through the engine's public API: asked by the engine itself, answered under its lock.

#[cfg(test)]
#[expect(dead_code, reason = "a shared test module; this crate uses part of it")]
mod support;

use commander_core::{
    AnswerKey, CommandError, CursorMove, EntryKind, EntryView, Event, Field, FieldAnswer, FieldId, FieldKind,
    FieldValue, FieldViewKind, ListingState, MASK_FIELD, MASK_FOLDERS_FIELD, MaskMode, PANEL_MASK_MATCHED, PanelId,
    PanelView, QUESTION_SELECT_BY_MASK_TITLE, Question, QuestionView, RecentLists, Selection, StoreError, Text,
    TextArg, TextKey, TextRule, core_text, form_question,
};
use commander_testing::{MemoryRecent, Node};
use helpers::*;
use support::{
    Asking, Setup, assert_no_event_before_the_barrier, engine_on, engine_with_recent, events_until, next_event,
    wait_both_ready,
};

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/a.jpg", 1),
        Node::File("home/b.jpg", 2),
        Node::File("home/c.txt", 3),
        Node::Folder("home/docs"),
    ];

    /// An engine on `TREE` over `recent`, both panels listed at `home`.
    pub(crate) fn listed_with(recent: MemoryRecent) -> Setup {
        let setup = engine_with_recent(TREE, recent);
        wait_both_ready(&setup);
        setup
    }

    pub(crate) fn lists(masks: &[&str]) -> RecentLists {
        RecentLists { masks: masks.iter().map(|mask| (*mask).to_owned()).collect() }
    }

    pub(crate) fn suggestions(shown: &QuestionView) -> Vec<String> {
        let FieldViewKind::Text { suggestions, .. } = &shown.fields[0].kind else { unreachable!("the mask is a text") };
        suggestions.clone()
    }

    pub(crate) fn with_folders(text: &str) -> Vec<FieldAnswer> {
        let mut values = mask(text);
        values.push(FieldAnswer { field: FieldId::new(MASK_FOLDERS_FIELD).unwrap(), value: FieldValue::Check(true) });
        values
    }

    /// An engine on `TREE` with `modules`, both panels listed at `home`.
    pub(crate) fn listed(modules: Vec<Box<dyn commander_core::Module>>) -> Setup {
        let setup = engine_on(TREE, modules);
        wait_both_ready(&setup);
        setup
    }

    pub(crate) fn left(setup: &Setup) -> PanelView {
        setup.engine.snapshot().unwrap().left
    }

    pub(crate) fn row(setup: &Setup, name: &str) -> EntryView {
        left(setup).rows.entries.into_iter().find(|entry| entry.name == name).unwrap()
    }

    pub(crate) fn selected_names(view: &PanelView) -> Vec<String> {
        view.rows.entries.iter().filter(|entry| entry.selected).map(|entry| entry.name.clone()).collect()
    }

    /// Moves the left cursor to `name` and waits for the panel it publishes.
    pub(crate) fn cursor_on(setup: &Setup, name: &str) {
        let entry = row(setup, name).id;
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry }).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { .. }));
    }

    pub(crate) fn next_asked(setup: &Setup) -> QuestionView {
        let Event::QuestionAsked { question } =
            next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }))
        else {
            unreachable!("only asked questions are awaited")
        };
        *question
    }

    /// Asks the left panel's mask question in `mode` and returns it as shown.
    pub(crate) fn ask(setup: &Setup, mode: MaskMode) -> QuestionView {
        setup.engine.select_by_mask(PanelId::Left, mode).unwrap();
        next_asked(setup)
    }

    pub(crate) fn mask(text: &str) -> Vec<FieldAnswer> {
        vec![FieldAnswer { field: FieldId::new(MASK_FIELD).unwrap(), value: FieldValue::Text(text.to_owned()) }]
    }

    pub(crate) fn answer(setup: &Setup, shown: &QuestionView, values: Vec<FieldAnswer>) -> Result<(), CommandError> {
        setup.engine.answer_question(shown.id, AnswerKey::Confirm, false, values)
    }

    /// Asks in `mode`, answers `text` and returns the panel it publishes.
    pub(crate) fn select(setup: &Setup, mode: MaskMode, text: &str) -> PanelView {
        let shown = ask(setup, mode);
        answer(setup, &shown, mask(text)).unwrap();
        let Event::PanelChanged { view, .. } =
            next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }))
        else {
            unreachable!("only the left panel is awaited")
        };
        view
    }

    /// The events up to the barrier's, the barrier's included, without the menu bar's.
    pub(crate) fn until_the_barrier(setup: &Setup) -> Vec<Event> {
        setup.engine.activate_panel(PanelId::Right).unwrap();
        let seen = events_until(&setup.events, |event| matches!(event, Event::ActivePanelChanged { .. }));
        seen.into_iter().filter(|event| !matches!(event, Event::MenuChanged { .. })).collect()
    }

    pub(crate) fn field_value(shown: &QuestionView) -> String {
        let FieldViewKind::Text { value, .. } = &shown.fields[0].kind else { unreachable!("the mask is a text") };
        value.clone()
    }

    fn text(key: &str) -> Text {
        Text::new(TextKey::new(key).unwrap())
    }

    /// The `Asking` module's form with one required field `name`.
    pub(crate) fn name_form() -> Question {
        let kind = FieldKind::Text {
            value: String::new(),
            placeholder: None,
            select: Selection::End,
            rule: TextRule::Required,
            suggestions: Vec::new(),
        };
        let name = Field { id: FieldId::new("name").unwrap(), label: text("ask.form.name"), hint: None, kind };
        form_question(text("ask.form.title"), None, vec![name], text("ask.form.confirm")).unwrap()
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_failed_save_keeps_the_mask_for_the_next_question() {
        let setup = listed_with(MemoryRecent::failing(StoreError::Broken));
        select(&setup, MaskMode::Add, "*.jpg");
        assert_eq!(setup.recent.saves(), Vec::<RecentLists>::new());
        assert_eq!(suggestions(&ask(&setup, MaskMode::Add)), ["*.jpg"]);
    }

    #[test]
    fn a_mask_answered_after_the_panel_moved_is_not_remembered() {
        let setup = listed(Vec::new());
        let shown = ask(&setup, MaskMode::Add);
        setup.engine.open_entry(PanelId::Left, row(&setup, "docs").id).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.listing == ListingState::Ready && view.folder.segments.last().is_some_and(|name| name == "docs"))
        });
        answer(&setup, &shown, mask("*.jpg")).unwrap();
        until_the_barrier(&setup);
        assert_eq!(setup.recent.saves(), Vec::<RecentLists>::new());
        assert_eq!(suggestions(&ask(&setup, MaskMode::Add)), Vec::<String>::new());
    }

    #[test]
    fn cancel_remembers_nothing() {
        let setup = listed(Vec::new());
        let shown = ask(&setup, MaskMode::Add);
        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, mask("*.jpg")).unwrap();
        until_the_barrier(&setup);
        assert_eq!(setup.recent.saves(), Vec::<RecentLists>::new());
        assert_eq!(suggestions(&ask(&setup, MaskMode::Add)), Vec::<String>::new());
    }

    #[test]
    fn an_invalid_mask_is_refused_under_the_field_and_selects_nothing() {
        let setup = listed(Vec::new());
        let shown = ask(&setup, MaskMode::Add);
        let refused = answer(&setup, &shown, mask("*|a|b")).unwrap_err();
        let CommandError::InvalidFields { problems } = refused else { unreachable!("{refused:?}") };
        assert_eq!(problems.iter().map(|problem| problem.field.as_str()).collect::<Vec<_>>(), [MASK_FIELD]);
        assert_eq!(setup.engine.snapshot().unwrap().question.map(|question| question.id), Some(shown.id));

        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        assert_eq!(
            until_the_barrier(&setup),
            [Event::QuestionClosed { question: shown.id }, Event::ActivePanelChanged { panel: PanelId::Right }]
        );
        assert_eq!(left(&setup).selected, 0);
    }

    #[test]
    fn cancel_selects_nothing() {
        let setup = listed(Vec::new());
        let shown = ask(&setup, MaskMode::Add);
        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        assert_eq!(
            until_the_barrier(&setup),
            [Event::QuestionClosed { question: shown.id }, Event::ActivePanelChanged { panel: PanelId::Right }]
        );
        assert_eq!(left(&setup).selected, 0);
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }

    #[test]
    fn a_mask_answered_after_the_panel_moved_changes_nothing() {
        let setup = listed(Vec::new());
        let shown = ask(&setup, MaskMode::Add);
        setup.engine.open_entry(PanelId::Left, row(&setup, "docs").id).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.listing == ListingState::Ready && view.folder.segments.last().is_some_and(|name| name == "docs"))
        });

        answer(&setup, &shown, mask("*")).unwrap();
        assert_eq!(
            until_the_barrier(&setup),
            [Event::QuestionClosed { question: shown.id }, Event::ActivePanelChanged { panel: PanelId::Right }]
        );
        let docs = left(&setup);
        assert_eq!(docs.folder.segments.last().map(String::as_str), Some("docs"));
        assert_eq!(docs.selected, 0);
    }

    #[test]
    fn shutdown_drops_a_waiting_mask_question() {
        let setup = listed(Vec::new());
        let shown = ask(&setup, MaskMode::Add);
        setup.engine.shutdown();
        assert_eq!(answer(&setup, &shown, mask("*")), Err(CommandError::UnknownQuestion { question: shown.id }));
        assert_eq!(left(&setup).selected, 0);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_question_suggests_the_masks_loaded_at_the_start() {
        let setup = listed_with(MemoryRecent::with(lists(&["*.md", "*.jpg"])));
        assert_eq!(suggestions(&ask(&setup, MaskMode::Add)), ["*.md", "*.jpg"]);
    }

    #[test]
    fn an_applied_mask_is_saved_newest_first() {
        let setup = listed_with(MemoryRecent::with(lists(&["*.md"])));
        select(&setup, MaskMode::Add, "*.jpg");
        select(&setup, MaskMode::Remove, " *.md ");
        assert_eq!(setup.recent.saves(), [lists(&["*.jpg", "*.md"]), lists(&["*.md", "*.jpg"])]);
        assert_eq!(suggestions(&ask(&setup, MaskMode::Add)), ["*.md", "*.jpg"]);
    }

    #[test]
    fn the_folders_box_selects_folders_too() {
        let setup = listed(Vec::new());
        let shown = ask(&setup, MaskMode::Add);
        answer(&setup, &shown, with_folders("*")).unwrap();
        let view = next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }));
        let Event::PanelChanged { view, .. } = view else { unreachable!("only the left panel is awaited") };
        assert_eq!(selected_names(&view), ["docs", "a.jpg", "b.jpg", "c.txt"]);
    }

    #[test]
    fn asks_with_the_cursor_files_extension() {
        let setup = listed(Vec::new());
        cursor_on(&setup, "a.jpg");
        let shown = ask(&setup, MaskMode::Add);
        assert_eq!(field_value(&shown), "*.jpg");
        assert_eq!(shown.title, core_text(QUESTION_SELECT_BY_MASK_TITLE));
        assert_eq!(shown.fields[0].id.as_str(), MASK_FIELD);
    }

    #[test]
    fn asks_txt_when_the_cursor_is_on_a_folder() {
        let setup = listed(Vec::new());
        cursor_on(&setup, "docs");
        assert_eq!(field_value(&ask(&setup, MaskMode::Add)), "*.txt");
    }

    #[test]
    fn the_answer_selects_and_publishes_the_panel_before_it_returns() {
        let setup = listed(Vec::new());
        cursor_on(&setup, "a.jpg");
        let shown = ask(&setup, MaskMode::Add);
        answer(&setup, &shown, Vec::new()).unwrap();

        let seen = until_the_barrier(&setup);
        assert_eq!(seen.len(), 3, "{seen:?}");
        assert_eq!(seen[0], Event::QuestionClosed { question: shown.id });
        let Event::PanelChanged { panel: PanelId::Left, view } = &seen[1] else { unreachable!("{seen:?}") };
        assert_eq!(view.selected, 2);
        assert_eq!(selected_names(view), ["a.jpg", "b.jpg"]);
        assert_eq!(
            view.status,
            core_text(PANEL_MASK_MATCHED)
                .with("count", TextArg::Count(2))
                .with("mask", TextArg::Text("*.jpg".to_owned()))
                .with("selected", TextArg::Count(2))
        );
        assert_eq!(seen[2], Event::ActivePanelChanged { panel: PanelId::Right });
    }

    #[test]
    fn remove_unselects_the_matches() {
        let setup = listed(Vec::new());
        let all = select(&setup, MaskMode::Add, "*");
        assert_eq!(all.selected, 3);
        assert_eq!(selected_names(&all), ["a.jpg", "b.jpg", "c.txt"]);
        assert!(all.rows.entries.iter().any(|entry| entry.kind == EntryKind::Folder && !entry.selected));

        let left = select(&setup, MaskMode::Remove, "*.jpg");
        assert_eq!(left.selected, 1);
        assert_eq!(selected_names(&left), ["c.txt"]);
    }

    #[test]
    fn a_mask_question_waits_behind_a_shown_question() {
        let (module, _reports) = Asking::new(vec![name_form()]);
        let setup = listed(vec![Box::new(module)]);
        setup.engine.run_action(&Asking::action(), PanelId::Left).unwrap();
        let form = next_asked(&setup);

        setup.engine.select_by_mask(PanelId::Left, MaskMode::Add).unwrap();
        assert_no_event_before_the_barrier(&setup);

        let name = FieldAnswer { field: FieldId::new("name").unwrap(), value: FieldValue::Text("x".to_owned()) };
        answer(&setup, &form, vec![name]).unwrap();
        let seen = events_until(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));
        assert!(matches!(seen.first(), Some(Event::QuestionClosed { question }) if *question == form.id), "{seen:?}");
        let Some(Event::QuestionAsked { question }) = seen.last() else { unreachable!("the mask is asked") };
        assert_eq!(question.title, core_text(QUESTION_SELECT_BY_MASK_TITLE));
    }
}
