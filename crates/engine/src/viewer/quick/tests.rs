//! The quick view over `FakeContent`. Behind the closed gate of the rest the follower never comes to a turn: the test
//! takes it itself, so "nothing came" is looked at after the turn that would have brought it. Whatever a turn begins, it
//! says so under the same lock, before anything is read.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use commander_core::{
    BrowseStep, CopyWhat, CoreKey, Entry, FilterRequest, FindHow, FindQuery, ListingState, Order, PanelView, Text,
    TextArg, VIEWER_FACT_KIND, VIEWER_FACT_LINES, VIEWER_FACT_LINK, VIEWER_FACT_VALUE, VIEWER_KIND_FOLDER,
    VIEWER_KIND_LINK, VIEWER_NOTE_LINK, VIEWER_NOTE_QUICK_CLOUD, VIEWER_NOTE_QUICK_LINK, VIEWER_NOTE_QUICK_PHONE,
    ViewerMode, ViewerPlace, ViewerRequest, ZoneAct, ZoneKey, ZoneKind, core_text,
};
use commander_testing::{FakeContent, FakeFolderSource, Gate, MemoryZoneFiles, Node, ZoneCall};

use super::*;
use crate::engine::{LIMITS, Limits};
use crate::listing::{Arrival, Keep, start_listing};
use crate::panels::SortedListing;
use crate::testing::{
    Setup, cursor_on, engine_over_content_with_limits, events_so_far, home, next_event, next_quick_view, next_viewer,
    open_left, open_new_zone, open_stick, root, zone_info,
};
use crate::viewer::session::HUNG_VIEWERS;
use crate::viewer::wakes::Rest;

const GUARD: Duration = Duration::from_secs(10);

const TREE: &[Node<'_>] = &[
    Node::File("home/a.txt", 5),
    Node::File("home/b.txt", 5),
    Node::File("home/c.txt", 5),
    Node::File("home/d.txt", 5),
    Node::File("home/e.txt", 5),
    Node::File("home/f.txt", 5),
    Node::File("home/link", 5),
    Node::File("home/page.html", 5),
    Node::File("home/photo.png", 24),
    Node::File("home/docs/inner.txt", 5),
];

/// An engine over `TREE` and its content, with the two waits of the quick view at gates.
struct Quickly {
    setup: Setup,
    content: Arc<FakeContent>,
    rest: Arc<Gate>,
    patience: Arc<Gate>,
}

/// The first bytes of a PNG of 4 × 3, which is all the engine reads of it.
fn png() -> Vec<u8> {
    [b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".as_slice(), &4_u32.to_be_bytes(), &3_u32.to_be_bytes()].concat()
}

/// Both gates closed, the cursor on `name`, the quick view off.
fn at(name: &str, content: FakeContent) -> Quickly {
    let quickly = over(TREE, content);
    cursor_on(&quickly.setup, name);
    quickly
}

fn over(tree: &[Node<'_>], content: FakeContent) -> Quickly {
    for name in ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt", "f.txt"] {
        content.put(&home().join(name), b"12345");
    }
    content.link(&home().join("link"), Path::new("a.txt"));
    content.put(&home().join("page.html"), b"<a href='https://ok.example/'>web</a>");
    content.put(&home().join("photo.png"), &png());
    content.folder(&home().join("docs"));
    let (content, rest, patience) = (Arc::new(content), Arc::new(Gate::new()), Arc::new(Gate::new()));
    let limits = Limits {
        readers: GUARD,
        quick_rest: Rest::Until(Arc::clone(&rest)),
        patience: Rest::Until(Arc::clone(&patience)),
        ..LIMITS
    };
    let setup = engine_over_content_with_limits(tree, Arc::clone(&content), limits);
    assert!(setup.engine.wait_idle(GUARD));
    Quickly { setup, content, rest, patience }
}

/// The names of the quick views among `events`, one for each.
fn names_in(events: &[Event]) -> Vec<String> {
    let quick = |event: &Event| match event {
        Event::QuickViewChanged { quick_view } => Some(quick_view.as_ref().map(|view| view.name.clone())),
        _ => None,
    };
    events.iter().filter_map(quick).map(Option::unwrap_or_default).collect()
}

/// Asks until `is_so`, for what no event tells; a guard, never a timing assumption.
fn until(what: &str, is_so: impl Fn() -> bool) {
    let deadline = Instant::now() + GUARD;
    while !is_so() {
        assert!(Instant::now() < deadline, "not within {GUARD:?}: {what}");
        std::thread::yield_now();
    }
}

fn reason_of(view: &ViewerView) -> Option<&Text> {
    match &view.body {
        ViewerBody::Failed { reason } => Some(reason),
        _ => None,
    }
}

fn value_of(view: &ViewerView, label: CoreKey) -> Option<Text> {
    view.facts.iter().find(|fact| fact.label == core_text(label)).map(|fact| fact.value.clone())
}

impl Quickly {
    fn toggle(&self) {
        self.setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
    }

    fn view(&self) -> Option<ViewerView> {
        self.setup.engine.snapshot().unwrap().quick_view
    }

    /// The next quick view of `name` that is no longer `Opening`, a text once its lines are counted: then nothing more is
    /// said of it. None of another entry comes before it.
    fn shown(&self, name: &str) -> ViewerView {
        loop {
            let view = next_quick_view(&self.setup).expect("the quick view is on");
            assert_eq!(view.name, name);
            let is_counted = value_of(&view, VIEWER_FACT_LINES).is_some();
            if view.body != ViewerBody::Opening && (is_counted || !matches!(view.body, ViewerBody::Text(_))) {
                return view;
            }
        }
    }

    /// Turned on, the file `name` under the cursor shown.
    fn on(self, name: &str) -> Self {
        self.toggle();
        self.shown(name);
        self
    }

    fn wakes(&self) -> Wakes {
        let state = self.setup.engine.inner().state.lock_lenient();
        state.viewers.quick.as_ref().expect("the quick view is on").wakes.clone()
    }

    /// The turn that the follower takes once the cursor rested.
    fn turn(&self) -> bool {
        self.turn_with(false)
    }

    fn turn_with(&self, is_patience_over: bool) -> bool {
        turn(self.setup.engine.inner(), &self.wakes(), is_patience_over)
    }

    fn cursor_on(&self, name: &str) {
        cursor_on(&self.setup, name);
    }

    fn events(&self) -> Vec<Event> {
        events_so_far(&self.setup.engine, &self.setup.events)
    }

    fn away(&self) -> usize {
        self.setup.engine.inner().state.lock_lenient().viewers.away()
    }

    /// The files read so far.
    fn paths(&self) -> BTreeSet<PathBuf> {
        self.content.reads().into_iter().map(|read| read.path).collect()
    }

    /// A turn shows nothing new: no event, and no session that would read.
    fn assert_nothing_comes(&self) {
        self.events();
        let before = self.view().map(|view| view.viewer);
        assert!(!self.turn());
        assert_eq!(names_in(&self.events_of_new_views(before)), Vec::<String>::new());
        assert_eq!(self.view().map(|view| view.viewer), before);
    }

    /// The events so far but for those of the view `known`: the count of its lines may still speak.
    fn events_of_new_views(&self, known: Option<ViewerId>) -> Vec<Event> {
        let is_known = |event: &Event| matches!(event, Event::QuickViewChanged { quick_view: Some(view) } if Some(view.viewer) == known);
        self.events().into_iter().filter(|event| !is_known(event)).collect()
    }

    fn left(&self) -> PanelView {
        self.setup.engine.snapshot().unwrap().left
    }

    fn open(&self, name: &str) {
        let entry = self.left().rows.entries.iter().find(|entry| entry.name == name).unwrap().id;
        self.setup.engine.open_entry(PanelId::Left, entry).unwrap();
    }

    fn wait_listed(&self) {
        next_event(
            &self.setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready),
        );
    }

    /// Plugs a phone that lists and holds `tree`, and shows it in the left panel.
    fn phone(&self, tree: &[Node<'_>], files: MemoryZoneFiles) -> Arc<MemoryZoneFiles> {
        let files = Arc::new(files);
        let key = ZoneKey::new("phone:1");
        self.setup.zones.set_files(&key, Arc::clone(&files) as _);
        open_new_zone(
            &self.setup,
            zone_info("phone:1", ZoneKind::Phone, root()),
            FakeFolderSource::new(&root(), tree).unwrap(),
        );
        files
    }

    /// The left panel lists `entries` in place of its own, the cursor on `name`, as after an operation.
    fn lists(&self, entries: Vec<Entry>, name: &str) {
        let inner = self.setup.engine.inner();
        let mut guard = inner.state.lock_lenient();
        let state = &mut *guard;
        let listing = SortedListing::new(entries, Order::default());
        state.panels.get_mut(PanelId::Left).listed(listing, &mut state.entry_ids, Some(name.as_ref())).unwrap();
        state.queue_panel(PanelId::Left);
        drop(guard);
        inner.send_events();
    }
}

/// A file whose first look waits at a gate, for each of `names`.
fn holding(names: &[&str]) -> (FakeContent, Vec<Arc<Gate>>) {
    names.iter().fold((FakeContent::new(), Vec::new()), |(content, mut gates), name| {
        let (content, gate) = content.held_at(&home().join(name));
        gates.push(gate);
        (content, gates)
    })
}

/// The quick view on `e.txt` behind the four held threads of `a` to `d`.
fn four_held() -> (Quickly, Vec<Arc<Gate>>) {
    let (content, gates) = holding(&["a.txt", "b.txt", "c.txt", "d.txt"]);
    let quickly = at("a.txt", content);
    quickly.toggle();
    for (name, gate) in ["b.txt", "c.txt", "d.txt", "e.txt"].into_iter().zip(&gates) {
        assert!(gate.wait_until_reached());
        quickly.cursor_on(name);
        assert_eq!(quickly.turn(), name == "e.txt", "{name}");
    }
    assert_eq!(quickly.away(), HUNG_VIEWERS);
    (quickly, gates)
}

mod negative {
    use super::*;

    #[test]
    fn a_cursor_that_moves_through_fifty_files_reads_one() {
        let names: Vec<String> = (0..50).map(|at| format!("home/{at:02}.txt")).collect();
        let tree: Vec<Node<'_>> = names.iter().map(|name| Node::File(name, 5)).collect();
        let content = FakeContent::new();
        for name in &names {
            content.put(&root().join(name), b"12345");
        }
        let quickly = over(&tree, content);
        quickly.cursor_on("00.txt");
        let quickly = quickly.on("00.txt");

        for at in 1..50 {
            quickly.cursor_on(&format!("{at:02}.txt"));
            // The follower heard of this move: were the rest over with it, this file would be read.
            until("the rest began again", || !quickly.wakes().is_woken());
        }
        let first = quickly.view().map(|view| view.viewer);
        assert_eq!(names_in(&quickly.events_of_new_views(first)), Vec::<String>::new(), "the cursor does not rest yet");
        quickly.rest.open();

        quickly.shown("49.txt");
        assert_eq!(quickly.paths(), BTreeSet::from([home().join("00.txt"), home().join("49.txt")]));
    }

    #[test]
    fn a_turn_shows_what_the_cursor_is_on_by_then() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        quickly.cursor_on("b.txt");
        // The follower was woken for `b.txt`, and comes to its turn after the next move.
        quickly.cursor_on("c.txt");
        quickly.events();

        quickly.turn();

        quickly.shown("c.txt");
        assert!(!quickly.paths().contains(&home().join("b.txt")));
    }

    #[test]
    fn an_answer_of_a_file_the_cursor_left_is_dropped() {
        let (content, gates) = holding(&["a.txt"]);
        let quickly = at("a.txt", content);
        quickly.toggle();
        assert!(gates[0].wait_until_reached());
        quickly.cursor_on("b.txt");
        quickly.turn();
        while next_quick_view(&quickly.setup).unwrap().name != "b.txt" {}
        let second = quickly.shown("b.txt");
        assert_eq!(quickly.away(), 1);

        gates[0].open();

        // The thread of the first file is back: whatever it had to say was said before.
        until("the first thread is back", || quickly.away() == 0);
        assert_eq!(names_in(&quickly.events()), Vec::<String>::new());
        assert_eq!(quickly.view(), Some(second), "nor do its facts stand under the second one's name");
        assert!(!quickly.paths().contains(&home().join("a.txt")));
    }

    #[test]
    fn a_cursor_that_went_and_came_back_reads_nothing() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        quickly.cursor_on("b.txt");
        quickly.cursor_on("a.txt");

        quickly.assert_nothing_comes();
    }

    #[test]
    fn while_an_open_is_pending_the_old_entry_stays_and_nothing_of_the_new_folder_is_read() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        let stick = Path::new("/Volumes/STICK");
        let (source, gate) = FakeFolderSource::new(stick, &[Node::File("new.txt", 5)]).unwrap().held();
        quickly.setup.zones.add(zone_info("/Volumes/STICK", ZoneKind::Volume, stick.to_path_buf()), Arc::new(source));
        let came = next_event(
            &quickly.setup.events,
            |event| matches!(event, Event::ZonesChanged { zones } if zones.len() == 2),
        );
        let Event::ZonesChanged { zones } = came else { unreachable!("only zones are awaited") };
        quickly.setup.engine.open_zone(PanelId::Left, zones[1].id).unwrap();
        assert!(gate.wait_until_reached());

        quickly.assert_nothing_comes();
        assert_eq!(quickly.view().unwrap().name, "a.txt");

        // The rows shown are still the old ones, and so is the cursor on them.
        quickly.cursor_on("b.txt");
        quickly.turn();
        quickly.shown("b.txt");
        assert_eq!(quickly.paths(), BTreeSet::from([home().join("a.txt"), home().join("b.txt")]));
    }

    #[test]
    fn an_open_that_fails_reads_nothing_again() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        quickly.setup.source.remove("home/docs");

        quickly.open("docs");

        next_event(&quickly.setup.events, |event| matches!(event, Event::OpenFailed { .. }));
        quickly.assert_nothing_comes();
        assert_eq!(quickly.view().unwrap().name, "a.txt");
    }

    #[test]
    fn a_folder_listed_again_reads_nothing_again() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        let before = quickly.left().cursor;
        let inner = quickly.setup.engine.inner();
        let folder = inner.state.lock_lenient().panels.get(PanelId::Left).location().clone();

        start_listing(inner, PanelId::Left, folder, Arrival::Refreshed { keep: Keep::None }).unwrap();

        quickly.wait_listed();
        assert_ne!(quickly.left().cursor, before, "the same entry has another id");
        quickly.assert_nothing_comes();
        assert_eq!(quickly.view().unwrap().name, "a.txt");
    }

    #[test]
    fn a_link_is_not_followed() {
        let resolved = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&resolved);
        let content = FakeContent::new().before_resolves(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        let quickly = at("link", content);

        quickly.toggle();
        let first = quickly.shown("link");
        // A look asked for by the user follows it no more than the first.
        quickly.setup.engine.viewer(ViewerRequest::Reload { viewer: first.viewer }).unwrap();
        let again = quickly.shown("link");

        for view in [first, again] {
            assert_eq!((view.mode, view.modes.as_slice()), (ViewerMode::Info, [ViewerMode::Info].as_slice()));
            assert_eq!(view.body, ViewerBody::Info { preview: None, quick_look: false });
            assert_eq!(view.notes, [core_text(VIEWER_NOTE_QUICK_LINK)]);
            assert_eq!(value_of(&view, VIEWER_FACT_KIND), Some(core_text(VIEWER_KIND_LINK)));
            let target = core_text(VIEWER_FACT_VALUE).with("value", TextArg::Path("a.txt".to_owned()));
            assert_eq!(value_of(&view, VIEWER_FACT_LINK), Some(target));
        }
        assert_eq!((resolved.load(Ordering::SeqCst), quickly.paths()), (0, BTreeSet::new()));
        // The full viewer over the same link does follow it: the fake would have counted.
        open_left(&quickly.setup);
        let note = core_text(VIEWER_NOTE_LINK).with("name", TextArg::Text("link".to_owned()));
        while !next_viewer(&quickly.setup).unwrap().notes.contains(&note) {}
        assert_eq!(resolved.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_file_that_became_a_link_is_not_followed_by_a_reload() {
        let resolved = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&resolved);
        let content = FakeContent::new().before_resolves(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        let quickly = at("a.txt", content).on("a.txt");
        quickly.content.link(&home().join("a.txt"), &home().join("b.txt"));

        let viewer = quickly.view().unwrap().viewer;
        quickly.setup.engine.viewer(ViewerRequest::Reload { viewer }).unwrap();

        assert_eq!(quickly.shown("a.txt").notes, [core_text(VIEWER_NOTE_QUICK_LINK)]);
        assert_eq!(resolved.load(Ordering::SeqCst), 0);
        assert!(!quickly.paths().contains(&home().join("b.txt")));
    }

    #[test]
    fn a_file_in_the_cloud_is_not_read() {
        let quickly = at("a.txt", FakeContent::new());
        quickly.content.with_facts(&home().join("a.txt"), |facts| facts.in_the_cloud = true);

        quickly.toggle();

        let view = quickly.shown("a.txt");
        assert_eq!(view.modes, [ViewerMode::Info]);
        assert_eq!(view.body, ViewerBody::Info { preview: None, quick_look: false });
        assert_eq!(view.notes, [core_text(VIEWER_NOTE_QUICK_CLOUD)]);
        // The worker does all it was asked for one after the other: the next file is read after it.
        quickly.cursor_on("b.txt");
        quickly.turn();
        quickly.shown("b.txt");
        assert_eq!(quickly.paths(), BTreeSet::from([home().join("b.txt")]));
    }

    #[test]
    fn a_folder_in_the_cloud_is_not_walked() {
        let quickly = at("docs", FakeContent::new());
        quickly.content.with_facts(&home().join("docs"), |facts| facts.in_the_cloud = true);
        let listings = quickly.setup.source.listings();

        quickly.toggle();

        let view = quickly.shown("docs");
        assert_eq!(view.notes, [core_text(VIEWER_NOTE_QUICK_CLOUD)]);
        assert_eq!(value_of(&view, VIEWER_FACT_KIND), Some(core_text(VIEWER_KIND_FOLDER)));
        // Its thread is back once the quick view is off: it walks no more.
        quickly.toggle();
        until("its thread is back", || quickly.away() == 0);
        assert_eq!(quickly.setup.source.listings(), listings);
    }

    #[test]
    fn a_large_file_of_a_phone_is_not_read() {
        let limit = usize::try_from(QUICK_PHONE_LIMIT).unwrap();
        let bytes = vec![b'a'; limit + 1];
        // The one is as large as its row says; the other grew since it was listed.
        for listed in [QUICK_PHONE_LIMIT + 1, 5] {
            let quickly = over(TREE, FakeContent::new());
            let files = MemoryZoneFiles::new(&[("/disk/film.txt", &bytes)]);
            let files = quickly.phone(&[Node::File("film.txt", listed)], files);

            quickly.toggle();

            let mut view = quickly.shown("film.txt");
            while view.notes.is_empty() {
                view = quickly.shown("film.txt");
            }
            assert_eq!(view.notes, [core_text(VIEWER_NOTE_QUICK_PHONE)], "{listed}");
            assert_eq!(
                (view.modes.as_slice(), &view.body),
                ([ViewerMode::Info].as_slice(), &ViewerBody::Info { preview: None, quick_look: false })
            );
            quickly.toggle();
            until("its thread is back", || quickly.away() == 0);
            assert!(!files.calls().iter().any(|call| matches!(call, ZoneCall::Open(_))), "{listed}");
            assert_eq!(files.calls().is_empty(), listed > QUICK_PHONE_LIMIT, "what the row says is not asked again");
        }
    }

    #[test]
    fn a_phones_folder_is_not_taken_for_a_file() {
        let quickly = over(TREE, FakeContent::new());
        let files = quickly.phone(&[Node::File("DCIM/a.jpg", 5)], MemoryZoneFiles::new(&[]));

        quickly.toggle();

        let view = quickly.shown("DCIM");
        assert_eq!(value_of(&view, VIEWER_FACT_KIND), Some(core_text(VIEWER_KIND_FOLDER)));
        assert_eq!(view.body, ViewerBody::Info { preview: None, quick_look: false });
        quickly.toggle();
        until("its thread is back", || quickly.away() == 0);
        assert_eq!(files.calls(), []);
    }

    #[test]
    fn the_parent_row_and_an_empty_panel_show_nothing_to_view() {
        let nothing = |view: ViewerView| {
            assert_eq!((view.name.as_str(), view.mode, view.modes.len()), ("", ViewerMode::Info, 0));
            assert_eq!(reason_of(&view), Some(&CommandError::NothingToView.text()));
        };
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        quickly.cursor_on("..");
        quickly.events();
        quickly.turn();
        nothing(quickly.view().unwrap());
        assert_eq!(names_in(&quickly.events()), [""]);
        quickly.assert_nothing_comes();
        quickly.toggle();

        // Turned on over it at once, too.
        quickly.toggle();
        nothing(quickly.view().unwrap());

        open_stick(&quickly.setup, &[]);
        quickly.turn();
        nothing(quickly.view().unwrap());
    }

    #[test]
    fn a_disk_that_does_not_answer_leaves_the_cursor_and_the_toggle_free() {
        let (content, gates) = holding(&["a.txt"]);
        let quickly = at("a.txt", content);

        quickly.toggle();

        assert!(gates[0].wait_until_reached());
        assert_eq!(quickly.view().unwrap().body, ViewerBody::Opening);
        quickly.cursor_on("b.txt");
        quickly.toggle();
        assert_eq!(quickly.view(), None);
        assert_eq!(quickly.away(), 1, "the disk still holds its thread");
        gates[0].open();
    }

    #[test]
    fn four_held_threads_are_said_and_the_next_move_tries_again() {
        let (quickly, gates) = four_held();
        let busy = CommandError::ViewerBusy.text();
        let waiting = quickly.view().unwrap();
        assert_eq!((waiting.name.as_str(), &waiting.body), ("e.txt", &ViewerBody::Opening), "they may be back soon");

        assert!(!quickly.turn_with(true));

        let said = quickly.view().unwrap();
        assert_eq!((said.name.as_str(), said.viewer, reason_of(&said)), ("e.txt", waiting.viewer, Some(&busy)));
        quickly.assert_nothing_comes();

        quickly.cursor_on("f.txt");
        assert!(quickly.turn());
        let next = quickly.view().unwrap();
        assert_eq!((next.name.as_str(), &next.body), ("f.txt", &ViewerBody::Opening));
        assert_eq!(quickly.paths(), BTreeSet::new());
        for gate in &gates {
            gate.open();
        }
    }

    #[test]
    fn a_held_thread_that_ends_shows_the_file_waited_for() {
        for is_said in [false, true] {
            let (quickly, gates) = four_held();
            if is_said {
                quickly.patience.open();
            }
            quickly.rest.open();
            if is_said {
                let is_busy = |view: &ViewerView| reason_of(view) == Some(&CommandError::ViewerBusy.text());
                while !next_quick_view(&quickly.setup).as_ref().is_some_and(is_busy) {}
            }

            gates[2].open();

            // The follower is woken by the thread's end, and by nothing else.
            let is_text = |view: &ViewerView| view.name == "e.txt" && matches!(view.body, ViewerBody::Text(_));
            while !next_quick_view(&quickly.setup).as_ref().is_some_and(is_text) {}
            assert_eq!(quickly.paths(), BTreeSet::from([home().join("e.txt")]));
            for gate in &gates {
                gate.open();
            }
        }
    }

    #[test]
    fn fifty_steps_on_a_disk_that_answers_are_never_refused() {
        // The patience never ends here: whatever the threads of the files left do, each file is shown in the end.
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        quickly.rest.open();

        for step in 1..=50 {
            let name = ["a.txt", "b.txt", "c.txt", "d.txt"][step % 4];
            quickly.cursor_on(name);
            loop {
                let view = next_quick_view(&quickly.setup).unwrap();
                assert_eq!(reason_of(&view), None, "{step}");
                if view.name == name && view.body != ViewerBody::Opening {
                    break;
                }
            }
        }
    }

    #[test]
    fn a_request_of_the_full_viewer_is_refused_with_the_quick_views_id() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        let view = quickly.view().unwrap();
        let viewer = view.viewer;
        let query = FindQuery { text: "1".to_owned(), how: FindHow::Text, match_case: false, whole_words: false };

        for request in [
            ViewerRequest::Find { viewer, query, back: false, asked: 1 },
            ViewerRequest::EndFind { viewer },
            ViewerRequest::GoTo { viewer, text: "1".to_owned(), asked: 1 },
            ViewerRequest::Copy { viewer, what: CopyWhat::All, read: 1 },
            ViewerRequest::Browse { viewer, step: BrowseStep::Next },
            ViewerRequest::Mark { viewer },
            ViewerRequest::Follow { viewer, link: 0 },
            ViewerRequest::Back { viewer },
            ViewerRequest::QuickLook { viewer },
        ] {
            let refused = quickly.setup.engine.viewer(request.clone());
            assert_eq!(refused, Err(CommandError::UnknownViewer), "{request:?}");
        }
        assert_eq!((view.browse, view.can_go_back), (None, false));
        quickly.setup.engine.viewer(ViewerRequest::Close).unwrap();
        assert_eq!(quickly.view().unwrap().viewer, viewer, "the full viewer alone is closed");
    }

    /// `page.html` in the quick view; its address.
    fn page() -> (Quickly, String) {
        let quickly = at("page.html", FakeContent::new());
        quickly.toggle();
        let ViewerBody::Html { address } = quickly.shown("page.html").body else { unreachable!("a page is shown") };
        (quickly, address)
    }

    #[test]
    fn only_the_exact_address_of_its_page_may_be_gone_to() {
        let (quickly, address) = page();
        let engine = &quickly.setup.engine;

        for other in [
            address.replace("page.html", "a.txt"),
            address.replace("f/page.html", "l/0"),
            format!("{address}/"),
            format!("{address}?a"),
            "https://ok.example/".to_owned(),
            "about:blank".to_owned(),
        ] {
            assert!(!engine.page_navigates(&other), "{other}");
        }
        assert!(engine.page_navigates(&address));
        assert!(engine.page_navigates(&format!("{address}#part")));

        // Each viewer has a page of its own by now, and each may be gone to.
        open_left(&quickly.setup);
        let full = std::iter::repeat_with(|| next_viewer(&quickly.setup).unwrap()).find_map(|view| match view.body {
            ViewerBody::Html { address } => Some(address),
            _ => None,
        });
        let full = full.unwrap();
        assert_ne!(full, address);
        assert!(engine.page_navigates(&full) && engine.page_navigates(&address));
    }

    #[test]
    fn a_link_of_its_page_asks_nothing() {
        for is_full_open in [false, true] {
            let (quickly, address) = page();
            if is_full_open {
                open_left(&quickly.setup);
                while !matches!(next_viewer(&quickly.setup).unwrap().body, ViewerBody::Html { .. }) {}
            }

            for link in ["l/0", "f/a.txt"] {
                assert!(!quickly.setup.engine.page_navigates(&address.replace("f/page.html", link)));
                let state = quickly.setup.engine.inner().state.lock_lenient();
                let quick = state.viewers.quick.as_ref().and_then(Quick::session).unwrap();
                assert_eq!((quick.clicked, quick.following.is_some()), (None, false), "{link}");
            }

            // A click that was handed over is done before the worker keeps to a mode asked for after it.
            let viewer = quickly.view().unwrap().viewer;
            quickly.setup.engine.viewer(ViewerRequest::SetMode { viewer, mode: ViewerMode::Hex }).unwrap();
            let is_hex = |event: &Event| {
                matches!(event, Event::QuickViewChanged { quick_view: Some(view) }
                    if matches!(view.body, ViewerBody::Hex(_)))
            };
            let is_asked = |event: &Event| matches!(event, Event::QuestionAsked { .. });
            let next = next_event(&quickly.setup.events, |event| is_hex(event) || is_asked(event));
            assert!(is_hex(&next), "{next:?}");
            assert_eq!(quickly.view().unwrap().said, None);
        }
    }

    #[test]
    fn the_token_of_the_file_left_is_not_alive() {
        let quickly = at("photo.png", FakeContent::new());
        quickly.toggle();
        let ViewerBody::Image { address, .. } = quickly.shown("photo.png").body else {
            unreachable!("a picture is shown")
        };
        let token = address.trim_start_matches("view://localhost/").split('/').next().unwrap();
        let engine = &quickly.setup.engine;
        assert!(engine.is_token_alive(token));

        quickly.cursor_on("a.txt");
        quickly.turn();

        assert!(!engine.is_token_alive(token));
    }

    #[test]
    fn a_leaving_zone_is_not_read() {
        let quickly = over(TREE, FakeContent::new());
        let stick = Path::new("/Volumes/STICK");
        for name in ["x.txt", "y.txt"] {
            quickly.content.put(&stick.join(name), b"12345");
        }
        let zone = open_stick(&quickly.setup, &[Node::File("x.txt", 5), Node::File("y.txt", 5)]);
        let quickly = quickly.on("x.txt");
        let gate = quickly.setup.zones.hold_acts();

        quickly.setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

        let view = quickly.view().unwrap();
        assert_eq!((view.name.as_str(), reason_of(&view)), ("", Some(&CommandError::NothingToView.text())));
        quickly.cursor_on("y.txt");
        quickly.assert_nothing_comes();
        assert_eq!(quickly.paths(), BTreeSet::from([stick.join("x.txt")]));
        gate.open();
    }

    #[test]
    fn a_zone_that_leaves_before_the_cursor_is_looked_at_is_not_read() {
        let quickly = over(TREE, FakeContent::new());
        let zone = open_stick(&quickly.setup, &[Node::File("x.txt", 5), Node::File("y.txt", 5)]);
        for name in ["x.txt", "y.txt"] {
            quickly.content.put(&Path::new("/Volumes/STICK").join(name), b"12345");
        }
        let quickly = quickly.on("x.txt");
        quickly.cursor_on("y.txt");
        quickly.events();
        // No event is sent between this and the turn, not even by a barrier: nobody looked at the cursor since.
        quickly.setup.engine.inner().state.lock_lenient().zones.begin_act(&[zone], ZoneAct::Eject);

        quickly.turn();

        assert!(!names_in(&quickly.events()).contains(&"y.txt".to_owned()));
        assert!(!quickly.paths().contains(Path::new("/Volumes/STICK/y.txt")));
    }

    #[test]
    fn an_eject_does_not_wait_for_the_quick_view() {
        let quickly = over(TREE, FakeContent::new());
        quickly.content.put(Path::new("/Volumes/STICK/x.txt"), b"12345");
        let zone = open_stick(&quickly.setup, &[Node::File("x.txt", 5)]);
        // The follower waits for the rest all the while, and the readers' limit never ends the wait here.
        let quickly = quickly.on("x.txt");
        assert!(quickly.rest.wait_until_reached());

        quickly.setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

        next_event(
            &quickly.setup.events,
            |event| matches!(event, Event::ZonesChanged { zones } if !zones.iter().any(|shown| shown.id == zone)),
        );
        assert_eq!(quickly.setup.zones.acts().len(), 1);
    }

    #[test]
    fn shutdown_ends_the_follower_while_it_waits() {
        // For the rest, for a held thread, and for the first move after a rest.
        let rests = at("a.txt", FakeContent::new()).on("a.txt");
        assert!(rests.rest.wait_until_reached());
        let (waits, gates) = four_held();
        waits.rest.open();
        assert!(waits.patience.wait_until_reached());
        for gate in &gates {
            gate.open();
        }
        let idles = at("a.txt", FakeContent::new()).on("a.txt");
        idles.rest.open();

        for quickly in [rests, waits, idles] {
            quickly.setup.engine.shutdown();

            assert_eq!(quickly.setup.engine.inner().workers.running(), 0);
            assert_eq!(quickly.view(), None);
            quickly.toggle();
            assert_eq!((quickly.view(), quickly.setup.engine.inner().workers.running()), (None, 0));
        }
    }

    #[test]
    fn a_follower_that_panics_turns_the_quick_view_off() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        let inner = quickly.setup.engine.inner();
        let wakes = quickly.wakes();

        run(inner, &wakes, |_, _| std::panic::resume_unwind(Box::new("a follower that breaks")));

        while next_quick_view(&quickly.setup).is_some() {}
        assert_eq!(quickly.view(), None);
        // One that breaks late leaves the quick view turned on after it alone.
        quickly.toggle();
        run(inner, &wakes, |_, _| std::panic::resume_unwind(Box::new("a follower that breaks")));
        assert!(quickly.view().is_some());
    }

    #[test]
    fn a_follower_that_cannot_start_turns_the_quick_view_off() {
        let quickly = at("a.txt", FakeContent::new());
        quickly.setup.engine.inner().workers.close();

        assert_eq!(quickly.setup.engine.viewer(ViewerRequest::ToggleQuickView), Err(CommandError::Internal));

        assert_eq!((quickly.view(), quickly.away()), (None, 0));
    }
}

mod positive {
    use super::*;

    #[test]
    fn it_follows_the_cursor() {
        let quickly = at("a.txt", FakeContent::new());
        quickly.toggle();
        assert_eq!(quickly.view().unwrap().name, "a.txt", "published before the toggle returns");
        assert!(matches!(quickly.shown("a.txt").body, ViewerBody::Text(_)));
        quickly.rest.open();

        for name in ["b.txt", "docs", "c.txt"] {
            quickly.cursor_on(name);
            while !next_quick_view(&quickly.setup)
                .is_some_and(|view| view.name == name && view.body != ViewerBody::Opening)
            {}
        }
    }

    #[test]
    fn a_listing_that_arrives_shows_its_first_cursor() {
        let quickly = over(TREE, FakeContent::new());
        quickly.content.put(Path::new("/Volumes/STICK/new.txt"), b"12345");
        quickly.cursor_on("a.txt");
        let quickly = quickly.on("a.txt");

        open_stick(&quickly.setup, &[Node::File("new.txt", 5)]);
        quickly.events();
        quickly.turn();

        quickly.shown("new.txt");
    }

    #[test]
    fn a_changed_file_is_read_again() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        let first = quickly.view().unwrap().viewer;
        quickly.content.put(&home().join("a.txt"), b"123456");

        quickly.lists(vec![Entry::new("a.txt", EntryKind::File, 6)], "a.txt");
        quickly.events();
        quickly.turn();

        let view = quickly.shown("a.txt");
        assert_ne!(view.viewer, first);
        let ViewerBody::Text(body) = view.body else { unreachable!("a text is shown") };
        assert_eq!(body.size, 6);
    }

    #[test]
    fn a_file_whose_date_alone_changed_is_read_again() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        let first = quickly.view().unwrap().viewer;
        let dated = Entry::new("a.txt", EntryKind::File, 5).with_modified(Timestamp::from_secs(1));

        quickly.lists(vec![dated], "a.txt");
        quickly.events();
        quickly.turn();

        assert_ne!(quickly.view().unwrap().viewer, first);
        quickly.shown("a.txt");
    }

    #[test]
    fn a_filter_that_moves_the_cursor_is_followed() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");

        quickly.setup.engine.filter(PanelId::Left, FilterRequest::Quick { text: "c.t".to_owned() }).unwrap();
        quickly.events();
        quickly.turn();

        quickly.shown("c.txt");
    }

    #[test]
    fn a_phones_small_file_is_shown() {
        let quickly = over(TREE, FakeContent::new());
        let files = MemoryZoneFiles::new(&[("/disk/note.txt", b"12345")]);
        quickly.phone(&[Node::File("note.txt", 5)], files);

        quickly.toggle();

        while !matches!(quickly.shown("note.txt").body, ViewerBody::Text(_)) {}
    }

    #[test]
    fn a_zone_that_stays_is_read_anew() {
        let quickly = over(TREE, FakeContent::new());
        quickly.content.put(Path::new("/Volumes/STICK/x.txt"), b"12345");
        let zone = open_stick(&quickly.setup, &[Node::File("x.txt", 5)]);
        let quickly = quickly.on("x.txt");
        let first = quickly.view().unwrap().viewer;
        quickly
            .setup
            .zones
            .refuse_acts(&ZoneKey::new("/Volumes/STICK"), commander_core::DiskError::InUse { program: None });

        quickly.setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();
        next_event(&quickly.setup.events, |event| matches!(event, Event::ZoneActFailed { .. }));
        quickly.wait_listed();
        quickly.events();
        quickly.turn();

        assert_ne!(quickly.shown("x.txt").viewer, first);
    }

    #[test]
    fn the_mouse_changes_its_mode_and_its_place_alone() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");
        open_left(&quickly.setup);
        let full = quickly.setup.engine.snapshot().unwrap().viewer.unwrap().viewer;
        let viewer = quickly.view().unwrap().viewer;

        quickly.setup.engine.viewer(ViewerRequest::SetMode { viewer, mode: ViewerMode::Hex }).unwrap();
        let place = ViewerPlace::Start;
        let show = ViewerRequest::Show { viewer, at: place, before: 0, fills: false, asked: 7 };
        quickly.setup.engine.viewer(show).unwrap();

        let answers = |view: &ViewerView| match &view.body {
            ViewerBody::Hex(body) => body.answers == 7,
            _ => false,
        };
        while !next_quick_view(&quickly.setup).as_ref().is_some_and(answers) {}
        let shown = quickly.setup.engine.snapshot().unwrap().viewer.unwrap();
        assert_eq!(
            (shown.viewer, shown.modes.contains(&ViewerMode::Hex) && shown.mode == ViewerMode::Hex),
            (full, false)
        );
    }

    #[test]
    fn both_viewers_have_their_own_ids() {
        let quickly = at("a.txt", FakeContent::new()).on("a.txt");

        open_left(&quickly.setup);

        let snapshot = quickly.setup.engine.snapshot().unwrap();
        let (full, quick) = (snapshot.viewer.unwrap(), snapshot.quick_view.unwrap());
        assert_eq!((full.name.as_str(), quick.name.as_str()), ("a.txt", "a.txt"));
        assert_ne!(full.viewer, quick.viewer);
        quickly.toggle();
        assert!(quickly.setup.engine.snapshot().unwrap().viewer.is_some(), "each ends by itself");
        assert_eq!(quickly.view(), None);
    }
}
