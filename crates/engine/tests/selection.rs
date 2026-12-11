//! The selection through the engine's public API: every request is applied under the lock and published before the
//! command returns.

#[cfg(test)]
#[expect(dead_code, reason = "a shared test module; this crate uses part of it")]
mod support;

use commander_core::{
    ByteSize, CommandError, CursorMove, EntryKind, EntryView, Event, ListingState, PANEL_SUMMARY_SIZED, PanelId,
    PanelView, SPACE_ADVANCES_SETTING, SelectRequest, SettingUpdate, SettingValue, TextArg, core_text,
};
use commander_testing::Node;
use helpers::*;
use support::{Setup, assert_no_event_before_the_barrier, engine_on, next_event, wait_both_ready};

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/a.jpg", 1),
        Node::File("home/b.jpg", 2),
        Node::File("home/C.JPG", 3),
        Node::File("home/d.txt", 4),
        Node::Folder("home/docs"),
    ];

    /// An engine on `TREE`, both panels listed at `home`: the left one shows `..`, `docs`, `a.jpg`, `b.jpg`, `C.JPG`
    /// and `d.txt`, the cursor on `..`.
    pub(crate) fn listed() -> Setup {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        setup
    }

    pub(crate) fn left(setup: &Setup) -> PanelView {
        setup.engine.snapshot().unwrap().left
    }

    pub(crate) fn row(setup: &Setup, name: &str) -> EntryView {
        left(setup).rows.entries.into_iter().find(|entry| entry.name == name).unwrap()
    }

    pub(crate) fn selected_names(setup: &Setup) -> Vec<String> {
        left(setup).rows.entries.iter().filter(|entry| entry.selected).map(|entry| entry.name.clone()).collect()
    }

    pub(crate) fn cursor_name(setup: &Setup) -> String {
        let view = left(setup);
        let cursor = view.cursor.unwrap().entry;
        view.rows.entries.into_iter().find(|entry| entry.id == cursor).unwrap().name
    }

    /// Moves the left cursor to `name` and waits for the panel it publishes.
    pub(crate) fn cursor_on(setup: &Setup, name: &str) {
        let entry = row(setup, name).id;
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry }).unwrap();
        published_left(setup);
    }

    /// The next left panel the engine published.
    pub(crate) fn published_left(setup: &Setup) -> PanelView {
        let Event::PanelChanged { view, .. } =
            next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }))
        else {
            unreachable!("only left panels are awaited")
        };
        view
    }

    pub(crate) fn select(setup: &Setup, request: SelectRequest) {
        setup.engine.select(PanelId::Left, request).unwrap();
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_stale_entry_is_refused_and_publishes_nothing() {
        let setup = listed();
        let home_entry = row(&setup, "a.jpg").id;
        let docs = row(&setup, "docs").id;
        setup.engine.open_entry(PanelId::Left, docs).unwrap();
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.folder.segments.ends_with(&["docs".to_owned()]) && view.listing == ListingState::Ready),
        );

        let refused = setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: home_entry });
        assert_eq!(refused, Err(CommandError::UnknownEntry { entry: home_entry }));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn space_on_the_parent_row_selects_nothing_and_moves_on() {
        let setup = listed();
        let parent = row(&setup, "..");
        assert_eq!(parent.kind, EntryKind::Parent);

        select(&setup, SelectRequest::ToggleByKey { entry: parent.id });
        assert_eq!(selected_names(&setup), Vec::<String>::new());
        assert_eq!(cursor_name(&setup), "docs");
    }

    #[test]
    fn space_stays_when_its_setting_is_off() {
        let setup = listed();
        let off = SettingUpdate { key: SPACE_ADVANCES_SETTING.to_owned(), value: SettingValue::Toggle(false) };
        setup.engine.update_setting(off).unwrap();
        cursor_on(&setup, "a.jpg");

        select(&setup, SelectRequest::ToggleByKey { entry: row(&setup, "a.jpg").id });
        assert_eq!(selected_names(&setup), ["a.jpg"]);
        assert_eq!(cursor_name(&setup), "a.jpg");
    }
}

mod positive {
    use super::*;

    #[test]
    fn space_toggles_and_moves_to_the_next_row() {
        let setup = listed();
        cursor_on(&setup, "a.jpg");

        select(&setup, SelectRequest::ToggleByKey { entry: row(&setup, "a.jpg").id });
        let view = left(&setup);
        assert_eq!(selected_names(&setup), ["a.jpg"]);
        assert_eq!(cursor_name(&setup), "b.jpg");
        assert_eq!(
            view.status,
            core_text(PANEL_SUMMARY_SIZED)
                .with("count", TextArg::Count(5))
                .with("selected", TextArg::Count(1))
                .with("size", TextArg::Size(ByteSize::new(1)))
        );
    }

    #[test]
    fn toggle_keeps_the_cursor() {
        let setup = listed();
        cursor_on(&setup, "a.jpg");

        select(&setup, SelectRequest::Toggle { entry: row(&setup, "b.jpg").id });
        assert_eq!(selected_names(&setup), ["b.jpg"]);
        assert_eq!(cursor_name(&setup), "a.jpg");
    }

    #[test]
    fn all_none_and_invert_publish_the_panel_before_they_return() {
        let setup = listed();
        let mut published = Vec::new();
        for request in [SelectRequest::All, SelectRequest::None, SelectRequest::Invert] {
            setup.engine.select(PanelId::Left, request).unwrap();
            published.push(setup.events.try_iter().find_map(|event| match event {
                Event::PanelChanged { panel: PanelId::Left, view } => Some(view.selected),
                _ => None,
            }));
        }
        assert_eq!(published, [Some(5), Some(0), Some(5)]);
    }

    #[test]
    fn same_extension_ignores_the_case() {
        let setup = listed();
        cursor_on(&setup, "a.jpg");

        select(&setup, SelectRequest::SameExtension);
        assert_eq!(selected_names(&setup), ["a.jpg", "b.jpg", "C.JPG"]);
    }

    #[test]
    fn shift_down_then_shift_up_marks_the_rows_left() {
        let setup = listed();
        cursor_on(&setup, "a.jpg");

        select(&setup, SelectRequest::Sweep { to: CursorMove::Next });
        select(&setup, SelectRequest::Sweep { to: CursorMove::Next });
        assert_eq!(
            (selected_names(&setup), cursor_name(&setup)),
            (vec!["a.jpg".to_owned(), "b.jpg".to_owned()], "C.JPG".to_owned())
        );

        select(&setup, SelectRequest::Sweep { to: CursorMove::Previous });
        assert_eq!(selected_names(&setup), ["a.jpg", "b.jpg", "C.JPG"]);
        assert_eq!(cursor_name(&setup), "b.jpg");
    }
}
