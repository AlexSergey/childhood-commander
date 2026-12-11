//! Folder sizes and the breakdown end to end in the core: the engine on the real local folder source over fixture
//! trees. A hard link is counted each time it is listed, a link is never followed, a folder that cannot be read makes
//! a size partial, and the breakdown lists the largest first. Links and modes are made inside the fixture's temporary
//! folder only; a mode is put back on drop. A sizing is awaited by the panel's last publish (no row counting), a
//! breakdown by its `BreakdownChanged` whose total is counted.

#![cfg(test)]

#[expect(dead_code, reason = "a shared test module; this crate uses part of it")]
mod support;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use commander_core::{
    BreakdownRequest, BreakdownView, ByteSize, CursorMove, EntryId, Event, ListingState, PanelId, PanelView, SizeScope,
    SizeView,
};
use commander_engine::Engine;
use commander_testing::{FixtureTree, Node};
use support::{engine_below, settle, wait_for};

/// Puts back the mode of a folder when dropped, so the tree can always be removed.
struct Mode(PathBuf);

impl Drop for Mode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

/// The tree and the engine on it, both panels in `home/`; the tree is removed when this is dropped.
struct Setup {
    engine: Engine,
    events: Receiver<Event>,
    home: PathBuf,
    _tree: FixtureTree,
}

/// Builds `nodes` (paths under `home/`), then `after` on the tree's home folder, then the engine.
fn setup(nodes: &[Node<'_>], after: impl FnOnce(&std::path::Path)) -> Setup {
    let mut all = vec![Node::Folder("home"), Node::Folder("data")];
    all.extend_from_slice(nodes);
    let tree = FixtureTree::build(&all).unwrap();
    let home = tree.root().join("home");
    after(&home);
    let engine = engine_below(tree.root(), &home, &tree.root().join("data"));
    let events = engine.subscribe();
    settle(&engine, &events);
    Setup { engine, events, home, _tree: tree }
}

impl Setup {
    fn left(&self) -> PanelView {
        self.engine.snapshot().unwrap().left
    }

    fn id_of(&self, name: &str) -> EntryId {
        self.left().rows.entries.iter().find(|entry| entry.name == name).map(|entry| entry.id).unwrap()
    }

    /// The left panel's last publish once a sizing is over: ready, no row counting, a row counted.
    fn until_sized(&self) -> PanelView {
        let event = wait_for(&self.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.listing == ListingState::Ready
                    && view.rows.entries.iter().all(|entry| entry.size != SizeView::Counting)
                    && view.rows.entries.iter().any(|entry| matches!(entry.size, SizeView::Counted { .. })))
        });
        let Event::PanelChanged { view, .. } = event else { unreachable!("only a panel is awaited") };
        view
    }

    /// Sizes the folder `name` alone (the cursor on it, nothing selected) and returns its size once counted.
    fn size_of(&self, name: &str) -> SizeView {
        self.engine.move_cursor(PanelId::Left, CursorMove::To { entry: self.id_of(name) }).unwrap();
        self.engine.size_folders(PanelId::Left, SizeScope::Selection).unwrap();
        size_in(&self.until_sized(), name)
    }

    /// The breakdown published next that has `segments` and a counted total.
    fn until_breakdown(&self, segments: &[&str]) -> BreakdownView {
        let event = wait_for(&self.events, |event| {
            matches!(event, Event::BreakdownChanged { breakdown: Some(view) }
                if view.segments == segments && matches!(view.total, SizeView::Counted { .. }))
        });
        let Event::BreakdownChanged { breakdown: Some(view) } = event else {
            unreachable!("only a breakdown is awaited")
        };
        view
    }
}

fn size_in(view: &PanelView, name: &str) -> SizeView {
    view.rows.entries.iter().find(|entry| entry.name == name).map(|entry| entry.size).unwrap()
}

fn counted(bytes: u64, partial: bool) -> SizeView {
    SizeView::Counted { bytes: ByteSize::new(bytes), partial }
}

/// The lines of a breakdown as (name, share).
fn lines_of(view: &BreakdownView) -> Vec<(&str, u16)> {
    view.lines.iter().map(|line| (line.name.as_str(), line.share)).collect()
}

mod negative {
    use super::*;

    #[test]
    fn a_link_to_a_folder_is_counted_as_itself_and_never_followed() {
        let setup = setup(&[Node::Folder("home/box"), Node::File("home/big/huge.bin", 1_048_576)], |home| {
            symlink("../big", home.join("box/to-big")).unwrap();
        });

        // The local source lists a link as itself with size 0: nothing of `big` is counted.
        assert_eq!(setup.size_of("box"), counted(0, false));
    }

    #[test]
    fn a_folder_that_cannot_be_read_makes_the_size_partial() {
        let setup = setup(&[Node::File("home/box/a.txt", 10), Node::Folder("home/box/locked")], |_| {});
        let locked = setup.home.join("box/locked");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let _restore = Mode(locked.clone());
        if fs::read_dir(&locked).is_ok() {
            println!("skipped: root reads a folder of mode 000");
            return;
        }

        assert_eq!(setup.size_of("box"), counted(10, true));
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_hard_link_is_counted_each_time_it_is_listed() {
        let setup = setup(&[Node::File("home/hard/a.bin", 1_000)], |home| {
            fs::hard_link(home.join("hard/a.bin"), home.join("hard/b.bin")).unwrap();
        });

        assert_eq!(setup.size_of("hard"), counted(2_000, false));
    }

    #[test]
    fn the_breakdown_lists_the_largest_first_and_goes_in_and_back() {
        let setup = setup(
            &[
                Node::File("home/top/big/x.bin", 3_000),
                Node::File("home/top/mid/y.bin", 2_000),
                Node::File("home/top/small.txt", 1_000),
            ],
            |_| {},
        );
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry: setup.id_of("top") }).unwrap();

        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();
        let top = setup.until_breakdown(&["top"]);

        assert_eq!(lines_of(&top), [("big", 500), ("mid", 333), ("small.txt", 167)]);
        assert_eq!(top.total, counted(6_000, false));

        let big = top.lines.iter().find(|line| line.name == "big").unwrap().line;
        setup.engine.breakdown(BreakdownRequest::Into { line: big }).unwrap();
        let inside = setup.until_breakdown(&["top", "big"]);

        assert_eq!(lines_of(&inside), [("x.bin", 1_000)]);

        setup.engine.breakdown(BreakdownRequest::Back).unwrap();
        let back = setup.until_breakdown(&["top"]);

        assert_eq!(lines_of(&back), lines_of(&top));

        setup.engine.breakdown(BreakdownRequest::Close).unwrap();
        wait_for(&setup.events, |event| matches!(event, Event::BreakdownChanged { breakdown: None }));
    }

    #[test]
    fn every_folder_sized_at_once_reaches_the_snapshot() {
        let setup = setup(&[Node::File("home/hard/a.bin", 1_000), Node::File("home/top/x.bin", 3_000)], |_| {});

        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        setup.until_sized();

        let snapshot = setup.left();
        assert_eq!(size_in(&snapshot, "hard"), counted(1_000, false));
        assert_eq!(size_in(&snapshot, "top"), counted(3_000, false));
        assert_eq!(size_in(&snapshot, ".."), SizeView::Unknown);
    }
}
