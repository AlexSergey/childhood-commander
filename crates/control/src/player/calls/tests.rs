use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use commander_core::{
    ActionId, CancelToken, CursorMove, Event, FunctionKeys, KeyCommand, ListingState, MaskMode, NoZoneOperations,
    NullTrace, PanelId, PickerKind, Place, PreviewError, SelectHow, SizeScope, SortKey, UserCommandId,
    VIEWER_FACT_LINES, ViewerAct, ViewerBody, ViewerRequest, ViewerView, core_text,
};
use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_testing::{
    FakeClock, FakeContent, FakeDesktop, FakeFolderSource, FakePreviews, FakePrograms, FakeZones, FixedKeyboard, Gate,
    MemoryNavigation, MemoryRecent, MemorySelectionList, MemorySettingsStore, Node, RecordingOperations, startup_disk,
};

use super::*;
use crate::player::{Call, Played, Player, Silent, Witness};

/// The guard of a command that is expected to end.
const GUARD: Duration = Duration::from_secs(10);

/// What a command held on purpose is given.
const SHORT: Duration = Duration::from_millis(50);

/// The file every viewer test looks at.
const FILE: &str = "/Volumes/Commander/home/a.txt";

/// The second picture of `engine_on_pictures`.
const SECOND: &str = "/Volumes/Commander/home/b.png";

/// An engine whose startup disk lists `FILE`, read by `content`, the cursor of the left panel on it.
fn engine_on_a_file(content: FakeContent) -> (Engine, Receiver<Event>) {
    content.put(Path::new(FILE), b"a");
    engine_listing(&[Node::File("home/a.txt", 1)], "a.txt", content)
}

/// An engine whose home holds the pictures `a.png` and `b.png`, the cursor of the left panel on the first.
fn engine_on_pictures(content: FakeContent) -> (Engine, Receiver<Event>) {
    for path in ["/Volumes/Commander/home/a.png", SECOND] {
        content.put(Path::new(path), b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x01\0\0\0\x01");
    }
    engine_listing(&[Node::File("home/a.png", 1), Node::File("home/b.png", 1)], "a.png", content)
}

/// An engine whose startup disk lists `tree`, read by `content`, the cursor of the left panel on `name`.
fn engine_listing(tree: &[Node<'_>], name: &str, content: FakeContent) -> (Engine, Receiver<Event>) {
    let root = Path::new("/Volumes/Commander");
    let source = FakeFolderSource::new(root, tree).unwrap();
    let ports = Ports {
        zones: Arc::new(FakeZones::new().with(startup_disk(root, "Disk"), Arc::new(source))),
        clock: Arc::new(FakeClock::at(0)),
        operations: Arc::new(RecordingOperations::new()),
        zone_operations: Arc::new(NoZoneOperations),
        settings: Arc::new(MemorySettingsStore::new()),
        programs: Arc::new(FakePrograms::new()),
        selection_list: Arc::new(MemorySelectionList::new()),
        keyboard: Arc::new(FixedKeyboard::new(FunctionKeys::Standard)),
        recent: Arc::new(MemoryRecent::new()),
        navigation: Arc::new(MemoryNavigation::new()),
        content: Arc::new(content),
        previews: Arc::new(FakePreviews::refusing(PreviewError::Unreadable)),
        desktop: Arc::new(FakeDesktop::new()),
        journal: Arc::new(NullTrace),
    };
    let config = EngineConfig { home: root.join("home"), applications: root.join("Applications") };
    let engine = Engine::new(Registry::new().unwrap(), ports, config).unwrap();
    let events = engine.subscribe();
    while {
        let shown = engine.snapshot().unwrap();
        shown.left.listing != ListingState::Ready || shown.right.listing != ListingState::Ready
    } {
        events.recv_timeout(GUARD).unwrap();
    }
    let rows = engine.snapshot().unwrap().left.rows.entries;
    let entry = rows.iter().find(|entry| entry.name == name).unwrap().id;
    engine.move_cursor(PanelId::Left, CursorMove::To { entry }).unwrap();
    (engine, events)
}

fn run(player: &mut Player<'_>, command: &KeyCommand, witness: &mut dyn Witness) -> Played {
    player.play(Call::Command { panel: PanelId::Left, command }, witness).unwrap()
}

fn body(engine: &Engine) -> Option<ViewerBody> {
    engine.snapshot().unwrap().viewer.map(|view| view.body)
}

fn act(act: ViewerAct) -> KeyCommand {
    KeyCommand::Viewer { act }
}

/// Waits until the lines of the text shown are counted: nothing more is said of it then.
fn counted(engine: &Engine) {
    let is_said = |view: &ViewerView| view.facts.iter().any(|fact| fact.label == core_text(VIEWER_FACT_LINES));
    // Subscribed before it is looked at: what is said after that comes as an event.
    let events = engine.subscribe();
    let mut shown = engine.snapshot().unwrap().viewer;
    while !shown.as_ref().is_some_and(is_said) {
        let event = events.recv_timeout(GUARD).expect("the lines are counted within the guard");
        if let Event::ViewerChanged { viewer } = event {
            shown = viewer;
        }
    }
}

/// An engine that shows the text of `FILE`, its lines counted; its reads are held at the gate while the flag is set.
fn engine_on_a_text() -> (Engine, Receiver<Event>, Arc<Gate>, Arc<AtomicBool>) {
    let (gate, is_held) = (Arc::new(Gate::new()), Arc::new(AtomicBool::new(false)));
    let (held, holds) = (Arc::clone(&gate), Arc::clone(&is_held));
    let (engine, events) = engine_on_a_file(FakeContent::new().judging(move |_, _| {
        if holds.load(Ordering::SeqCst) {
            held.wait_or_cancel(&CancelToken::new());
        }
        Ok(())
    }));
    (engine, events, gate, is_held)
}

/// Reads the text shown in `encoding`, as its list does.
fn encode(player: &mut Player<'_>, encoding: Option<&str>, witness: &mut dyn Witness) -> Played {
    let viewer = player.engine.snapshot().unwrap().viewer.unwrap().viewer;
    let request = ViewerRequest::SetEncoding { viewer, encoding: encoding.map(str::to_owned) };
    player.ask_viewer(request, witness).unwrap()
}

/// The encoding of the rows shown, and whether it is guessed.
fn encoding(engine: &Engine) -> Option<(String, bool)> {
    let Some(ViewerBody::Text(text)) = body(engine) else { return None };
    Some((text.encoding, text.guessed))
}

/// Opens the gate of the read of the new rows once the viewer says that the old ones are read anew.
struct OpensForRows<'a>(&'a Gate);

impl Witness for OpensForRows<'_> {
    fn saw(&mut self, event: &Event) -> bool {
        if matches!(event, Event::ViewerChanged { .. }) {
            self.0.open();
        }
        true
    }
}

/// Opens the gate of the file's read once the viewer says it is opening.
struct Opens<'a>(&'a Gate);

impl Witness for Opens<'_> {
    fn saw(&mut self, event: &Event) -> bool {
        if matches!(event, Event::ViewerChanged { viewer: Some(view) } if view.body == ViewerBody::Opening) {
            self.0.open();
        }
        true
    }
}

/// Opens the gate of the file's read once the quick view says it is opening.
struct OpensQuick<'a>(&'a Gate);

impl Witness for OpensQuick<'_> {
    fn saw(&mut self, event: &Event) -> bool {
        if matches!(event, Event::QuickViewChanged { quick_view: Some(view) } if view.body == ViewerBody::Opening) {
            self.0.open();
        }
        true
    }
}

/// Says nothing of what the viewer shows, as the sandbox runner's recorder; opens the gate of the file's read once a
/// view says it is opening.
struct SaysNothingOfTheViewer<'a>(&'a Gate);

impl Witness for SaysNothingOfTheViewer<'_> {
    fn saw(&mut self, event: &Event) -> bool {
        let (Event::ViewerChanged { viewer: view } | Event::QuickViewChanged { quick_view: view }) = event else {
            return true;
        };
        if view.as_ref().is_some_and(|view| view.body == ViewerBody::Opening) {
            self.0.open();
        }
        false
    }
}

fn quick_body(engine: &Engine) -> Option<ViewerBody> {
    engine.snapshot().unwrap().quick_view.map(|view| view.body)
}

mod negative {
    use super::*;

    #[test]
    fn an_act_without_a_viewer_is_refused() {
        let (engine, events) = engine_on_a_file(FakeContent::new());
        let mut player = Player::new(&engine, events, GUARD);

        for each in [ViewerAct::Close, ViewerAct::Hex, ViewerAct::Reload] {
            let outcome = run(&mut player, &act(each), &mut Silent);

            assert!(matches!(&outcome, Played::Refused(refusal) if refusal.code == "unknown-viewer"), "{outcome:?}");
        }
    }

    #[test]
    fn next_without_a_viewer_is_refused() {
        let (engine, events) = engine_on_pictures(FakeContent::new());
        let mut player = Player::new(&engine, events, GUARD);

        for each in [ViewerAct::Next, ViewerAct::Previous, ViewerAct::Mark] {
            let outcome = run(&mut player, &act(each), &mut Silent);

            assert!(matches!(&outcome, Played::Refused(refusal) if refusal.code == "unknown-viewer"), "{outcome:?}");
        }
    }

    #[test]
    fn next_on_a_text_does_nothing() {
        let (engine, events) = engine_on_a_file(FakeContent::new());
        let mut player = Player::new(&engine, events, GUARD);
        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Done);
        counted(&engine);
        let shown = engine.snapshot().unwrap();

        for each in [ViewerAct::Next, ViewerAct::Previous, ViewerAct::Mark] {
            assert_eq!(run(&mut player, &act(each), &mut Silent), Played::Done);
        }

        let after = engine.snapshot().unwrap();
        assert_eq!((after.viewer, after.left), (shown.viewer, shown.left));
    }

    #[test]
    fn rendered_without_such_a_mode_does_nothing() {
        let (engine, events) = engine_on_a_file(FakeContent::new());
        let mut player = Player::new(&engine, events, GUARD);
        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Done);
        counted(&engine);
        let shown = engine.snapshot().unwrap().viewer;

        // The file has its text, its bytes and the info: there is nothing rendered, and the mode shown changes nothing.
        for each in [ViewerAct::Rendered, ViewerAct::Text] {
            assert_eq!(run(&mut player, &act(each), &mut Silent), Played::Done);
        }

        assert_eq!(engine.snapshot().unwrap().viewer, shown);
    }

    #[test]
    fn view_of_a_file_that_is_not_read_yet_is_still_running() {
        let (content, gate) = FakeContent::new().held_at(Path::new(FILE));
        let (engine, events) = engine_on_a_file(content);
        let mut player = Player::new(&engine, events, SHORT);

        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Running);

        assert_eq!(body(&engine), Some(ViewerBody::Opening));
        gate.open();
    }

    #[test]
    fn a_quick_view_still_opening_has_not_ended() {
        let (content, gate) = FakeContent::new().held_at(Path::new(FILE));
        let (engine, events) = engine_on_a_file(content);
        let mut player = Player::new(&engine, events, SHORT);

        assert_eq!(run(&mut player, &KeyCommand::QuickView, &mut Silent), Played::Running);

        assert_eq!(quick_body(&engine), Some(ViewerBody::Opening));
        gate.open();
    }

    #[test]
    fn what_was_said_of_the_text_before_a_reload_is_no_end_of_it() {
        let (engine, events, gate, is_held) = engine_on_a_text();
        let mut player = Player::new(&engine, events, GUARD);
        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Done);
        // Nobody has read this event yet: it is the first one the wait below meets.
        counted(&engine);
        is_held.store(true, Ordering::SeqCst);

        assert_eq!(run(&mut player, &act(ViewerAct::Reload), &mut Opens(&gate)), Played::Done);

        assert!(body(&engine).is_some_and(|body| body != ViewerBody::Opening));
    }

    #[test]
    fn another_encoding_is_still_running_while_the_old_rows_are_shown() {
        let (engine, events, gate, is_held) = engine_on_a_text();
        let mut player = Player::new(&engine, events, SHORT);
        engine.viewer(ViewerRequest::Open { panel: PanelId::Left }).unwrap();
        counted(&engine);
        is_held.store(true, Ordering::SeqCst);

        assert_eq!(encode(&mut player, Some("KOI8-R"), &mut Silent), Played::Running);

        assert_eq!(encoding(&engine), Some(("UTF-8".to_owned(), false)));
        gate.open();
    }

    #[test]
    fn an_encoding_that_is_none_ends_at_once() {
        let (engine, events) = engine_on_a_file(FakeContent::new());
        let mut player = Player::new(&engine, events, GUARD);
        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Done);

        assert_eq!(encode(&mut player, Some("no such encoding"), &mut Silent), Played::Done);

        assert_eq!(encoding(&engine), Some(("UTF-8".to_owned(), false)));
    }

    /// The commands with no core call, one by one: a step that adds a toggle adds its row here.
    #[test]
    fn the_windows_own_commands_do_not_play() {
        let own = [
            KeyCommand::OpenSettings,
            KeyCommand::ShowKeys,
            KeyCommand::ToggleAgentControl,
            KeyCommand::ToggleDebugJournal,
            KeyCommand::ShowBreakdown,
            KeyCommand::UserMenu,
            KeyCommand::ShowMenu,
            KeyCommand::ContextMenu,
            KeyCommand::OpenPalette,
            KeyCommand::EjectZone,
            KeyCommand::ToggleButtonBar,
            KeyCommand::Quit,
            KeyCommand::RunUserCommand { command: UserCommandId::new(1) },
            KeyCommand::QuickFilter,
            KeyCommand::Viewer { act: ViewerAct::ZoomIn },
            KeyCommand::Viewer { act: ViewerAct::Slideshow },
            KeyCommand::Viewer { act: ViewerAct::Wrap },
            KeyCommand::Viewer { act: ViewerAct::Encoding },
            KeyCommand::Viewer { act: ViewerAct::Find },
            KeyCommand::Viewer { act: ViewerAct::FindNext },
            KeyCommand::Viewer { act: ViewerAct::FindPrevious },
            KeyCommand::Viewer { act: ViewerAct::GoTo },
            KeyCommand::Viewer { act: ViewerAct::SelectAll },
            KeyCommand::Viewer { act: ViewerAct::Outline },
            KeyCommand::Viewer { act: ViewerAct::Copy },
            KeyCommand::Viewer { act: ViewerAct::QuickLook },
        ];

        for command in own {
            assert!(!plays(&command), "{command:?}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn view_waits_until_the_file_is_looked_at() {
        let (content, gate) = FakeContent::new().held_at(Path::new(FILE));
        let (engine, events) = engine_on_a_file(content);
        let mut player = Player::new(&engine, events, GUARD);

        assert_eq!(run(&mut player, &KeyCommand::View, &mut Opens(&gate)), Played::Done);

        assert!(body(&engine).is_some_and(|body| body != ViewerBody::Opening));
    }

    #[test]
    fn the_quick_view_waits_until_its_file_is_read_and_ends_at_once_when_turned_off() {
        let (content, gate) = FakeContent::new().held_at(Path::new(FILE));
        let (engine, events) = engine_on_a_file(content);
        let mut player = Player::new(&engine, events, GUARD);

        assert_eq!(run(&mut player, &KeyCommand::QuickView, &mut OpensQuick(&gate)), Played::Done);
        assert!(quick_body(&engine).is_some_and(|body| body != ViewerBody::Opening));

        assert_eq!(run(&mut player, &KeyCommand::QuickView, &mut Silent), Played::Done);
        assert_eq!(quick_body(&engine), None);
    }

    #[test]
    fn a_witness_that_says_nothing_of_the_viewer_still_waits_for_the_file() {
        for command in [KeyCommand::View, KeyCommand::QuickView] {
            let (content, gate) = FakeContent::new().held_at(Path::new(FILE));
            let (engine, events) = engine_on_a_file(content);
            let mut player = Player::new(&engine, events, GUARD);

            let outcome = run(&mut player, &command, &mut SaysNothingOfTheViewer(&gate));

            assert_eq!(outcome, Played::Done, "{command:?}");
            assert!(body(&engine).or_else(|| quick_body(&engine)).is_some_and(|body| body != ViewerBody::Opening));
        }
    }

    #[test]
    fn another_encoding_waits_until_its_rows_are_shown() {
        let (engine, events, gate, is_held) = engine_on_a_text();
        let mut player = Player::new(&engine, events, GUARD);
        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Done);
        counted(&engine);
        is_held.store(true, Ordering::SeqCst);

        assert_eq!(encode(&mut player, Some("KOI8-R"), &mut OpensForRows(&gate)), Played::Done);

        assert_eq!(encoding(&engine), Some(("KOI8-R".to_owned(), false)));
        assert_eq!(encode(&mut player, None, &mut Silent), Played::Done);
        assert_eq!(encoding(&engine), Some(("UTF-8".to_owned(), false)));
    }

    #[test]
    fn hex_waits_until_the_bytes_are_shown() {
        let (engine, events) = engine_on_a_file(FakeContent::new());
        let mut player = Player::new(&engine, events, GUARD);
        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Done);

        assert_eq!(run(&mut player, &act(ViewerAct::Hex), &mut Silent), Played::Done);

        assert!(matches!(body(&engine), Some(ViewerBody::Hex(_))), "{:?}", body(&engine));
    }

    #[test]
    fn viewer_back_plays() {
        let content = FakeContent::new();
        content.put(Path::new("/Volumes/Commander/home/a.md"), b"[b](b.md)\n");
        content.put(Path::new("/Volumes/Commander/home/b.md"), b"# B\n");
        let tree = [Node::File("home/a.md", 1), Node::File("home/b.md", 1)];
        let (engine, events) = engine_listing(&tree, "a.md", content);
        let mut player = Player::new(&engine, events, GUARD);
        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Done);
        let name = || engine.snapshot().unwrap().viewer.unwrap().name;
        // No link led to the first one.
        assert_eq!(run(&mut player, &act(ViewerAct::Back), &mut Silent), Played::Done);
        assert_eq!(name(), "a.md");
        let told = engine.subscribe();
        let viewer = engine.snapshot().unwrap().viewer.unwrap().viewer;
        engine.viewer(ViewerRequest::Follow { viewer, link: 0 }).unwrap();
        while name() != "b.md" {
            told.recv_timeout(GUARD).unwrap();
        }

        assert_eq!(run(&mut player, &act(ViewerAct::Back), &mut Silent), Played::Done);

        assert_eq!(name(), "a.md");
        assert!(matches!(body(&engine), Some(ViewerBody::Markdown { .. })), "{:?}", body(&engine));
    }

    #[test]
    fn next_waits_for_the_picture() {
        let (content, gate) = FakeContent::new().held_at(Path::new(SECOND));
        let (engine, events) = engine_on_pictures(content);
        let mut player = Player::new(&engine, events, GUARD);
        // The second one is asked for ahead too, and its disk does not answer until the step says it is opening.
        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Done);

        assert_eq!(run(&mut player, &act(ViewerAct::Next), &mut Opens(&gate)), Played::Done);

        let view = engine.snapshot().unwrap().viewer.unwrap();
        assert_eq!((view.name.as_str(), view.browse.map(|place| place.at)), ("b.png", Some(2)));
        assert!(matches!(view.body, ViewerBody::Image { .. }), "{view:?}");
    }

    #[test]
    fn mark_selects_the_picture_shown() {
        let (engine, events) = engine_on_pictures(FakeContent::new());
        let mut player = Player::new(&engine, events, GUARD);
        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Done);

        assert_eq!(run(&mut player, &act(ViewerAct::Mark), &mut Silent), Played::Done);

        let shown = engine.snapshot().unwrap();
        let selected: Vec<&str> =
            shown.left.rows.entries.iter().filter(|entry| entry.selected).map(|entry| entry.name.as_str()).collect();
        assert_eq!((selected, shown.viewer.unwrap().browse.map(|place| place.marked)), (vec!["a.png"], Some(true)));
    }

    #[test]
    fn close_closes_the_viewer() {
        let (engine, events) = engine_on_a_file(FakeContent::new());
        let mut player = Player::new(&engine, events, GUARD);
        assert_eq!(run(&mut player, &KeyCommand::View, &mut Silent), Played::Done);
        assert!(body(&engine).is_some());
        assert_eq!(run(&mut player, &act(ViewerAct::Reload), &mut Silent), Played::Done);
        assert!(body(&engine).is_some_and(|body| body != ViewerBody::Opening));

        assert_eq!(run(&mut player, &act(ViewerAct::Close), &mut Silent), Played::Done);

        assert_eq!(body(&engine), None);
    }

    #[test]
    fn the_core_calls_play() {
        let calls = [
            KeyCommand::MoveCursor { to: CursorMove::Next },
            KeyCommand::Open,
            KeyCommand::OpenParent,
            KeyCommand::GoBack,
            KeyCommand::GoForward,
            KeyCommand::OpenPlace { place: Place::Home },
            KeyCommand::ClearHistory,
            KeyCommand::OpenInOther,
            KeyCommand::SwapPanels,
            KeyCommand::MirrorPanel,
            KeyCommand::ToggleLinked,
            KeyCommand::GoToFolder,
            KeyCommand::ShowPicker { list: PickerKind::History, panel: None },
            KeyCommand::ShowPicker { list: PickerKind::Recent, panel: None },
            KeyCommand::ShowPicker { list: PickerKind::Places, panel: None },
            KeyCommand::ShowPicker { list: PickerKind::Places, panel: Some(PanelId::Left) },
            KeyCommand::ShowPicker { list: PickerKind::Places, panel: Some(PanelId::Right) },
            KeyCommand::AddFavourite { both: false },
            KeyCommand::AddFavourite { both: true },
            KeyCommand::SwitchPanel,
            KeyCommand::ToggleSelect,
            KeyCommand::Select { how: SelectHow::All },
            KeyCommand::SelectByMask { mode: MaskMode::Add },
            KeyCommand::RunAction { action: ActionId::parse("demo.peek").unwrap() },
            KeyCommand::SizeFolders { which: SizeScope::All },
            KeyCommand::CancelSizing,
            KeyCommand::CountEntries,
            KeyCommand::ComparePanels,
            KeyCommand::LoadSelection,
            KeyCommand::SaveSelection,
            KeyCommand::SortBy { key: SortKey::Size },
            KeyCommand::ToggleFoldersFirst,
            KeyCommand::ToggleHidden,
            KeyCommand::FilterByMask,
            KeyCommand::ClearFilters,
            KeyCommand::View,
            KeyCommand::QuickView,
            KeyCommand::Viewer { act: ViewerAct::Close },
            KeyCommand::Viewer { act: ViewerAct::Rendered },
            KeyCommand::Viewer { act: ViewerAct::Text },
            KeyCommand::Viewer { act: ViewerAct::Hex },
            KeyCommand::Viewer { act: ViewerAct::Info },
            KeyCommand::Viewer { act: ViewerAct::Reload },
            KeyCommand::Viewer { act: ViewerAct::Next },
            KeyCommand::Viewer { act: ViewerAct::Previous },
            KeyCommand::Viewer { act: ViewerAct::Mark },
            KeyCommand::Viewer { act: ViewerAct::Back },
        ];

        for command in calls {
            assert!(plays(&command), "{command:?}");
        }
    }
}
