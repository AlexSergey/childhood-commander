//! The demo action end to end in the core: the engine with the demo module, the real local folder source on a fixture
//! tree and the real settings file in a temporary data folder. The events from the user's first command on are
//! written one per line and compared with a golden file; `UPDATE_GOLDEN=1 npm run test:e2e:core` rewrites it and the
//! diff is read before commit.
//!
//! The two start listings run on two threads that share one id counter, so their order and ids depend on scheduling:
//! recording starts only once both panels are ready, and an entry is printed by its name, never by its id.

#![cfg(test)]

mod lines;
mod support;

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use commander_core::{ActionId, CommandError, CursorMove, EntryId, Event, ListingState, PanelId};
use commander_engine::Engine;
use commander_testing::{FixtureTree, Node};
use lines::{Names, event_line, remember};
use support::{GUARD, assert_golden, engine, settle, wait_for};

const HOME: &[Node<'static>] =
    &[Node::File("photos/a.jpg", 2_048), Node::File("photos/b.jpg", 4_096), Node::File("notes.txt", 12)];

/// The two trees and the engine on them; the trees are removed when this is dropped.
struct Setup {
    engine: Engine,
    events: Receiver<Event>,
    names: Names,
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
    let mut names = Names::new();
    remember(&mut names, &snapshot.left);
    remember(&mut names, &snapshot.right);
    Setup { engine, events, names, root: home.root().to_path_buf(), log: Vec::new(), _home: home, _data: data }
}

impl Setup {
    /// The id the left panel gives `name` now; the right panel lists the same names under other ids.
    fn id_of(&self, name: &str) -> EntryId {
        let left = self.engine.snapshot().unwrap().left;
        left.rows.entries.iter().find(|entry| entry.name == name).map(|entry| entry.id).unwrap()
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

mod negative {
    use super::*;

    #[test]
    fn peek_on_a_file_shows_not_a_folder() {
        let mut setup = setup();
        assert_golden(&setup.peek("notes.txt"), "golden/demo-peek-file.txt");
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
        assert_golden(&setup.peek("photos"), "golden/demo-peek.txt");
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
