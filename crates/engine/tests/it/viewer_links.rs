//! The links of a document: a file of its folder opens in the viewer and leads back, an address of the web is asked
//! about before the browser gets it, and any other link is said not to be opened.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use commander_core::{
    AgentPlace, AnswerKey, Answerer, Block, BrowseStep, CommandError, ContentError, CoreKey, Inline, OpenedBy,
    QuestionBody, QuestionView, Text, TextArg, VIEWER_FAILED_GONE, VIEWER_FAILED_PHONE_TOO_LARGE,
    VIEWER_FAILED_UNREADABLE, VIEWER_LINK_FAILED, VIEWER_LINK_MAIL_FAILED, VIEWER_LINK_OUTSIDE, VIEWER_LINK_REFUSED,
    VIEWER_NOTE_CHANGED, ViewerBody, ViewerId, ViewerMode, ViewerPlace, ViewerRequest, ViewerView, core_text,
};
use commander_engine::Served;
use commander_testing::{FakeContent, FakeDesktop, Gate, MemoryZoneFiles, Node};

use crate::support::{Setup, assert_no_event_before_the_barrier, engine_with_desktop, root, until};
use crate::viewer::helpers::*;

const FILES: &[Node<'_>] = &[
    Node::File("home/a.txt", 5),
    Node::File("home/link.md", 5),
    Node::File("home/photo.png", 5),
    Node::File("home/readme.md", 5),
    Node::Folder("home/docs"),
];
const WEB: &str = "https://ok.example/a?b=c#d";
/// How many files the way back holds.
const VIEWER_BACK: usize = 32;

fn in_home(name: &str) -> PathBuf {
    root().join("home").join(name)
}

/// A document of these links, each a paragraph: the number of a link is its place.
fn linking(links: &[&str]) -> String {
    links.iter().map(|link| ["[a link](<", link, ">)\n\n"].concat()).collect()
}

/// `home/readme.md` with `links`, listed over `content` and `desktop`; around it `b.md`, `docs/a.md`, which leads up to
/// it, and a file outside of the folder.
fn listed_on(content: FakeContent, desktop: FakeDesktop, links: &[&str]) -> (Setup, Arc<FakeDesktop>) {
    let desktop = Arc::new(desktop);
    let given = Arc::clone(&desktop);
    let setup = listed_by(content, |content| engine_with_desktop(FILES, content, given));
    setup.content.put(&in_home("readme.md"), linking(links).as_bytes());
    setup.content.put(&in_home("b.md"), b"# B\n\n[itself](b.md)\n");
    setup.content.put(&in_home("photo.png"), &png(3, 4));
    setup.content.put(&in_home("docs/a.md"), b"# A\n\n[up](../readme.md)\n\n![p](../photo.png)\n");
    setup.content.put(&root().join("outside/secret.txt"), b"secret");
    (setup, desktop)
}

fn opened_on(content: FakeContent, desktop: FakeDesktop, links: &[&str]) -> (Setup, Arc<FakeDesktop>, ViewerId) {
    let (setup, desktop) = listed_on(content, desktop, links);
    open_file(&setup, "readme.md");
    let viewer = first_shown(&setup).viewer;
    (setup, desktop, viewer)
}

fn opened_with(links: &[&str]) -> (Setup, Arc<FakeDesktop>, ViewerId) {
    opened_on(FakeContent::new(), FakeDesktop::new(), links)
}

fn follow(setup: &Setup, viewer: ViewerId, link: u32) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::Follow { viewer, link })
}

fn back(setup: &Setup, viewer: ViewerId) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::Back { viewer })
}

/// Follows the link and waits until another file is shown.
fn followed(setup: &Setup, viewer: ViewerId, link: u32) -> ViewerView {
    follow(setup, viewer, link).unwrap();
    another(setup, viewer)
}

pub(crate) fn gone_back(setup: &Setup, viewer: ViewerId) -> ViewerView {
    back(setup, viewer).unwrap();
    another(setup, viewer)
}

/// The first file shown after `viewer`, once it is read.
pub(crate) fn another(setup: &Setup, viewer: ViewerId) -> ViewerView {
    std::iter::repeat_with(|| first_shown(setup)).find(|view| view.viewer != viewer).unwrap()
}

/// What is said next.
pub(crate) fn said(setup: &Setup) -> Text {
    std::iter::repeat_with(|| next_viewer(setup).unwrap()).find_map(|view| view.said).unwrap()
}

pub(crate) fn asked(setup: &Setup) -> Option<QuestionView> {
    setup.engine.snapshot().unwrap().question
}

pub(crate) fn answer(setup: &Setup, answer: AnswerKey) {
    let question = asked(setup).expect("a question").id;
    setup.engine.answer_question(question, answer, false, Vec::new()).unwrap();
}

/// The address the question shows.
pub(crate) fn address_asked(setup: &Setup) -> Option<String> {
    let message = asked(setup)?.message?;
    message.args().values().find_map(|arg| match arg {
        TextArg::Text(address) => Some(address.clone()),
        _ => None,
    })
}

fn mode(setup: &Setup, viewer: ViewerId, mode: ViewerMode) -> ViewerView {
    set_mode(setup, viewer, mode).unwrap();
    std::iter::repeat_with(|| first_shown(setup)).find(|view| view.mode == mode).unwrap()
}

/// The address of the first picture of the document.
fn picture(view: &ViewerView) -> Option<String> {
    let ViewerBody::Markdown { document, .. } = &view.body else { unreachable!("no document: {view:?}") };
    let inlines = document.blocks.iter().filter_map(|block| match block {
        Block::Paragraph { inlines } => Some(inlines),
        _ => None,
    });
    inlines.flatten().find_map(|inline| match inline {
        Inline::Image { address, .. } => address.clone(),
        _ => None,
    })
}

fn anchor(view: &ViewerView) -> u64 {
    let ViewerBody::Text(body) = &view.body else { unreachable!("no text: {view:?}") };
    body.anchor
}

fn is_document(view: &ViewerView) -> bool {
    matches!(view.body, ViewerBody::Markdown { .. })
}

/// Nothing outside of the folder was read.
pub(crate) fn assert_nothing_outside_read(setup: &Setup) {
    let outside: Vec<_> = paths_read(setup).into_iter().filter(|path| !path.starts_with(root().join("home"))).collect();
    assert_eq!(outside, Vec::<PathBuf>::new());
}

/// The document stays as it is and says `reason`; nothing is asked, opened or read.
fn assert_said(setup: &Setup, viewer: ViewerId, link: u32, reason: CoreKey) {
    let before = (shown(setup).unwrap().body, setup.content.reads().len());

    follow(setup, viewer, link).unwrap();

    assert_eq!(said(setup), core_text(reason), "{link}");
    let view = shown(setup).unwrap();
    assert_eq!((view.viewer, view.can_go_back), (viewer, false), "{link}");
    assert_eq!((view.body, setup.content.reads().len()), before, "{link}");
    assert_eq!(asked(setup), None);
}

mod negative {
    use super::*;

    #[test]
    fn a_link_of_another_scheme_is_said_and_not_opened() {
        let links = ["javascript:alert(1)", "file:///etc/passwd", "//ok.example/x", "data:text/html,x", "/etc/passwd"];
        let (setup, desktop, viewer) = opened_with(&links);

        for link in 0..5 {
            assert_said(&setup, viewer, link, VIEWER_LINK_REFUSED);
        }

        setup.engine.shutdown();
        assert_eq!(desktop.opened(), [""; 0]);
    }

    #[test]
    fn a_link_above_the_folder_is_said() {
        let (setup, _, viewer) = opened_with(&["../outside/secret.txt", "docs/../../outside/secret.txt"]);

        for link in 0..2 {
            assert_said(&setup, viewer, link, VIEWER_LINK_REFUSED);
        }
    }

    #[test]
    fn a_link_through_a_symbolic_link_that_leads_out_is_said() {
        let (setup, _, viewer) = opened_with(&["out.txt", "way/secret.txt", "way"]);
        setup.content.link(&in_home("out.txt"), Path::new("../outside/secret.txt"));
        setup.content.link(&in_home("way"), &root().join("outside"));

        for link in 0..3 {
            assert_said(&setup, viewer, link, VIEWER_LINK_OUTSIDE);
        }

        assert_nothing_outside_read(&setup);
    }

    #[test]
    fn a_folder_whose_name_begins_as_that_of_the_root_is_outside() {
        let (setup, _, viewer) = opened_with(&["out.txt"]);
        setup.content.put(&root().join("home-2/secret.txt"), b"secret");
        setup.content.link(&in_home("out.txt"), &root().join("home-2/secret.txt"));

        assert_said(&setup, viewer, 0, VIEWER_LINK_OUTSIDE);
    }

    #[test]
    fn a_file_that_is_not_there_is_said_and_the_document_stays() {
        let (setup, _, viewer) = opened_with(&["missing.md"]);

        assert_said(&setup, viewer, 0, VIEWER_FAILED_GONE);
    }

    /// The folder in the middle of the path leads out by the third `resolve`: after that of the document's folder and
    /// that of the link.
    #[test]
    fn a_folder_that_leads_out_since_it_was_resolved_is_refused_unread() {
        let resolves = AtomicUsize::new(0);
        let content = FakeContent::new().before_resolves(move |content| {
            if resolves.fetch_add(1, Ordering::Relaxed) == 2 {
                content.put(&root().join("outside/a.md"), b"secret");
                content.link(&in_home("docs"), &root().join("outside"));
            }
        });
        let (setup, _, viewer) = opened_on(content, FakeDesktop::new(), &["docs/a.md"]);
        let before = setup.content.reads().len();

        let view = followed(&setup, viewer, 0);

        assert_eq!((view.body, view.can_go_back), (failed(VIEWER_FAILED_UNREADABLE), true));
        assert_eq!(setup.content.reads().len(), before);
        // Nor by a later look at it.
        reload(&setup, view.viewer).unwrap();
        assert_eq!(first_shown(&setup).body, failed(VIEWER_FAILED_UNREADABLE));
        assert_eq!(setup.content.reads().len(), before);
        assert!(is_document(&gone_back(&setup, view.viewer)));
    }

    #[test]
    fn a_file_that_became_a_link_between_its_look_and_its_read_is_not_read() {
        let is_swapped = AtomicBool::new(false);
        let content = FakeContent::new().before_reads(move |content| {
            let last = content.reads().last().map(|read| read.path.clone());
            if last == Some(in_home("notes.txt")) && !is_swapped.swap(true, Ordering::Relaxed) {
                content.link(&in_home("notes.txt"), &root().join("outside/secret.txt"));
            }
        });
        let (setup, _, viewer) = opened_on(content, FakeDesktop::new(), &["notes.txt"]);
        setup.content.put(&in_home("notes.txt"), b"notes");

        let view = followed(&setup, viewer, 0);

        assert_eq!(view.body, failed(VIEWER_FAILED_UNREADABLE));
        assert_nothing_outside_read(&setup);
    }

    #[test]
    fn cancel_opens_nothing() {
        let (setup, desktop, viewer) = opened_with(&[WEB]);
        follow(&setup, viewer, 0).unwrap();
        let question = asked(&setup).expect("a question");
        assert_eq!(question.default, AnswerKey::Cancel);

        answer(&setup, AnswerKey::Cancel);

        assert_eq!((asked(&setup), shown(&setup).unwrap().said), (None, None));
        setup.engine.shutdown();
        assert_eq!(desktop.opened(), [""; 0]);
    }

    #[test]
    fn an_agent_can_not_open_it() {
        let (setup, desktop, viewer) = opened_with(&[WEB]);
        setup.engine.set_agent_listening(true).unwrap();
        follow(&setup, viewer, 0).unwrap();
        let question = asked(&setup).expect("a question").id;

        for place in [AgentPlace::Sandbox, AgentPlace::RealDisk] {
            let session = setup.engine.agent_connected(place).unwrap();
            let by = Answerer::Agent { session };
            let given = setup.engine.answer_as(by, question, AnswerKey::Confirm, false, Vec::new());
            assert!(matches!(given, Err(CommandError::NeedsTheUser { .. })), "{place:?} {given:?}");
            setup.engine.agent_disconnected(session);
        }

        assert_eq!(asked(&setup).map(|question| question.id), Some(question));
        setup.engine.shutdown();
        assert_eq!(desktop.opened(), [""; 0]);
    }

    #[test]
    fn closing_the_viewer_ends_its_question() {
        let (setup, _, viewer) = opened_with(&[WEB]);
        follow(&setup, viewer, 0).unwrap();
        assert_eq!(address_asked(&setup).as_deref(), Some(WEB));

        close(&setup).unwrap();

        assert_eq!(asked(&setup), None);
    }

    #[test]
    fn another_file_ends_the_question_of_the_one_before() {
        let (setup, desktop, viewer) = opened_with(&[WEB, "b.md"]);
        follow(&setup, viewer, 0).unwrap();

        open_file(&setup, "a.txt");
        assert_eq!(asked(&setup), None);

        open_file(&setup, "readme.md");
        let viewer = std::iter::repeat_with(|| first_shown(&setup)).find(is_document).unwrap().viewer;
        follow(&setup, viewer, 0).unwrap();
        assert!(asked(&setup).is_some());
        followed(&setup, viewer, 1);
        assert_eq!(asked(&setup), None);
        setup.engine.shutdown();
        assert_eq!(desktop.opened(), [""; 0]);
    }

    #[test]
    fn a_question_that_waits_ends_with_its_viewer_too() {
        let (setup, _, viewer) = opened_with(&[WEB]);
        setup.engine.ask_quit().unwrap();
        let quit = asked(&setup);
        follow(&setup, viewer, 0).unwrap();

        close(&setup).unwrap();

        assert_eq!(asked(&setup), quit);
        answer(&setup, AnswerKey::Cancel);
        assert_eq!(asked(&setup), None);
    }

    #[test]
    fn a_second_press_asks_no_second_question() {
        let (setup, _, viewer) = opened_with(&[WEB, "https://other.example/"]);
        follow(&setup, viewer, 0).unwrap();

        follow(&setup, viewer, 0).unwrap();
        follow(&setup, viewer, 1).unwrap();

        assert_eq!(address_asked(&setup).as_deref(), Some(WEB));
        answer(&setup, AnswerKey::Cancel);
        assert_eq!(asked(&setup), None);
    }

    #[test]
    fn a_press_while_the_browser_is_being_opened_asks_nothing() {
        let (desktop, gate) = FakeDesktop::held();
        let (setup, desktop, viewer) = opened_on(FakeContent::new(), desktop, &[WEB]);
        follow(&setup, viewer, 0).unwrap();
        answer(&setup, AnswerKey::Confirm);
        assert!(gate.wait_until_reached());

        follow(&setup, viewer, 0).unwrap();

        assert_eq!(asked(&setup), None);
        gate.open();
        until("the browser opens it", || desktop.opened() == [WEB]);
        until("the next press asks again", || {
            follow(&setup, viewer, 0).unwrap();
            asked(&setup).is_some()
        });
    }

    #[test]
    fn a_browser_that_does_not_open_is_said() {
        let mail = "mailto:a@ok.example";
        for (desktop, address, reason) in [
            (FakeDesktop::failing(), WEB, VIEWER_LINK_FAILED),
            (FakeDesktop::refusing(), WEB, VIEWER_LINK_FAILED),
            (FakeDesktop::failing(), mail, VIEWER_LINK_MAIL_FAILED),
        ] {
            let (setup, _, viewer) = opened_on(FakeContent::new(), desktop, &[address]);
            follow(&setup, viewer, 0).unwrap();

            answer(&setup, AnswerKey::Confirm);

            assert_eq!(said(&setup), core_text(reason));
            assert!(is_document(&shown(&setup).unwrap()));
        }
    }

    #[test]
    fn an_answer_after_the_close_says_nothing() {
        let (desktop, gate) = FakeDesktop::failing_when_open();
        let (setup, _, viewer) = opened_on(FakeContent::new(), desktop, &[WEB]);
        follow(&setup, viewer, 0).unwrap();
        answer(&setup, AnswerKey::Confirm);
        assert!(gate.wait_until_reached());
        open_file(&setup, "a.txt");
        settled(&setup);

        gate.open();

        let later = published_to_the_end(&setup);
        assert!(later.iter().flatten().all(|view| view.said.is_none()), "{later:?}");
    }

    #[test]
    fn a_link_number_that_is_not_there_is_refused() {
        let (setup, _, viewer) = opened_with(&["b.md"]);

        for link in [1, u32::MAX] {
            assert_eq!(follow(&setup, viewer, link), Err(CommandError::UnknownViewer));
        }
        // Its text shows no link.
        mode(&setup, viewer, ViewerMode::Text);
        assert_eq!(follow(&setup, viewer, 0), Err(CommandError::UnknownViewer));
        open_file(&setup, "a.txt");
        let text = settled(&setup).viewer;
        assert_eq!(follow(&setup, text, 0), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn follow_with_an_old_viewer_is_refused() {
        let (setup, _, viewer) = opened_with(&["b.md"]);
        let now = followed(&setup, viewer, 0).viewer;

        assert_eq!(follow(&setup, viewer, 0), Err(CommandError::UnknownViewer));
        assert_eq!(back(&setup, viewer), Err(CommandError::UnknownViewer));
        close(&setup).unwrap();
        assert_eq!(follow(&setup, now, 0), Err(CommandError::UnknownViewer));
        assert_eq!(back(&setup, now), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn file_33_drops_the_first() {
        let (setup, _, viewer) = opened_with(&["b.md"]);
        let mut view = followed(&setup, viewer, 0);
        // `b.md` leads to itself.
        for _ in 0..VIEWER_BACK {
            view = followed(&setup, view.viewer, 0);
        }

        for _ in 0..VIEWER_BACK {
            assert!(view.can_go_back);
            view = gone_back(&setup, view.viewer);
        }

        assert_eq!((view.name.as_str(), view.can_go_back), ("b.md", false));
    }

    #[test]
    fn back_without_a_way_does_nothing() {
        let (setup, _, viewer) = opened_with(&["b.md"]);

        back(&setup, viewer).unwrap();

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(shown(&setup).unwrap().viewer, viewer);
    }

    #[test]
    fn back_to_a_file_that_is_gone_says_so() {
        let (setup, _, viewer) = opened_with(&["docs/a.md"]);
        let first = followed(&setup, viewer, 0);
        let second = followed(&setup, first.viewer, 0);
        setup.content.fail(&in_home("docs/a.md"), ContentError::NotFound);

        let gone = gone_back(&setup, second.viewer);

        assert_eq!((gone.name.as_str(), gone.body), ("a.md", failed(VIEWER_FAILED_GONE)));
        assert!(gone.can_go_back);
        let view = gone_back(&setup, gone.viewer);
        assert_eq!((view.name.as_str(), is_document(&view), view.can_go_back), ("readme.md", true, false));
    }

    #[test]
    fn a_browse_and_another_open_end_the_way() {
        let (setup, _, viewer) = opened_with(&["b.md"]);
        assert!(followed(&setup, viewer, 0).can_go_back);

        open_file(&setup, "photo.png");

        let photo = another(&setup, viewer);
        assert!(!photo.can_go_back);
        setup.engine.viewer(ViewerRequest::Browse { viewer: photo.viewer, step: BrowseStep::Next }).unwrap();
        assert!(!shown(&setup).unwrap().can_go_back);
    }

    #[test]
    fn a_reload_or_another_mode_ends_a_link_that_is_being_looked_for() {
        let act: [fn(&Setup, ViewerId); 3] = [
            |setup, viewer| reload(setup, viewer).unwrap(),
            |setup, viewer| set_mode(setup, viewer, ViewerMode::Info).unwrap(),
            |setup, viewer| {
                let encoding = Some("windows-1251".to_owned());
                setup.engine.viewer(ViewerRequest::SetEncoding { viewer, encoding }).unwrap();
            },
        ];
        for act in act {
            let (content, gate) = FakeContent::new().held_at(&in_home("b.md"));
            let (setup, _, viewer) = opened_on(content, FakeDesktop::new(), &["b.md"]);
            follow(&setup, viewer, 0).unwrap();
            assert!(gate.wait_until_reached());

            act(&setup, viewer);
            gate.open();

            let published = published_to_the_end(&setup);
            assert!(published.iter().flatten().all(|view| view.viewer == viewer && view.said.is_none()));
        }
    }

    #[test]
    fn back_from_a_file_that_does_not_answer_shows_the_document() {
        let gate = Arc::new(Gate::new());
        let held = Arc::clone(&gate);
        let content = FakeContent::new().judging(move |_, read| {
            if read.path == in_home("notes.txt") {
                held.wait_or_cancel(&commander_core::CancelToken::new());
            }
            Ok(())
        });
        let (setup, _, viewer) = opened_on(content, FakeDesktop::new(), &["notes.txt"]);
        setup.content.put(&in_home("notes.txt"), b"notes");
        follow(&setup, viewer, 0).unwrap();
        assert!(gate.wait_until_reached());
        let hung = shown(&setup).unwrap().viewer;

        let view = gone_back(&setup, hung);

        assert!(is_document(&view), "{view:?}");
        gate.open();
        let later = published_to_the_end(&setup);
        assert!(later.iter().flatten().all(|later| later.viewer == view.viewer), "{later:?}");
    }

    #[test]
    fn a_phones_link_that_leads_nowhere_is_said() {
        let setup = listed();
        let text = linking(&["missing.md", "../up.md"]);
        let files = MemoryZoneFiles::new(&[("/disk/docs/readme.md", text.as_bytes()), ("/disk/up.md", b"up")]);
        open_phone(&setup, phone_source(&[Node::File("docs/readme.md", 5)]), files);
        open_in_docs(&setup);
        let viewer = first_shown(&setup).viewer;

        for (link, reason) in [(0, VIEWER_FAILED_GONE), (1, VIEWER_LINK_REFUSED)] {
            follow(&setup, viewer, link).unwrap();
            assert_eq!(said(&setup), core_text(reason));
        }
    }

    #[test]
    fn what_a_link_names_is_never_printed() {
        let (setup, _, viewer) = opened_with(&["https://secret.example/"]);
        follow(&setup, viewer, 0).unwrap();

        let snapshot = setup.engine.snapshot().unwrap();

        let body = snapshot.question.as_ref().map(|question| &question.body);
        assert_eq!(body, Some(&QuestionBody::Address { by: OpenedBy::Browser }));
        assert!(!format!("{snapshot:?}").contains("secret"));
    }
}

/// Opens `docs/readme.md` of the phone.
fn open_in_docs(setup: &Setup) {
    let snapshot = setup.engine.snapshot().unwrap();
    let docs = snapshot.left.rows.entries.iter().find(|entry| entry.name == "docs").unwrap().id;
    setup.engine.open_entry(commander_core::PanelId::Left, docs).unwrap();
    crate::support::next_event(&setup.events, |event| {
        matches!(event, commander_core::Event::PanelChanged { panel: commander_core::PanelId::Left, view }
            if view.listing == commander_core::ListingState::Ready
                && view.rows.entries.iter().any(|entry| entry.name == "readme.md"))
    });
    open_file(setup, "readme.md");
}

mod positive {
    use super::*;

    #[test]
    fn a_file_of_the_folder_opens_and_back_returns_in_its_mode() {
        let (setup, _, viewer) = opened_with(&["b.md#a-part"]);
        assert!(!shown(&setup).unwrap().can_go_back);

        let b = followed(&setup, viewer, 0);
        assert_eq!((b.name.as_str(), b.mode, b.can_go_back), ("b.md", ViewerMode::Markdown, true));
        assert_eq!((b.panel, b.browse), (commander_core::PanelId::Left, None));
        mode(&setup, b.viewer, ViewerMode::Hex);
        let readme = gone_back(&setup, b.viewer);

        assert_eq!((readme.name.as_str(), is_document(&readme), readme.can_go_back), ("readme.md", true, false));
        assert!(readme.viewer != viewer && readme.viewer != b.viewer);
        // The window finds by it what it kept of the place in the document.
        assert_eq!((b.origin, readme.origin), (b.viewer, viewer));
    }

    #[test]
    fn back_returns_to_the_encoding_and_the_place_of_the_text() {
        let (setup, _) = listed_on(FakeContent::new(), FakeDesktop::new(), &[]);
        let lines: String = (0..3_000).map(|line| ["line ", &line.to_string(), " \u{e9}t\u{e9}\n"].concat()).collect();
        let latin: Vec<u8> = format!("[b](b.md)\n\n{lines}").chars().map(|each| each as u8).collect();
        setup.content.put(&in_home("readme.md"), &latin);
        open_file(&setup, "readme.md");
        let viewer = first_shown(&setup).viewer;
        let encoding = Some("windows-1250".to_owned());
        setup.engine.viewer(ViewerRequest::SetEncoding { viewer, encoding: encoding.clone() }).unwrap();
        first_shown(&setup);
        mode(&setup, viewer, ViewerMode::Text);
        let at = ViewerPlace::Offset { offset: 30_000 };
        let show = ViewerRequest::Show { viewer, at, before: 0, fills: false, asked: next_asked() };
        setup.engine.viewer(show).unwrap();
        let place = std::iter::repeat_with(|| anchor(&first_shown(&setup))).find(|anchor| *anchor > 0).unwrap();
        mode(&setup, viewer, ViewerMode::Markdown);

        let b = followed(&setup, viewer, 0);
        let readme = gone_back(&setup, b.viewer);

        assert!(is_document(&readme));
        let text = mode(&setup, readme.viewer, ViewerMode::Text);
        assert_eq!(anchor(&text), place);
        let ViewerBody::Text(body) = text.body else { unreachable!("no text") };
        assert_eq!(Some(body.encoding), encoding);
    }

    #[test]
    fn a_file_below_leads_back_above_it_within_the_root() {
        let (setup, _, viewer) = opened_with(&["docs/a.md"]);

        let a = followed(&setup, viewer, 0);
        assert_eq!(served(&setup, &picture(&a).unwrap()), found(png(3, 4), "image/png"));
        let readme = followed(&setup, a.viewer, 0);

        assert_eq!((readme.name.as_str(), is_document(&readme), readme.can_go_back), ("readme.md", true, true));
    }

    #[test]
    fn a_link_inside_the_folder_that_stays_in_it_is_followed() {
        let (setup, _, viewer) = opened_with(&["way/a.md", "to-b.md"]);
        setup.content.link(&in_home("way"), Path::new("docs"));
        setup.content.link(&in_home("to-b.md"), Path::new("b.md"));

        let a = followed(&setup, viewer, 0);
        assert_eq!((a.name.as_str(), is_document(&a)), ("a.md", true));
        // The page is the file that was opened: `../readme.md` is counted from its own folder.
        let readme = followed(&setup, a.viewer, 0);
        assert_eq!(followed(&setup, readme.viewer, 1).name, "b.md");
    }

    #[test]
    fn a_document_opened_by_a_symbolic_link_has_the_folder_it_is_in() {
        let (setup, _) = listed_on(FakeContent::new(), FakeDesktop::new(), &[]);
        setup.content.link(&in_home("link.md"), Path::new("docs/a.md"));
        setup.content.put(&in_home("docs/a.md"), linking(&["c.md", "../b.md"]).as_bytes());
        setup.content.put(&in_home("docs/c.md"), b"# C");
        open_file(&setup, "link.md");
        let viewer = first_shown(&setup).viewer;

        assert_said(&setup, viewer, 1, VIEWER_LINK_REFUSED);
        let c = followed(&setup, viewer, 0);
        assert_eq!((c.name.as_str(), c.notes.len()), ("c.md", 0));
        assert_eq!(gone_back(&setup, c.viewer).notes, [link_note("link.md")]);
    }

    #[test]
    fn a_folder_opens_on_its_info() {
        let (setup, _, viewer) = opened_with(&["docs/"]);

        let docs = followed(&setup, viewer, 0);

        assert_eq!((docs.name.as_str(), docs.mode, docs.body), ("docs", ViewerMode::Info, info()));
        assert!(docs.can_go_back);
    }

    #[test]
    fn a_file_replaced_between_its_look_and_its_read_is_read_again() {
        let is_swapped = AtomicBool::new(false);
        let content = FakeContent::new().before_reads(move |content| {
            let last = content.reads().last().map(|read| read.path.clone());
            if last == Some(in_home("notes.txt")) && !is_swapped.swap(true, Ordering::Relaxed) {
                content.replace(&in_home("notes.txt"), b"other");
            }
        });
        let (setup, _, viewer) = opened_on(content, FakeDesktop::new(), &["notes.txt"]);
        setup.content.put(&in_home("notes.txt"), b"notes");

        let view = followed(&setup, viewer, 0);

        assert!(view.notes.contains(&core_text(VIEWER_NOTE_CHANGED)), "{view:?}");
        let text = std::iter::once(view).chain(std::iter::repeat_with(|| first_shown(&setup)));
        let rows = text.filter_map(|view| match view.body {
            ViewerBody::Text(body) => Some(body.rows),
            _ => None,
        });
        assert_eq!(rows.take(1).flatten().map(|row| row.text).collect::<Vec<_>>(), ["other"]);
    }

    #[test]
    fn open_gives_the_whole_address_once() {
        let long = format!("https://ok.example/{}?q=\u{e9}#x", "a".repeat(1_900));
        for address in [long.as_str(), "mailto:a@ok.example?bcc=b@other.example&body=x", "https://\u{430}pple.example/"]
        {
            let (setup, desktop, viewer) = opened_with(&[address]);
            follow(&setup, viewer, 0).unwrap();
            assert_eq!(address_asked(&setup).as_deref(), Some(address));

            answer(&setup, AnswerKey::Confirm);

            until("the browser opens it", || !desktop.opened().is_empty());
            setup.engine.shutdown();
            assert_eq!(desktop.opened(), [address]);
            assert_eq!(shown(&setup).unwrap().viewer, viewer);
        }
    }

    #[test]
    fn a_reload_and_another_mode_keep_the_question() {
        let (setup, _, viewer) = opened_with(&[WEB]);
        follow(&setup, viewer, 0).unwrap();

        reload(&setup, viewer).unwrap();
        mode(&setup, viewer, ViewerMode::Info);

        assert_eq!(address_asked(&setup).as_deref(), Some(WEB));
    }

    #[test]
    fn a_new_file_has_a_new_token_and_the_old_one_is_dead() {
        let (setup, _) = listed_on(FakeContent::new(), FakeDesktop::new(), &[]);
        setup.content.put(&in_home("readme.md"), b"[a](docs/a.md)\n\n![p](photo.png)\n");
        open_file(&setup, "readme.md");
        let readme = first_shown(&setup);
        let old = picture(&readme).unwrap();
        assert_eq!(served(&setup, &old), found(png(3, 4), "image/png"));
        follow(&setup, readme.viewer, 0).unwrap();

        let opening = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| view.viewer != readme.viewer);

        assert_eq!(opening.map(|view| view.body), Some(ViewerBody::Opening));
        assert_eq!(served(&setup, &old), Served::NotFound);
        let a = first_shown(&setup);
        let new = picture(&a).unwrap();
        assert_ne!(new, old);
        back(&setup, a.viewer).unwrap();
        assert_eq!(served(&setup, &new), Served::NotFound);
        assert_eq!(served(&setup, &old), Served::NotFound);
    }

    #[test]
    fn fifty_files_there_and_back_are_never_busy() {
        let (setup, _, mut viewer) = opened_with(&["b.md"]);

        for _ in 0..50 {
            viewer = followed(&setup, viewer, 0).viewer;
            back(&setup, viewer).unwrap();
            viewer = another(&setup, viewer).viewer;
        }

        assert!(is_document(&shown(&setup).unwrap()));
    }

    #[test]
    fn a_phones_link_opens_its_file() {
        let setup = listed();
        let text = linking(&["docs/b.md", "docs", "large.txt"]);
        let b = b"# B\n\n[up](../readme.md)\n\n![p](p.png)\n".as_slice();
        let large = vec![b'a'; 64 * 1024 * 1024 + 1];
        let files = MemoryZoneFiles::new(&[
            ("/disk/readme.md", text.as_bytes()),
            ("/disk/docs/b.md", b),
            ("/disk/docs/p.png", &png(3, 4)),
            ("/disk/large.txt", &large),
        ]);
        open_phone(&setup, phone_source(&[Node::File("readme.md", 5)]), files);
        open_file(&setup, "readme.md");
        let viewer = first_shown(&setup).viewer;

        let b = followed(&setup, viewer, 0);
        assert_eq!((b.name.as_str(), picture(&b), b.can_go_back), ("b.md", None, true));
        let readme = followed(&setup, b.viewer, 0);
        assert_eq!((readme.name.as_str(), is_document(&readme)), ("readme.md", true));
        let docs = followed(&setup, readme.viewer, 1);
        assert_eq!((docs.name.as_str(), docs.body), ("docs", info_of_a_phone()));
        let readme = gone_back(&setup, docs.viewer);
        assert!(is_document(&readme));
        let ViewerBody::Failed { reason } = followed(&setup, readme.viewer, 2).body else { unreachable!("it is read") };
        assert_eq!(reason.key().as_str(), core_text(VIEWER_FAILED_PHONE_TOO_LARGE).key().as_str());
    }
}
