//! The compare form through the engine's public API: asked by the engine itself, answered under its lock.

use crate::support::{Setup, engine_on, events_until, next_event, wait_both_ready};
use commander_core::{
    AnswerKey, COMPARE_DIFFER_FIELD, CommandError, Event, FieldAnswer, FieldId, FieldValue, FieldViewKind,
    FilterRequest, ListingState, PANEL_COMPARED, PANEL_COMPARED_NONE, PanelId, PanelView, QUESTION_COMPARE_TITLE,
    QuestionView, SelectRequest, TextArg, core_text,
};
use commander_testing::Node;
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/left/common-01.txt", 1),
        Node::File("home/left/common-02.txt", 1),
        Node::File("home/left/common-03.txt", 1),
        Node::File("home/left/common-04.txt", 1),
        Node::File("home/left/common-05.txt", 1),
        Node::File("home/left/common-06.txt", 1),
        Node::File("home/left/common-07.txt", 1),
        Node::File("home/left/common-08.txt", 1),
        Node::File("home/left/common-09.txt", 1),
        Node::File("home/left/common-10.txt", 1),
        Node::File("home/right/common-01.txt", 1),
        Node::File("home/right/common-02.txt", 1),
        Node::File("home/right/common-03.txt", 1),
        Node::File("home/right/common-04.txt", 1),
        Node::File("home/right/common-05.txt", 1),
        Node::File("home/right/common-06.txt", 1),
        Node::File("home/right/common-07.txt", 1),
        Node::File("home/right/common-08.txt", 1),
        Node::File("home/right/common-09.txt", 1),
        Node::File("home/right/common-10.txt", 1),
        Node::File("home/right/only-right.txt", 1),
    ];

    /// Opens `folder` of `home` in `panel` and waits for the panel to list it.
    fn open_in(setup: &Setup, panel: PanelId, folder: &str) {
        let shown = setup.engine.snapshot().unwrap();
        let view = if panel == PanelId::Left { shown.left } else { shown.right };
        let entry = view.rows.entries.iter().find(|entry| entry.name == folder).unwrap().id;
        setup.engine.open_entry(panel, entry).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: changed, view }
                if *changed == panel && view.listing == ListingState::Ready
                    && view.folder.segments.last().is_some_and(|name| name == folder))
        });
    }

    /// An engine on `TREE` with the left panel on `left` and the right panel on `right`, both listed.
    pub(crate) fn compared() -> Setup {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        open_in(&setup, PanelId::Left, "left");
        open_in(&setup, PanelId::Right, "right");
        setup
    }

    /// An engine with both panels on `left`.
    pub(crate) fn alike() -> Setup {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        open_in(&setup, PanelId::Left, "left");
        open_in(&setup, PanelId::Right, "left");
        setup
    }

    pub(crate) fn panel(setup: &Setup, which: PanelId) -> PanelView {
        let shown = setup.engine.snapshot().unwrap();
        if which == PanelId::Left { shown.left } else { shown.right }
    }

    pub(crate) fn next_asked(setup: &Setup) -> QuestionView {
        let Event::QuestionAsked { question } =
            next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }))
        else {
            unreachable!("only asked questions are awaited")
        };
        *question
    }

    /// Asks the compare form and returns it as shown.
    pub(crate) fn ask(setup: &Setup) -> QuestionView {
        setup.engine.compare_panels().unwrap();
        next_asked(setup)
    }

    pub(crate) fn differ(shown: &QuestionView) -> String {
        let FieldViewKind::Choice { selected, .. } = &shown.fields[0].kind else { unreachable!("differ is a choice") };
        selected.clone()
    }

    pub(crate) fn confirm(setup: &Setup, shown: &QuestionView, values: Vec<FieldAnswer>) -> Result<(), CommandError> {
        setup.engine.answer_question(shown.id, AnswerKey::Confirm, false, values)
    }

    /// The events up to the barrier's, the barrier's included, without the menu bar's.
    pub(crate) fn until_the_barrier(setup: &Setup) -> Vec<Event> {
        setup.engine.activate_panel(PanelId::Right).unwrap();
        let seen = events_until(&setup.events, |event| matches!(event, Event::ActivePanelChanged { .. }));
        seen.into_iter().filter(|event| !matches!(event, Event::MenuChanged { .. })).collect()
    }

    pub(crate) fn selected_names(view: &PanelView) -> Vec<String> {
        view.rows.entries.iter().filter(|entry| entry.selected).map(|entry| entry.name.clone()).collect()
    }
}

mod negative {
    use super::*;

    #[test]
    fn cancel_selects_nothing() {
        let setup = compared();
        let shown = ask(&setup);
        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        assert_eq!(
            until_the_barrier(&setup),
            [Event::QuestionClosed { question: shown.id }, Event::ActivePanelChanged { panel: PanelId::Right }]
        );
        assert_eq!(panel(&setup, PanelId::Right).selected, 0);
    }

    #[test]
    fn an_answer_after_a_panel_moved_selects_nothing() {
        let setup = compared();
        let shown = ask(&setup);
        setup.engine.open_parent(PanelId::Left).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.listing == ListingState::Ready && view.folder.segments.last().is_some_and(|name| name == "home"))
        });

        confirm(&setup, &shown, Vec::new()).unwrap();
        assert_eq!(
            until_the_barrier(&setup),
            [Event::QuestionClosed { question: shown.id }, Event::ActivePanelChanged { panel: PanelId::Right }]
        );
        assert_eq!(panel(&setup, PanelId::Left).selected, 0);
        assert_eq!(panel(&setup, PanelId::Right).selected, 0);
    }

    #[test]
    fn a_file_the_other_panels_filter_hides_is_not_missing_there() {
        let setup = compared();
        // Only `only-right.txt` is shown on the right, its ten common files are not.
        setup.engine.filter(PanelId::Right, FilterRequest::Quick { text: "only".to_owned() }).unwrap();

        confirm(&setup, &ask(&setup), Vec::new()).unwrap();

        let (left, right) = (panel(&setup, PanelId::Left), panel(&setup, PanelId::Right));
        assert_eq!((left.selected, left.status), (0, core_text(PANEL_COMPARED_NONE)));
        assert_eq!(selected_names(&right), ["only-right.txt"]);
    }

    #[test]
    fn a_file_its_own_panels_filter_hides_is_neither_selected_nor_counted() {
        let setup = compared();
        setup.engine.filter(PanelId::Right, FilterRequest::Quick { text: "common".to_owned() }).unwrap();

        confirm(&setup, &ask(&setup), Vec::new()).unwrap();
        setup.engine.filter(PanelId::Right, FilterRequest::ClearQuick).unwrap();

        let right = panel(&setup, PanelId::Right);
        assert_eq!((right.selected, selected_names(&right)), (0, Vec::new()));
        let left = panel(&setup, PanelId::Left);
        assert_eq!(left.status, core_text(PANEL_COMPARED_NONE));
    }

    #[test]
    fn nothing_differs_says_so_in_both_panels() {
        let setup = alike();
        let shown = ask(&setup);
        confirm(&setup, &shown, Vec::new()).unwrap();
        let seen = until_the_barrier(&setup);
        assert_eq!(seen.len(), 4, "{seen:?}");
        for which in [PanelId::Left, PanelId::Right] {
            let view = panel(&setup, which);
            assert_eq!(view.selected, 0);
            assert_eq!(view.status, core_text(PANEL_COMPARED_NONE));
        }
    }

    #[test]
    fn shutdown_drops_a_waiting_compare_question() {
        let setup = compared();
        let shown = ask(&setup);
        setup.engine.shutdown();
        assert_eq!(confirm(&setup, &shown, Vec::new()), Err(CommandError::UnknownQuestion { question: shown.id }));
        assert_eq!(panel(&setup, PanelId::Right).selected, 0);
    }
}

mod positive {
    use super::*;

    #[test]
    fn asks_the_compare_form_with_the_default_options() {
        let setup = compared();
        let shown = ask(&setup);
        assert_eq!(shown.title, core_text(QUESTION_COMPARE_TITLE));
        assert_eq!(differ(&shown), "newer");
    }

    #[test]
    fn the_eleventh_file_only_in_the_right_panel_is_selected_alone() {
        let setup = compared();
        let shown = ask(&setup);
        confirm(&setup, &shown, Vec::new()).unwrap();
        let seen = until_the_barrier(&setup);
        assert_eq!(seen.len(), 4, "{seen:?}");
        assert_eq!(seen[0], Event::QuestionClosed { question: shown.id });
        let Event::PanelChanged { panel: PanelId::Left, view: left } = &seen[1] else { unreachable!("{seen:?}") };
        let Event::PanelChanged { panel: PanelId::Right, view: right } = &seen[2] else { unreachable!("{seen:?}") };
        assert_eq!(left.selected, 0);
        assert_eq!(left.status, core_text(PANEL_COMPARED_NONE));
        assert_eq!(right.selected, 1);
        assert_eq!(selected_names(right), ["only-right.txt"]);
        assert_eq!(right.status, core_text(PANEL_COMPARED).with("count", TextArg::Count(1)));
    }

    #[test]
    fn the_compare_replaces_both_selections() {
        let setup = compared();
        let first =
            panel(&setup, PanelId::Left).rows.entries.iter().find(|entry| entry.name == "common-01.txt").unwrap().id;
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: first }).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }));
        assert_eq!(panel(&setup, PanelId::Left).selected, 1);

        let shown = ask(&setup);
        confirm(&setup, &shown, Vec::new()).unwrap();
        until_the_barrier(&setup);
        assert_eq!(panel(&setup, PanelId::Left).selected, 0);
        assert_eq!(selected_names(&panel(&setup, PanelId::Right)), ["only-right.txt"]);
    }

    #[test]
    fn the_options_answered_after_a_panel_moved_are_kept() {
        let setup = compared();
        let shown = ask(&setup);
        setup.engine.open_parent(PanelId::Left).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.listing == ListingState::Ready && view.folder.segments.last().is_some_and(|name| name == "home"))
        });
        let size = FieldAnswer {
            field: FieldId::new(COMPARE_DIFFER_FIELD).unwrap(),
            value: FieldValue::Choice("size".to_owned()),
        };
        confirm(&setup, &shown, vec![size]).unwrap();
        until_the_barrier(&setup);
        assert_eq!(differ(&ask(&setup)), "size");
    }

    #[test]
    fn the_options_answered_are_kept_for_the_next_compare() {
        let setup = compared();
        let shown = ask(&setup);
        let size = FieldAnswer {
            field: FieldId::new(COMPARE_DIFFER_FIELD).unwrap(),
            value: FieldValue::Choice("size".to_owned()),
        };
        confirm(&setup, &shown, vec![size]).unwrap();
        until_the_barrier(&setup);
        assert_eq!(differ(&ask(&setup)), "size");
    }
}
