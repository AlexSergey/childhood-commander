//! An HTML file in the viewer: it opens as its page, made safe, with the styles and the pictures of its folder. The
//! file as it is on the disk is given by no address, and what was left out is said.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AnswerKey, Block, ByteSize, CancelToken, ContentError, CoreKey, Event, Inline, Text, TextArg, VIEWER_FACT_LINES,
    VIEWER_FAILED_PERMISSION, VIEWER_KIND_HTML, VIEWER_LINK_OUTSIDE, VIEWER_LINK_REFUSED, VIEWER_NOTE_FRAMES,
    VIEWER_NOTE_MEDIA, VIEWER_NOTE_REMOTE_IMAGES, VIEWER_NOTE_REMOTE_STYLES, VIEWER_NOTE_SCRIPTS, VIEWER_NOTE_TOO_DEEP,
    VIEWER_NOTE_TOO_LARGE, ViewerBody, ViewerId, ViewerMode, ViewerRequest, ViewerView, core_text,
};
use commander_engine::Served;
use commander_testing::{FakeContent, FakeDesktop, Gate, MemoryZoneFiles, Node};

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_with_desktop, events_until, next_event, root, until,
};
use crate::viewer::helpers::*;
use crate::viewer_links::{address_asked, another, answer, asked, assert_nothing_outside_read, gone_back, said};

const FILES: &[Node<'_>] = &[
    Node::File("home/a.txt", 5),
    Node::File("home/link.html", 5),
    Node::File("home/page.html", 5),
    Node::File("home/readme.md", 5),
    Node::Folder("home/docs"),
];
const WITH_PAGE: [ViewerMode; 4] = [ViewerMode::Html, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info];
const LIMIT: u64 = 16 * 1024 * 1024;
const HOSTILE: &str = include_str!("../../../../fixtures/viewer/hostile.html");
/// What `make_safe` writes of it, its links under a token of zeros.
const HOSTILE_SAFE: &str = include_str!("../../../../fixtures/viewer/hostile.safe.html");
const HOSTILE_PART: &str = include_str!("../../../../fixtures/viewer/hostile.svg");
const ZEROS: &str = "00000000000000000000000000000000";
/// A page with all that a page of its folder has, and one link to the web.
const TEXT: &str = "<link rel=stylesheet href=x.css><h1 id=part>Hello</h1><img src='pics/a b.png'>\
                    <a href='https://ok.example/'>web</a>";
const WEB: &str = "https://ok.example/a?b=c#d";
const MAIL: &str = "mailto:a@ok.example?subject=b&body=c";
/// A page whose links are `WEB` and `MAIL`.
const TWO: &str =
    "<a href='https://ok.example/a?b=c#d'>web</a><a href='mailto:a@ok.example?subject=b&amp;body=c'>mail</a>";

fn in_home(name: &str) -> PathBuf {
    root().join("home").join(name)
}

/// `home/page.html` holds `text` over `content`, with a style and a picture beside it.
fn listed_on(content: FakeContent, text: &[u8]) -> Setup {
    listed_over_desktop(content, Arc::new(FakeDesktop::new()), text)
}

fn listed_over_desktop(content: FakeContent, desktop: Arc<FakeDesktop>, text: &[u8]) -> Setup {
    let setup = listed_by(content, |content| engine_with_desktop(FILES, content, desktop));
    setup.content.put(&in_home("page.html"), text);
    setup.content.put(&in_home("x.css"), b"h1 { color: teal }");
    setup.content.put(&in_home("pics/a b.png"), &png(3, 4));
    setup
}

fn opened_page(text: &str) -> (Setup, ViewerView) {
    let setup = listed_on(FakeContent::new(), text.as_bytes());
    open_file(&setup, "page.html");
    let view = first_shown(&setup);
    (setup, view)
}

fn address(view: &ViewerView) -> String {
    let ViewerBody::Html { address } = &view.body else { unreachable!("no page: {view:?}") };
    address.clone()
}

/// The address of the file `inside` by the token of `address`.
fn beside(address: &str, inside: &str) -> String {
    let (before, _) = address.split_once("/f/").unwrap();
    format!("{before}/f/{inside}")
}

fn token(address: &str) -> &str {
    address.split('/').nth(3).unwrap()
}

/// The page that `address` gives, which is told from any other file.
fn page_at(setup: &Setup, address: &str) -> String {
    let Served::Found { bytes, media, page } = served(setup, address) else { unreachable!("nothing at the address") };
    assert_eq!((media, page), ("text/html; charset=utf-8", true));
    String::from_utf8(bytes).unwrap()
}

fn turned_to(setup: &Setup, viewer: ViewerId, mode: ViewerMode) -> ViewerView {
    set_mode(setup, viewer, mode).unwrap();
    std::iter::repeat_with(|| first_shown(setup)).find(|view| view.mode == mode).unwrap()
}

fn read_in(setup: &Setup, viewer: ViewerId, encoding: &str) {
    setup.engine.viewer(ViewerRequest::SetEncoding { viewer, encoding: Some(encoding.to_owned()) }).unwrap();
}

/// The links of a page, by its address, that a click on it would do something with: one to the web is asked about, one
/// out of the folder is said to be refused.
const LINKS: [fn(&str) -> String; 2] = [|address| link(address, 0), |address| beside(address, "../a.txt")];

/// The next page shown.
fn next_page(setup: &Setup) -> ViewerView {
    std::iter::repeat_with(|| first_shown(setup)).find(|view| matches!(view.body, ViewerBody::Html { .. })).unwrap()
}

/// The address of the link `number` by the token of `address`.
fn link(address: &str, number: usize) -> String {
    let (before, _) = address.split_once("/f/").unwrap();
    format!("{before}/l/{number}")
}

/// A click in the page: the web view goes nowhere.
fn click(setup: &Setup, address: &str) {
    assert!(!setup.engine.page_navigates(address), "{address}");
}

/// The address that the next question names whole.
fn next_question(setup: &Setup) -> Option<String> {
    next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));
    address_asked(setup)
}

/// The thread that counts the lines of a text, by its name.
const COUNTING: &str = "commander-viewer-index";

/// `text` in `home/page.html` over `desktop`, shown as its page; the count of its lines waits for the gate.
fn opened_with_barrier(desktop: Arc<FakeDesktop>, text: &str) -> (Setup, ViewerView, Arc<Gate>) {
    let gate = Arc::new(Gate::new());
    let held = Arc::clone(&gate);
    let content = FakeContent::new().judging(move |_, _| {
        if std::thread::current().name() == Some(COUNTING) {
            held.wait_or_cancel(&CancelToken::new());
        }
        Ok(())
    });
    let setup = listed_over_desktop(content, desktop, text.as_bytes());
    open_file(&setup, "page.html");
    let view = with_count_begun(&setup, first_shown(&setup).viewer);
    assert!(gate.wait_until_reached(), "the lines are being counted");
    (setup, view, gate)
}

/// The page once its text was shown: its lines are counted from then on, whatever the mode.
fn with_count_begun(setup: &Setup, viewer: ViewerId) -> ViewerView {
    turned_to(setup, viewer, ViewerMode::Text);
    turned_to(setup, viewer, ViewerMode::Html)
}

/// The barrier after clicks that do nothing. The end of the count is handed to the worker once the gate opens, so after
/// them: it is no click, takes the place of none and ends none. What is told until then is that count alone: no
/// question, no word and no other file.
///
/// A file that a click leads to is looked for by a further work, which may come after it: so the clicks before it are
/// on the web, or on a path that is refused, which is said at once.
fn assert_nothing_came(setup: &Setup, gate: &Gate, viewer: ViewerId) {
    gate.open();
    let is_counted = |view: &ViewerView| value_of(view, VIEWER_FACT_LINES).is_some();
    let seen = events_until(&setup.events, |event| {
        matches!(event, Event::QuestionAsked { .. })
            || matches!(event, Event::ViewerChanged { viewer: Some(view) } if view.said.is_some() || is_counted(view))
    });
    let Some(Event::ViewerChanged { viewer: Some(view) }) = seen.last() else { unreachable!("a question: {seen:?}") };
    assert!(is_counted(view), "{:?}", view.said);
    assert_eq!((view.viewer, &view.said, asked(setup)), (viewer, &None, None));
}

fn counted(key: CoreKey, count: u64) -> Text {
    core_text(key).with("count", TextArg::Count(count))
}

mod negative {
    use super::*;

    #[test]
    fn the_page_served_is_the_one_made_safe() {
        let (setup, view) = opened_page(HOSTILE);
        setup.content.put(&in_home("hostile.svg"), HOSTILE_PART.as_bytes());
        setup.content.put(&in_home("x.html"), HOSTILE.as_bytes());
        let address = address(&view);

        let page = page_at(&setup, &address);

        assert_eq!(page, HOSTILE_SAFE.replace(ZEROS, token(&address)));
        for inside in ["page.html", "hostile.svg", "x.css", "x.html", "pics/a%20b.png"] {
            if let Served::Found { bytes, .. } = served(&setup, &beside(&address, inside)) {
                assert!(!String::from_utf8_lossy(&bytes).to_lowercase().contains("<script"), "{inside}");
            }
        }
    }

    #[test]
    fn another_page_of_the_folder_is_not_served() {
        let (setup, view) = opened_page(TEXT);
        let address = address(&view);
        for name in ["other.html", "x.htm", "x.png", "x.svg", "x", "docs/page.html", "x.css"] {
            setup.content.put(&in_home(name), HOSTILE.as_bytes());
        }

        for inside in ["other.html", "x.htm", "x.png", "x.svg", "x", "docs/page.html", "Page.html", "docs", ""] {
            assert_eq!(served(&setup, &beside(&address, inside)), Served::NotFound, "{inside}");
        }
        let style = served(&setup, &beside(&address, "x.css"));
        assert_eq!(style, found(HOSTILE.as_bytes().to_vec(), "text/css; charset=utf-8"), "a style, never a page");
        assert_eq!(served(&setup, &address.replace("/f/page.html", "/p/0")), Served::NotFound);
    }

    #[test]
    fn what_is_neither_a_picture_nor_a_style_is_not_served() {
        let (setup, view) = opened_page(TEXT);
        setup.content.put(&in_home("x.js"), b"alert(1)");
        setup.content.put(&in_home("x.pdf"), b"%PDF-1.7");
        setup.content.put(&in_home("x.css.txt"), b"p {}");
        setup.content.put(&in_home("x.woff2"), b"wOF2");

        for inside in ["x.js", "x.pdf", "x.css.txt", "x.woff2", "a.txt", "readme.md"] {
            assert_eq!(served(&setup, &beside(&address(&view), inside)), Served::NotFound, "{inside}");
        }
    }

    #[test]
    fn a_style_through_a_link_that_leads_out_is_not_served() {
        let (setup, view) = opened_page(TEXT);
        setup.content.put(&root().join("outside/secret.css"), b"p {}");
        setup.content.link(&in_home("out.css"), &root().join("outside/secret.css"));
        setup.content.link(&in_home("way"), &root().join("outside"));

        for inside in ["out.css", "way/secret.css", "../outside/secret.css", "%2e%2e/outside/secret.css"] {
            assert_eq!(served(&setup, &beside(&address(&view), inside)), Served::NotFound, "{inside}");
        }
    }

    #[test]
    fn a_style_beside_the_page_that_holds_a_dear_drawing_is_not_found() {
        let (setup, view) = opened_page(TEXT);
        let copied = "p { background: url(\"data:image/svg+xml,\
                      <svg><g id='a'><use href='%23b'/></g><g id='b'><use href='%23a'/></g></svg>\") }";
        let wide = |mark: &[u8], order: fn(u16) -> [u8; 2]| {
            [mark, &copied.encode_utf16().flat_map(order).collect::<Vec<_>>()].concat()
        };
        for style in [
            copied.as_bytes().to_vec(),
            copied.replace("data", "\\64 ata").into_bytes(),
            wide(b"\xff\xfe", u16::to_le_bytes),
            wide(b"\xfe\xff", u16::to_be_bytes),
        ] {
            setup.content.put(&in_home("x.css"), &style);
            assert_eq!(served(&setup, &beside(&address(&view), "x.css")), Served::NotFound);
        }
    }

    #[test]
    fn a_style_above_4_mib_is_not_served() {
        let (setup, view) = opened_page(TEXT);
        setup.content.put(&in_home("whole.css"), &vec![b' '; 4 * 1024 * 1024]);
        setup.content.put(&in_home("large.css"), &vec![b' '; 4 * 1024 * 1024 + 1]);

        assert!(matches!(served(&setup, &beside(&address(&view), "whole.css")), Served::Found { .. }));
        assert_eq!(served(&setup, &beside(&address(&view), "large.css")), Served::NotFound);
    }

    #[test]
    fn a_link_asked_of_the_channel_does_nothing() {
        let (setup, view) = opened_page(TEXT);
        let address = address(&view);
        let link = address.replace("/f/page.html", "/l/0");
        assert!(page_at(&setup, &address).contains(&link), "the page has that link");

        assert_eq!(served(&setup, &link), Served::NotFound);

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }

    #[test]
    fn the_page_is_not_served_with_a_dead_token() {
        let ends: [fn(&Setup); 3] =
            [|setup| close(setup).unwrap(), |setup| open_file(setup, "a.txt"), |setup| setup.engine.shutdown()];
        for (number, end) in ends.into_iter().enumerate() {
            let (setup, view) = opened_page(TEXT);
            let address = address(&view);
            page_at(&setup, &address);

            end(&setup);

            for inside in ["page.html", "x.css", "pics/a%20b.png"] {
                assert_eq!(served(&setup, &beside(&address, inside)), Served::NotFound, "{number} {inside}");
            }
            assert!(!setup.engine.page_navigates(&address), "{number}");
        }
    }

    #[test]
    fn a_page_read_again_has_a_new_token() {
        let again: [fn(&Setup, ViewerId); 4] = [
            |setup, viewer| reload(setup, viewer).unwrap(),
            |setup, viewer| read_in(setup, viewer, "windows-1251"),
            |setup, viewer| {
                turned_to(setup, viewer, ViewerMode::Info);
                read_in(setup, viewer, "windows-1251");
                set_mode(setup, viewer, ViewerMode::Html).unwrap();
            },
            // Another mode reads the file and finds that it changed.
            |setup, viewer| {
                setup.content.replace(&in_home("page.html"), TEXT.as_bytes());
                turned_to(setup, viewer, ViewerMode::Text);
                set_mode(setup, viewer, ViewerMode::Html).unwrap();
            },
        ];
        for (number, again) in again.into_iter().enumerate() {
            let (setup, view) = opened_page(TEXT);
            let before = address(&view);

            again(&setup, view.viewer);
            let after = address(&next_page(&setup));

            assert_ne!(token(&before), token(&after), "{number}");
            assert_eq!(beside(&before, ""), beside(&after, "").replace(token(&after), token(&before)), "{number}");
            assert_eq!(served(&setup, &before), Served::NotFound, "{number}");
            assert!(!setup.engine.page_navigates(&before), "{number}");
            let page = page_at(&setup, &after);
            let links = page.matches("view://localhost/").count();
            assert_eq!((links, page.matches(&after.replace("/f/page.html", "/l/")).count()), (1, 1), "{number}");
        }
    }

    #[test]
    fn a_page_is_kept_while_another_mode_is_shown() {
        let (setup, view) = opened_page(TEXT);
        let page = page_at(&setup, &address(&view));
        let before = setup.content.reads().len();

        let info = turned_to(&setup, view.viewer, ViewerMode::Info);
        assert_eq!(page_at(&setup, &address(&view)), page, "it is given meanwhile");
        let back = turned_to(&setup, view.viewer, ViewerMode::Html);

        assert_eq!((info.body, back.body), (super::info(), view.body.clone()));
        assert_eq!(page_at(&setup, &address(&view)), page);
        assert_eq!(setup.content.reads().len(), before);
    }

    #[test]
    fn a_page_goes_with_its_address_when_another_mode_cannot_be_read() {
        for mode in [ViewerMode::Text, ViewerMode::Hex] {
            let (setup, view) = opened_page(TEXT);
            let before = address(&view);
            setup.content.fail_reads(&in_home("page.html"), ContentError::PermissionDenied);

            set_mode(&setup, view.viewer, mode).unwrap();
            let failed = std::iter::repeat_with(|| first_shown(&setup)).find(|view| view.mode == mode).unwrap();

            assert_eq!(failed.body, ViewerBody::Failed { reason: core_text(VIEWER_FAILED_PERMISSION) }, "{mode:?}");
            assert_eq!(served(&setup, &before), Served::NotFound, "{mode:?}");
            assert_eq!(served(&setup, &beside(&before, "x.css")), Served::NotFound, "{mode:?}");
            assert!(!setup.engine.page_navigates(&before), "{mode:?}");
            // Coming back reads it anew, and says what came of that.
            let back = turned_to(&setup, view.viewer, ViewerMode::Html);
            assert!(matches!(back.body, ViewerBody::Failed { .. }), "{mode:?}: {back:?}");
        }
    }

    #[test]
    fn a_file_above_16_mib_is_shown_as_text() {
        let above = "<p>a line</p>\n".repeat(1_200_000);
        assert!(u64::try_from(above.len()).unwrap() > LIMIT);

        let (setup, view) = opened_page(&above);

        assert_eq!((view.mode, view.modes.as_slice()), (ViewerMode::Text, &WITH_PAGE[1..]));
        let limit = TextArg::Size(ByteSize::new(LIMIT));
        assert_eq!(view.notes, [core_text(VIEWER_NOTE_TOO_LARGE).with("limit", limit)]);
        assert!(setup.content.reads().iter().all(|read| read.len < LIMIT), "none of it is read whole");
    }

    #[test]
    fn a_page_too_deep_is_shown_as_text() {
        let (_setup, view) = opened_page(&"<div>".repeat(513));

        assert_eq!((view.mode, view.modes.as_slice()), (ViewerMode::Text, &WITH_PAGE[1..]));
        assert_eq!(view.notes, [core_text(VIEWER_NOTE_TOO_DEEP)]);
    }

    #[test]
    fn only_the_page_shown_may_be_gone_to() {
        let others: [fn(&str) -> String; 14] = [
            |address| address.replace(token(address), ZEROS),
            |address| address.replace("/f/page.html", "/l/0"),
            |address| address.replace("/f/page.html", "/p/0"),
            |address| address.replace("localhost", "other"),
            |address| address.replace("localhost", "localhost:80"),
            |address| address.replace("view:", "https:"),
            |address| beside(address, "other.html"),
            |address| beside(address, "x.css"),
            |address| beside(address, "Page.html"),
            |address| beside(address, "%70age.html"),
            |address| beside(address, ""),
            |address| format!("{address}?a"),
            |address| format!("{address}/"),
            str::to_uppercase,
        ];
        for other in others {
            // One of them may open a file in the place of the page.
            let (setup, view) = opened_page(TEXT);
            let address = address(&view);
            assert!(setup.engine.page_navigates(&address), "the page itself");
            click(&setup, &other(&address));
        }

        let (setup, view) = opened_page(TEXT);
        let address = address(&view);
        for other in [
            "file:///etc/passwd".to_owned(),
            "javascript:alert(1)".to_owned(),
            "data:text/html,a".to_owned(),
            "view://other/".to_owned(),
            "https://ok.example/".to_owned(),
            "about:srcdoc".to_owned(),
            "#part".to_owned(),
            String::new(),
        ] {
            click(&setup, &other);
        }
        turned_to(&setup, view.viewer, ViewerMode::Text);
        assert!(!setup.engine.page_navigates(&address), "no page is shown");
    }

    #[test]
    fn page_navigates_does_not_wait_for_a_disk() {
        let (content, gate) = FakeContent::new().held();
        let setup = listed_on(content, TEXT.as_bytes());
        open_file(&setup, "page.html");
        assert!(gate.wait_until_reached());

        assert!(!setup.engine.page_navigates("view://localhost/x/f/page.html"));

        gate.open();
        first_shown(&setup);
    }

    #[test]
    fn a_page_may_be_gone_to_while_its_folder_does_not_answer() {
        let (content, gate) = FakeContent::new().held_at(&in_home("x.css"));
        let setup = listed_on(content, TEXT.as_bytes());
        open_file(&setup, "page.html");
        let address = address(&first_shown(&setup));

        let style = beside(&address, "x.css").replace("view://localhost", "");
        let engine = &setup.engine;

        std::thread::scope(|scope| {
            let style = scope.spawn(|| engine.serve(&style));
            assert!(gate.wait_until_reached());
            assert!(engine.page_navigates(&address));
            page_at(&setup, &address);
            gate.open();
            assert!(matches!(style.join().unwrap(), Served::Found { .. }));
        });
    }

    #[test]
    fn a_link_of_another_token_does_nothing() {
        let others: [fn(&str) -> String; 2] =
            [|address| address.replace(token(address), ZEROS), |address| address.replace("localhost", "other")];
        for other in others {
            for click_on in LINKS {
                let (setup, view, gate) = opened_with_barrier(Arc::default(), TEXT);

                click(&setup, &click_on(&other(&address(&view))));

                assert_nothing_came(&setup, &gate, view.viewer);
            }
        }
    }

    #[test]
    fn a_link_of_the_page_before_a_reload_does_nothing() {
        for click_on in LINKS {
            let (setup, view, gate) = opened_with_barrier(Arc::default(), TEXT);
            let before = address(&view);
            reload(&setup, view.viewer).unwrap();
            next_page(&setup);

            click(&setup, &click_on(&before));

            assert_nothing_came(&setup, &gate, view.viewer);
        }
    }

    #[test]
    fn a_link_of_the_page_before_a_change_of_the_file_does_nothing() {
        for click_on in LINKS {
            let (setup, view, gate) = opened_with_barrier(Arc::default(), TEXT);
            let before = address(&view);
            setup.content.replace(&in_home("page.html"), b"<a href='https://new.example/'>web</a>");
            let after = address(&with_count_begun(&setup, view.viewer));
            assert_ne!(token(&before), token(&after));

            click(&setup, &click_on(&before));
            assert_nothing_came(&setup, &gate, view.viewer);

            click(&setup, &link(&after, 0));
            assert_eq!(next_question(&setup).as_deref(), Some("https://new.example/"));
        }
    }

    #[test]
    fn a_number_out_of_the_list_does_nothing() {
        for (text, number) in [(TEXT, 1), (TEXT, usize::MAX), ("<p>no link", 0)] {
            let (setup, view, gate) = opened_with_barrier(Arc::default(), text);

            click(&setup, &link(&address(&view), number));

            assert_nothing_came(&setup, &gate, view.viewer);
        }
    }

    #[test]
    fn a_web_address_asked_by_a_frame_asks_nothing() {
        for address in ["https://ok.example/", "http://ok.example/", "mailto:a@ok.example"] {
            let (setup, view, gate) = opened_with_barrier(Arc::default(), TEXT);

            click(&setup, address);

            assert_nothing_came(&setup, &gate, view.viewer);
        }
    }

    #[test]
    fn a_navigation_without_a_page_does_nothing() {
        for click_on in LINKS {
            let (setup, view, gate) = opened_with_barrier(Arc::default(), TEXT);
            let link = click_on(&address(&view));
            turned_to(&setup, view.viewer, ViewerMode::Info);

            click(&setup, &link);
            assert_nothing_came(&setup, &gate, view.viewer);

            close(&setup).unwrap();
            while next_viewer(&setup).is_some() {}
            click(&setup, &link);
            assert_no_event_before_the_barrier(&setup);
            assert_eq!((asked(&setup), shown(&setup)), (None, None));
        }
    }

    #[test]
    fn a_click_repeated_while_its_question_is_open_asks_no_second() {
        let (setup, view, gate) = opened_with_barrier(Arc::default(), TWO);
        let address = address(&view);
        click(&setup, &link(&address, 0));
        assert_eq!(next_question(&setup).as_deref(), Some(WEB));

        click(&setup, &link(&address, 0));
        click(&setup, &link(&address, 1));

        assert_eq!(address_asked(&setup).as_deref(), Some(WEB));
        answer(&setup, AnswerKey::Cancel);
        assert_nothing_came(&setup, &gate, view.viewer);
    }

    #[test]
    fn a_hundred_navigations_ask_one_question() {
        let (setup, view, gate) = opened_with_barrier(Arc::default(), TWO);
        let address = address(&view);

        for _ in 0..100 {
            click(&setup, &link(&address, 0));
        }

        assert_eq!(next_question(&setup).as_deref(), Some(WEB));
        answer(&setup, AnswerKey::Cancel);
        assert_nothing_came(&setup, &gate, view.viewer);
    }

    #[test]
    fn a_click_while_the_browser_is_being_opened_asks_nothing() {
        let (desktop, browser) = FakeDesktop::held();
        let desktop = Arc::new(desktop);
        let (setup, view, gate) = opened_with_barrier(Arc::clone(&desktop), TWO);
        let address = address(&view);
        click(&setup, &link(&address, 0));
        next_question(&setup);
        answer(&setup, AnswerKey::Confirm);
        assert!(browser.wait_until_reached());

        click(&setup, &link(&address, 1));

        assert_nothing_came(&setup, &gate, view.viewer);
        browser.open();
        until("the browser opens it", || desktop.opened() == [WEB]);
    }

    #[test]
    fn cancel_opens_nothing_and_a_new_click_asks_again() {
        let desktop = Arc::new(FakeDesktop::new());
        let (setup, view, gate) = opened_with_barrier(Arc::clone(&desktop), TWO);
        let address = address(&view);
        click(&setup, &link(&address, 0));
        next_question(&setup);
        answer(&setup, AnswerKey::Cancel);
        assert_nothing_came(&setup, &gate, view.viewer);

        click(&setup, &link(&address, 0));

        assert_eq!(next_question(&setup).as_deref(), Some(WEB));
        setup.engine.shutdown();
        assert_eq!(desktop.opened(), [""; 0]);
    }

    #[test]
    fn a_click_that_leaves_the_folder_is_said() {
        let (setup, view) = opened_page(TEXT);
        let address = address(&view);
        setup.content.put(&root().join("outside/secret.txt"), b"secret");
        setup.content.link(&in_home("out.txt"), Path::new("../outside/secret.txt"));

        for (inside, reason) in [
            ("out.txt", VIEWER_LINK_OUTSIDE),
            ("../outside/secret.txt", VIEWER_LINK_REFUSED),
            ("%2e%2E/outside/secret.txt", VIEWER_LINK_REFUSED),
            ("docs%2F..%2F..%2Foutside/secret.txt", VIEWER_LINK_REFUSED),
            ("", VIEWER_LINK_REFUSED),
        ] {
            click(&setup, &beside(&address, inside));
            assert_eq!(said(&setup), core_text(reason), "{inside}");
        }

        let now = shown(&setup).unwrap();
        assert_eq!((now.viewer, now.body, asked(&setup)), (view.viewer, view.body, None));
        assert_nothing_outside_read(&setup);
    }

    #[test]
    fn a_file_named_as_an_address_is_a_file() {
        for inside in ["https:/x.html", "https%3A/x.html", "https://x.html"] {
            let (setup, view) = opened_page(TEXT);
            setup.content.put(&in_home("https:/x.html"), b"<p>a file");

            click(&setup, &beside(&address(&view), inside));

            let file = another(&setup, view.viewer);
            assert_eq!((file.name.as_str(), file.mode, asked(&setup)), ("x.html", ViewerMode::Html, None), "{inside}");
        }
    }

    /// The disk does not answer for the file of the first click: the second one returns at once, and is the one that
    /// counts.
    #[test]
    fn a_click_does_not_wait_for_a_disk() {
        let (content, gate) = FakeContent::new().held_at(&in_home("b.html"));
        let setup = listed_on(content, TEXT.as_bytes());
        setup.content.put(&in_home("b.html"), b"<p>b");
        open_file(&setup, "page.html");
        let view = first_shown(&setup);
        click(&setup, &beside(&address(&view), "b.html"));
        assert!(gate.wait_until_reached());

        click(&setup, &link(&address(&view), 0));
        gate.open();

        assert_eq!(next_question(&setup).as_deref(), Some("https://ok.example/"));
        assert_eq!(shown(&setup).unwrap().viewer, view.viewer);
    }

    #[test]
    fn a_page_whose_name_is_not_utf_8_opens_as_text() {
        let setup = listed_on(FakeContent::new(), TEXT.as_bytes());
        let target = root().join("home").join(OsStr::from_bytes(b"p\xffge.html"));
        setup.content.put(&target, TEXT.as_bytes());
        setup.content.link(&in_home("link.html"), &target);
        open_file(&setup, "link.html");

        let view = first_shown(&setup);

        assert_eq!((view.mode, view.modes.as_slice()), (ViewerMode::Text, &WITH_PAGE[1..]));
        assert_eq!((kind_of(&view), view.notes), (Some(core_text(VIEWER_KIND_HTML)), vec![link_note("link.html")]));
    }

    #[test]
    fn the_notes_of_a_page_go_with_its_mode() {
        let (setup, view) = opened_page("<script></script><p>a");

        let text = turned_to(&setup, view.viewer, ViewerMode::Text);
        let back = turned_to(&setup, view.viewer, ViewerMode::Html);

        assert_eq!((view.notes, text.notes), (vec![core_text(VIEWER_NOTE_SCRIPTS)], vec![]));
        assert_eq!(back.notes, [core_text(VIEWER_NOTE_SCRIPTS)]);
    }

    #[test]
    fn a_page_read_again_says_only_what_it_leaves_out_then() {
        let (setup, view) = opened_page("<script></script><p>a");
        setup.content.replace(&in_home("page.html"), b"<audio src=a.mp3></audio>");

        reload(&setup, view.viewer).unwrap();

        assert_eq!(next_page(&setup).notes, [counted(VIEWER_NOTE_MEDIA, 1)]);
    }

    #[test]
    fn a_phones_page_gives_nothing_but_itself() {
        let setup = listed_on(FakeContent::new(), TEXT.as_bytes());
        let files = MemoryZoneFiles::new(&[
            ("/disk/page.html", TEXT.as_bytes()),
            ("/disk/x.css", b"h1 {}"),
            ("/disk/pics/a b.png", &png(3, 4)),
        ]);
        open_phone(&setup, phone_source(&[Node::File("page.html", 5)]), files);
        open_file(&setup, "page.html");

        let address = address(&first_shown(&setup));

        assert!(page_at(&setup, &address).contains("Hello"));
        assert!(setup.engine.page_navigates(&address));
        for inside in ["x.css", "pics/a%20b.png", "other.html"] {
            assert_eq!(served(&setup, &beside(&address, inside)), Served::NotFound, "{inside}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_style_beside_the_page_with_an_icon_a_font_or_a_picture_is_served() {
        let (setup, view) = opened_page(TEXT);
        for style in [
            "p { background: url(\"data:image/svg+xml,%3csvg xmlns='http://www.w3.org/2000/svg'%3e%3c/svg%3e\") }",
            "@font-face { src: url(data:font/woff2;base64,d09GMg) } p { background: url(data:image/png;base64,iVBO) }",
        ] {
            setup.content.put(&in_home("x.css"), style.as_bytes());
            let given = served(&setup, &beside(&address(&view), "x.css"));
            assert_eq!(given, found(style.as_bytes().to_vec(), "text/css; charset=utf-8"));
        }
    }

    #[test]
    fn an_html_file_opens_as_its_page() {
        let (setup, view) = opened_page(TEXT);

        assert_eq!((view.mode, view.modes.as_slice()), (ViewerMode::Html, WITH_PAGE.as_slice()));
        assert_eq!((kind_of(&view), view.notes.len()), (Some(core_text(VIEWER_KIND_HTML)), 0));
        let address = address(&view);
        assert!(address.starts_with("view://localhost/") && address.ends_with("/f/page.html"), "{address}");
        assert!(page_at(&setup, &address).contains("<h1 id=\"part\">Hello</h1>"));
    }

    #[test]
    fn its_style_and_picture_are_served() {
        let (setup, view) = opened_page(TEXT);
        setup.content.put(&in_home("docs/UP.CSS"), b"p {}");
        let address = address(&view);

        let style = |bytes: &[u8]| found(bytes.to_vec(), "text/css; charset=utf-8");
        assert_eq!(served(&setup, &beside(&address, "x.css")), style(b"h1 { color: teal }"));
        assert_eq!(served(&setup, &beside(&address, "docs/UP.CSS")), style(b"p {}"));
        assert_eq!(served(&setup, &beside(&address, "pics/a%20b.png")), found(png(3, 4), "image/png"));
    }

    #[test]
    fn what_was_left_out_is_said_in_order() {
        let (_setup, view) = opened_page(
            "<link rel=stylesheet href=https://a.test/x.css><video src=a.mp4></video><audio src=b.mp3></audio>\
             <img src=https://a.test/x.png><iframe src=a.html></iframe><p onclick=a()>a</p>",
        );

        assert_eq!(
            view.notes,
            [
                core_text(VIEWER_NOTE_SCRIPTS),
                counted(VIEWER_NOTE_FRAMES, 1),
                counted(VIEWER_NOTE_REMOTE_IMAGES, 1),
                counted(VIEWER_NOTE_MEDIA, 2),
                counted(VIEWER_NOTE_REMOTE_STYLES, 1),
            ]
        );
    }

    #[test]
    fn a_click_on_a_file_opens_it_and_back_returns() {
        let (setup, view, gate) = opened_with_barrier(Arc::default(), TEXT);
        let before = address(&view);
        setup.content.put(&in_home("docs/a b.html"), b"<p>another");

        click(&setup, &beside(&before, "docs/a%20b.html?q#part"));
        let file = another(&setup, view.viewer);

        assert_eq!((file.name.as_str(), file.mode, file.can_go_back), ("a b.html", ViewerMode::Html, true));
        assert_eq!(served(&setup, &before), Served::NotFound);
        let back = gone_back(&setup, file.viewer);
        let after = address(&back);
        assert_eq!((back.origin, back.can_go_back), (view.origin, false));
        assert_ne!(token(&after), token(&before));
        with_count_begun(&setup, back.viewer);
        click(&setup, &link(&before, 0));
        assert_nothing_came(&setup, &gate, back.viewer);
        click(&setup, &link(&after, 0));
        assert_eq!(next_question(&setup).as_deref(), Some("https://ok.example/"));
    }

    #[test]
    fn a_click_on_the_web_asks_with_its_whole_address() {
        for (number, web) in [WEB, MAIL].into_iter().enumerate() {
            let desktop = Arc::new(FakeDesktop::new());
            let setup = listed_over_desktop(FakeContent::new(), Arc::clone(&desktop), TWO.as_bytes());
            open_file(&setup, "page.html");
            let view = first_shown(&setup);

            click(&setup, &link(&address(&view), number));
            assert_eq!(next_question(&setup).as_deref(), Some(web));
            answer(&setup, AnswerKey::Confirm);

            until("it is opened", || !desktop.opened().is_empty());
            setup.engine.shutdown();
            assert_eq!(desktop.opened(), [web]);
        }
    }

    #[test]
    fn a_link_still_asks_after_the_mode_went_and_came_back() {
        let (setup, view) = opened_page(TEXT);
        turned_to(&setup, view.viewer, ViewerMode::Info);
        let back = turned_to(&setup, view.viewer, ViewerMode::Html);

        click(&setup, &link(&address(&back), 0));

        assert_eq!(next_question(&setup).as_deref(), Some("https://ok.example/"));
    }

    #[test]
    fn a_click_in_a_phones_page_opens_a_file_of_the_phone() {
        let setup = listed_on(FakeContent::new(), TEXT.as_bytes());
        let files = MemoryZoneFiles::new(&[("/disk/page.html", TEXT.as_bytes()), ("/disk/b.html", b"<p>b")]);
        open_phone(&setup, phone_source(&[Node::File("page.html", 5), Node::File("b.html", 4)]), files);
        open_file(&setup, "page.html");
        let view = first_shown(&setup);

        click(&setup, &beside(&address(&view), "b.html"));

        let file = another(&setup, view.viewer);
        assert_eq!((file.name.as_str(), file.mode), ("b.html", ViewerMode::Html));
    }

    #[test]
    fn a_fragment_of_the_page_may_go_on() {
        let (setup, view) = opened_page(TEXT);
        let address = address(&view);

        for fragment in ["", "#", "#part", "#a#b", "#%C3%A9?a/b"] {
            assert!(setup.engine.page_navigates(&format!("{address}{fragment}")), "{fragment}");
        }
        turned_to(&setup, view.viewer, ViewerMode::Info);
        turned_to(&setup, view.viewer, ViewerMode::Html);
        assert!(setup.engine.page_navigates(&address), "it came back");
    }

    #[test]
    fn a_page_a_document_links_to_has_the_root_of_the_document() {
        let setup = listed_on(FakeContent::new(), TEXT.as_bytes());
        setup.content.put(&in_home("readme.md"), b"[the page](docs/a%20page.html)\n\n![p](pics/a%20b.png)");
        setup
            .content
            .put(&in_home("docs/a page.html"), b"<link rel=stylesheet href=../x.css><img src='../pics/a b.png'>");
        open_file(&setup, "readme.md");
        let document = first_shown(&setup);

        setup.engine.viewer(ViewerRequest::Follow { viewer: document.viewer, link: 0 }).unwrap();
        let page = next_page(&setup);

        let address = address(&page);
        assert!(address.ends_with("/f/docs/a%20page.html"), "{address}");
        assert!(page.can_go_back && setup.engine.page_navigates(&address));
        assert!(page_at(&setup, &address).contains("../x.css"));
        assert!(matches!(served(&setup, &beside(&address, "x.css")), Served::Found { .. }));
        assert_eq!(served(&setup, &beside(&address, "pics/a%20b.png")), found(png(3, 4), "image/png"));

        setup.engine.viewer(ViewerRequest::Back { viewer: page.viewer }).unwrap();
        let back = std::iter::repeat_with(|| first_shown(&setup)).find(|view| view.viewer != page.viewer).unwrap();
        assert_eq!((back.origin, served(&setup, &address)), (document.origin, Served::NotFound));
        assert!(picture_of(&back).is_some_and(|picture| picture.ends_with("/f/pics/a%20b.png")));
    }

    /// The address of the first picture of a document.
    fn picture_of(view: &ViewerView) -> Option<String> {
        let ViewerBody::Markdown { document, .. } = &view.body else { unreachable!("no document: {view:?}") };
        document.blocks.iter().find_map(|block| match block {
            Block::Paragraph { inlines } => inlines.iter().find_map(|inline| match inline {
                Inline::Image { address, .. } => address.clone(),
                _ => None,
            }),
            _ => None,
        })
    }

    #[test]
    fn an_encoding_chosen_is_the_one_the_page_is_read_in() {
        let setup = listed_on(FakeContent::new(), b"<p>r\xe9sum\xe9");
        open_file(&setup, "page.html");
        let view = first_shown(&setup);
        assert!(page_at(&setup, &address(&view)).contains("r\u{e9}sum\u{e9}"));

        read_in(&setup, view.viewer, "windows-1251");

        assert!(page_at(&setup, &address(&next_page(&setup))).contains("r\u{439}sum\u{439}"));
    }
}
