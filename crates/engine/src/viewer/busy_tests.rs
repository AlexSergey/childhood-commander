//! A file opened while as many threads as may hang are held: it waits for one of them without a lock, and only then
//! says that they are too many. The patience is a gate, which nothing but the test opens.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use commander_core::{
    BrowseStep, CancelToken, CommandError, FindHow, FindQuery, ViewerBody, ViewerId, ViewerRequest, ViewerView, ZoneAct,
};
use commander_testing::{ContentRead, FakeContent, Gate, Node};

use super::Rest;
use super::session::HUNG_VIEWERS;
use crate::engine::{LIMITS, Limits};
use crate::testing::{
    Setup, cursor_on, engine_over_content, engine_over_content_with_limits, home, next_quick_view, next_viewer,
    open_left, open_stick,
};

const GUARD: Duration = Duration::from_secs(10);

/// How much a search reads at once; the index reads more, and the rows of the start less.
const BLOCK: u64 = 64 * 1024;

const TREE: &[Node<'_>] = &[
    Node::File("home/a.txt", 5),
    Node::File("home/b.txt", 5),
    Node::File("home/c.txt", 5),
    Node::File("home/d.txt", 5),
    Node::File("home/e.txt", 5),
    Node::File("home/f.txt", 5),
    Node::File("home/one.png", 24),
    Node::File("home/two.png", 24),
];

/// Four viewers closed while their disk does not answer, and the patience at a gate.
struct Busy {
    setup: Setup,
    content: Arc<FakeContent>,
    held: Vec<Arc<Gate>>,
    patience: Arc<Gate>,
}

fn busy() -> Busy {
    let hung = ["a.txt", "b.txt", "c.txt", "d.txt"];
    let (content, held) = hung.iter().fold((FakeContent::new(), Vec::new()), |(content, mut held), name| {
        let (content, gate) = content.held_at(&home().join(name));
        held.push(gate);
        (content, held)
    });
    for name in ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt", "f.txt"] {
        content.put(&home().join(name), b"12345");
    }
    let png = [b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".as_slice(), &4_u32.to_be_bytes(), &3_u32.to_be_bytes()].concat();
    for name in ["one.png", "two.png"] {
        content.put(&home().join(name), &png);
    }
    let (content, patience) = (Arc::new(content), Arc::new(Gate::new()));
    let limits = Limits { patience: Rest::Until(Arc::clone(&patience)), ..LIMITS };
    let setup = engine_over_content_with_limits(TREE, Arc::clone(&content), limits);
    assert!(setup.engine.wait_idle(GUARD));
    for (name, gate) in hung.iter().zip(&held) {
        cursor_on(&setup, name);
        open_left(&setup);
        assert!(gate.wait_until_reached());
        setup.engine.viewer(ViewerRequest::Close).unwrap();
        while next_viewer(&setup).is_some() {}
    }
    assert_eq!(away(&setup), HUNG_VIEWERS);
    Busy { setup, content, held, patience }
}

fn away(setup: &Setup) -> usize {
    setup.engine.inner().state.lock_lenient().viewers.away()
}

/// Asks until `is_so`, for what no event tells; a guard, never a timing assumption.
fn until(what: &str, is_so: impl Fn() -> bool) {
    let deadline = Instant::now() + GUARD;
    while !is_so() {
        assert!(Instant::now() < deadline, "not within {GUARD:?}: {what}");
        std::thread::yield_now();
    }
}

fn is_busy(view: &ViewerView) -> bool {
    view.body == ViewerBody::Failed { reason: CommandError::ViewerBusy.text() }
}

impl Busy {
    fn open(&self, name: &str) {
        cursor_on(&self.setup, name);
        open_left(&self.setup);
    }

    fn view(&self) -> Option<ViewerView> {
        self.setup.engine.snapshot().unwrap().viewer
    }

    /// Opens `name`, which waits.
    fn wait_with(&self, name: &str) -> ViewerView {
        self.open(name);
        let view = next_viewer(&self.setup).unwrap();
        assert_eq!((view.name.as_str(), &view.body), (name, &ViewerBody::Opening));
        view
    }

    /// The next view that `is_so`.
    fn next(&self, is_so: impl Fn(&ViewerView) -> bool) -> ViewerView {
        std::iter::repeat_with(|| next_viewer(&self.setup).unwrap()).find(|view| is_so(view)).unwrap()
    }

    fn paths(&self) -> BTreeSet<PathBuf> {
        self.content.reads().into_iter().map(|read| read.path).collect()
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        for gate in &self.held {
            gate.open();
        }
    }
}

/// `HUNG_VIEWERS` viewers of a long text, each closed after `ask`, when a read of it that `is_held` waits at the gate.
fn closed_while_held(is_held: fn(&ContentRead) -> bool, ask: impl Fn(&Setup, ViewerId)) -> (Setup, Arc<Gate>) {
    let gate = Arc::new(Gate::new());
    let held = Arc::clone(&gate);
    let content = Arc::new(FakeContent::new().judging(move |_, read| {
        if is_held(read) {
            held.wait_or_cancel(&CancelToken::new());
        }
        Ok(())
    }));
    content.put(&home().join("a.txt"), "0123456\n".repeat(20_000).as_bytes());
    let setup = engine_over_content(TREE, Arc::clone(&content));
    assert!(setup.engine.wait_idle(GUARD));
    cursor_on(&setup, "a.txt");
    for closed in 0..HUNG_VIEWERS {
        open_left(&setup);
        let mut views = std::iter::repeat_with(|| next_viewer(&setup).unwrap());
        ask(&setup, views.find(|view| matches!(view.body, ViewerBody::Text(_))).unwrap().viewer);
        until("it reads", || content.reads().iter().filter(|read| is_held(read)).count() > closed);
        setup.engine.viewer(ViewerRequest::Close).unwrap();
        while next_viewer(&setup).is_some() {}
    }
    (setup, gate)
}

mod negative {
    use super::*;

    #[test]
    fn a_closed_session_is_away_until_its_index_is_back() {
        let (setup, gate) = closed_while_held(|read| read.len > BLOCK, |_, _| {});

        until("each worker is back, no index is", || away(&setup) == HUNG_VIEWERS);
        gate.open();
        until("each index is back", || away(&setup) == 0);
    }

    #[test]
    fn a_closed_session_is_away_until_its_search_is_back() {
        let is_of_the_search = |read: &ContentRead| read.len <= BLOCK && read.offset >= BLOCK;
        let query = FindQuery { text: "x".to_owned(), how: FindHow::Text, match_case: false, whole_words: false };
        let (setup, gate) = closed_while_held(is_of_the_search, |setup, viewer| {
            let find = ViewerRequest::Find { viewer, query: query.clone(), back: false, asked: 1 };
            setup.engine.viewer(find).unwrap();
        });

        until("each worker is back, no search is", || away(&setup) == HUNG_VIEWERS);
        gate.open();
        until("each search is back", || away(&setup) == 0);
    }

    #[test]
    fn too_many_held_threads_are_said_once_the_patience_is_over() {
        let busy = busy();
        let waiting = busy.wait_with("e.txt");

        busy.patience.open();

        let said = busy.next(|view| view.body != ViewerBody::Opening);
        assert!(is_busy(&said), "{said:?}");
        assert_eq!((said.viewer, said.name.as_str()), (waiting.viewer, "e.txt"));
        assert_eq!(busy.paths(), BTreeSet::new(), "nothing was read");
        assert_eq!(away(&busy.setup), HUNG_VIEWERS);
    }

    #[test]
    fn a_reload_after_that_waits_again() {
        let busy = busy();
        let viewer = busy.wait_with("e.txt").viewer;
        busy.patience.open();
        busy.next(is_busy);

        busy.setup.engine.viewer(ViewerRequest::Reload { viewer }).unwrap();

        assert_eq!(next_viewer(&busy.setup).unwrap().body, ViewerBody::Opening);
        busy.next(is_busy);
        busy.held[0].open();
        busy.next(|view| matches!(view.body, ViewerBody::Text(_)));
    }

    #[test]
    fn whatever_ends_the_viewer_ends_its_wait_at_once() {
        type End = fn(&Busy);
        let ends: [(&str, End); 3] = [
            ("close", |busy| busy.setup.engine.viewer(ViewerRequest::Close).unwrap()),
            ("another file", |busy| busy.open("f.txt")),
            ("an end while it is said", |busy| {
                busy.patience.open();
                busy.next(is_busy);
                busy.setup.engine.viewer(ViewerRequest::Close).unwrap();
            }),
        ];
        for (name, end) in ends {
            let busy = busy();
            busy.wait_with("e.txt");
            let is_waiting = || busy.setup.engine.inner().workers.running();
            let before = is_waiting();

            end(&busy);

            // The patience has no end here: the thread that waited is back for another reason.
            let left = if name == "another file" { before } else { before - 1 };
            until(name, || is_waiting() == left && away(&busy.setup) == HUNG_VIEWERS);
            assert_eq!(busy.paths(), BTreeSet::new(), "{name}");
        }
    }

    #[test]
    fn an_eject_ends_the_wait_at_once() {
        let busy = busy();
        busy.content.put(Path::new("/Volumes/STICK/x.txt"), b"x");
        let zone = open_stick(&busy.setup, &[Node::File("x.txt", 1)]);
        busy.wait_with("x.txt");

        busy.setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

        while next_viewer(&busy.setup).is_some() {}
        until("its thread is back", || away(&busy.setup) == HUNG_VIEWERS);
        assert_eq!(busy.paths(), BTreeSet::new());
    }

    #[test]
    fn a_quit_ends_the_wait_at_once() {
        let busy = busy();
        busy.wait_with("e.txt");
        let running = || busy.setup.engine.inner().workers.running();
        let before = running();

        // What a quit does first, with the four still held, for which it would wait.
        busy.setup.engine.inner().state.lock_lenient().viewers.end();

        until("its thread is back", || running() == before - 1);
        busy.held.iter().for_each(|gate| gate.open());
        busy.setup.engine.shutdown();
        assert_eq!(running(), 0);
        assert_eq!(busy.view().unwrap().body, ViewerBody::Opening, "nothing is said late");
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_held_thread_that_is_back_shows_the_file_waited_for() {
        for is_said in [false, true] {
            let busy = busy();
            let viewer = busy.wait_with("e.txt").viewer;
            if is_said {
                busy.patience.open();
                busy.next(is_busy);
            }

            busy.held[2].open();

            let shown = busy.next(|view| matches!(view.body, ViewerBody::Text(_)));
            assert_eq!((shown.viewer, shown.name.as_str()), (viewer, "e.txt"), "said: {is_said}");
            assert_eq!(shown.notes, []);
            assert_eq!(busy.paths(), BTreeSet::from([home().join("e.txt")]));
        }
    }

    #[test]
    fn a_step_while_it_waits_shows_the_picture_stepped_to() {
        let busy = busy();
        let viewer = busy.wait_with("one.png").viewer;

        busy.setup.engine.viewer(ViewerRequest::Browse { viewer, step: BrowseStep::Next }).unwrap();

        let next = busy.next(|view| view.name == "two.png");
        assert_eq!(next.body, ViewerBody::Opening);
        busy.held[0].open();
        let shown = busy.next(|view| view.body != ViewerBody::Opening);
        assert!(matches!(shown.body, ViewerBody::Image { .. }), "{shown:?}");
        assert_eq!(shown.name, "two.png");
    }

    #[test]
    fn a_thread_that_is_back_shows_what_both_views_wait_for() {
        let busy = busy();
        cursor_on(&busy.setup, "f.txt");
        busy.setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
        assert_eq!(next_quick_view(&busy.setup).unwrap().body, ViewerBody::Opening);
        busy.wait_with("f.txt");

        busy.held[3].open();

        let (mut full, mut quick) = (false, false);
        let deadline = Instant::now() + GUARD;
        while !(full && quick) {
            assert!(Instant::now() < deadline, "full: {full}, quick: {quick}");
            let snapshot = busy.setup.engine.snapshot().unwrap();
            let is_shown = |view: Option<ViewerView>| view.is_some_and(|view| matches!(view.body, ViewerBody::Text(_)));
            (full, quick) = (is_shown(snapshot.viewer), is_shown(snapshot.quick_view));
            std::thread::yield_now();
        }
    }

    /// The patience is over at once here, so any wait would say that too many are held.
    #[test]
    fn files_opened_one_after_another_never_wait_while_there_is_a_place() {
        let busy = busy();
        busy.patience.open();
        // One place is for the thread of the file before, which may still be on its way back.
        let left = HUNG_VIEWERS - 2;
        busy.held.iter().take(2).for_each(|gate| gate.open());

        for press in 0..50 {
            until("those before are back", || away(&busy.setup) == left);
            let name = ["e.txt", "f.txt"][press % 2];
            busy.open(name);
            let viewer = busy.view().unwrap().viewer;

            let shown = busy.next(|view| view.viewer == viewer && view.body != ViewerBody::Opening);
            assert!(matches!(shown.body, ViewerBody::Text(_)), "{press}: {:?}", shown.body);
            assert_eq!(shown.name, name);
        }
    }
}
