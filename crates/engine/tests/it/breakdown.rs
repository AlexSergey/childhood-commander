//! The breakdown through the engine's public API: a level is listed, its folders are walked on a worker that never
//! follows a link, and the view is published at its start, its listing and its end; `Into`, `Back`, `Close`, a new
//! `Show` and shutdown change or end it.

use std::sync::Arc;

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_with_source, next_event, root, wait_both_ready, zones_where,
};
use commander_core::{
    BREAKDOWN_TITLE, BreakdownRequest, BreakdownView, ByteSize, CommandError, CursorMove, EntryKind, Event, PanelId,
    SizeView, TextArg, ZoneInfo, ZoneState, core_text,
};
use commander_testing::{FakeFolderSource, Gate, Node, startup_disk};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/a.txt", 10),
        Node::File("home/docs/big.bin", 592),
        Node::File("home/docs/small.txt", 100),
        Node::File("home/docs/inner/c.txt", 300),
        Node::File("home/far/far.bin", 5000),
        Node::File("home/docs/locked/x.bin", 50),
    ];

    /// An engine on `TREE` with `home/docs/link` a link to `home/far` (own size 8) and `home/docs/locked` denied,
    /// both panels listed at `home`.
    pub(crate) fn listed() -> Setup {
        let source = FakeFolderSource::new(&root(), TREE)
            .unwrap()
            .with_link_to_folder("home/docs/link", "home/far")
            .with_denied(&["home/docs/locked"]);
        let setup = engine_with_source(source);
        wait_both_ready(&setup);
        setup
    }

    /// An engine on `home/mounted` holding `m.txt` (3 bytes) and the folder `disk`, at which a volume holding 9000
    /// bytes is mounted, both panels listed at `home`.
    pub(crate) fn mounted() -> Setup {
        let nodes = [Node::File("home/mounted/m.txt", 3), Node::File("home/mounted/disk/huge.bin", 9000)];
        let source = FakeFolderSource::new(&root(), &nodes).unwrap().with_mount_point("home/mounted/disk");
        let setup = engine_with_source(source);
        wait_both_ready(&setup);
        setup
    }

    pub(crate) fn counted(bytes: u64, partial: bool) -> SizeView {
        SizeView::Counted { bytes: ByteSize::new(bytes), partial }
    }

    /// Moves the cursor of `panel` to `name` and waits for the panel it publishes.
    pub(crate) fn cursor_on(setup: &Setup, panel: PanelId, name: &str) {
        let snapshot = setup.engine.snapshot().unwrap();
        let view = if panel == PanelId::Left { snapshot.left } else { snapshot.right };
        let entry = view.rows.entries.iter().find(|entry| entry.name == name).unwrap().id;
        setup.engine.move_cursor(panel, CursorMove::To { entry }).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: p, .. } if *p == panel));
    }

    /// The next breakdown the engine published that `wanted` accepts.
    pub(crate) fn next_breakdown_where(
        setup: &Setup,
        wanted: impl Fn(&Option<BreakdownView>) -> bool,
    ) -> Option<BreakdownView> {
        let Event::BreakdownChanged { breakdown } = next_event(
            &setup.events,
            |event| matches!(event, Event::BreakdownChanged { breakdown } if wanted(breakdown)),
        ) else {
            unreachable!("only breakdowns are awaited")
        };
        breakdown
    }

    /// The next `BreakdownChanged`.
    pub(crate) fn next_breakdown(setup: &Setup) -> Option<BreakdownView> {
        next_breakdown_where(setup, |_| true)
    }

    /// The next breakdown whose total is `Counted`.
    pub(crate) fn settled_breakdown(setup: &Setup) -> BreakdownView {
        next_breakdown_where(setup, |view| {
            view.as_ref().is_some_and(|view| matches!(view.total, SizeView::Counted { .. }))
        })
        .unwrap()
    }

    /// Opens the breakdown of the left `docs` and waits until it is settled.
    pub(crate) fn shown_docs(setup: &Setup) -> BreakdownView {
        cursor_on(setup, PanelId::Left, "docs");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();
        settled_breakdown(setup)
    }

    pub(crate) fn line_of(view: &BreakdownView, name: &str) -> u32 {
        view.lines.iter().find(|line| line.name == name).unwrap().line
    }
}

mod negative {
    use super::*;

    #[test]
    fn show_on_a_file_is_refused_not_a_folder() {
        let setup = listed();
        cursor_on(&setup, PanelId::Left, "a.txt");
        let shown = setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left });
        assert_eq!(shown, Err(CommandError::NotAFolder));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn show_on_the_parent_row_is_refused_not_a_folder() {
        let setup = listed();
        cursor_on(&setup, PanelId::Left, "..");
        let shown = setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left });
        assert_eq!(shown, Err(CommandError::NotAFolder));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn into_without_a_breakdown_is_refused_unknown_line() {
        let setup = listed();
        let into = setup.engine.breakdown(BreakdownRequest::Into { line: 0 });
        assert_eq!(into, Err(CommandError::UnknownLine { line: 0 }));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn into_a_line_not_shown_is_refused_unknown_line() {
        let setup = listed();
        shown_docs(&setup);
        let into = setup.engine.breakdown(BreakdownRequest::Into { line: 99 });
        assert_eq!(into, Err(CommandError::UnknownLine { line: 99 }));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn into_a_files_line_is_refused_not_a_folder() {
        let setup = listed();
        let view = shown_docs(&setup);
        let into = setup.engine.breakdown(BreakdownRequest::Into { line: line_of(&view, "big.bin") });
        assert_eq!(into, Err(CommandError::NotAFolder));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn back_and_close_without_a_breakdown_do_nothing() {
        let setup = listed();
        assert_eq!(setup.engine.breakdown(BreakdownRequest::Back), Ok(()));
        assert_eq!(setup.engine.breakdown(BreakdownRequest::Close), Ok(()));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn back_at_the_first_folder_does_nothing() {
        let setup = listed();
        shown_docs(&setup);
        assert_eq!(setup.engine.breakdown(BreakdownRequest::Back), Ok(()));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_link_to_a_folder_is_a_line_of_its_own_size_never_followed() {
        let setup = listed();
        let view = shown_docs(&setup);
        let link = view.lines.iter().find(|line| line.name == "link").unwrap();
        assert_eq!((link.kind, link.size), (EntryKind::Link, SizeView::Bytes { bytes: ByteSize::new(8) }));
        assert_eq!(view.total, counted(1000, true));
    }

    #[test]
    fn a_volume_mounted_at_a_line_is_not_counted_and_the_line_counts_as_itself() {
        let setup = mounted();
        cursor_on(&setup, PanelId::Left, "mounted");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();
        let view = settled_breakdown(&setup);
        let disk = view.lines.iter().find(|line| line.name == "disk").unwrap();
        assert_eq!((disk.kind, disk.size), (EntryKind::Folder, counted(0, false)));
        assert_eq!(view.total, counted(3, false));
    }

    #[test]
    fn an_unreadable_folder_is_counted_partial() {
        let setup = listed();
        let view = shown_docs(&setup);
        let locked = view.lines.iter().find(|line| line.name == "locked").unwrap();
        assert_eq!(locked.size, counted(0, true));
        assert_eq!(view.total, counted(1000, true));
    }

    #[test]
    fn a_folder_that_cannot_be_listed_shows_no_lines_and_is_partial() {
        let setup = listed();
        let view = shown_docs(&setup);
        setup.engine.breakdown(BreakdownRequest::Into { line: line_of(&view, "locked") }).unwrap();
        let inside = settled_breakdown(&setup);
        assert_eq!(inside.segments, ["docs", "locked"]);
        assert_eq!(inside.lines.len(), 0);
        assert_eq!(inside.total, counted(0, true));
    }

    #[test]
    fn back_to_a_level_still_counting_once_its_disk_is_gone_ends_it_partial() {
        let source = FakeFolderSource::new(&root(), TREE).unwrap().with_denied(&["home/docs/locked"]);
        let (source, _inner) = source.with_held("home/docs/inner");
        let setup = engine_with_source(source);
        wait_both_ready(&setup);
        cursor_on(&setup, PanelId::Left, "docs");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();
        let listed = next_breakdown_where(&setup, |view| view.as_ref().is_some_and(|view| !view.lines.is_empty()));
        let listed = listed.unwrap();
        setup.engine.breakdown(BreakdownRequest::Into { line: line_of(&listed, "locked") }).unwrap();
        settled_breakdown(&setup);

        setup.zones.remove(&startup_disk(&root(), "Disk").key);
        zones_where(&setup.events, <[_]>::is_empty);
        setup.engine.breakdown(BreakdownRequest::Back).unwrap();
        let back = settled_breakdown(&setup);
        assert_eq!(back.segments, ["docs"]);
        let inner = back.lines.iter().find(|line| line.name == "inner").unwrap();
        assert_eq!(inner.size, counted(0, true));
        assert!(back.lines.iter().all(|line| line.size != SizeView::Counting), "{back:?}");
    }

    /// The breakdown of `docs`, whose three folders are walked, the first one held by the gate.
    fn walking() -> (Setup, Arc<Gate>) {
        let tree = [
            Node::File("home/docs/one/a.txt", 1),
            Node::File("home/docs/two/b.txt", 2),
            Node::File("home/docs/three/c.txt", 3),
        ];
        let (source, gate) = FakeFolderSource::new(&root(), &tree).unwrap().with_held("home/docs/one");
        let setup = engine_with_source(source);
        wait_both_ready(&setup);
        cursor_on(&setup, PanelId::Left, "docs");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();
        next_breakdown_where(&setup, |view| view.as_ref().is_some_and(|view| !view.lines.is_empty()));
        // The walk is in the first folder, so the listings can be counted from here.
        assert!(gate.wait_until_reached());
        (setup, gate)
    }

    #[test]
    fn it_ends_partial_when_its_zone_is_gone_or_not_ready() {
        let disk = startup_disk(&root(), "Disk");
        for state in [None, Some(ZoneState::Silent), Some(ZoneState::Locked), Some(ZoneState::Busy)] {
            let (setup, _gate) = walking();
            let before = setup.source.listings();

            match state {
                None => setup.zones.remove(&disk.key),
                Some(state) => setup.zones.add(ZoneInfo { state, ..disk.clone() }, Arc::clone(&setup.source) as _),
            }

            let ended = settled_breakdown(&setup);
            assert!(ended.lines.iter().all(|line| line.size == counted(0, true)), "{state:?}: {ended:?}");
            // The walk was cancelled with it; shutdown joins its worker.
            setup.engine.shutdown();
            assert_eq!(setup.source.listings(), before, "{state:?}");
        }
    }

    #[test]
    fn it_never_goes_on_to_a_disk_mounted_anew_at_the_same_path() {
        let (setup, _gate) = walking();
        let before = setup.source.listings();
        let disk = startup_disk(&root(), "Disk");

        setup.zones.add(ZoneInfo { epoch: disk.epoch + 1, ..disk }, Arc::clone(&setup.source) as _);

        let ended = settled_breakdown(&setup);
        assert!(ended.lines.iter().all(|line| line.size == counted(0, true)), "{ended:?}");
        // The panels that went home are listed by now, so the shutdown cuts none of them short.
        wait_both_ready(&setup);
        setup.engine.breakdown(BreakdownRequest::Into { line: ended.lines[0].line }).unwrap();
        let inside = settled_breakdown(&setup);
        assert_eq!((inside.lines.len(), inside.total), (0, counted(0, true)));
        setup.engine.shutdown();
        let breakdowns = setup.source.listings() - before;
        assert_eq!(breakdowns, 2, "the two panels that went home, and nothing of the breakdown");
    }

    #[test]
    fn a_source_that_is_lost_is_asked_once_and_not_for_each_folder_left() {
        let (setup, gate) = walking();
        let before = setup.source.listings();
        setup.source.disappear();
        gate.open();

        let ended = settled_breakdown(&setup);

        // The held one ends as it would have; the next is the one that tells.
        let sizes: Vec<SizeView> = ended.lines.iter().map(|line| line.size).collect();
        assert_eq!(sizes, [counted(1, false), counted(0, true), counted(0, true)]);
        setup.engine.shutdown();
        assert_eq!(setup.source.listings(), before + 1);
    }

    #[test]
    fn close_cancels_the_walk_and_nothing_follows_it() {
        let setup = listed();
        cursor_on(&setup, PanelId::Left, "docs");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();
        setup.engine.breakdown(BreakdownRequest::Close).unwrap();
        assert_eq!(next_breakdown_where(&setup, Option::is_none), None);
        // Shutdown joins the cancelled worker: anything it published would come before the barrier.
        setup.engine.shutdown();

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().breakdown, None);
    }
}

mod positive {
    use super::*;

    #[test]
    fn show_lists_the_folder_largest_first_with_shares() {
        let setup = listed();
        let view = shown_docs(&setup);
        let lines: Vec<(&str, SizeView, u16)> =
            view.lines.iter().map(|line| (line.name.as_str(), line.size, line.share)).collect();
        let bytes = |bytes| SizeView::Bytes { bytes: ByteSize::new(bytes) };
        assert_eq!(
            lines,
            [
                ("big.bin", bytes(592), 592),
                ("inner", counted(300, false), 300),
                ("small.txt", bytes(100), 100),
                ("link", bytes(8), 8),
                ("locked", counted(0, true), 0),
            ]
        );
        assert_eq!(
            (view.panel, view.segments.clone(), view.total),
            (PanelId::Left, vec!["docs".to_owned()], counted(1000, true))
        );
        assert_eq!(view.title, core_text(BREAKDOWN_TITLE).with("name", TextArg::Text("docs".to_owned())));
    }

    #[test]
    fn with_the_clock_still_a_level_sends_its_start_its_listing_and_its_end() {
        let setup = listed();
        cursor_on(&setup, PanelId::Left, "docs");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();

        let start = next_breakdown(&setup).unwrap();
        assert_eq!((start.lines.len(), start.total), (0, SizeView::Counting));
        let listing = next_breakdown(&setup).unwrap();
        let counting: Vec<&str> = listing
            .lines
            .iter()
            .filter(|line| line.size == SizeView::Counting)
            .map(|line| line.name.as_str())
            .collect();
        assert_eq!(counting, ["inner", "locked"]);
        assert_eq!(next_breakdown(&setup).unwrap().total, counted(1000, true));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn into_walks_the_lines_folder() {
        let setup = listed();
        let view = shown_docs(&setup);
        setup.engine.breakdown(BreakdownRequest::Into { line: line_of(&view, "inner") }).unwrap();
        let inside = settled_breakdown(&setup);
        assert_eq!(inside.segments, ["docs", "inner"]);
        let lines: Vec<(&str, u16)> = inside.lines.iter().map(|line| (line.name.as_str(), line.share)).collect();
        assert_eq!(lines, [("c.txt", 1000)]);
        assert_eq!(inside.total, counted(300, false));
    }

    #[test]
    fn into_the_line_of_a_mount_point_walks_its_volume() {
        let setup = mounted();
        cursor_on(&setup, PanelId::Left, "mounted");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();
        let view = settled_breakdown(&setup);
        setup.engine.breakdown(BreakdownRequest::Into { line: line_of(&view, "disk") }).unwrap();
        let inside = settled_breakdown(&setup);
        assert_eq!(inside.segments, ["mounted", "disk"]);
        assert_eq!(inside.total, counted(9000, false));
    }

    #[test]
    fn back_shows_the_kept_level_without_walking_again() {
        let setup = listed();
        let first = shown_docs(&setup);
        setup.engine.breakdown(BreakdownRequest::Into { line: line_of(&first, "inner") }).unwrap();
        settled_breakdown(&setup);

        setup.engine.breakdown(BreakdownRequest::Back).unwrap();
        assert_eq!(next_breakdown(&setup), Some(first));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_new_show_replaces_the_open_breakdown() {
        let setup = listed();
        shown_docs(&setup);
        cursor_on(&setup, PanelId::Right, "docs");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Right }).unwrap();
        let view = next_breakdown_where(&setup, |view| {
            view.as_ref().is_some_and(|view| view.panel == PanelId::Right && view.total != SizeView::Counting)
        })
        .unwrap();
        assert_eq!(view.panel, PanelId::Right);
    }

    #[test]
    fn the_snapshot_carries_the_open_breakdown() {
        let setup = listed();
        let view = shown_docs(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().breakdown, Some(view));
    }

    #[test]
    fn shutdown_ends_a_running_walk() {
        let setup = listed();
        cursor_on(&setup, PanelId::Left, "docs");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();
        setup.engine.shutdown();
        // Shutdown joined the worker: every event it sent is already queued.
        while setup.events.try_recv().is_ok() {}

        assert_eq!(setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }), Ok(()));
        assert_no_event_before_the_barrier(&setup);
    }
}
