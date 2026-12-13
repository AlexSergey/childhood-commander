//! Counting through the engine's public API: what the selection (or the cursor's entry) holds, said in the status
//! line, walked on a worker that never follows a link and is cancelled with the panel's sizings.

use std::sync::Arc;

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_with_source, next_event, root, wait_both_ready,
};
use commander_core::{
    ByteSize, CursorMove, EntryView, Event, ListingState, PANEL_COUNTED, PANEL_COUNTED_PARTIAL, PANEL_COUNTING,
    PANEL_SUMMARY, PanelId, PanelView, SelectRequest, SizeView, Text, TextArg, core_text,
};
use commander_testing::{FakeFolderSource, Gate, Node};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/a.txt", 3),
        Node::File("home/docs/b.txt", 100),
        Node::File("home/docs/inner/c.txt", 200),
        Node::File("home/far/big.bin", 1000),
        Node::File("home/locked/x.txt", 5),
        Node::File("home/locked/closed/y.txt", 7),
        Node::File("home/slow/d.txt", 1),
    ];

    /// `TREE` with `home/docs/out` a link to the folder `home/far` (own size 8) and `home/locked/closed` denied.
    pub(crate) fn source() -> FakeFolderSource {
        FakeFolderSource::new(&root(), TREE)
            .unwrap()
            .with_link_to_folder("home/docs/out", "home/far")
            .with_denied(&["home/locked/closed"])
    }

    /// An engine on `source()`, both panels listed at `home`, the left cursor on `..`.
    pub(crate) fn listed() -> Setup {
        ready(engine_with_source(source()))
    }

    /// `listed` whose listing of `home/slow` waits on the returned gate.
    pub(crate) fn held() -> (Setup, Arc<Gate>) {
        let (source, gate) = source().with_held("home/slow");
        (ready(engine_with_source(source)), gate)
    }

    fn ready(setup: Setup) -> Setup {
        wait_both_ready(&setup);
        setup
    }

    pub(crate) fn left(setup: &Setup) -> PanelView {
        setup.engine.snapshot().unwrap().left
    }

    pub(crate) fn row_of(view: &PanelView, name: &str) -> EntryView {
        view.rows.entries.iter().find(|entry| entry.name == name).unwrap().clone()
    }

    pub(crate) fn counted(bytes: u64, partial: bool) -> SizeView {
        SizeView::Counted { bytes: ByteSize::new(bytes), partial }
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

    /// Moves the left cursor to `name` and waits for the panel it publishes.
    pub(crate) fn cursor_on(setup: &Setup, name: &str) {
        let entry = row_of(&left(setup), name).id;
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry }).unwrap();
        published_left(setup);
    }

    /// Selects the left `name` and waits for the panel it publishes.
    pub(crate) fn select(setup: &Setup, name: &str) {
        let entry = row_of(&left(setup), name).id;
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry }).unwrap();
        published_left(setup);
    }

    /// The left panels published up to the first whose status is a final tally.
    pub(crate) fn until_counted(setup: &Setup) -> Vec<PanelView> {
        let mut seen = Vec::new();
        loop {
            let view = published_left(setup);
            let done =
                [PANEL_COUNTED, PANEL_COUNTED_PARTIAL].iter().any(|key| view.status.key() == core_text(*key).key());
            seen.push(view);
            if done {
                return seen;
            }
        }
    }

    pub(crate) fn tally(files: u64, folders: u64, links: u64, bytes: u64) -> Text {
        core_text(PANEL_COUNTED)
            .with("files", TextArg::Count(files))
            .with("folders", TextArg::Count(folders))
            .with("links", TextArg::Count(links))
            .with("size", TextArg::Size(ByteSize::new(bytes)))
    }

    pub(crate) fn counting(bytes: u64) -> Text {
        core_text(PANEL_COUNTING).with("size", TextArg::Size(ByteSize::new(bytes)))
    }

    pub(crate) fn summary(count: u64, selected: u64) -> Text {
        core_text(PANEL_SUMMARY).with("count", TextArg::Count(count)).with("selected", TextArg::Count(selected))
    }
}

mod negative {
    use super::*;

    #[test]
    fn nothing_is_counted_on_the_parent_row() {
        let setup = listed();

        setup.engine.count_entries(PanelId::Left).unwrap();
        let view = published_left(&setup);

        assert_eq!(view.status, summary(5, 0));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_link_to_a_folder_is_counted_as_one_link() {
        let setup = listed();
        cursor_on(&setup, "docs");

        setup.engine.count_entries(PanelId::Left).unwrap();
        let last = until_counted(&setup).pop().unwrap();

        assert_eq!(last.status, tally(2, 2, 1, 308));
        assert_eq!(row_of(&last, "docs").size, counted(308, false));
    }

    #[test]
    fn an_unreadable_subfolder_makes_the_count_partial() {
        let setup = listed();
        cursor_on(&setup, "locked");

        setup.engine.count_entries(PanelId::Left).unwrap();
        let last = until_counted(&setup).pop().unwrap();

        let expected = core_text(PANEL_COUNTED_PARTIAL)
            .with("files", TextArg::Count(1))
            .with("folders", TextArg::Count(2))
            .with("links", TextArg::Count(0))
            .with("size", TextArg::Size(ByteSize::new(5)))
            .with("unreadable", TextArg::Count(1));
        assert_eq!(last.status, expected);
        assert_eq!(row_of(&last, "locked").size, counted(5, true));
    }

    #[test]
    fn a_source_that_is_lost_is_asked_once_and_the_count_is_partial() {
        let setup = listed();
        setup.engine.select(PanelId::Left, SelectRequest::All).unwrap();
        published_left(&setup);
        let before = setup.source.listings();
        setup.source.disappear();

        setup.engine.count_entries(PanelId::Left).unwrap();

        let last = until_counted(&setup).pop().unwrap();
        assert_eq!(last.status.key(), core_text(PANEL_COUNTED_PARTIAL).key());
        assert_eq!(last.status.args().get("unreadable"), Some(&TextArg::Count(1)));
        setup.engine.shutdown();
        assert_eq!(setup.source.listings(), before + 1);
    }

    #[test]
    fn a_count_asked_while_another_folder_opens_does_nothing() {
        let (setup, gate) = held();
        cursor_on(&setup, "docs");
        setup.engine.open_entry(PanelId::Left, row_of(&left(&setup), "slow").id).unwrap();
        published_left(&setup);

        setup.engine.count_entries(PanelId::Left).unwrap();
        gate.open();
        let arrived = published_left(&setup);
        // Shutdown joins every worker: anything a count published would come before the barrier.
        setup.engine.shutdown();

        assert_eq!((arrived.listing, arrived.status), (ListingState::Ready, summary(1, 0)));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn cancel_sizing_stops_a_count_and_brings_the_summary_back() {
        let (setup, gate) = held();
        cursor_on(&setup, "slow");

        setup.engine.count_entries(PanelId::Left).unwrap();
        assert_eq!(published_left(&setup).status, counting(0));

        setup.engine.cancel_sizing(PanelId::Left).unwrap();
        assert_eq!(published_left(&setup).status, summary(5, 0));
        gate.open();
        // Shutdown joins the cancelled worker: anything it published would come before the barrier.
        setup.engine.shutdown();

        assert_no_event_before_the_barrier(&setup);
    }
}

mod positive {
    use super::*;

    #[test]
    fn counting_files_only_says_the_tally_at_once() {
        let setup = listed();
        select(&setup, "a.txt");

        setup.engine.count_entries(PanelId::Left).unwrap();

        assert_eq!(published_left(&setup).status, tally(1, 0, 0, 3));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn counting_a_selection_walks_its_folders_and_sizes_them() {
        let setup = listed();
        select(&setup, "a.txt");
        select(&setup, "docs");

        setup.engine.count_entries(PanelId::Left).unwrap();
        let first = published_left(&setup);
        let last = until_counted(&setup).pop().unwrap();

        assert_eq!(first.status, counting(3));
        assert_eq!(last.status, tally(3, 2, 1, 311));
        assert_eq!(row_of(&last, "docs").size, counted(308, false));
    }

    #[test]
    fn with_the_clock_standing_still_a_count_publishes_its_start_and_its_end() {
        let setup = listed();
        select(&setup, "docs");
        select(&setup, "locked");

        setup.engine.count_entries(PanelId::Left).unwrap();
        let published = until_counted(&setup);
        setup.engine.shutdown();

        assert_eq!(published.len(), 2);
        assert_no_event_before_the_barrier(&setup);
    }
}
