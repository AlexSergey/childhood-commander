//! The demo action end to end in the core: the engine with the demo module, the real local folder source on a fixture
//! tree and the real settings file in a temporary data folder. The events from the user's first command on are
//! written one per line and compared with a golden file; `UPDATE_GOLDEN=1 npm run test:e2e:core` rewrites it and the
//! diff is read before commit.
//!
//! The two start listings run on two threads that share one id counter, so their order and ids depend on scheduling:
//! recording starts only once both panels are ready, and an entry is printed by its name, never by its id.

#![cfg(test)]

mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use commander_core::{
    ActionId, CommandError, CursorMove, EntryId, Event, ListingState, ModuleView, PanelId, PanelView, Snapshot, Text,
    TextArg, ViewBody,
};
use commander_engine::Engine;
use commander_testing::{FixtureTree, Node};
use support::engine;

/// How long a wait for an event may take before the test fails: a guard, never a timing assumption.
const GUARD: Duration = Duration::from_secs(10);

const HOME: &[Node<'static>] =
    &[Node::File("photos/a.jpg", 2_048), Node::File("photos/b.jpg", 4_096), Node::File("notes.txt", 12)];

/// The two trees and the engine on them; the trees are removed when this is dropped.
struct Setup {
    engine: Engine,
    events: Receiver<Event>,
    names: BTreeMap<EntryId, String>,
    root: PathBuf,
    log: Vec<String>,
    _home: FixtureTree,
    _data: FixtureTree,
}

fn setup() -> Setup {
    let home = FixtureTree::build(HOME).unwrap();
    let data = FixtureTree::build(&[]).unwrap();
    let engine = engine(home.root(), &data.root().join("data"));
    let events = engine.subscribe();
    let snapshot = settle(&engine, &events);
    let mut names = BTreeMap::new();
    remember(&mut names, &snapshot.left);
    remember(&mut names, &snapshot.right);
    Setup { engine, events, names, root: home.root().to_path_buf(), log: Vec::new(), _home: home, _data: data }
}

fn remember(names: &mut BTreeMap<EntryId, String>, view: &PanelView) {
    names.extend(view.entries.iter().map(|entry| (entry.id, entry.name.clone())));
}

impl Setup {
    /// The id the left panel gives `name` now; the right panel lists the same names under other ids.
    fn id_of(&self, name: &str) -> EntryId {
        let left = self.engine.snapshot().unwrap().left;
        left.entries.iter().find(|entry| entry.name == name).map(|entry| entry.id).unwrap()
    }

    /// The user's session: the cursor to `name`, the peek, the view closed. Returns the events, one per line.
    fn peek(&mut self, name: &str) -> String {
        let peek = ActionId::parse("demo.peek").unwrap();
        self.engine.move_cursor(PanelId::Left, CursorMove::To { entry: self.id_of(name) }).unwrap();
        self.engine.run_action(&peek, PanelId::Left).unwrap();
        let shows = self.record_until(|event| matches!(event, Event::ModuleShows { .. }));
        let Event::ModuleShows { view, .. } = shows else { unreachable!("only a shown view is awaited") };
        self.engine.close_view(view).unwrap();
        self.record_until(|event| matches!(event, Event::ViewClosed { .. }));
        self.log.join("\n") + "\n"
    }

    /// Receives events up to and including the first `wanted` accepts, writing each one to the log.
    fn record_until(&mut self, wanted: impl Fn(&Event) -> bool) -> Event {
        loop {
            let event = self.events.recv_timeout(GUARD).expect("the awaited event within the guard");
            if let Event::PanelChanged { view, .. } = &event {
                remember(&mut self.names, view);
            }
            self.log.push(event_line(&event, &self.names, &self.root));
            if wanted(&event) {
                return event;
            }
        }
    }
}

/// An event as one line: its type, then its fields in a stable order. An entry by its name, a path relative to the
/// fixture root, a view by its number.
fn event_line(event: &Event, names: &BTreeMap<EntryId, String>, root: &Path) -> String {
    let name = |id: &EntryId| names.get(id).map_or("?", String::as_str).to_owned();
    match event {
        Event::PanelChanged { panel, view } => {
            let list = |names: Vec<String>| format!("[{}]", names.join(", "));
            let entries = view.entries.iter().map(|entry| entry.name.clone()).collect();
            format!(
                "panel-changed panel={panel:?} folder=/{} listing={:?} entries={} cursor={} selected={} status={}",
                view.folder.segments.join("/"),
                view.listing,
                list(entries),
                view.cursor.as_ref().map_or("none".to_owned(), name),
                list(view.selected.iter().map(name).collect()),
                text_line(&view.status, root),
            )
        }
        Event::ModuleShows { view, module, content } => {
            format!("module-shows view={} module={} {}", view.get(), module.as_str(), view_line(content, root))
        }
        Event::ViewClosed { view } => format!("view-closed view={}", view.get()),
        other => format!("{other:?}"),
    }
}

fn view_line(view: &ModuleView, root: &Path) -> String {
    let body = match &view.body {
        ViewBody::Text { text } => format!("text {}", text_line(text, root)),
        ViewBody::List { items } => {
            let lines: Vec<String> = items.iter().map(|item| text_line(&item.text, root)).collect();
            format!("list [{}]", lines.join(" | "))
        }
        other => format!("{other:?}"),
    };
    format!("title={} body={body}", text_line(&view.title, root))
}

fn text_line(text: &Text, root: &Path) -> String {
    let args: Vec<String> = text
        .args()
        .iter()
        .map(|(name, arg)| {
            let value = match arg {
                TextArg::Count(count) => count.to_string(),
                TextArg::Size(size) => format!("{}B", size.get()),
                TextArg::Date(date) => format!("@{}", date.secs()),
                TextArg::Path(path) => {
                    Path::new(path).strip_prefix(root).unwrap_or(Path::new(path)).display().to_string()
                }
                TextArg::Text(text) => text.clone(),
            };
            format!("{name}={value}")
        })
        .collect();
    format!("{}({})", text.key().as_str(), args.join(", "))
}

/// Waits until both panels are `Ready` and everything published so far has been received. The two listings run on
/// two threads, so the order of their events is not fixed; this returns only after the state is settled.
fn settle(engine: &Engine, events: &Receiver<Event>) -> Snapshot {
    loop {
        let snapshot = engine.snapshot().expect("a snapshot");
        if snapshot.left.listing == ListingState::Ready && snapshot.right.listing == ListingState::Ready {
            break;
        }
        events.recv_timeout(GUARD).expect("a panel to become ready within the guard");
    }
    // Events reach the receiver in the order they were queued: once the barrier arrives, every earlier one has.
    engine.activate_panel(PanelId::Left).expect("the left panel activates");
    wait_for(events, |event| matches!(event, Event::ActivePanelChanged { .. }));
    engine.snapshot().expect("a snapshot")
}

/// The first event `wanted` accepts, skipping the others; fails the test after the guard.
fn wait_for(events: &Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event {
    loop {
        let event = events.recv_timeout(GUARD).expect("the awaited event within the guard");
        if wanted(&event) {
            return event;
        }
    }
}

fn assert_golden(actual: &str, file: &str) {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden").join(file);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&golden, actual).unwrap();
    }
    assert_eq!(actual, std::fs::read_to_string(&golden).unwrap());
}

mod negative {
    use super::*;

    #[test]
    fn peek_on_a_file_shows_not_a_folder() {
        let mut setup = setup();
        assert_golden(&setup.peek("notes.txt"), "demo-peek-file.txt");
    }

    #[test]
    fn a_stale_entry_after_a_new_listing_is_refused() {
        let setup = setup();
        let stale = setup.id_of("notes.txt");
        setup.engine.open_entry(PanelId::Left, setup.id_of("photos")).unwrap();
        wait_for(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.listing == ListingState::Ready && view.folder.segments == ["photos"])
        });

        let result = setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry: stale });

        assert_eq!(result, Err(CommandError::UnknownEntry { entry: stale }));
    }
}

mod positive {
    use super::*;

    #[test]
    fn peek_shows_the_folder_entries() {
        let mut setup = setup();
        assert_golden(&setup.peek("photos"), "demo-peek.txt");
    }

    #[test]
    fn closing_the_view_publishes_view_closed() {
        let setup = setup();
        let peek = ActionId::parse("demo.peek").unwrap();
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry: setup.id_of("photos") }).unwrap();
        setup.engine.run_action(&peek, PanelId::Left).unwrap();
        let Event::ModuleShows { view, .. } = wait_for(&setup.events, |e| matches!(e, Event::ModuleShows { .. }))
        else {
            unreachable!("only a shown view is awaited")
        };

        setup.engine.close_view(view).unwrap();

        let closed = wait_for(&setup.events, |event| matches!(event, Event::ViewClosed { .. }));
        assert_eq!(closed, Event::ViewClosed { view });
        assert_eq!(setup.engine.close_view(view), Err(CommandError::UnknownView { view }));
    }
}
