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
    ActionId, AgentPlace, AgentSessionId, AnswerKey, Answerer, Event, FieldAnswer, FieldId, FieldValue, GO_TO_FIELD,
    KeyCommand, ListingState, MASK_FIELD, PanelId, PanelView, PickerKind, PickerRequest, SelectRequest, ZoneAct,
    ZoneView, name_field,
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

/// The names of the folder `panel` shows, below its zone's root.
fn folder(engine: &Engine, panel: PanelId) -> Vec<String> {
    let shown = engine.snapshot().unwrap();
    if panel == PanelId::Left { shown.left.folder.segments } else { shown.right.folder.segments }
}

/// The player's answer Go with `text` to the Go to folder dialog shown.
fn go<'a>(engine: &Engine, text: &str) -> Call<'a> {
    let question = engine.snapshot().unwrap().question.expect("the dialog").id;
    let field = FieldId::new(GO_TO_FIELD).unwrap();
    let values = vec![FieldAnswer { field, value: FieldValue::Text(text.to_owned()) }];
    Call::Answer { by: Answerer::User, question, answer: AnswerKey::Confirm, for_all: false, values }
}

/// The item labelled `label` of the history list opened for the left panel, as the player finds it: its detail.
fn picked(engine: &Engine, player: &Player<'_>, label: &str) -> Result<Option<String>, PlayError> {
    let (_, item) = player.picker_item(label)?;
    let picker = engine.snapshot().unwrap().picker.expect("the list");
    Ok(picker.items.into_iter().find(|shown| shown.id == item).expect("an item of the list").detail)
}

/// An engine whose left panel went to `a/src`, to `b/src`, to `a/src` again and to `c`, its history shown.
fn two_named_src() -> Engine {
    let engine = engine_over(&[Node::Folder("a/src"), Node::Folder("b/src"), Node::Folder("c")], false);
    let mut player = player(&engine);
    for path in ["a/src", "b/src", "a/src", "c"] {
        engine.go_to_folder(PanelId::Left).unwrap();
        let went = player.play(go(&engine, &format!("{SOURCE_ROOT}/{path}")), &mut Silent);
        assert!(matches!(went, Ok(Played::Done)), "{went:?}");
    }
    engine.picker(PickerRequest::Open { panel: PanelId::Left, list: PickerKind::History }).unwrap();
    engine
}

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

/// Keeps each listing it is told was waited for.
#[derive(Default)]
struct Listed(Vec<(PanelId, PanelView)>);

impl Witness for Listed {
    fn saw(&mut self, _event: &Event) -> bool {
        true
    }

    fn listed_again(&mut self, panel: PanelId, view: &PanelView) {
        self.0.push((panel, view.clone()));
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
    fn two_items_of_one_name_and_two_folders_need_the_detail() {
        let engine = two_named_src();
        let player = player(&engine);

        let found = picked(&engine, &player, "src");

        assert!(matches!(&found, Err(PlayError::AmbiguousName { rows, .. }) if rows.len() == 3), "{found:?}");
        assert!(matches!(picked(&engine, &player, "~/d/src"), Err(PlayError::NotListed { .. })));
    }

    #[test]
    fn a_dialog_the_user_closed_ends_no_later_answer() {
        let engine = engine_over(&[Node::Folder("docs")], false);
        let mut player = player(&engine);
        let mask = Call::Command { panel: PanelId::Left, command: &KeyCommand::FilterByMask };
        assert!(matches!(player.play(mask, &mut Silent), Ok(Played::Done)));
        let mask = engine.snapshot().unwrap().question.unwrap().id;
        engine.answer_question(mask, AnswerKey::Cancel, false, Vec::new()).unwrap();
        let asked = player.play(Call::Command { panel: PanelId::Left, command: &KeyCommand::GoToFolder }, &mut Silent);
        assert!(matches!(asked, Ok(Played::Done)), "{asked:?}");
        let mut told = Told::default();

        let went = player.play(go(&engine, &format!("{SOURCE_ROOT}/docs")), &mut told);

        assert!(matches!(went, Ok(Played::Done)), "{went:?}");
        let listed = told.0.iter().any(|event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.listing == ListingState::Ready && view.folder.segments == ["docs"])
        });
        assert!(listed, "done only once the folder is listed: {:?}", told.0);
    }

    #[test]
    fn a_dialog_the_user_opened_after_the_agents_is_of_its_own_panel() {
        let engine = engine_over(&[Node::Folder("docs")], false);
        let mut player = player(&engine);
        let ask = Call::Command { panel: PanelId::Left, command: &KeyCommand::GoToFolder };
        assert!(matches!(player.play(ask, &mut Silent), Ok(Played::Done)));
        let agents = engine.snapshot().unwrap().question.unwrap().id;
        engine.answer_question(agents, AnswerKey::Cancel, false, Vec::new()).unwrap();
        engine.activate_panel(PanelId::Right).unwrap();
        engine.go_to_folder(PanelId::Right).unwrap();

        let went = player.play(go(&engine, &format!("{SOURCE_ROOT}/docs")), &mut Silent);

        assert!(matches!(went, Ok(Played::Done)), "{went:?}");
        assert_eq!(folder(&engine, PanelId::Right), ["docs"]);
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
    fn a_back_is_not_ended_by_a_ready_left_from_before_it() {
        let engine = engine_over(&[Node::Folder("a/b")], false);
        let mut player = player(&engine);
        let start = engine.snapshot().unwrap();
        let a = start.left.rows.entries.iter().find(|entry| entry.name == "a").unwrap().id;
        assert!(matches!(player.play(Call::Open { panel: PanelId::Left, entry: a }, &mut Silent), Ok(Played::Done)));
        // A `Ready` of `a` the player has not read yet, sent before the Back.
        engine.move_cursor(PanelId::Left, commander_core::CursorMove::Next).unwrap();
        let mut listed = Listed::default();

        let back = player.play(Call::Command { panel: PanelId::Left, command: &KeyCommand::GoBack }, &mut listed);

        assert!(matches!(back, Ok(Played::Done)), "{back:?}");
        let folders: Vec<_> = listed.0.iter().map(|(panel, view)| (*panel, view.folder.segments.clone())).collect();
        assert_eq!(folders, [(PanelId::Left, start.left.folder.segments)]);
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
    fn go_to_folder_opened_by_the_user_ends_once_the_folder_is_listed_or_refused() {
        let engine = engine_over(&[Node::Folder("docs")], false);
        let events = engine.subscribe();
        settle(&engine, &events);
        let mut player = Player::new(&engine, engine.subscribe(), GUARD);
        engine.go_to_folder(PanelId::Left).unwrap();
        player.catch_up(&mut Silent);

        let refused = player.play(go(&engine, &format!("{SOURCE_ROOT}/nope")), &mut Silent);
        let asked_again = engine.snapshot().unwrap().question.is_some();
        let went = player.play(go(&engine, &format!("{SOURCE_ROOT}/docs")), &mut Silent);

        assert!(matches!(refused, Ok(Played::Done)), "{refused:?}");
        assert!(asked_again, "the dialog is asked again");
        assert!(matches!(went, Ok(Played::Done)), "{went:?}");
        assert_eq!(folder(&engine, PanelId::Left), ["docs"]);
    }

    #[test]
    fn a_mask_dialog_opened_by_the_user_ends_with_its_answer() {
        let engine = two_files();
        let events = engine.subscribe();
        settle(&engine, &events);
        let mut player = Player::new(&engine, engine.subscribe(), GUARD);
        engine.filter_by_mask(PanelId::Left).unwrap();
        let question = engine.snapshot().unwrap().question.unwrap().id;
        let mask = FieldAnswer { field: FieldId::new(MASK_FIELD).unwrap(), value: FieldValue::Text("a*".to_owned()) };
        let answer = AnswerKey::Confirm;
        let call = Call::Answer { by: Answerer::User, question, answer, for_all: false, values: vec![mask] };

        let answered = player.play(call, &mut Silent);

        assert!(matches!(answered, Ok(Played::Done)), "{answered:?}");
        assert_eq!(engine.snapshot().unwrap().left.filter.mask.as_deref(), Some("a*"));
    }

    #[test]
    fn an_item_is_found_by_its_detail_when_its_name_is_not_enough() {
        let engine = two_named_src();
        let player = player(&engine);
        let picker = engine.snapshot().unwrap().picker.unwrap();
        let details: Vec<String> = picker.items.iter().filter_map(|item| item.detail.clone()).collect();
        let of = |end: &str| details.iter().find(|detail| detail.ends_with(end)).unwrap().clone();

        for detail in [of("a/src"), of("b/src")] {
            assert_eq!(picked(&engine, &player, &detail).unwrap(), Some(detail), "one folder listed twice is one");
        }
    }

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
    fn a_favourites_name_answered_ends_once_its_tab_is_there() {
        let composed = Composed::case("volumes", "an unmounted volume leaves its disk, and is mounted again");
        let engine = composed.engine();
        let mut player = Player::new(engine, engine.subscribe(), GUARD);
        let add = KeyCommand::AddFavourite { both: false };

        let asked = player.play(Call::Command { panel: PanelId::Left, command: &add }, &mut Silent);
        let question = engine.snapshot().unwrap().question.unwrap().id;
        let values = vec![FieldAnswer { field: name_field(), value: FieldValue::Text("Start".to_owned()) }];
        let answer = AnswerKey::Confirm;
        let call = Call::Answer { by: Answerer::User, question, answer, for_all: false, values };
        let answered = player.play(call, &mut Silent);

        assert!(matches!(asked, Ok(Played::Done)), "{asked:?}");
        assert!(matches!(answered, Ok(Played::Done)), "{answered:?}");
        let tabs = engine.snapshot().unwrap().favourites.tabs;
        assert_eq!(tabs.iter().map(|tab| tab.name.as_str()).collect::<Vec<_>>(), ["Start"]);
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
