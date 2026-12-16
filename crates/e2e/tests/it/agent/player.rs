//! `commander_control::Player` on an engine whose startup disk lists a `FakeFolderSource`: an entry found by its name
//! in the whole listing, by its row when two rows show it, and a wait ended by the end of the session it plays for.
//! On a composed case and an engine that operates: a zone's act ends on its own zone's change, and a wait for an
//! operation's end ends once the panels it touched are listed again.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use commander_control::{Call, PlayError, Played, Player, Silent, Until, Witness};
use commander_core::{
    ActionId, AgentPlace, AgentSessionId, Event, ListingState, PanelId, PanelView, SelectRequest, ZoneAct, ZoneView,
};
use commander_engine::Engine;
use commander_testing::{FakeFolderSource, FixtureTree, Node, RecordingOperations};

use super::support::Composed;
use crate::support::{
    GUARD, SOURCE_ROOT, engine_operating, engine_operating_over_source, engine_over_source, settle, wait_for,
};

/// What a wait that nothing ends is given: no event is to come, so the limit is reached.
const SHORT: Duration = Duration::from_millis(50);

/// The name both `a\xff` and `a\xfe` are shown by.
const SHOWN_TWICE: &str = "a\u{FFFD}";

/// An engine over `nodes`, `a\xff` and `a\xfe` among them when `twice`.
fn engine_over(nodes: &[Node<'_>], twice: bool) -> Engine {
    let source = FakeFolderSource::new(Path::new(SOURCE_ROOT), nodes).expect("a fake tree");
    let source = if twice { source.with_exact("x1", b"a\xff").with_exact("x2", b"a\xfe") } else { source };
    engine_over_source(source)
}

/// A player on `engine`, its panels listed first.
fn player(engine: &Engine) -> Player<'_> {
    let events = engine.subscribe();
    settle(engine, &events);
    Player::new(engine, events, GUARD)
}

fn two_files() -> Engine {
    engine_over(&[Node::File("a.txt", 1), Node::File("b.txt", 2)], false)
}

fn shown_twice() -> Engine {
    engine_over(&[Node::File("x1", 1), Node::File("x2", 2)], true)
}

/// Keeps every event it is told.
#[derive(Default)]
struct Told(Vec<Event>);

impl Witness for Told {
    fn saw(&mut self, event: &Event) -> bool {
        self.0.push(event.clone());
        true
    }
}

/// Whether the zone named `name` is shown and mounted.
fn mounted(zones: &[ZoneView], name: &str) -> Option<bool> {
    let zone = zones.iter().find(|zone| zone.name == name)?;
    Some(zone.volume.as_ref().is_none_or(|volume| volume.mounted))
}

mod negative {
    use super::*;

    #[test]
    fn a_name_not_listed_is_not_listed() {
        let engine = two_files();
        let player = player(&engine);

        let missing = player.entry(PanelId::Left, "c.txt", None);
        let elsewhere = player.entry(PanelId::Left, "b.txt", Some(0));

        assert!(matches!(missing, Err(PlayError::NotListed { panel: PanelId::Left, name }) if name == "c.txt"));
        assert!(matches!(elsewhere, Err(PlayError::NotListed { name, .. }) if name == "b.txt"));
    }

    #[test]
    fn a_name_shown_twice_needs_its_row() {
        let engine = shown_twice();
        let player = player(&engine);

        let found = player.entry(PanelId::Left, SHOWN_TWICE, None);

        assert!(matches!(&found, Err(PlayError::AmbiguousName { rows, .. }) if rows == &[0, 1]), "{found:?}");
    }

    #[test]
    fn a_wait_ends_when_its_session_ends() {
        let engine = two_files();
        let (mut of_none, of_another, of_session) = (player(&engine), player(&engine), player(&engine));
        engine.set_agent_listening(true).unwrap();
        let session = engine.agent_connected(AgentPlace::Sandbox).unwrap();
        let mut of_session = of_session.of_session(session);
        let mut of_another = of_another.of_session(AgentSessionId::new(session.get() + 1));

        engine.agent_disconnected(session);

        let ended = of_session.wait(Until::QuestionAsked, GUARD, &mut Silent);
        let later = of_session.wait(Until::OperationEnded, GUARD, &mut Silent);
        assert!(matches!(ended, Err(PlayError::Disconnected)), "{ended:?}");
        assert!(matches!(later, Err(PlayError::Disconnected)), "{later:?}");
        assert!(matches!(of_another.wait(Until::QuestionAsked, SHORT, &mut Silent), Ok(false)));
        assert!(matches!(of_none.wait(Until::QuestionAsked, SHORT, &mut Silent), Ok(false)));
    }

    #[test]
    fn a_wait_for_an_operations_end_ends_by_its_limit() {
        // The right panel heads into the held `docs`, so it is listed again only once the gate opens.
        let source = FakeFolderSource::new(Path::new(SOURCE_ROOT), &[Node::Folder("docs"), Node::File("a.txt", 1)])
            .expect("a fake tree");
        let (source, gate) = source.with_held("docs");
        let engine = engine_operating_over_source(source, Arc::new(RecordingOperations::new()));
        let events = engine.subscribe();
        let snapshot = settle(&engine, &events);
        let id_of =
            |view: &PanelView, name: &str| view.rows.entries.iter().find(|entry| entry.name == name).unwrap().id;
        engine.open_entry(PanelId::Right, id_of(&snapshot.right, "docs")).unwrap();
        // A guard no test waits for: only the wait's own limit may end it.
        let mut player = Player::new(&engine, engine.subscribe(), Duration::from_secs(3600));
        engine
            .move_cursor(PanelId::Left, commander_core::CursorMove::To { entry: id_of(&snapshot.left, "a.txt") })
            .unwrap();
        engine.run_action(&ActionId::parse("file-operations.trash").unwrap(), PanelId::Left).unwrap();
        wait_for(&events, |event| matches!(event, Event::OperationFinished { .. }));
        let (sender, answers) = mpsc::channel();

        std::thread::scope(|scope| {
            scope.spawn(|| {
                let _ = sender.send(player.wait(Until::OperationEnded, SHORT, &mut Silent));
            });
            let answered = answers.recv_timeout(GUARD);
            // Opened before any assert, so a wait that outlasts its limit still ends and the test fails, not hangs.
            gate.open();
            let reached = answered.expect("the wait ends by its limit");

            assert!(matches!(reached, Ok(false)), "{reached:?}");
        });
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_name_shown_twice_is_found_by_its_row() {
        let engine = shown_twice();
        let player = player(&engine);

        let first = player.entry(PanelId::Left, SHOWN_TWICE, Some(0)).unwrap();
        let second = player.entry(PanelId::Left, SHOWN_TWICE, Some(1)).unwrap();

        assert_ne!(first, second);
    }

    #[test]
    fn an_entry_past_the_first_window_is_found() {
        let names: Vec<String> = (0..600).map(|number| format!("file-{number:04}.txt")).collect();
        let nodes: Vec<Node<'_>> = names.iter().map(|name| Node::File(name, 1)).collect();
        let engine = engine_over(&nodes, false);
        let player = player(&engine);

        let found = player.entry(PanelId::Left, "file-0550.txt", None);

        assert!(found.is_ok(), "{found:?}");
        assert_eq!(engine.snapshot().unwrap().left.rows.first, 0);
    }

    #[test]
    fn each_zone_act_ends_on_its_own_zones_change() {
        let composed = Composed::case("volumes", "an unmounted volume leaves its disk, and is mounted again");
        let engine = composed.engine();
        let mut player = Player::new(engine, engine.subscribe(), GUARD);
        let card = player.zone("CARD").unwrap();

        let unmounted = player.play(Call::ZoneAct { zone: card, act: ZoneAct::Unmount }, &mut Silent);
        let after_unmount = mounted(&engine.snapshot().unwrap().zones, "CARD");
        // A volume that is not mounted is a zone of its own.
        let card = player.zone("CARD").unwrap();
        let remounted = player.play(Call::ZoneAct { zone: card, act: ZoneAct::Mount }, &mut Silent);
        let after_mount = mounted(&engine.snapshot().unwrap().zones, "CARD");

        assert!(matches!(unmounted, Ok(Played::Done)), "{unmounted:?}");
        assert_eq!(after_unmount, Some(false));
        assert!(matches!(remounted, Ok(Played::Done)), "{remounted:?}");
        assert_eq!(after_mount, Some(true));
    }

    #[test]
    fn a_wait_for_an_operations_end_ends_once_its_panels_are_listed_again() {
        let home = FixtureTree::build(&[Node::Folder("docs"), Node::File("a.txt", 5)]).unwrap();
        let data = FixtureTree::build(&[]).unwrap();
        let engine = engine_operating(home.root(), &data.root().join("data"), Arc::new(RecordingOperations::new()));
        let events = engine.subscribe();
        let snapshot = settle(&engine, &events);
        let mut player = Player::new(&engine, engine.subscribe(), GUARD);
        let id_of =
            |view: &PanelView, name: &str| view.rows.entries.iter().find(|entry| entry.name == name).unwrap().id;
        engine.open_entry(PanelId::Right, id_of(&snapshot.right, "docs")).unwrap();
        wait_for(&events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Right, view }
                if view.listing == ListingState::Ready && view.folder.segments == ["docs"])
        });
        engine.select(PanelId::Left, SelectRequest::Toggle { entry: id_of(&snapshot.left, "a.txt") }).unwrap();
        engine.run_action(&ActionId::parse("file-operations.copy").unwrap(), PanelId::Left).unwrap();
        wait_for(&events, |event| matches!(event, Event::OperationFinished { .. }));
        let mut told = Told::default();

        let reached = player.wait(Until::OperationEnded, GUARD, &mut told);

        assert!(matches!(reached, Ok(true)), "{reached:?}");
        let finished = told.0.iter().position(|event| matches!(event, Event::OperationFinished { .. }));
        let finished = finished.expect("the operation's end told");
        for panel in [PanelId::Left, PanelId::Right] {
            let listed = told.0[finished..].iter().any(|event| {
                matches!(event, Event::PanelChanged { panel: changed, view }
                    if *changed == panel && view.listing == ListingState::Ready)
            });
            assert!(listed, "the {panel:?} panel listed again before the wait ended");
        }
    }
}
