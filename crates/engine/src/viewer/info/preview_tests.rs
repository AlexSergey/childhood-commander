//! What macOS is asked for the info of a file, and what it is never asked for. "Not asked" is looked at once the worker
//! did all that was put in its mailbox, so nothing comes later.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use commander_core::{
    CancelToken, Event, PanelId, PreviewError, ViewerBody, ViewerId, ViewerMode, ViewerRequest, ViewerView, ZoneAct,
    ZoneKey, ZoneKind,
};
use commander_testing::{FakeContent, FakeDesktop, FakeFolderSource, FakePreviews, Gate, MemoryZoneFiles, Node};

use super::*;
use crate::engine::{LIMITS, Limits};
use crate::testing::{
    Setup, cursor_on, engine_with_mac, home, next_event, next_quick_view, open_left, open_new_zone, open_stick, root,
    zone_info,
};
use crate::viewer::wakes::Rest;

const GUARD: Duration = Duration::from_secs(10);
const PDF: &[u8] = b"%PDF-1.7\n";
/// Bytes of no kind that is known.
const BYTES: &[u8] = b"\x01\x02\0\x03";

/// The files of `home`, each with its bytes, the left cursor on the first.
fn over(files: &[(&str, &[u8])], previews: &Arc<FakePreviews>, limits: Limits) -> (Setup, Arc<FakeContent>) {
    let content = Arc::new(FakeContent::new());
    let names: Vec<String> = files.iter().map(|(name, _)| format!("home/{name}")).collect();
    let tree: Vec<Node<'_>> = names.iter().map(|name| Node::File(name, 5)).collect();
    for (name, bytes) in files {
        content.put(&home().join(name), bytes);
    }
    let setup = engine_with_mac(
        &tree,
        Arc::clone(&content),
        Arc::clone(previews),
        Arc::new(FakeDesktop::new().with_app("Preview")),
        limits,
    );
    assert!(setup.engine.wait_idle(GUARD));
    cursor_on(&setup, files[0].0);
    (setup, content)
}

/// Asks until `is_so`, for what no event tells; a guard, never a timing assumption.
fn until(what: &str, is_so: impl Fn() -> bool) {
    let deadline = Instant::now() + GUARD;
    while !is_so() {
        assert!(Instant::now() < deadline, "not within {GUARD:?}: {what}");
        std::thread::yield_now();
    }
}

fn full(setup: &Setup) -> ViewerView {
    setup.engine.snapshot().unwrap().viewer.expect("a viewer")
}

fn quick(setup: &Setup) -> ViewerView {
    setup.engine.snapshot().unwrap().quick_view.expect("the quick view is on")
}

/// Waits until the worker of `viewer` did all it was asked for.
fn settle(setup: &Setup, viewer: ViewerId) {
    until("the worker is idle", || {
        let mut state = setup.engine.inner().state.lock_lenient();
        state.viewers.current(viewer).expect("it is shown").mailbox.is_idle()
    });
}

fn set_mode(setup: &Setup, viewer: ViewerId, mode: ViewerMode) {
    setup.engine.viewer(ViewerRequest::SetMode { viewer, mode }).unwrap();
}

/// F3, then the info, once all that it asks for came.
fn info_of_left(setup: &Setup) -> ViewerView {
    open_left(setup);
    let viewer = full(setup).viewer;
    settle(setup, viewer);
    set_mode(setup, viewer, ViewerMode::Info);
    settle(setup, viewer);
    let view = full(setup);
    assert_eq!(view.mode, ViewerMode::Info);
    view
}

fn preview_of(view: &ViewerView) -> Option<&str> {
    match &view.body {
        ViewerBody::Info { preview, .. } => preview.as_deref(),
        other => unreachable!("no info: {other:?}"),
    }
}

fn has_app(view: &ViewerView) -> bool {
    view.facts.iter().any(|fact| fact.label == core_text(VIEWER_FACT_APP))
}

/// How many threads of the files left are not back.
fn away(setup: &Setup) -> usize {
    setup.engine.inner().state.lock_lenient().viewers.away()
}

fn held() -> (Arc<FakePreviews>, Arc<Gate>) {
    let (previews, gate) = FakePreviews::of(4, 3).held();
    (Arc::new(previews), gate)
}

mod negative {
    use super::*;

    #[test]
    fn no_preview_is_asked_for_a_page_a_phones_file_or_a_file_in_the_cloud() {
        let png: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x04\0\0\0\x03";
        let ours: [(&str, &[u8]); 7] = [
            ("page.html", b"<p>a</p>"),
            ("readme.md", b"# a"),
            ("note.txt", b"a"),
            ("table.csv", b"a,b"),
            ("data.json", b"{}"),
            ("data.xml", b"<a/>"),
            ("photo.png", png),
        ];
        let previews = Arc::new(FakePreviews::of(4, 3));
        for file in ours {
            let (setup, _) = over(&[file], &previews, LIMITS);
            assert_eq!(preview_of(&info_of_left(&setup)), None, "{}", file.0);
        }

        let (setup, content) = over(&[("a.pdf", PDF)], &previews, LIMITS);
        content.with_facts(&home().join("a.pdf"), |facts| facts.in_the_cloud = true);
        assert_eq!(preview_of(&info_of_left(&setup)), None);

        // The disk has a file at the very path of the phone's.
        content.put(&root().join("b.pdf"), PDF);
        setup.zones.set_files(&ZoneKey::new("phone:1"), Arc::new(MemoryZoneFiles::new(&[("/disk/b.pdf", PDF)])));
        let source = FakeFolderSource::new(&root(), &[Node::File("b.pdf", 9)]).unwrap();
        open_new_zone(&setup, zone_info("phone:1", ZoneKind::Phone, root()), source);
        cursor_on(&setup, "b.pdf");
        let view = info_of_left(&setup);
        assert_eq!((view.name.as_str(), preview_of(&view)), ("b.pdf", None));
        assert!(view.facts.iter().any(|fact| fact.value == core_text(VIEWER_KIND_DRAWN)), "it was read");

        assert_eq!(previews.thumbnails().len(), 0);
    }

    #[test]
    fn the_quick_view_asks_none_for_a_link() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let (setup, content) = over(&[("link", b""), ("a.pdf", PDF)], &previews, LIMITS);
        content.link(&home().join("link"), Path::new("a.pdf"));

        setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
        settle(&setup, quick(&setup).viewer);

        assert_eq!((preview_of(&quick(&setup)), previews.thumbnails().len()), (None, 0));
    }

    #[test]
    fn the_quick_view_asks_none_for_a_file_in_the_cloud() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let (setup, content) = over(&[("a.pdf", PDF)], &previews, LIMITS);
        content.with_facts(&home().join("a.pdf"), |facts| facts.in_the_cloud = true);

        setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
        settle(&setup, quick(&setup).viewer);

        assert_eq!((preview_of(&quick(&setup)), previews.thumbnails().len()), (None, 0));
    }

    #[test]
    fn a_file_that_became_a_link_since_it_was_read_is_not_asked_about() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let (setup, content) = over(&[("data.bin", BYTES), ("a.pdf", PDF)], &previews, LIMITS);
        open_left(&setup);
        let viewer = full(&setup).viewer;
        settle(&setup, viewer);
        content.link(&home().join("data.bin"), Path::new("a.pdf"));

        set_mode(&setup, viewer, ViewerMode::Info);
        settle(&setup, viewer);

        assert_eq!((preview_of(&full(&setup)), previews.thumbnails().len()), (None, 0));
    }

    #[test]
    fn a_preview_that_does_not_come_leaves_the_info() {
        for error in [PreviewError::Silent, PreviewError::Unreadable, PreviewError::TooLarge] {
            let previews = Arc::new(FakePreviews::refusing(error));
            let (setup, _) = over(&[("a.pdf", PDF)], &previews, LIMITS);

            open_left(&setup);
            settle(&setup, full(&setup).viewer);

            let views = setup.events.try_iter().filter_map(|event| match event {
                Event::ViewerChanged { viewer } => viewer.filter(|view| view.body != ViewerBody::Opening),
                _ => None,
            });
            let told: Vec<_> = views.map(|view| (has_app(&view), view.body, view.notes)).collect();
            let info = ViewerBody::Info { preview: None, quick_look: true };
            assert_eq!(told, [(false, info.clone(), Vec::new()), (true, info, Vec::new())], "nothing after its app");
            assert_eq!(previews.thumbnails(), [home().join("a.pdf")]);
        }
    }

    #[test]
    fn a_panic_of_the_service_leaves_the_info() {
        let previews = Arc::new(FakePreviews::panicking());
        let (setup, _) = over(&[("a.pdf", PDF)], &previews, LIMITS);

        assert_eq!((preview_of(&info_of_left(&setup)), previews.thumbnails().len()), (None, 1));
    }

    #[test]
    fn a_wait_for_a_preview_holds_no_reader() {
        let (previews, gate) = held();
        let (setup, _) = over(&[("a.pdf", PDF)], &previews, LIMITS);

        open_left(&setup);
        assert!(gate.wait_until_reached());

        let key = {
            let state = setup.engine.inner().state.lock_lenient();
            let zone = state.panels.get(PanelId::Left).location().zone;
            state.zones.info(zone).unwrap().key.clone()
        };
        assert!(setup.engine.inner().readers.wait(&[key], Duration::ZERO, &CancelToken::new()), "nobody reads");
        gate.open();
    }

    #[test]
    fn no_thumbnail_is_asked_for_a_file_named_as_what_the_viewer_shows_whatever_its_bytes_say() {
        let (page, nul): (&[u8], &[u8]) = (b"%PDF-<html><img src=x></html>", b"<h1>a</h1>\0");
        let files = [
            ("a.html", page),
            ("a.HTML", page),
            ("b.html", nul),
            ("b.md", nul),
            ("a.svg", nul),
            ("a.xhtml", nul),
            ("a.webarchive", b"bplist00"),
            ("a.txt", page),
            ("a.png", page),
        ];
        let previews = Arc::new(FakePreviews::of(4, 3));
        for file in files {
            let (setup, _) = over(&[file], &previews, LIMITS);
            let view = info_of_left(&setup);
            assert_eq!((preview_of(&view), has_app(&view)), (None, true), "{}", file.0);
            assert_eq!(previews.thumbnails().len(), 0, "{}", file.0);
        }
    }

    #[test]
    fn the_quick_view_asks_none_for_a_page_with_the_bytes_of_a_pdf() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let (setup, _) = over(&[("a.html", b"%PDF-<html></html>")], &previews, LIMITS);

        setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
        settle(&setup, quick(&setup).viewer);

        assert_eq!((preview_of(&quick(&setup)), has_app(&quick(&setup))), (None, true));
        assert_eq!(previews.thumbnails().len(), 0);
    }

    #[test]
    fn no_thumbnail_is_asked_for_when_the_link_or_its_target_is_named_as_a_page() {
        for (link, target) in [("link.html", "a.pdf"), ("link.pdf", "a.html")] {
            let previews = Arc::new(FakePreviews::of(4, 3));
            let (setup, content) = over(&[(link, b""), (target, PDF)], &previews, LIMITS);
            content.link(&home().join(link), Path::new(target));

            let view = info_of_left(&setup);

            assert_eq!((view.name.as_str(), preview_of(&view)), (target, None));
            assert_eq!(previews.thumbnails().len(), 0, "{link}");
        }
    }

    // In the tests of a held thumbnail the gate stays closed: the wait ends by its token alone.

    #[test]
    fn another_mode_gives_a_thumbnail_up_and_the_info_asks_for_it_anew() {
        let (previews, gate) = held();
        let (setup, _) = over(&[("a.pdf", PDF)], &previews, LIMITS);
        open_left(&setup);
        assert!(gate.wait_until_reached());
        let viewer = full(&setup).viewer;

        set_mode(&setup, viewer, ViewerMode::Hex);
        settle(&setup, viewer);

        assert!(matches!(full(&setup).body, ViewerBody::Hex(_)));
        set_mode(&setup, viewer, ViewerMode::Info);
        gate.open();
        settle(&setup, viewer);
        assert!(preview_of(&full(&setup)).is_some());
        assert_eq!(previews.thumbnails().len(), 2);
    }

    #[test]
    fn a_reload_gives_a_thumbnail_up() {
        let (previews, gate) = held();
        let (setup, _) = over(&[("a.pdf", PDF)], &previews, LIMITS);
        open_left(&setup);
        assert!(gate.wait_until_reached());

        setup.engine.viewer(ViewerRequest::Reload { viewer: full(&setup).viewer }).unwrap();

        until("it is asked for anew", || previews.thumbnails().len() == 2);
        gate.open();
    }

    #[test]
    fn the_next_file_of_the_quick_view_gives_a_thumbnail_up() {
        let (previews, gate) = held();
        let rest = Arc::new(Gate::new());
        rest.open();
        let limits = Limits { quick_rest: Rest::Until(rest), ..LIMITS };
        let (setup, _) = over(&[("a.pdf", PDF), ("b.pdf", PDF)], &previews, limits);
        setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
        assert!(gate.wait_until_reached());

        cursor_on(&setup, "b.pdf");

        until("the next one is asked for", || previews.thumbnails().len() == 2);
        until("the first one is back", || away(&setup) == 0);
        assert_eq!(previews.thumbnails(), [home().join("a.pdf"), home().join("b.pdf")]);
        gate.open();
    }

    #[test]
    fn a_close_gives_a_thumbnail_up() {
        let (previews, gate) = held();
        let (setup, _) = over(&[("a.pdf", PDF)], &previews, LIMITS);
        open_left(&setup);
        assert!(gate.wait_until_reached());

        setup.engine.viewer(ViewerRequest::Close).unwrap();

        until("its thread is back", || away(&setup) == 0);
        assert!(setup.engine.wait_idle(GUARD));
    }

    #[test]
    fn an_eject_gives_a_thumbnail_up() {
        let (previews, gate) = held();
        let (setup, content) = over(&[("a.txt", b"a")], &previews, LIMITS);
        content.put(Path::new("/Volumes/STICK/a.pdf"), PDF);
        let zone = open_stick(&setup, &[Node::File("a.pdf", 9)]);
        open_left(&setup);
        assert!(gate.wait_until_reached());

        setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

        next_event(
            &setup.events,
            |event| matches!(event, Event::ZonesChanged { zones } if !zones.iter().any(|shown| shown.id == zone)),
        );
        until("its thread is back", || away(&setup) == 0);
        assert!(setup.engine.wait_idle(GUARD));
    }

    #[test]
    fn a_quit_gives_a_thumbnail_up() {
        for request in [ViewerRequest::Open { panel: PanelId::Left }, ViewerRequest::ToggleQuickView] {
            let (previews, gate) = held();
            let (setup, _) = over(&[("a.pdf", PDF)], &previews, LIMITS);
            setup.engine.viewer(request).unwrap();
            assert!(gate.wait_until_reached());

            setup.engine.shutdown();

            assert!(setup.engine.wait_idle(Duration::ZERO), "its thread ended within the shutdown");
        }
    }

    #[test]
    fn a_thumbnail_that_comes_after_another_mode_was_shown_is_dropped() {
        let (previews, gate) = FakePreviews::of(4, 3).deaf().held();
        let previews = Arc::new(previews);
        let (setup, _) = over(&[("a.pdf", PDF)], &previews, LIMITS);
        open_left(&setup);
        assert!(gate.wait_until_reached());
        let viewer = full(&setup).viewer;
        set_mode(&setup, viewer, ViewerMode::Hex);

        gate.open();
        settle(&setup, viewer);

        set_mode(&setup, viewer, ViewerMode::Info);
        settle(&setup, viewer);
        assert!(preview_of(&full(&setup)).is_some());
        assert_eq!(previews.thumbnails().len(), 2, "the info asked anew");
    }

    #[test]
    fn a_cursor_that_walks_over_fifty_files_leaves_one_thread_behind_and_is_never_refused() {
        let names: Vec<String> = (0..50).map(|at| format!("{at:02}.pdf")).collect();
        let files: Vec<(&str, &[u8])> = names.iter().map(|name| (name.as_str(), PDF)).collect();
        // The worst there may be: a thumbnail that goes on after its cancel.
        let (previews, gate) = FakePreviews::of(4, 3).deaf().held();
        let previews = Arc::new(previews);
        let rest = Arc::new(Gate::new());
        rest.open();
        // The patience never ends here: a file that waited for a held thread would wait for good.
        let patience = Rest::Until(Arc::new(Gate::new()));
        let limits = Limits { quick_rest: Rest::Until(rest), patience, ..LIMITS };
        let (setup, _) = over(&files, &previews, limits);
        setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
        assert!(gate.wait_until_reached());

        for name in &names[1..] {
            cursor_on(&setup, name);
            loop {
                let view = next_quick_view(&setup).unwrap();
                if view.name == *name && view.body != ViewerBody::Opening {
                    assert_eq!(preview_of(&view), None);
                    break;
                }
            }
        }

        until("the others are back", || away(&setup) == 1);
        until("the last one has its app", || has_app(&quick(&setup)));
        assert_eq!(previews.thumbnails(), [home().join("00.pdf")]);
        gate.open();
        until("the last one has its own", || preview_of(&quick(&setup)).is_some());
        assert_eq!(previews.thumbnails(), [home().join("00.pdf"), home().join("49.pdf")]);
    }

    #[test]
    fn another_mode_does_not_wait_for_the_turn_of_a_preview_which_is_asked_for_once_the_info_is_back() {
        let (previews, gate) = held();
        let (setup, _) = over(&[("a.pdf", PDF)], &previews, LIMITS);
        setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
        assert!(gate.wait_until_reached());
        open_left(&setup);
        let viewer = full(&setup).viewer;
        let waits = || setup.engine.inner().state.lock_lenient().viewers.has_kept_a_thumbnail_waiting();
        until("the second one waits for its turn", waits);

        set_mode(&setup, viewer, ViewerMode::Hex);
        settle(&setup, viewer);

        assert!(matches!(full(&setup).body, ViewerBody::Hex(_)));
        set_mode(&setup, viewer, ViewerMode::Info);
        gate.open();
        settle(&setup, viewer);
        assert!(preview_of(&full(&setup)).is_some());
        assert_eq!(previews.thumbnails().len(), 2, "one for each viewer");
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_app_is_told_while_the_thumbnail_of_another_file_is_waited_for() {
        let (previews, gate) = held();
        // The quick view stays on its first file.
        let limits = Limits { quick_rest: Rest::Until(Arc::new(Gate::new())), ..LIMITS };
        let (setup, _) = over(&[("a.pdf", PDF), ("b.pdf", PDF)], &previews, limits);
        setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
        assert!(gate.wait_until_reached());
        cursor_on(&setup, "b.pdf");

        open_left(&setup);

        until("its app is told", || has_app(&full(&setup)));
        assert_eq!((full(&setup).name.as_str(), preview_of(&full(&setup))), ("b.pdf", None));
        assert_eq!(previews.thumbnails(), [home().join("a.pdf")]);
        gate.open();
    }

    #[test]
    fn unknown_bytes_have_theirs_once_their_info_is_shown_and_are_asked_about_once() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let (setup, _) = over(&[("data.bin", BYTES)], &previews, LIMITS);
        open_left(&setup);
        let viewer = full(&setup).viewer;
        settle(&setup, viewer);
        assert_eq!((full(&setup).mode, previews.thumbnails().len()), (ViewerMode::Hex, 0));

        for _ in 0..2 {
            set_mode(&setup, viewer, ViewerMode::Info);
            settle(&setup, viewer);
            assert!(preview_of(&full(&setup)).is_some());
            set_mode(&setup, viewer, ViewerMode::Hex);
            settle(&setup, viewer);
        }

        assert_eq!(previews.thumbnails(), [home().join("data.bin")]);
    }

    #[test]
    fn a_file_read_again_is_asked_about_again() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let (setup, _) = over(&[("a.pdf", PDF)], &previews, LIMITS);
        let first = info_of_left(&setup);

        setup.engine.viewer(ViewerRequest::Reload { viewer: first.viewer }).unwrap();
        settle(&setup, first.viewer);

        let again = full(&setup);
        assert!(preview_of(&again).is_some_and(|address| Some(address) != preview_of(&first)));
        assert_eq!(previews.thumbnails().len(), 2);
    }
}
