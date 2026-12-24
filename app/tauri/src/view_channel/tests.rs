//! The channel over a fake core with a gate for each group that shall hang, and the key of the IPC over Tauri's mock.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::thread;

use commander_core::{CancelToken, PanelId};
use commander_store::DataFolder;
use commander_testing::{FixtureTree, Gate, Node};
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponse};
use tauri::test::{INVOKE_KEY, MockRuntime, mock_app, mock_builder, mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{App, State, WebviewWindowBuilder};

use super::*;
use crate::compose::{Mode, Paths, compose, test_host};
use crate::test_support::GUARD;

const PAGE_POLICY: &str = "default-src 'none'; img-src view: data:; style-src view: 'unsafe-inline'; form-action 'none'; base-uri 'none'; sandbox";
const OTHER_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

/// Answers with the path it was asked for; a group with a gate waits at it, and a path with `panic` in it panics.
#[derive(Default)]
struct FakeCore {
    gates: HashMap<&'static str, Gate>,
    ended: Mutex<HashSet<String>>,
}

impl FakeCore {
    /// A core in which each of `groups` hangs until its gate is opened.
    fn hanging(groups: &[&'static str]) -> Arc<Self> {
        Arc::new(Self { gates: groups.iter().map(|group| (*group, Gate::new())).collect(), ended: Mutex::default() })
    }

    /// The token `group` ends: its session was closed.
    fn end(&self, group: &str) {
        self.ended.lock().unwrap().insert(group.to_owned());
    }

    fn let_go(&self) {
        self.gates.values().for_each(Gate::open);
    }
}

impl Serves for FakeCore {
    fn serve(&self, path: &str) -> Served {
        if let Some(gate) = path.split('/').nth(1).and_then(|group| self.gates.get(group)) {
            gate.wait_or_cancel(&CancelToken::new());
        }
        assert!(!path.contains("panic"), "a panic of the core");
        if path.contains("missing") {
            return Served::NotFound;
        }
        Served::Found { bytes: path.as_bytes().to_vec(), media: "image/png", page: false }
    }

    fn is_alive(&self, token: &str) -> bool {
        !self.ended.lock().unwrap_or_else(PoisonError::into_inner).contains(token)
    }
}

/// The answers of a channel, each with the number of its request.
struct Answers {
    sender: Sender<(usize, Response<Vec<u8>>)>,
    receiver: Receiver<(usize, Response<Vec<u8>>)>,
    asked: usize,
}

impl Answers {
    fn new() -> Self {
        let (sender, receiver) = channel();
        Self { sender, receiver, asked: 0 }
    }

    /// Asks `view` for `address`.
    fn ask(&mut self, view: &ViewChannel, address: &str) {
        self.send(view, &get(address));
    }

    fn send(&mut self, view: &ViewChannel, request: &Request<Vec<u8>>) {
        let (sender, number) = (self.sender.clone(), self.asked);
        self.asked += 1;
        view.ask(request, Box::new(move |response| sender.send((number, response)).unwrap()));
    }

    fn next(&self) -> Response<Vec<u8>> {
        self.receiver.recv_timeout(GUARD).unwrap().1
    }

    /// The answers that are there already: what `ask` gave on this thread.
    fn at_once(&self) -> Vec<Response<Vec<u8>>> {
        self.receiver.try_iter().map(|(_, response)| response).collect()
    }

    /// How often each request was answered: every answer, until no responder is left that could give one.
    fn all(self) -> BTreeMap<usize, usize> {
        let Self { sender, receiver, asked } = self;
        drop(sender);
        let mut counts: BTreeMap<usize, usize> = (0..asked).map(|number| (number, 0)).collect();
        loop {
            match receiver.recv_timeout(GUARD) {
                Ok((number, _)) => *counts.entry(number).or_default() += 1,
                Err(end) => {
                    assert_eq!(end, RecvTimeoutError::Disconnected, "a request is still not answered: {counts:?}");
                    return counts;
                }
            }
        }
    }
}

fn request(method: &str, address: &str) -> Request<Vec<u8>> {
    Request::builder().method(method).uri(address).body(Vec::new()).unwrap()
}

fn get(address: &str) -> Request<Vec<u8>> {
    request("GET", address)
}

/// The whole of a response, to compare it with another.
fn whole(response: &Response<Vec<u8>>) -> String {
    format!("{response:?}")
}

/// The headers of a response, sorted.
fn headers(response: &Response<Vec<u8>>) -> BTreeMap<&str, &str> {
    response.headers().iter().map(|(name, value)| (name.as_str(), value.to_str().unwrap())).collect()
}

fn policy(response: &Response<Vec<u8>>) -> &str {
    headers(response)["content-security-policy"]
}

fn found(page: bool) -> Served {
    Served::Found { bytes: b"content".to_vec(), media: if page { "text/html" } else { "image/png" }, page }
}

fn over(core: &Arc<FakeCore>) -> ViewChannel {
    ViewChannel::new(Arc::<FakeCore>::clone(core))
}

/// The commands of the mock app that ran.
#[derive(Default)]
struct Runs(AtomicUsize);

#[tauri::command]
#[expect(clippy::needless_pass_by_value, reason = "Tauri hands a command its state by value")]
fn counted(runs: State<'_, Runs>) {
    runs.0.fetch_add(1, Ordering::SeqCst);
}

/// An app with the scheme registered, as the shell's.
fn app_with_the_scheme() -> App<MockRuntime> {
    let app = register(mock_builder())
        .invoke_handler(tauri::generate_handler![counted])
        .build(mock_context(noop_assets()))
        .unwrap();
    app.manage(Runs::default());
    app
}

/// Sends the command `counted` from a page of the channel with `key`. The receiver is disconnected once nobody can
/// answer any more.
fn call_from_a_shown_page(app: &App<MockRuntime>, key: &str) -> Receiver<InvokeResponse> {
    let window = WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default()).build().unwrap();
    let request = InvokeRequest {
        cmd: "counted".into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: "view://localhost/0123456789abcdef0123456789abcdef/f/a.html".parse().unwrap(),
        body: InvokeBody::default(),
        headers: tauri::http::HeaderMap::default(),
        invoke_key: key.to_owned(),
    };
    let (sender, answers) = channel();
    let webview: &tauri::Webview<MockRuntime> = window.as_ref();
    webview.clone().on_message(
        request,
        Box::new(move |_webview, _command, response, _callback, _error| sender.send(response).unwrap()),
    );
    answers
}

fn runs(app: &App<MockRuntime>) -> usize {
    app.state::<Runs>().0.load(Ordering::SeqCst)
}

mod negative {
    use super::*;

    #[test]
    fn another_scheme_is_refused() {
        for address in ["http://localhost/t/f/a", "https://localhost/t/f/a", "tauri://localhost/t/f/a", "/t/f/a"] {
            assert_eq!(asked_path(&get(address)), None, "{address}");
        }
    }

    #[test]
    fn another_host_a_port_or_a_user_is_refused() {
        for address in [
            "view://evil/t/f/a",
            "view://LOCALHOST/t/f/a",
            "view://localhost.evil/t/f/a",
            "view://127.0.0.1/t/f/a",
            "view://localhost:80/t/f/a",
            "view://user@localhost/t/f/a",
            "view://user:word@localhost/t/f/a",
        ] {
            assert_eq!(asked_path(&get(address)), None, "{address}");
        }
    }

    #[test]
    fn every_method_but_get_is_refused() {
        for method in ["HEAD", "POST", "PUT", "DELETE", "OPTIONS", "PATCH", "TRACE", "CONNECT", "get", "OTHER"] {
            assert_eq!(asked_path(&request(method, "view://localhost/t/f/a")), None, "{method}");
        }
    }

    #[test]
    fn a_query_is_refused_an_empty_one_too() {
        for address in ["view://localhost/t/f/a?b=c", "view://localhost/t/f/a?"] {
            assert_eq!(asked_path(&get(address)), None, "{address}");
        }
    }

    #[test]
    fn a_panic_is_answered_as_not_found() {
        let (view, mut answers) = (over(&FakeCore::hanging(&[])), Answers::new());

        answers.ask(&view, "view://localhost/t/f/panic");

        assert_eq!(whole(&answers.next()), whole(&answer(Served::NotFound)));
    }

    #[test]
    fn before_the_engine_everything_is_refused() {
        let app = mock_app();

        let served = AppEngine(app.handle().clone()).serve("/0123456789abcdef0123456789abcdef/f/a.png");

        assert!(matches!(served, Served::NotFound), "{served:?}");
    }

    #[test]
    fn after_the_engines_end_everything_is_refused() {
        let tree = FixtureTree::build(&[Node::Folder("home")]).unwrap();
        let root = fs::canonicalize(tree.root()).unwrap();
        let paths = Paths {
            data_folder: DataFolder::open(root.join("data")).unwrap(),
            home: root.join("home"),
            applications: root.join("Applications"),
        };
        let app = mock_app();
        app.manage(compose(paths, test_host(&root), Mode::DryRun { log: None }).unwrap().engine);
        app.state::<Engine>().shutdown();

        let served = AppEngine(app.handle().clone()).serve("/0123456789abcdef0123456789abcdef/f/a.png");

        assert!(matches!(served, Served::NotFound), "{served:?}");
    }

    #[test]
    fn every_refusal_is_the_same_answer() {
        let refused = [
            get("http://localhost/t/f/a"),
            get("view://evil/t/f/a"),
            get("view://localhost:80/t/f/a"),
            request("POST", "view://localhost/t/f/a"),
            get("view://localhost/t/f/a?"),
            get("view://localhost/t/f/panic"),
            get("view://localhost/t/f/missing"),
        ];
        let view = over(&FakeCore::hanging(&[]));

        for request in refused {
            let mut answers = Answers::new();
            answers.send(&view, &request);
            let response = answers.next();

            assert_eq!(response.status(), 404, "{request:?}");
            assert!(response.body().is_empty(), "{request:?}");
            assert_eq!(whole(&response), whole(&answer(Served::NotFound)), "{request:?}");
        }
    }

    #[test]
    fn a_fifth_request_of_a_group_waits() {
        let core = FakeCore::hanging(&["slow"]);
        let (view, mut answers) = (over(&core), Answers::new());

        for _ in 0..5 {
            answers.ask(&view, "view://localhost/slow/f/a");
        }

        assert_eq!(view.counts(), (4, 1));
        core.let_go();
        assert!(answers.all().values().all(|times| *times == 1));
    }

    #[test]
    fn a_group_that_hangs_does_not_stop_another() {
        let core = FakeCore::hanging(&["slow"]);
        let (view, mut answers) = (over(&core), Answers::new());
        for _ in 0..4 + 2_048 {
            answers.ask(&view, "view://localhost/slow/f/a");
        }

        answers.ask(&view, "view://localhost/next/f/b");

        assert_eq!(answers.next().body(), b"/next/f/b");
        core.let_go();
    }

    #[test]
    fn a_seventeenth_read_waits_whatever_its_group() {
        let core = FakeCore::hanging(&["a", "b", "c", "d", "e"]);
        let (view, mut answers) = (over(&core), Answers::new());

        for group in ["a", "b", "c", "d", "e"] {
            for _ in 0..4 {
                answers.ask(&view, &format!("view://localhost/{group}/f/a"));
            }
        }

        assert_eq!(view.counts(), (16, 4));
        core.let_go();
        assert!(answers.all().values().all(|times| *times == 1));
    }

    #[test]
    fn the_2049th_waiting_request_of_a_group_is_answered_busy() {
        let core = FakeCore::hanging(&["slow"]);
        let (view, mut answers) = (over(&core), Answers::new());
        for _ in 0..4 + 2_048 {
            answers.ask(&view, "view://localhost/slow/f/a");
        }
        assert!(answers.at_once().is_empty());

        answers.ask(&view, "view://localhost/slow/f/a");

        let refused = answers.at_once();
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].status(), 503);
        assert_eq!(whole(&refused[0]), whole(&busy()));
        assert_eq!(view.counts(), (4, 2_048));
        core.let_go();
    }

    #[test]
    fn the_4097th_waiting_request_is_answered_busy() {
        let core = FakeCore::hanging(&["a", "b", "c", "d"]);
        let (view, mut answers) = (over(&core), Answers::new());
        for group in ["a", "b", "c", "d"] {
            for _ in 0..4 + 1_024 {
                answers.ask(&view, &format!("view://localhost/{group}/f/a"));
            }
        }
        assert!(answers.at_once().is_empty());
        assert_eq!(view.counts(), (16, 4_096));

        answers.ask(&view, "view://localhost/next/f/a");

        let refused = answers.at_once();
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].status(), 503);
        assert_eq!(view.counts(), (16, 4_096));
        core.let_go();
    }

    #[test]
    fn what_waits_for_a_token_that_ended_is_refused_at_once() {
        let core = FakeCore::hanging(&["old", "other"]);
        let (view, mut answers) = (over(&core), Answers::new());
        for group in ["old", "other"] {
            for _ in 0..4 + 10 {
                answers.ask(&view, &format!("view://localhost/{group}/f/a"));
            }
        }
        core.end("old");

        view.let_go_of_the_ended();

        // The disk of both still does not answer: the reads stay, and so does what waits for the other.
        let refused = answers.at_once();
        assert_eq!(refused.len(), 10);
        assert!(refused.iter().all(|response| whole(response) == whole(&answer(Served::NotFound))));
        assert_eq!(view.counts(), (8, 10));
        core.let_go();
        assert!((0..8 + 10).all(|_| answers.next().status() == 200));
    }

    #[test]
    fn a_waiting_request_whose_answer_panics_stops_neither_the_others_nor_the_events() {
        let core = FakeCore::hanging(&["old"]);
        let (view, mut answers) = (over(&core), Answers::new());
        for _ in 0..4 {
            answers.ask(&view, "view://localhost/old/f/a");
        }
        view.ask(
            &get("view://localhost/old/f/a"),
            Box::new(|response| assert_eq!(response.status(), 0, "a panic of the answer")),
        );
        for _ in 0..3 {
            answers.ask(&view, "view://localhost/old/f/a");
        }
        core.end("old");

        // It returns: a panic here would end the thread of the events.
        view.let_go_of_the_ended();

        let refused = answers.at_once();
        assert_eq!(refused.len(), 3);
        assert!(refused.iter().all(|response| whole(response) == whole(&answer(Served::NotFound))));
        assert_eq!(view.counts(), (4, 0));
        core.let_go();
    }

    #[test]
    fn a_token_that_ended_while_it_is_read_waits_no_more() {
        let core = FakeCore::hanging(&["old"]);
        let (view, mut answers) = (over(&core), Answers::new());
        for _ in 0..4 {
            answers.ask(&view, "view://localhost/old/f/a");
        }
        core.end("old");
        view.let_go_of_the_ended();

        answers.ask(&view, "view://localhost/old/f/a");

        let refused = answers.at_once();
        assert_eq!(refused.len(), 1);
        assert_eq!(whole(&refused[0]), whole(&answer(Served::NotFound)));
        assert_eq!(view.counts(), (4, 0));
        core.let_go();
    }

    #[test]
    fn nothing_is_kept_of_a_token_that_ended_once_its_reads_are_back() {
        let mut desk = Desk::default();
        let job = Job { group: "old".to_owned(), path: "/old/f/a".to_owned(), respond: Box::new(|_| {}) };
        assert!(matches!(desk.take(job), Place::Read(_)));
        desk.let_go(&HashSet::from(["old".to_owned()]));
        assert!(!desk.ended.is_empty());

        assert!(desk.end("old").is_none());

        assert!(desk.groups().is_empty() && desk.ended.is_empty());
    }

    #[test]
    fn a_change_of_the_viewer_lets_go_of_what_ended_and_another_event_does_not() {
        lets_go_of_what_ended(&Event::ViewerChanged { viewer: None });
    }

    #[test]
    fn a_change_of_the_quick_view_lets_go_of_what_ended() {
        lets_go_of_what_ended(&Event::QuickViewChanged { quick_view: None });
    }

    /// The request that waits for a token which ended is answered once `change` is heard, and not by another event.
    fn lets_go_of_what_ended(change: &Event) {
        let app = mock_app();
        let core = FakeCore::hanging(&["old"]);
        app.manage(over(&core));
        let view = app.state::<ViewChannel>();
        let mut answers = Answers::new();
        for _ in 0..5 {
            answers.ask(&view, "view://localhost/old/f/a");
        }
        core.end("old");

        hear(app.handle(), &Event::ActivePanelChanged { panel: PanelId::Left });
        assert!(answers.at_once().is_empty());
        hear(app.handle(), change);

        assert_eq!(answers.at_once().len(), 1);
        core.let_go();
    }

    #[test]
    fn a_thread_that_cannot_start_is_answered_busy_and_gives_its_place_back() {
        let view = ViewChannel::with_threads(FakeCore::hanging(&[]), |_work| Err(io::Error::other("no thread")));
        let mut answers = Answers::new();

        for _ in 0..5 {
            answers.ask(&view, "view://localhost/t/f/a");
        }

        let refused = answers.at_once();
        assert_eq!(refused.len(), 5);
        assert!(refused.iter().all(|response| response.status() == 503));
        assert_eq!(view.counts(), (0, 0));
    }

    #[test]
    fn a_responder_that_panics_gives_its_place_back() {
        let view = over(&FakeCore::hanging(&[]));
        for _ in 0..4 {
            view.ask(
                &get("view://localhost/t/f/a"),
                Box::new(|response| assert_eq!(response.status(), 0, "a panic of the web view's library")),
            );
        }
        let mut answers = Answers::new();

        answers.ask(&view, "view://localhost/t/f/b");

        assert_eq!(answers.next().body(), b"/t/f/b");
    }

    #[test]
    fn every_request_is_answered_once() {
        let core = FakeCore::hanging(&["a", "b", "c", "d"]);
        let (view, mut answers) = (over(&core), Answers::new());
        for _ in 0..30 {
            for group in ["a", "b", "c", "d", "free"] {
                answers.ask(&view, &format!("view://localhost/{group}/f/a"));
                answers.ask(&view, &format!("view://localhost/{group}/f/panic"));
                answers.ask(&view, &format!("view://localhost/{group}/f/a?"));
            }
        }
        core.end("a");
        view.let_go_of_the_ended();
        core.let_go();
        // Whoever closes the window does not wait for the threads, and they still answer.
        drop(view);

        let counts = answers.all();

        assert_eq!(counts.len(), 450);
        assert!(counts.values().all(|times| *times == 1), "{counts:?}");
    }

    #[test]
    fn a_request_from_the_view_origin_without_the_key_runs_nothing() {
        let app = app_with_the_scheme();

        let answers = call_from_a_shown_page(&app, "not the key");

        assert!(matches!(answers.recv_timeout(GUARD), Err(RecvTimeoutError::Disconnected)));
        assert_eq!(runs(&app), 0);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_policy_of_a_page_is_byte_for_byte() {
        assert_eq!(policy(&answer(found(true))), PAGE_POLICY);
    }

    /// The browser tests prove what this very text holds back.
    #[test]
    fn the_policy_of_a_page_is_the_fixture() {
        let fixture = include_str!("../../../../fixtures/viewer/page-policy.txt");

        assert_eq!(policy(&answer(found(true))), fixture);
    }

    #[test]
    fn the_policy_of_anything_else_is_byte_for_byte() {
        for response in [answer(found(false)), answer(Served::NotFound), busy()] {
            assert_eq!(policy(&response), OTHER_POLICY);
        }
    }

    #[test]
    fn every_answer_has_the_four_headers_and_no_other() {
        let four = |policy| {
            BTreeMap::from([
                ("x-content-type-options", "nosniff"),
                ("cache-control", "no-store"),
                ("referrer-policy", "no-referrer"),
                ("content-security-policy", policy),
            ])
        };
        let typed = |media, policy| {
            let mut all = four(policy);
            all.insert("content-type", media);
            all
        };

        for (response, status, body, expected) in [
            (answer(found(true)), 200, &b"content"[..], typed("text/html", PAGE_POLICY)),
            (answer(found(false)), 200, b"content", typed("image/png", OTHER_POLICY)),
            (answer(Served::NotFound), 404, b"", four(OTHER_POLICY)),
            (busy(), 503, b"", four(OTHER_POLICY)),
        ] {
            assert_eq!(response.status(), status);
            assert_eq!(response.body(), body);
            assert_eq!(headers(&response), expected);
            assert_eq!(response.headers().len(), expected.len(), "a header is there twice");
        }
    }

    #[test]
    fn a_request_is_answered_off_the_thread_that_asked() {
        let view = over(&FakeCore::hanging(&[]));
        let (sender, answered_on) = channel();

        view.ask(
            &get("view://localhost/t/f/a"),
            Box::new(move |_| {
                let thread = thread::current();
                sender.send((thread.id(), thread.name().map(str::to_owned))).unwrap();
            }),
        );

        let (id, name) = answered_on.recv_timeout(GUARD).unwrap();
        assert_ne!(id, thread::current().id());
        assert_eq!(name.as_deref(), Some("commander-view"));
    }

    #[test]
    fn the_escapes_reach_the_core_as_they_came() {
        let (view, mut answers) = (over(&FakeCore::hanging(&[])), Answers::new());

        answers.ask(&view, "view://localhost/t/f/a%20b%2Fc%2e%C3%A9+%25");

        assert_eq!(answers.next().body(), b"/t/f/a%20b%2Fc%2e%C3%A9+%25");
    }

    #[test]
    fn a_range_is_answered_with_the_whole() {
        let mut request = get("view://localhost/t/f/a");
        request.headers_mut().insert("range", "bytes=0-1".parse().unwrap());
        let (view, mut answers) = (over(&FakeCore::hanging(&[])), Answers::new());

        answers.send(&view, &request);

        let response = answers.next();
        assert_eq!((response.status().as_u16(), &response.body()[..]), (200, &b"/t/f/a"[..]));
    }

    #[test]
    fn hundreds_of_pictures_a_page_asks_for_at_once_are_all_given() {
        let core = FakeCore::hanging(&["page"]);
        let (view, mut answers) = (over(&core), Answers::new());
        for number in 0..900 {
            answers.ask(&view, &format!("view://localhost/page/f/{number}.png"));
        }

        core.let_go();

        assert!((0..900).all(|_| answers.next().status() == 200));
    }

    #[test]
    fn what_waits_is_read_once_a_place_is_free() {
        let core = FakeCore::hanging(&["slow"]);
        let (view, mut answers) = (over(&core), Answers::new());
        for number in 0..52 {
            answers.ask(&view, &format!("view://localhost/slow/f/{number}"));
        }

        core.let_go();

        let mut read: Vec<Vec<u8>> = (0..52).map(|_| answers.next().into_body()).collect();
        let mut asked: Vec<Vec<u8>> = (0..52).map(|number| format!("/slow/f/{number}").into_bytes()).collect();
        read.sort();
        asked.sort();
        assert_eq!(read, asked);
    }

    /// The control of `a_request_from_the_view_origin_without_the_key_runs_nothing`: the scheme's origin is trusted, so
    /// nothing may ever hand the key to a frame.
    #[test]
    fn the_key_alone_stands_there() {
        let app = app_with_the_scheme();

        let answers = call_from_a_shown_page(&app, INVOKE_KEY);

        assert!(matches!(answers.recv_timeout(GUARD), Ok(InvokeResponse::Ok(_))));
        assert_eq!(runs(&app), 1);
    }
}
