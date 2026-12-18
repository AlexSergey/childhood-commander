//! Folder sizes through the engine's public API: a sizing marks its folders `Counting`, walks them on a worker that
//! never follows a link, publishes at its start and its end, and is cancelled by a re-read, another folder,
//! `cancel_sizing` and shutdown.

use std::sync::Arc;

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_with_source, next_event, root, wait_both_ready,
};
use commander_core::{
    ByteSize, CursorMove, EntryView, Event, ListingState, PANEL_SUMMARY_AT_LEAST, PANEL_SUMMARY_SIZED, PanelId,
    PanelView, SPACE_SIZES_FOLDER_SETTING, SelectRequest, SettingUpdate, SettingValue, SizeScope, SizeView, Text,
    TextArg, core_text,
};
use commander_testing::{FakeFolderSource, Gate, Node};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/note.txt", 4),
        Node::File("home/docs/a.txt", 100),
        Node::File("home/docs/b.txt", 200),
        Node::File("home/docs/inner/c.txt", 300),
        Node::File("home/linked/z.txt", 10),
        Node::File("home/locked/x.txt", 5),
        Node::File("home/locked/closed/y.txt", 7),
        Node::File("home/slow/d.txt", 1),
    ];

    /// `TREE` with `home/linked/out` a link to the folder `home/docs` (own size 9) and `home/locked/closed` denied.
    pub(crate) fn source() -> FakeFolderSource {
        FakeFolderSource::new(&root(), TREE)
            .unwrap()
            .with_link_to_folder("home/linked/out", "home/docs")
            .with_denied(&["home/locked/closed"])
    }

    /// An engine on `source()`, both panels listed at `home`: the left one shows `..`, `docs`, `linked`, `locked`,
    /// `slow` and `note.txt`, the cursor on `..`.
    pub(crate) fn listed() -> Setup {
        ready(engine_with_source(source()))
    }

    /// `listed` whose listing of `home/slow` waits on the returned gate.
    pub(crate) fn held() -> (Setup, Arc<Gate>) {
        let (source, gate) = source().with_held("home/slow");
        (ready(engine_with_source(source)), gate)
    }

    /// An engine on `home/mounted` holding `m.txt` (3 bytes) and the folder `disk`, at which a volume holding 9000
    /// bytes is mounted, both panels listed at `home`.
    pub(crate) fn mounted() -> Setup {
        let nodes = [Node::File("home/mounted/m.txt", 3), Node::File("home/mounted/disk/huge.bin", 9000)];
        let source = FakeFolderSource::new(&root(), &nodes).unwrap().with_mount_point("home/mounted/disk");
        ready(engine_with_source(source))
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

    pub(crate) fn size_of(view: &PanelView, name: &str) -> SizeView {
        row_of(view, name).size
    }

    pub(crate) fn counted(bytes: u64, partial: bool) -> SizeView {
        SizeView::Counted { bytes: ByteSize::new(bytes), partial }
    }

    /// Moves the left cursor to `name` and waits for the panel it publishes.
    pub(crate) fn cursor_on(setup: &Setup, name: &str) {
        let entry = row_of(&left(setup), name).id;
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

    /// The left panels published up to the first in which no row is `Counting`.
    pub(crate) fn until_sized(setup: &Setup) -> Vec<PanelView> {
        let mut seen = Vec::new();
        loop {
            let view = published_left(setup);
            let done = view.rows.entries.iter().all(|entry| entry.size != SizeView::Counting);
            seen.push(view);
            if done {
                return seen;
            }
        }
    }

    /// Sizes the left `name` (the cursor put on it) and waits for its size.
    pub(crate) fn sized(setup: &Setup, name: &str) -> PanelView {
        cursor_on(setup, name);
        setup.engine.size_folders(PanelId::Left, SizeScope::Selection).unwrap();
        until_sized(setup).pop().unwrap()
    }

    pub(crate) fn status(key: commander_core::CoreKey, count: u64, selected: u64, bytes: u64) -> Text {
        core_text(key)
            .with("count", TextArg::Count(count))
            .with("selected", TextArg::Count(selected))
            .with("size", TextArg::Size(ByteSize::new(bytes)))
    }

    /// Opens the left `name` and waits for its listing.
    pub(crate) fn open(setup: &Setup, name: &str) {
        setup.engine.open_entry(PanelId::Left, row_of(&left(setup), name).id).unwrap();
        ready_left(setup);
    }

    pub(crate) fn ready_left(setup: &Setup) -> PanelView {
        let Event::PanelChanged { view, .. } = next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready
                && !view.rows.entries.is_empty())
        }) else {
            unreachable!("only left panels are awaited")
        };
        view
    }
}

mod negative {
    use super::*;

    #[test]
    fn the_parent_row_is_never_sized() {
        let setup = listed();
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        let last = until_sized(&setup).pop().unwrap();
        assert_eq!(size_of(&last, ".."), SizeView::Unknown);
    }

    #[test]
    fn a_link_to_a_folder_is_counted_without_following_it() {
        let setup = listed();
        assert_eq!(size_of(&sized(&setup, "linked"), "linked"), counted(19, false));
    }

    #[test]
    fn a_volume_mounted_inside_a_folder_is_not_counted() {
        let setup = mounted();
        assert_eq!(size_of(&sized(&setup, "mounted"), "mounted"), counted(3, false));
    }

    #[test]
    fn an_unreadable_subfolder_gives_a_partial_size() {
        let setup = listed();
        assert_eq!(size_of(&sized(&setup, "locked"), "locked"), counted(5, true));
    }

    #[test]
    fn a_source_that_is_lost_is_asked_once_and_leaves_the_folders_unknown() {
        let setup = listed();
        let before = setup.source.listings();
        setup.source.disappear();

        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();

        let last = until_sized(&setup).pop().unwrap();
        let folders = last.rows.entries.iter().filter(|row| row.kind == commander_core::EntryKind::Folder);
        assert!(folders.clone().count() > 1 && folders.clone().all(|row| row.size == SizeView::Unknown), "{last:?}");
        setup.engine.shutdown();
        assert_eq!(setup.source.listings(), before + 1);
    }

    #[test]
    fn cancel_sizing_leaves_the_folder_unknown() {
        let (setup, gate) = held();
        cursor_on(&setup, "slow");
        setup.engine.size_folders(PanelId::Left, SizeScope::Selection).unwrap();
        assert_eq!(size_of(&published_left(&setup), "slow"), SizeView::Counting);

        setup.engine.cancel_sizing(PanelId::Left).unwrap();
        assert_eq!(size_of(&published_left(&setup), "slow"), SizeView::Unknown);
        gate.open();
        // Shutdown joins the cancelled worker: anything it published would come before the barrier.
        setup.engine.shutdown();

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(size_of(&left(&setup), "slow"), SizeView::Unknown);
    }

    #[test]
    fn cancel_sizing_with_nothing_running_publishes_nothing() {
        let setup = listed();
        setup.engine.cancel_sizing(PanelId::Left).unwrap();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn opening_another_folder_cancels_the_sizing() {
        let (setup, gate) = held();
        cursor_on(&setup, "slow");
        setup.engine.size_folders(PanelId::Left, SizeScope::Selection).unwrap();
        published_left(&setup);

        open(&setup, "docs");
        gate.open();
        // Shutdown joins the cancelled worker: anything it published would come before the barrier.
        setup.engine.shutdown();

        assert_no_event_before_the_barrier(&setup);
        assert!(left(&setup).rows.entries.iter().all(|entry| entry.name != "slow"));
    }

    #[test]
    fn space_does_not_size_when_its_setting_is_off() {
        let setup = listed();
        let off = SettingUpdate { key: SPACE_SIZES_FOLDER_SETTING.to_owned(), value: SettingValue::Toggle(false) };
        setup.engine.update_setting(off).unwrap();
        cursor_on(&setup, "docs");

        let docs = row_of(&left(&setup), "docs").id;
        setup.engine.select(PanelId::Left, SelectRequest::ToggleByKey { entry: docs }).unwrap();
        let view = published_left(&setup);

        assert!(row_of(&view, "docs").selected);
        assert_eq!(size_of(&view, "docs"), SizeView::Unknown);
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn space_that_unselects_a_folder_does_not_size_it() {
        let setup = listed();
        let docs = row_of(&left(&setup), "docs").id;
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: docs }).unwrap();
        assert!(row_of(&published_left(&setup), "docs").selected);
        cursor_on(&setup, "docs");

        setup.engine.select(PanelId::Left, SelectRequest::ToggleByKey { entry: docs }).unwrap();
        let view = published_left(&setup);

        assert!(!row_of(&view, "docs").selected);
        assert_eq!(size_of(&view, "docs"), SizeView::Unknown);
        setup.engine.shutdown();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_counted_folder_is_not_sized_again() {
        let setup = listed();
        sized(&setup, "docs");

        setup.engine.size_folders(PanelId::Left, SizeScope::Selection).unwrap();
        let view = published_left(&setup);

        assert_eq!(size_of(&view, "docs"), counted(600, false));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn nothing_starts_after_shutdown() {
        let setup = listed();
        setup.engine.shutdown();
        assert_eq!(setup.engine.size_folders(PanelId::Left, SizeScope::All), Ok(()));
        assert_no_event_before_the_barrier(&setup);
    }
}

mod positive {
    use super::*;

    #[test]
    fn space_on_a_folder_selects_it_moves_on_and_sizes_it() {
        let setup = listed();
        cursor_on(&setup, "docs");
        let docs = row_of(&left(&setup), "docs").id;

        setup.engine.select(PanelId::Left, SelectRequest::ToggleByKey { entry: docs }).unwrap();
        let first = published_left(&setup);
        let last = until_sized(&setup).pop().unwrap();

        let docs_row = row_of(&first, "docs");
        assert!(docs_row.selected);
        assert_eq!(docs_row.size, SizeView::Counting);
        assert_eq!(first.cursor.map(|at| at.entry), Some(row_of(&first, "linked").id));
        assert_eq!(first.status, status(PANEL_SUMMARY_AT_LEAST, 5, 1, 0));
        assert_eq!(size_of(&last, "docs"), counted(600, false));
        assert_eq!(last.status, status(PANEL_SUMMARY_SIZED, 5, 1, 600));
    }

    #[test]
    fn a_folder_pointed_at_is_walked_though_a_volume_is_mounted_at_it() {
        let setup = mounted();
        open(&setup, "mounted");
        assert_eq!(size_of(&sized(&setup, "disk"), "disk"), counted(9000, false));
    }

    #[test]
    fn size_all_folders_sizes_every_folder() {
        let setup = listed();
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        let first = published_left(&setup);
        let last = until_sized(&setup).pop().unwrap();

        for name in ["docs", "linked", "locked", "slow"] {
            assert_eq!(size_of(&first, name), SizeView::Counting, "{name}");
        }
        assert_eq!(
            ["docs", "linked", "locked", "slow"].map(|name| size_of(&last, name)),
            [counted(600, false), counted(19, false), counted(5, true), counted(1, false)]
        );
    }

    #[test]
    fn with_the_clock_standing_still_a_sizing_publishes_its_start_and_its_end() {
        let setup = listed();
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();

        let published = until_sized(&setup);

        assert_eq!(published.len(), 2);
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_reread_drops_the_sizes() {
        let setup = listed();
        sized(&setup, "docs");

        open(&setup, "docs");
        setup.engine.open_parent(PanelId::Left).unwrap();
        let view = ready_left(&setup);

        assert_eq!(size_of(&view, "docs"), SizeView::Unknown);
    }
}
