use std::time::Duration;

use commander_core::PanelId;
use commander_testing::{FakeContent, Node};

use super::*;
use crate::testing::{Setup, cursor_on, engine_over_content, home, next_viewer, open_left};
use crate::viewer::session::Work;
use crate::viewer::{close, reload, set_encoding, set_mode};

const TOKEN: &str = "view://localhost/0123456789abcdef0123456789abcdef";
const GUARD: Duration = Duration::from_secs(10);

/// The page whose clicks are read.
fn page() -> String {
    format!("{TOKEN}/f/a%20b.html")
}

/// `page.html` of the home folder, shown, with one link to the web as `b.html` beside it has; its address.
fn shown_page() -> (Setup, ViewerId, String) {
    let content = Arc::new(FakeContent::new());
    for name in ["page.html", "b.html"] {
        content.put(&home().join(name), b"<a href='https://ok.example/'>web</a>");
    }
    let setup = engine_over_content(&[Node::File("home/page.html", 5)], content);
    assert!(setup.engine.wait_idle(GUARD));
    cursor_on(&setup, "page.html");
    open_left(&setup);
    let (viewer, address) = next_page(&setup, "page.html");
    (setup, viewer, address)
}

/// Waits until the page `name` is shown; its address.
fn next_page(setup: &Setup, name: &str) -> (ViewerId, String) {
    loop {
        let view = next_viewer(setup).unwrap();
        if let ViewerBody::Html { address } = view.body
            && view.name == name
        {
            return (view.viewer, address);
        }
    }
}

/// Sends the worker of the session shown away: what is handed over from now on waits for `take` and `work_on`.
fn without_worker(setup: &Setup) -> Start {
    let mut state = setup.engine.inner().state.lock_lenient();
    let session = state.viewers.open().unwrap();
    std::mem::take(&mut session.mailbox).close();
    session.start()
}

/// Does what the worker does with the click `work` that it took.
fn work_on(setup: &Setup, start: &Start, work: &Work) {
    let inner = setup.engine.inner();
    let Work::Click { number, address } = work else { unreachable!("no click: {work:?}") };
    let taken = crate::viewer::worker::taken(inner, start, work).unwrap();
    click(inner, start, &taken, *number, address.clone());
}

/// A click in the page on `link`, a part of its address below the token.
fn clicked(setup: &Setup, address: &str, link: &str) {
    assert!(!setup.engine.page_navigates(&address.replace("f/page.html", link)), "{link}");
}

/// What came of the clicks: the address asked about, and the file looked for.
fn came(setup: &Setup) -> (Option<String>, Option<PathBuf>) {
    let mut state = setup.engine.inner().state.lock_lenient();
    let asked = state.questions.address_asked().map(|ask| ask.address.clone());
    (asked, state.viewers.open().unwrap().following.as_ref().map(|wish| wish.path.clone()))
}

mod negative {
    use super::*;

    #[test]
    fn a_number_that_make_safe_does_not_write_is_nothing() {
        let long = format!("l/{}", "9".repeat(40));
        for written in [
            "l/", "l", "l/-1", "l/+1", "l/01", "l/1x", "l/1/2", "l/1/", "l//1", "l/0?q", "l/0#p", "l/0#", "l/%30",
            "L/0", "l/ 1", &long,
        ] {
            assert!(read_click(&page(), &format!("{TOKEN}/{written}")) == Click::Nothing, "{written}");
        }
    }

    #[test]
    fn another_token_host_or_scheme_is_nothing() {
        let token = TOKEN.rsplit('/').next().unwrap();
        for inside in ["f/a.html", "f/a%20b.html", "l/0"] {
            for before in [
                "view://localhost/0123456789abcdef0123456789abcdee".to_owned(),
                TOKEN.to_uppercase(),
                format!("view://localhost/{}", token.to_uppercase()),
                format!("view://localhost/{token}0"),
                format!("view://localhost/%30{}", token.trim_start_matches('0')),
                format!("view://localhost//{token}"),
                format!("view://localhost/./{token}"),
                format!("view://other/{token}"),
                format!("view://localhost.evil/{token}"),
                format!("view://localhost:80/{token}"),
                format!("view://localhost:/{token}"),
                format!("view://a@localhost/{token}"),
                format!("view://a:b@localhost/{token}"),
                format!("view://LOCALHOST/{token}"),
                format!("VIEW://localhost/{token}"),
                format!("view:/localhost/{token}"),
                format!("view:{token}"),
                format!("https://localhost/{token}"),
                format!("file://localhost/{token}"),
                format!(" {TOKEN}"),
                "view://localhost".to_owned(),
                String::new(),
            ] {
                let address = format!("{before}/{inside}");
                assert!(read_click(&page(), &address) == Click::Nothing, "{address}");
            }
        }
        for address in [
            "https://ok.example/",
            "mailto:a@ok.example",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,a",
            "about:srcdoc",
            "about:blank",
            TOKEN,
            "",
        ] {
            assert!(read_click(&page(), address) == Click::Nothing, "{address}");
        }
        for first in
            ["p/0", "F/a.html", "%66/a.html", "f", "/f/a.html", "./f/a.html", "x/../l/0", "%6C/0", "?f/a", "#f/a"]
        {
            assert!(read_click(&page(), &format!("{TOKEN}/{first}")) == Click::Nothing, "{first}");
        }
    }

    #[test]
    fn the_page_written_otherwise_is_not_the_page() {
        for rest in
            ["a b.html", "a%20b.htm%6C", "A%20b.html", "./a%20b.html", "/a%20b.html", "a%20b.html?", "a%20b.html/"]
        {
            assert!(read_click(&page(), &format!("{TOKEN}/f/{rest}")) == Click::Inside(rest.to_owned()), "{rest}");
        }
    }

    #[test]
    fn dots_below_the_files_lead_to_no_link_of_the_page() {
        let (setup, _, address) = shown_page();
        let mut state = setup.engine.inner().state.lock_lenient();
        for rest in
            ["../l/0", "%2e%2e/l/0", "a/../../l/0", ".%2E/l/0", "..%2Fl%2F0", "", ".", "?a", "#a", "a%2", "a%00"]
        {
            let click = read_click(&address, &address.replace("page.html", rest));
            assert_eq!(meaning_of(state.viewers.open().unwrap(), click), Some(Address::Refused), "{rest}");
        }
    }

    #[test]
    fn a_click_that_is_nothing_is_handed_to_nobody() {
        let (setup, _, address) = shown_page();
        let mut state = setup.engine.inner().state.lock_lenient();
        for (from, to) in [("f/page.html", "l/1"), ("f/page.html", "p/0"), ("localhost", "other"), ("view:", "https:")]
        {
            assert!(!navigate(&mut state, &address.replace(from, to)), "{to}");
            assert_eq!(state.viewers.open().unwrap().clicked, None, "{to}");
        }
        assert!(navigate(&mut state, &format!("{address}#part")));
        assert_eq!(state.viewers.open().unwrap().clicked, None, "the web view goes there itself");
    }

    #[test]
    fn a_click_on_the_web_while_another_address_is_asked_about_is_handed_to_nobody() {
        let (setup, viewer, address) = shown_page();
        let mut state = setup.engine.inner().state.lock_lenient();
        go(&mut state, viewer, Address::Web { address: "https://ok.example/".to_owned() }).unwrap();

        assert!(!navigate(&mut state, &address.replace("f/page.html", "l/0")));

        assert_eq!(state.viewers.open().unwrap().clicked, None);
    }

    /// Nothing comes between the click and what follows it: both are done under one lock.
    #[test]
    fn whatever_the_user_does_later_ends_a_click() {
        let later: [fn(&mut State, ViewerId); 4] = [
            |state, viewer| {
                set_mode(state, viewer, ViewerMode::Info).unwrap();
                set_mode(state, viewer, ViewerMode::Html).unwrap();
            },
            |state, viewer| drop(reload(state, viewer).unwrap()),
            |state, viewer| set_encoding(state, viewer, Some("windows-1251")).unwrap(),
            |state, _| close(state),
        ];
        for (number, later) in later.into_iter().enumerate() {
            for link in ["l/0", "f/a.txt"] {
                let (setup, viewer, address) = shown_page();
                let mut state = setup.engine.inner().state.lock_lenient();
                assert!(!navigate(&mut state, &address.replace("f/page.html", link)));

                later(&mut state, viewer);

                assert!(state.viewers.open().is_none_or(|session| session.clicked.is_none()), "{number} {link}");
                drop(state);
                setup.engine.shutdown();
                assert!(setup.engine.inner().state.lock_lenient().questions.address_asked().is_none(), "{number}");
            }
        }
    }

    #[test]
    fn a_click_that_ended_is_not_done_by_the_worker_that_holds_it() {
        let later: [fn(&mut State, ViewerId); 3] = [
            |state, viewer| set_mode(state, viewer, ViewerMode::Info).unwrap(),
            |state, viewer| drop(reload(state, viewer).unwrap()),
            |state, viewer| set_encoding(state, viewer, Some("windows-1251")).unwrap(),
        ];
        for (number, later) in later.into_iter().enumerate() {
            let (setup, viewer, address) = shown_page();
            let start = without_worker(&setup);
            clicked(&setup, &address, "l/0");
            let work = start.mailbox.take().unwrap();

            later(&mut setup.engine.inner().state.lock_lenient(), viewer);
            work_on(&setup, &start, &work);

            assert_eq!(came(&setup), (None, None), "{number}");
        }
    }

    /// A link to the web: the page gone back to is not read yet, and a file is looked for from no such page.
    #[test]
    fn a_click_that_waits_is_not_done_once_the_way_back_was_gone() {
        let (setup, _, address) = shown_page();
        clicked(&setup, &address, "f/b.html");
        let (viewer, address) = next_page(&setup, "b.html");
        let start = without_worker(&setup);
        assert!(!setup.engine.page_navigates(&address.replace("f/b.html", "l/0")));

        back(&mut setup.engine.inner().state.lock_lenient(), viewer).unwrap();
        assert_eq!(setup.engine.snapshot().unwrap().viewer.unwrap().name, "page.html");
        work_on(&setup, &start, &start.mailbox.take().unwrap());

        assert_eq!(came(&setup), (None, None));
    }

    #[test]
    fn a_click_the_worker_holds_is_not_done_once_a_newer_one_came() {
        let web = || (Some("https://ok.example/".to_owned()), None);
        let file = || (None, Some(PathBuf::from("b.html")));
        for (held, newer, came_of_it) in
            [("f/a.html", "l/0", web()), ("l/0", "f/b.html", file()), ("f/a.html", "f/b.html", file())]
        {
            let (setup, _, address) = shown_page();
            let start = without_worker(&setup);
            clicked(&setup, &address, held);
            let work = start.mailbox.take().unwrap();
            clicked(&setup, &address, newer);

            work_on(&setup, &start, &work);
            assert_eq!(came(&setup), (None, None), "{held}, then {newer}");

            work_on(&setup, &start, &start.mailbox.take().unwrap());
            assert_eq!(came(&setup), came_of_it, "{held}, then {newer}");
        }
    }

    #[test]
    fn a_click_that_another_mode_ended_is_not_revived_by_a_newer_one() {
        let (setup, viewer, address) = shown_page();
        let start = without_worker(&setup);
        clicked(&setup, &address, "l/0");
        let work = start.mailbox.take().unwrap();
        for mode in [ViewerMode::Info, ViewerMode::Html] {
            set_mode(&mut setup.engine.inner().state.lock_lenient(), viewer, mode).unwrap();
        }
        clicked(&setup, &address, "f/b.html");

        work_on(&setup, &start, &work);
        assert_eq!(came(&setup), (None, None));

        work_on(&setup, &start, &start.mailbox.take().unwrap());
        assert_eq!(came(&setup), (None, Some("b.html".into())));
    }

    #[test]
    fn a_newer_click_ends_the_search_of_the_one_before_at_once() {
        let (setup, _, address) = shown_page();
        let start = without_worker(&setup);
        clicked(&setup, &address, "f/b.html");
        work_on(&setup, &start, &start.mailbox.take().unwrap());
        assert_eq!(came(&setup), (None, Some("b.html".into())), "it is looked for");

        clicked(&setup, &address, "l/0");

        assert_eq!(came(&setup), (None, None));
    }

    #[test]
    fn nothing_prints_the_address_of_a_click() {
        for address in [
            Address::Web { address: "https://secret.example".to_owned() },
            Address::Inside { path: "secret.md".into(), fragment: None },
        ] {
            assert_eq!(format!("{:?}", Work::Click { number: 1, address }), "Click");
        }
    }

    #[test]
    fn an_address_or_a_path_of_a_link_is_never_printed() {
        let ask = AddressAsk { viewer: ViewerId::new(3), address: "https://secret.example".to_owned() };
        let wish = Wish { root: "/secret".into(), path: "secret.md".into() };

        assert_eq!(
            format!("{:?}", Asker::OpenAddress(ask)),
            "OpenAddress(AddressAsk { viewer: ViewerId(3), address: 22 })"
        );
        assert_eq!(format!("{wish:?}"), "Wish { path: 9, .. }");
    }
}

mod positive {
    use super::*;
    use crate::viewer::session::{Shown, begin};

    #[test]
    fn the_page_at_any_fragment_is_here() {
        for fragment in ["", "#", "#part", "#a#b", "#%C3%A9?a/b"] {
            assert!(read_click(&page(), &format!("{}{fragment}", page())) == Click::Here, "{fragment}");
        }
    }

    #[test]
    fn a_number_and_a_path_are_read() {
        for (written, click) in [
            ("l/0", Click::Link(0)),
            ("l/10", Click::Link(10)),
            ("f/b.html", Click::Inside("b.html".to_owned())),
            ("f/docs/b%20c.html?q#part", Click::Inside("docs/b%20c.html?q#part".to_owned())),
            ("f/", Click::Inside(String::new())),
        ] {
            assert!(read_click(&page(), &format!("{TOKEN}/{written}")) == click, "{written}");
        }
    }

    #[test]
    fn no_way_leads_back_to_a_zone_that_is_gone() {
        let setup = engine_over_content(&[Node::Folder("home")], Arc::new(FakeContent::new()));
        let mut state = setup.engine.inner().state.lock_lenient();
        let here = state.panels.get(PanelId::Left).location().clone();
        let (mut session, _) = begin(&mut state, PanelId::Left, here.clone(), "a.md".to_owned()).unwrap();
        let there = Location { zone: ZoneId::new(99), path: "/there/b.md".into() };
        for (number, at) in [here.clone(), there, here.clone()].into_iter().enumerate() {
            let viewer = ViewerId::new(u32::try_from(number).unwrap() + 10);
            session.file = Shown::new(at);
            drop(session.follow_to(viewer, here.clone(), PathBuf::new(), None));
        }

        assert!(session.way_back.drop_zones(|zone| zone != here.zone));
        assert!(!session.way_back.drop_zones(|zone| zone != here.zone));

        let left = std::iter::from_fn(|| session.way_back.pop()).map(|left| left.zone()).collect::<Vec<_>>();
        assert_eq!(left, [here.zone, here.zone]);
    }
}
