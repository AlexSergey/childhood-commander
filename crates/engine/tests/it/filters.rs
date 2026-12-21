//! The panels' filters through the engine's public API: "Show hidden files" (the command, the settings screen and
//! the start), the quick filter and the mask filter.

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_denying, engine_with_recent, engine_with_source_and_settings,
    events_until, next_event, root, wait_both_ready,
};
use commander_core::{
    AnswerKey, CommandError, Event, FieldAnswer, FieldId, FieldValue, FieldViewKind, FilterRequest, FilterView,
    KeyCommand, ListingState, MASK_FIELD, MenuItem, PanelId, PanelView, QUESTION_FILTER_BY_MASK_TITLE, QuestionView,
    RecentLists, SHOW_HIDDEN_SETTING, SettingUpdate, SettingValue, SortDirection, SortKey, StoreError, StoredSettings,
    core_text,
};
use commander_testing::{FakeFolderSource, MemoryRecent, MemorySettingsStore, Node};

/// `.git` (a dot name), `Icon` (marked hidden by the system), `a.txt` and `b.md`, in the home folder.
const TREE: &[Node<'_>] = &[
    Node::File("home/.git/config", 1),
    Node::File("home/Icon", 1),
    Node::File("home/a.txt", 2),
    Node::File("home/b.md", 3),
];

const EVERY_ROW: [&str; 5] = ["..", ".git", "a.txt", "b.md", "Icon"];
const NOT_HIDDEN: [&str; 3] = ["..", "a.txt", "b.md"];

/// An engine on `TREE` over `store`, both panels listed.
fn listed_with(store: MemorySettingsStore) -> Setup {
    let source = FakeFolderSource::new(&root(), TREE).unwrap().with_hidden(&["home/Icon"]);
    let setup = engine_with_source_and_settings(source, store);
    wait_both_ready(&setup);
    setup
}

fn listed() -> Setup {
    listed_with(MemorySettingsStore::new())
}

fn hidden_off() -> MemorySettingsStore {
    let values = [(SHOW_HIDDEN_SETTING.to_owned(), SettingValue::Toggle(false))];
    MemorySettingsStore::with(StoredSettings { values: values.into() })
}

fn names(view: &PanelView) -> Vec<&str> {
    view.rows.entries.iter().map(|entry| entry.name.as_str()).collect()
}

fn view_of(setup: &Setup, panel: PanelId) -> PanelView {
    let shown = setup.engine.snapshot().unwrap();
    if panel == PanelId::Left { shown.left } else { shown.right }
}

fn saved(setup: &Setup) -> Vec<Option<SettingValue>> {
    setup.store.saved().iter().map(|saved| saved.values.get(SHOW_HIDDEN_SETTING).cloned()).collect()
}

/// The question's close and then the barrier's event, and nothing else (the menu bar's left out).
fn assert_no_event_before_the_barrier_but_the_close(setup: &Setup, shown: &QuestionView) {
    setup.engine.activate_panel(PanelId::Right).unwrap();
    let mut seen = events_until(&setup.events, |event| matches!(event, Event::ActivePanelChanged { .. }));
    seen.retain(|event| !matches!(event, Event::MenuChanged { .. }));
    assert_eq!(
        seen,
        [Event::QuestionClosed { question: shown.id }, Event::ActivePanelChanged { panel: PanelId::Right }]
    );
}

/// The events up to the right panel's, the menu bar's left out.
fn until_the_right_panel(setup: &Setup) -> Vec<Event> {
    let mut seen =
        events_until(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Right, .. }));
    seen.retain(|event| !matches!(event, Event::MenuChanged { .. }));
    seen
}

/// The home folder of the filter tests: the folders `docs` (two files), `locked` (its listing denied where asked) and
/// `src`, and the files `a.txt`, `b.md` and `report.md`.
const NAV: &[Node<'_>] = &[
    Node::File("home/docs/readme.md", 1),
    Node::File("home/docs/report.txt", 1),
    Node::Folder("home/locked"),
    Node::File("home/src/main.rs", 1),
    Node::File("home/a.txt", 2),
    Node::File("home/b.md", 3),
    Node::File("home/report.md", 4),
];

const HOME_ROWS: [&str; 7] = ["..", "docs", "locked", "src", "a.txt", "b.md", "report.md"];

/// An engine on `NAV` whose `locked` folder cannot be listed, both panels listed at `home`.
fn nav() -> Setup {
    let setup = engine_denying(NAV, &["home/locked"]);
    wait_both_ready(&setup);
    setup
}

/// An engine on `NAV` over `recent`, both panels listed at `home`.
fn nav_with(recent: MemoryRecent) -> Setup {
    let setup = engine_with_recent(NAV, recent);
    wait_both_ready(&setup);
    setup
}

fn left_view(setup: &Setup) -> PanelView {
    view_of(setup, PanelId::Left)
}

/// The left panel as the next `PanelChanged` of it says.
fn next_left(setup: &Setup) -> PanelView {
    let Event::PanelChanged { view, .. } =
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }))
    else {
        unreachable!("only the left panel is awaited")
    };
    view
}

/// The left panel once it is ready in the folder named `name`.
fn ready_in(setup: &Setup, name: &str) -> PanelView {
    let Event::PanelChanged { view, .. } = next_event(&setup.events, |event| {
        matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
            if view.listing == ListingState::Ready && view.folder.segments.last().is_some_and(|last| last == name))
    }) else {
        unreachable!("only the left panel is awaited")
    };
    view
}

/// Applies `request` to the left panel and returns the panel it publishes.
fn filter(setup: &Setup, request: FilterRequest) -> PanelView {
    setup.engine.filter(PanelId::Left, request).unwrap();
    next_left(setup)
}

fn quick(text: &str) -> FilterRequest {
    FilterRequest::Quick { text: text.to_owned() }
}

/// Opens the left panel's folder `name` and returns it once listed.
fn open(setup: &Setup, name: &str) -> PanelView {
    let entry = left_view(setup).rows.entries.into_iter().find(|entry| entry.name == name).unwrap().id;
    setup.engine.open_entry(PanelId::Left, entry).unwrap();
    ready_in(setup, name)
}

/// Asks the left panel's mask filter and returns the dialog as shown.
fn ask_mask(setup: &Setup) -> QuestionView {
    setup.engine.filter_by_mask(PanelId::Left).unwrap();
    let Event::QuestionAsked { question } =
        next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }))
    else {
        unreachable!("only asked questions are awaited")
    };
    *question
}

fn mask(text: &str) -> Vec<FieldAnswer> {
    vec![FieldAnswer { field: FieldId::new(MASK_FIELD).unwrap(), value: FieldValue::Text(text.to_owned()) }]
}

/// Asks the mask filter, answers `text` and returns the left panel it publishes.
fn filter_by(setup: &Setup, text: &str) -> PanelView {
    let shown = ask_mask(setup);
    setup.engine.answer_question(shown.id, AnswerKey::Confirm, false, mask(text)).unwrap();
    next_left(setup)
}

fn suggestions(shown: &QuestionView) -> Vec<String> {
    let FieldViewKind::Text { suggestions, .. } = &shown.fields[0].kind else { unreachable!("the mask is a text") };
    suggestions.clone()
}

mod negative {
    use super::*;

    #[test]
    fn a_cancelled_mask_dialog_changes_nothing() {
        let setup = nav_with(MemoryRecent::new());
        let before = left_view(&setup);
        let shown = ask_mask(&setup);
        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, mask("*.md")).unwrap();
        assert_no_event_before_the_barrier_but_the_close(&setup, &shown);
        assert_eq!(left_view(&setup), before);
        assert_eq!(setup.recent.saves(), Vec::<RecentLists>::new());
    }

    #[test]
    fn a_mask_that_does_not_parse_stays_in_its_dialog() {
        let setup = nav_with(MemoryRecent::new());
        let shown = ask_mask(&setup);
        let refused = setup.engine.answer_question(shown.id, AnswerKey::Confirm, false, mask("*|a|b")).unwrap_err();
        let CommandError::InvalidFields { problems } = refused else { unreachable!("{refused:?}") };
        let problems: Vec<(&str, &str)> =
            problems.iter().map(|problem| (problem.field.as_str(), problem.text.key().as_str())).collect();
        assert_eq!(problems, [(MASK_FIELD, "core.field.problem.pattern.two-bars")]);
        assert_eq!(setup.engine.snapshot().unwrap().question.map(|question| question.id), Some(shown.id));
        assert_eq!(left_view(&setup).filter, FilterView::default());
    }

    #[test]
    fn a_filter_after_shutdown_changes_nothing() {
        let setup = nav();
        setup.engine.shutdown();
        assert_eq!(setup.engine.filter(PanelId::Left, quick("a")), Ok(()));
        assert_eq!(setup.engine.filter_by_mask(PanelId::Left), Ok(()));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(left_view(&setup).filter, FilterView::default());
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }

    #[test]
    fn an_empty_quick_text_clears_it() {
        let setup = nav();
        let typed = filter(&setup, quick("rep"));
        assert_eq!((names(&typed), typed.filter.quick.as_deref()), (vec!["..", "report.md"], Some("rep")));
        let cleared = filter(&setup, quick(""));
        assert_eq!((names(&cleared), cleared.filter.clone()), (HOME_ROWS.to_vec(), FilterView::default()));
    }

    #[test]
    fn a_notice_is_kept_while_the_quick_text_shows_the_same_rows() {
        let setup = nav();
        filter(&setup, quick("o"));
        let docs = left_view(&setup).rows.entries.into_iter().find(|entry| entry.name == "docs").unwrap().id;
        setup.engine.load_selection(PanelId::Left, docs).unwrap();
        let said = next_left(&setup);
        assert_eq!(said.status.key().as_str(), "core.panel.list.not-a-file");
        let same_rows = filter(&setup, quick("O"));
        assert_eq!((names(&same_rows), &same_rows.status), (names(&said), &said.status));
        let fewer = filter(&setup, quick("rep"));
        assert_eq!(fewer.status.key().as_str(), "core.panel.summary.filtered");
    }

    #[test]
    fn toggle_hidden_refuses_a_read_only_settings_file() {
        let setup = listed_with(MemorySettingsStore::failing_load(StoreError::NewerVersion { found: 9 }));
        assert_eq!(setup.engine.toggle_hidden(), Err(CommandError::SettingsReadOnly));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.store.saved(), []);
        for panel in [PanelId::Left, PanelId::Right] {
            assert_eq!(names(&view_of(&setup, panel)), EVERY_ROW);
        }
    }

    #[test]
    fn a_quick_search_that_finds_nothing_sends_no_event() {
        let setup = nav();
        assert_eq!(setup.engine.quick_search(PanelId::Left, "zzz".to_owned()), Ok(false));
        assert_eq!(setup.engine.quick_search(PanelId::Left, String::new()), Ok(false));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_quick_search_that_keeps_the_cursor_sends_no_event() {
        let setup = nav();
        assert_eq!(setup.engine.quick_search(PanelId::Left, "r".to_owned()), Ok(true));
        next_left(&setup);
        assert_eq!(setup.engine.quick_search(PanelId::Left, "re".to_owned()), Ok(true));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn after_shutdown_hidden_is_not_turned_over() {
        let setup = listed();
        setup.engine.shutdown();
        assert_eq!(setup.engine.toggle_hidden(), Ok(()));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.store.saved(), []);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_quick_search_publishes_the_panel_with_its_cursor() {
        let setup = nav();
        assert_eq!(setup.engine.quick_search(PanelId::Left, "REP".to_owned()), Ok(true));
        let moved = next_left(&setup);
        assert_eq!(names(&moved), HOME_ROWS);
        let at = moved.cursor.unwrap();
        assert_eq!((at.index, moved.rows.entries[at.index as usize].name.as_str()), (6, "report.md"));
        assert_eq!(setup.engine.quick_search(PanelId::Left, "ocs".to_owned()), Ok(true));
        assert_eq!(next_left(&setup).cursor.map(|at| at.index), Some(1));
    }

    #[test]
    fn the_quick_filter_clears_when_the_panel_leaves() {
        let setup = nav();
        let typed = filter(&setup, quick("o"));
        assert_eq!(names(&typed), ["..", "docs", "locked", "report.md"]);
        assert_eq!(typed.filter.left_out, 3);

        let docs = open(&setup, "docs");
        assert_eq!((names(&docs), docs.filter.quick.clone()), (vec!["..", "readme.md", "report.txt"], None));

        filter(&setup, quick("read"));
        setup.engine.open_parent(PanelId::Left).unwrap();
        let home = ready_in(&setup, "home");
        assert_eq!((names(&home), home.filter.quick.clone()), (HOME_ROWS.to_vec(), None));

        filter(&setup, quick("o"));
        let locked = left_view(&setup).rows.entries.into_iter().find(|entry| entry.name == "locked").unwrap().id;
        setup.engine.open_entry(PanelId::Left, locked).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::OpenFailed { panel: PanelId::Left, .. }));
        let kept = left_view(&setup);
        assert_eq!(
            (names(&kept), kept.filter.quick.as_deref()),
            (vec!["..", "docs", "locked", "report.md"], Some("o"))
        );

        let zone = kept.zone;
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        let again = ready_in(&setup, "home");
        assert_eq!(
            (names(&again), again.filter.quick.as_deref()),
            (vec!["..", "docs", "locked", "report.md"], Some("o"))
        );
    }

    #[test]
    fn the_mask_filter_stays_across_folders() {
        let setup = nav_with(MemoryRecent::new());
        let home = filter_by(&setup, "*.md");
        assert_eq!(names(&home), ["..", "docs", "locked", "src", "b.md", "report.md"]);
        assert_eq!(home.filter.mask.as_deref(), Some("*.md"));
        let docs = open(&setup, "docs");
        assert_eq!((names(&docs), docs.filter.mask.as_deref()), (vec!["..", "readme.md"], Some("*.md")));
        assert_eq!(docs.filter.left_out, 1);
        setup.engine.open_parent(PanelId::Left).unwrap();
        let back = ready_in(&setup, "home");
        assert_eq!(back.filter.mask.as_deref(), Some("*.md"));
        let cleared = filter(&setup, FilterRequest::ClearMask);
        assert_eq!((names(&cleared), cleared.filter.clone()), (HOME_ROWS.to_vec(), FilterView::default()));
    }

    #[test]
    fn a_folder_stays_shown_under_a_mask() {
        let setup = nav_with(MemoryRecent::new());
        let view = filter_by(&setup, "*.zzz");
        assert_eq!(names(&view), ["..", "docs", "locked", "src"]);
        assert_eq!(view.filter.left_out, 3);
    }

    #[test]
    fn the_mask_is_remembered_in_recent() {
        let setup = nav_with(MemoryRecent::with(RecentLists { masks: vec!["*.jpg".to_owned()] }));
        let shown = ask_mask(&setup);
        assert_eq!(shown.title, core_text(QUESTION_FILTER_BY_MASK_TITLE));
        assert_eq!(suggestions(&shown), ["*.jpg"]);
        setup.engine.answer_question(shown.id, AnswerKey::Confirm, false, mask(" *.md ")).unwrap();
        let view = next_left(&setup);
        assert_eq!(view.filter.mask.as_deref(), Some("*.md"));
        assert_eq!(setup.recent.saves(), [RecentLists { masks: vec!["*.md".to_owned(), "*.jpg".to_owned()] }]);
        assert_eq!(suggestions(&ask_mask(&setup)), ["*.md", "*.jpg"]);
    }

    #[test]
    fn the_mask_dialog_proposes_the_mask_shown() {
        let setup = nav_with(MemoryRecent::new());
        filter_by(&setup, "*.md");
        let FieldViewKind::Text { value, .. } = &ask_mask(&setup).fields[0].kind else { unreachable!("a text") };
        assert_eq!(value, "*.md");
    }

    #[test]
    fn clear_filters_shows_every_row_and_keeps_hidden_off() {
        let setup = listed_with(hidden_off());
        filter(&setup, quick("a"));
        let both = filter_by(&setup, "*.txt");
        assert_eq!(names(&both), ["..", "a.txt"]);
        let cleared = filter(&setup, FilterRequest::ClearAll);
        assert_eq!(names(&cleared), NOT_HIDDEN);
        assert_eq!(cleared.filter, FilterView { quick: None, mask: None, left_out: 2 });
        assert_eq!(saved(&setup), Vec::<Option<SettingValue>>::new());
    }

    #[test]
    fn a_sort_keeps_the_filter() {
        let setup = nav();
        filter(&setup, quick("o"));
        setup.engine.sort_by(PanelId::Left, SortKey::Name).unwrap();
        let Event::PanelChanged { view: sorted, .. } = next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.sort.direction == SortDirection::Descending && view.listing == ListingState::Ready)
        }) else {
            unreachable!("the left panel")
        };
        assert_eq!(names(&sorted), ["..", "locked", "docs", "report.md"]);
        assert_eq!(sorted.filter.quick.as_deref(), Some("o"));
    }

    #[test]
    fn turning_hidden_off_leaves_dot_and_flagged_entries_out() {
        let setup = listed();
        for (on, expected) in [(false, NOT_HIDDEN.to_vec()), (true, EVERY_ROW.to_vec())] {
            setup.engine.toggle_hidden().unwrap();
            let seen = until_the_right_panel(&setup);
            let (left, right) = (view_of(&setup, PanelId::Left), view_of(&setup, PanelId::Right));
            assert_eq!((names(&left), names(&right)), (expected.clone(), expected));
            assert_eq!(left.filter.left_out, if on { 0 } else { 2 });
            let value = SettingValue::Toggle(on);
            assert_eq!(saved(&setup).last(), Some(&Some(value.clone())));
            assert_eq!(
                seen,
                [
                    Event::SettingChanged { key: SHOW_HIDDEN_SETTING.to_owned(), value },
                    Event::PanelChanged { panel: PanelId::Left, view: left },
                    Event::PanelChanged { panel: PanelId::Right, view: right },
                ]
            );
        }
    }

    #[test]
    fn the_setting_from_the_settings_screen_filters_too() {
        let setup = listed();
        let update = SettingUpdate { key: SHOW_HIDDEN_SETTING.to_owned(), value: SettingValue::Toggle(false) };
        setup.engine.update_setting(update).unwrap();
        until_the_right_panel(&setup);
        for panel in [PanelId::Left, PanelId::Right] {
            assert_eq!(names(&view_of(&setup, panel)), NOT_HIDDEN);
        }
    }

    #[test]
    fn turning_hidden_over_sends_the_menu_with_its_check() {
        let setup = listed();
        for checked in [false, true] {
            setup.engine.toggle_hidden().unwrap();
            let Event::MenuChanged { menu } =
                next_event(&setup.events, |event| matches!(event, Event::MenuChanged { .. }))
            else {
                unreachable!("a menu is awaited")
            };
            let item = menu.menus.iter().flat_map(|menu| &menu.items).find_map(|item| match item {
                MenuItem::Command { command: KeyCommand::ToggleHidden, checked, .. } => Some(*checked),
                _ => None,
            });
            assert_eq!(item, Some(Some(checked)));
        }
    }

    #[test]
    fn the_start_reads_the_setting() {
        let setup = listed_with(hidden_off());
        for panel in [PanelId::Left, PanelId::Right] {
            let view = view_of(&setup, panel);
            assert_eq!((names(&view), view.filter.left_out), (NOT_HIDDEN.to_vec(), 2));
        }
        assert_eq!(setup.store.saved(), []);
    }
}
