//! The Quick Look panel of macOS on the file shown: opened by the user's own press on what is there now, and gone with
//! the file, whatever ends it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    BrowseStep, CommandError, ContentError, CoreKey, Desktop, DesktopError, Event, PanelId, Previews,
    VIEWER_FAILED_GONE, VIEWER_FAILED_PERMISSION, VIEWER_FAILED_UNREADABLE, VIEWER_QUICK_LOOK_FAILED,
    VIEWER_QUICK_LOOK_PHONE, ViewerBody, ViewerId, ViewerMode, ViewerRequest, ZoneAct, core_text,
};
use commander_testing::{FakeContent, FakeDesktop, FakePreviews, MemoryZoneFiles, Node};

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_with_desktop, engine_with_mac, next_event, root,
};
use crate::viewer::helpers::*;
use crate::viewer_links::{another, said};

const FILES: &[Node<'_>] = &[
    Node::File("home/a.txt", 5),
    Node::File("home/b.txt", 6),
    Node::File("home/doc.pdf", 9),
    Node::File("home/one.png", 5),
    Node::File("home/readme.md", 5),
    Node::File("home/two.png", 5),
    Node::Folder("home/docs"),
];

fn in_home(name: &str) -> PathBuf {
    root().join("home").join(name)
}

/// `home` over `content`, whose files the panel of `desktop` shows.
fn listed_to(desktop: Arc<dyn Desktop>, content: FakeContent) -> Setup {
    let setup = listed_by(content, |content| engine_with_desktop(FILES, content, desktop));
    setup.content.put(&in_home("readme.md"), b"[b](b.txt)\n");
    setup.content.put(&in_home("one.png"), &png(1, 1));
    setup.content.put(&in_home("two.png"), &png(2, 2));
    setup
}

fn listed_with_panel() -> (Setup, Arc<FakeDesktop>) {
    let desktop = Arc::new(FakeDesktop::new());
    (listed_to(Arc::clone(&desktop) as _, FakeContent::new()), desktop)
}

/// Opens `name` and waits until it is read.
fn opened(setup: &Setup, name: &str) -> ViewerId {
    open_file(setup, name);
    settled(setup).viewer
}

fn quick_look(setup: &Setup, viewer: ViewerId) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::QuickLook { viewer })
}

/// Opens the panel on the file `name` of `home`.
fn looked_at(setup: &Setup, desktop: &FakeDesktop, name: &str) -> ViewerId {
    let viewer = opened(setup, name);
    quick_look(setup, viewer).unwrap();
    assert!(desktop.wait_until_panel_did(1));
    assert_eq!(desktop.panel(), [Some(in_home(name))]);
    viewer
}

/// A Mac whose panel makes who asks for it panic.
struct Panicking;

impl Desktop for Panicking {
    fn copy_text(&self, _: &str) -> Result<(), DesktopError> {
        Err(DesktopError::Refused)
    }

    fn open_address(&self, _: &str) -> Result<(), DesktopError> {
        Err(DesktopError::Refused)
    }

    fn default_app(&self, _: &Path) -> Option<String> {
        None
    }

    fn show_quick_look(&self, _: &Path) -> Result<(), DesktopError> {
        std::panic::resume_unwind(Box::new("the panel was told to panic"));
    }

    fn close_quick_look(&self) {}
}

mod negative {
    use super::*;

    #[test]
    fn quick_look_is_refused_with_the_quick_views_id() {
        let (setup, desktop) = listed_with_panel();
        cursor_on(&setup, PanelId::Left, "a.txt");
        setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
        let shown = next_event(
            &setup.events,
            |event| matches!(event, Event::QuickViewChanged { quick_view: Some(view) } if view.body != ViewerBody::Opening),
        );
        let Event::QuickViewChanged { quick_view: Some(view) } = shown else { unreachable!("only it is awaited") };

        assert_eq!(quick_look(&setup, view.viewer), Err(CommandError::UnknownViewer));
        setup.engine.viewer(ViewerRequest::SetMode { viewer: view.viewer, mode: ViewerMode::Info }).unwrap();
        let info = setup.engine.snapshot().unwrap().quick_view.unwrap().body;
        assert_eq!(info, ViewerBody::Info { preview: None, quick_look: false }, "nor is it offered");

        setup.engine.shutdown();
        assert_eq!(desktop.panel(), []);
    }

    #[test]
    fn quick_look_of_a_closed_viewer_is_refused() {
        let (setup, desktop) = listed_with_panel();
        let viewer = opened(&setup, "a.txt");
        close(&setup).unwrap();

        assert_eq!(quick_look(&setup, viewer), Err(CommandError::UnknownViewer));

        setup.engine.shutdown();
        assert_eq!(desktop.panel(), []);
    }

    #[test]
    fn quick_look_of_a_phones_file_says_so() {
        let (setup, desktop) = listed_with_panel();
        let source = phone_source(&[Node::File("photo.txt", 3)]);
        open_phone(&setup, source, MemoryZoneFiles::new(&[(root().join("photo.txt").to_str().unwrap(), b"abc")]));
        let viewer = opened(&setup, "photo.txt");
        set_mode(&setup, viewer, ViewerMode::Info).unwrap();
        assert_eq!(settled(&setup).body, info_of_a_phone());

        quick_look(&setup, viewer).unwrap();

        assert_eq!(said(&setup), core_text(VIEWER_QUICK_LOOK_PHONE));
        setup.engine.shutdown();
        assert_eq!(desktop.panel(), []);
    }

    #[test]
    fn a_panel_that_fails_is_said() {
        let desktops: [Arc<dyn Desktop>; 3] =
            [Arc::new(FakeDesktop::failing()), Arc::new(FakeDesktop::refusing()), Arc::new(Panicking)];
        for desktop in desktops {
            let setup = listed_to(desktop, FakeContent::new());
            let viewer = opened(&setup, "a.txt");

            quick_look(&setup, viewer).unwrap();

            assert_eq!(said(&setup), core_text(VIEWER_QUICK_LOOK_FAILED));
            let view = shown(&setup).unwrap();
            assert_eq!((view.viewer, unasked(view.body)), (viewer, a_text("hello")), "the file stays as it was shown");
        }
    }

    #[test]
    fn a_disk_that_does_not_answer_never_opens_the_panel() {
        let (setup, desktop) = listed_with_panel();
        let viewer = opened(&setup, "a.txt");
        let gate = setup.content.stop_answering();

        quick_look(&setup, viewer).unwrap();
        assert!(gate.wait_until_reached(), "the file is looked at first");
        assert_eq!(desktop.panel(), []);
        close(&setup).unwrap();
        gate.open();

        published_to_the_end(&setup);
        assert_eq!(desktop.panel(), []);
    }

    #[test]
    fn what_is_not_there_any_more_is_said_and_not_shown() {
        type Change = fn(&FakeContent, &Path);
        let changes: [(Change, CoreKey); 4] = [
            (|content, file| content.fail(file, ContentError::NotFound), VIEWER_FAILED_GONE),
            (|content, file| content.fail(file, ContentError::PermissionDenied), VIEWER_FAILED_PERMISSION),
            (|content, file| content.fail(file, ContentError::Failed), VIEWER_FAILED_UNREADABLE),
            (|content, file| content.link(file, Path::new("b.txt")), VIEWER_FAILED_GONE),
        ];
        for (change, reason) in changes {
            let (setup, desktop) = listed_with_panel();
            let viewer = opened(&setup, "a.txt");
            change(&setup.content, &in_home("a.txt"));

            quick_look(&setup, viewer).unwrap();

            assert_eq!(said(&setup), core_text(reason));
            let view = shown(&setup).unwrap();
            assert_eq!(unasked(view.body), a_text("hello"), "what was read stays");
            setup.engine.shutdown();
            assert_eq!(desktop.panel(), []);
        }
    }

    #[test]
    fn a_panel_that_opens_after_the_viewer_is_closed_is_closed_too() {
        let (desktop, gate) = FakeDesktop::held();
        let desktop = Arc::new(desktop);
        let setup = listed_to(Arc::clone(&desktop) as _, FakeContent::new());
        let viewer = opened(&setup, "a.txt");
        quick_look(&setup, viewer).unwrap();
        assert!(gate.wait_until_reached());

        close(&setup).unwrap();
        assert_eq!(desktop.panel(), [], "the close waits for nobody");
        gate.open();

        assert!(desktop.wait_until_panel_did(2));
        assert_eq!(desktop.panel(), [Some(in_home("a.txt")), None]);
    }

    #[test]
    fn a_panel_that_fails_after_the_viewer_is_closed_says_nothing() {
        let (desktop, gate) = FakeDesktop::failing_when_open();
        let desktop = Arc::new(desktop);
        let setup = listed_to(Arc::clone(&desktop) as _, FakeContent::new());
        let viewer = opened(&setup, "a.txt");
        quick_look(&setup, viewer).unwrap();
        assert!(gate.wait_until_reached());

        close(&setup).unwrap();
        gate.open();

        assert_eq!(published_to_the_end(&setup), [None]);
        assert_eq!(desktop.panel(), []);
    }

    #[test]
    fn a_viewer_that_opened_no_panel_closes_none() {
        let (setup, desktop) = listed_with_panel();
        opened(&setup, "a.txt");

        close(&setup).unwrap();
        while next_viewer(&setup).is_some() {}
        opened(&setup, "b.txt");

        setup.engine.shutdown();
        assert_eq!(desktop.panel(), []);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_panel_opens_on_a_file_in_each_mode_and_on_a_folder() {
        let (setup, desktop) = listed_with_panel();
        let viewer = opened(&setup, "a.txt");
        for (count, mode) in [ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info].into_iter().enumerate() {
            set_mode(&setup, viewer, mode).unwrap();
            quick_look(&setup, viewer).unwrap();
            assert!(desktop.wait_until_panel_did(count + 1), "{mode:?}");
        }
        assert_eq!(desktop.panel(), vec![Some(in_home("a.txt")); 3], "it stays open from mode to mode");
        let view = shown(&setup).unwrap();
        assert_eq!((view.mode, view.body), (ViewerMode::Info, info()));

        open_file(&setup, "docs");
        let folder = another(&setup, viewer);
        assert_eq!(folder.body, info());
        quick_look(&setup, folder.viewer).unwrap();

        assert!(desktop.wait_until_panel_did(5));
        assert_eq!(desktop.panel()[3..], [None, Some(in_home("docs"))]);
        assert!(shown(&setup).unwrap().said.is_none());
    }

    #[test]
    fn the_panel_opens_on_a_file_that_is_in_the_cloud() {
        let (setup, desktop) = listed_with_panel();
        setup.content.with_facts(&in_home("a.txt"), |facts| facts.in_the_cloud = true);

        looked_at(&setup, &desktop, "a.txt");
    }

    #[test]
    fn a_read_again_keeps_the_panel_open() {
        let (setup, desktop) = listed_with_panel();
        let viewer = looked_at(&setup, &desktop, "a.txt");

        reload(&setup, viewer).unwrap();
        settled(&setup);

        assert_eq!(desktop.panel(), [Some(in_home("a.txt"))]);
    }

    #[test]
    fn the_panel_is_closed_with_the_viewer() {
        type End = fn(&Setup, ViewerId);
        let ask = |setup: &Setup, request: ViewerRequest| setup.engine.viewer(request).unwrap();
        let ends: [(&str, &str, End); 5] = [
            ("a close", "a.txt", |setup, _| close(setup).unwrap()),
            ("another file", "a.txt", |setup, _| open_file(setup, "b.txt")),
            ("the next picture", "one.png", |setup, viewer| {
                setup.engine.viewer(ViewerRequest::Browse { viewer, step: BrowseStep::Next }).unwrap();
            }),
            ("a link", "readme.md", |setup, viewer| {
                setup.engine.viewer(ViewerRequest::Follow { viewer, link: 0 }).unwrap();
            }),
            ("the app's end", "a.txt", |setup, _| setup.engine.shutdown()),
        ];
        for (way, name, end) in ends {
            let (setup, desktop) = listed_with_panel();
            let viewer = looked_at(&setup, &desktop, name);

            end(&setup, viewer);

            assert!(desktop.wait_until_panel_did(2), "{way}");
            setup.engine.shutdown();
            assert_eq!(desktop.panel(), [Some(in_home(name)), None], "{way}");
        }

        // The way back.
        let (setup, desktop) = listed_with_panel();
        let document = opened(&setup, "readme.md");
        ask(&setup, ViewerRequest::Follow { viewer: document, link: 0 });
        let viewer = another(&setup, document).viewer;
        quick_look(&setup, viewer).unwrap();
        assert!(desktop.wait_until_panel_did(1));
        ask(&setup, ViewerRequest::Back { viewer });
        assert!(desktop.wait_until_panel_did(2));
        assert_eq!(desktop.panel(), [Some(in_home("b.txt")), None]);
    }

    #[test]
    fn the_panel_is_closed_when_its_disk_is_gone() {
        let (setup, desktop) = listed_with_panel();
        open_docs_of_the_stick(&setup, stick_source(&[Node::File("docs/a.txt", 5)]));
        let viewer = settled(&setup).viewer;
        quick_look(&setup, viewer).unwrap();
        assert!(desktop.wait_until_panel_did(1));

        setup.zones.remove(&stick_key());

        assert!(desktop.wait_until_panel_did(2));
        assert_eq!(desktop.panel(), [Some(stick_root().join("docs")), None]);
    }

    #[test]
    fn an_eject_closes_the_panel_first() {
        let (setup, desktop) = listed_with_panel();
        setup.content.put(&stick_root().join("note.txt"), b"abc");
        let zone = plug(&setup, Arc::new(stick_source(&[Node::File("note.txt", 3)])));
        open_zone(&setup, zone);
        let viewer = opened(&setup, "note.txt");
        quick_look(&setup, viewer).unwrap();
        assert!(desktop.wait_until_panel_did(1));
        // A reader that does not leave: the eject waits for it.
        let gate = setup.content.stop_answering();
        reload(&setup, viewer).unwrap();
        assert!(gate.wait_until_reached());

        setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

        assert_eq!(desktop.panel(), [Some(stick_root().join("note.txt")), None], "before the wait for the readers");
        gate.open();
        next_event(
            &setup.events,
            |event| matches!(event, Event::ZonesChanged { zones } if zones.iter().all(|zone| zone.name != "STICK")),
        );
        assert_eq!(setup.zones.acts(), [(stick_key(), ZoneAct::Eject)]);
        assert_eq!(desktop.panel().len(), 2);
    }

    #[test]
    fn the_panel_does_not_wait_for_the_walk_of_a_folder() {
        let (setup, desktop) = listed_with_panel();
        let (source, gate) = stick_source(&[Node::File("docs/a.txt", 5)]).with_held("docs");
        open_docs_of_the_stick(&setup, source);
        let before = settled(&setup);
        assert!(gate.wait_until_reached());

        quick_look(&setup, before.viewer).unwrap();

        // The gate stays closed: the panel opens all the same, and the walk is begun again.
        assert!(desktop.wait_until_panel_did(1));
        assert_eq!(shown(&setup), Some(before.clone()));
        gate.open();
        let holds = |view: &commander_core::ViewerView| view.facts.len() > before.facts.len();
        let counted = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(holds).unwrap();
        assert_eq!((&counted.body, &counted.notes, counted.said), (&info(), &before.notes, None));
    }

    #[test]
    fn the_panel_does_not_wait_for_the_thumbnail_which_comes_after_it() {
        let (previews, gate) = FakePreviews::of(724, 1_024).held();
        let previews: Arc<dyn Previews> = Arc::new(previews);
        let desktop = Arc::new(FakeDesktop::new());
        let to = Arc::clone(&desktop) as _;
        let setup = listed_by(FakeContent::new(), |content| engine_with_mac(FILES, content, previews, to));
        setup.content.put(&in_home("doc.pdf"), b"%PDF-1.7\n");
        let viewer = opened(&setup, "doc.pdf");
        assert!(gate.wait_until_reached());

        quick_look(&setup, viewer).unwrap();

        assert!(desktop.wait_until_panel_did(1));
        assert_eq!(shown(&setup).unwrap().body, info());
        gate.open();
        let has_preview = |body: &ViewerBody| matches!(body, ViewerBody::Info { preview: Some(_), quick_look: true });
        while !has_preview(&next_viewer(&setup).unwrap().body) {}
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_press_after_a_failed_one_takes_back_what_was_said() {
        let (setup, desktop) = listed_with_panel();
        let viewer = opened(&setup, "a.txt");
        let bytes = b"hello";
        setup.content.fail(&in_home("a.txt"), ContentError::NotFound);
        quick_look(&setup, viewer).unwrap();
        assert_eq!(said(&setup), core_text(VIEWER_FAILED_GONE));
        setup.content.put(&in_home("a.txt"), bytes);

        quick_look(&setup, viewer).unwrap();

        assert!(desktop.wait_until_panel_did(1));
        assert_eq!(shown(&setup).unwrap().said, None);
    }
}
