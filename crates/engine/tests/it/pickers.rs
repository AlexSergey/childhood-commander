//! The history, recent folders and places pickers, through the engine's public API.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::history::{back, folder, listed, open, ready_in, view_of};
use crate::support::{Setup, assert_no_event_before_the_barrier, next_event, ports, root, zones_where};
use commander_core::{
    CancelToken, Capabilities, CommandError, Event, FolderSource, ListingSink, PICKER_NAME, PanelId, PickTarget,
    PickerItemId, PickerItemKind, PickerKind, PickerRequest, PickerView, Place, PlaceState, SourceError, Text, TextArg,
    ZoneId, ZoneInfo, ZoneKey, ZoneKind, ZoneState, core_text,
};
use commander_engine::{Engine, EngineConfig, Registry};
use commander_testing::{FakeFolderSource, FakeZones, Gate, Node, startup_disk};

const LEFT: PanelId = PanelId::Left;
const RIGHT: PanelId = PanelId::Right;
const STICK: &str = "/stick";

/// Home with `a` holding `b`, `c` and the Mac's folders, and a folder in the Applications folder.
const TREE: &[Node<'_>] = &[
    Node::Folder("home/a/b"),
    Node::Folder("home/c"),
    Node::Folder("home/Desktop"),
    Node::Folder("home/Documents"),
    Node::Folder("home/Downloads"),
    Node::Folder("Applications/Tool.app"),
];

/// The stick's folders.
const STICK_TREE: &[Node<'_>] = &[Node::Folder("l"), Node::Folder("g"), Node::Folder("sub")];

fn stick_info() -> ZoneInfo {
    ZoneInfo {
        key: ZoneKey::new(STICK),
        kind: ZoneKind::Volume,
        name: "Stick".to_owned(),
        root: STICK.into(),
        space: None,
        state: ZoneState::Ready,
        parts: None,
        epoch: 0,
        volume: None,
    }
}

/// The stick read through the fake, but `is_folder` answers as `answers` says (else as the fake does), each look
/// waiting on `gate` first when there is one.
struct Looked {
    inner: FakeFolderSource,
    answers: BTreeMap<PathBuf, Result<bool, SourceError>>,
    gate: Option<Arc<Gate>>,
}

impl FolderSource for Looked {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
        self.inner.list(folder, cancel, sink)
    }

    fn is_folder(&self, path: &Path) -> Result<bool, SourceError> {
        if let Some(gate) = &self.gate {
            gate.wait_or_cancel(&CancelToken::new());
        }
        self.answers.get(path).copied().unwrap_or_else(|| self.inner.is_folder(path))
    }
}

/// Connects the stick read through `source` and returns its id.
fn connect_stick(setup: &Setup, source: Looked) -> ZoneId {
    setup.zones.add(stick_info(), Arc::new(source));
    let zones = zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.kind == ZoneKind::Volume));
    zones.iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id
}

fn looked(answers: &[(&str, Result<bool, SourceError>)], gate: Option<Arc<Gate>>) -> Looked {
    let answers = answers.iter().map(|(path, answer)| (Path::new(STICK).join(path), *answer)).collect();
    Looked { inner: FakeFolderSource::new(Path::new(STICK), STICK_TREE).unwrap(), answers, gate }
}

/// The next picker the engine sends.
pub(crate) fn next_picker(setup: &Setup) -> Option<PickerView> {
    let Event::PickerChanged { picker } =
        next_event(&setup.events, |event| matches!(event, Event::PickerChanged { .. }))
    else {
        unreachable!("only a picker is awaited")
    };
    picker
}

/// Opens `list` for `panel` and returns its first view.
pub(crate) fn opened(setup: &Setup, panel: PanelId, list: PickerKind) -> PickerView {
    setup.engine.picker(PickerRequest::Open { panel, list }).unwrap();
    next_picker(setup).unwrap()
}

fn named(name: &str) -> Text {
    core_text(PICKER_NAME).with("name", TextArg::Text(name.to_owned()))
}

fn details(view: &PickerView) -> Vec<Option<&str>> {
    view.items.iter().map(|item| item.detail.as_deref()).collect()
}

fn letters(view: &PickerView) -> Vec<Option<char>> {
    view.items.iter().map(|item| item.letter).collect()
}

fn states(view: &PickerView) -> Vec<PlaceState> {
    view.items.iter().map(|item| item.state).collect()
}

/// The id of the item whose detail is `detail`.
fn item(view: &PickerView, detail: &str) -> PickerItemId {
    view.items.iter().find(|item| item.detail.as_deref() == Some(detail)).unwrap().id
}

/// The left panel: home → the stick's root → `first` → home → the stick's root → `second` → home, each the user's.
fn through_the_stick(setup: &Setup, stick: ZoneId, first: &str, second: &str) {
    for name in [first, second] {
        setup.engine.open_zone(LEFT, stick).unwrap();
        ready_in(setup, LEFT, "");
        open(setup, LEFT, name);
        setup.engine.open_place(LEFT, Place::Home).unwrap();
        ready_in(setup, LEFT, "home");
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_pick_without_a_picker_is_refused() {
        let setup = listed(TREE);

        let pick =
            setup.engine.picker(PickerRequest::Pick { item: PickerItemId::new(1), target: PickTarget::ThisPanel });
        let typed = setup.engine.picker(PickerRequest::Typed { text: "h".to_owned(), target: PickTarget::ThisPanel });

        assert_eq!(pick, Err(CommandError::NoPicker));
        assert_eq!(typed, Err(CommandError::NoPicker));
        assert_eq!(setup.engine.picker(PickerRequest::Close), Ok(()));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_missing_item_is_refused_with_its_reason() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        back(&setup, "home");
        setup.source.remove("home/a");
        let first = opened(&setup, LEFT, PickerKind::History);

        let looked = next_picker(&setup).unwrap();

        assert_eq!(states(&looked), [PlaceState::Missing, PlaceState::Here]);
        let refused =
            setup.engine.picker(PickerRequest::Pick { item: item(&first, "~/a"), target: PickTarget::ThisPanel });
        assert_eq!(refused, Err(CommandError::PlaceMissing));
        assert_eq!(setup.engine.snapshot().unwrap().picker, Some(looked));
        assert_eq!(folder(&view_of(&setup, LEFT)), "home");
    }

    #[test]
    fn a_letter_after_typing_filters_instead_of_picking() {
        let setup = listed(TREE);
        opened(&setup, LEFT, PickerKind::Places);
        setup.engine.picker(PickerRequest::Typed { text: "Dow".to_owned(), target: PickTarget::ThisPanel }).unwrap();
        assert_eq!(details(&next_picker(&setup).unwrap()), [Some("~/Downloads")]);

        setup.engine.picker(PickerRequest::Typed { text: "h".to_owned(), target: PickTarget::ThisPanel }).unwrap();

        let filtered = next_picker(&setup).unwrap();
        assert_eq!(filtered.typed, "h");
        assert_eq!(details(&filtered), [Some("~")]);
        assert_eq!(setup.engine.snapshot().unwrap().picker, Some(filtered));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn an_unknown_item_is_refused() {
        let setup = listed(TREE);
        let places = opened(&setup, LEFT, PickerKind::Places);
        setup.engine.picker(PickerRequest::Typed { text: "Dow".to_owned(), target: PickTarget::ThisPanel }).unwrap();
        next_picker(&setup);

        let unknown = PickerItemId::new(999);
        let filtered_out = item(&places, "~/Desktop");

        let pick = |item| setup.engine.picker(PickerRequest::Pick { item, target: PickTarget::ThisPanel });
        assert_eq!(pick(unknown), Err(CommandError::UnknownPickerItem { item: unknown }));
        assert_eq!(pick(filtered_out), Err(CommandError::UnknownPickerItem { item: filtered_out }));
        let group = setup.engine.picker(PickerRequest::Enter { group: Some(filtered_out) });
        assert_eq!(group, Err(CommandError::UnknownPickerItem { item: filtered_out }));
        assert!(setup.engine.snapshot().unwrap().picker.is_some());
    }

    #[test]
    fn a_look_after_close_changes_nothing() {
        let setup = listed(TREE);
        let gate = Arc::new(Gate::new());
        let stick = connect_stick(&setup, looked(&[("l", Err(SourceError::NotFound))], Some(Arc::clone(&gate))));
        through_the_stick(&setup, stick, "l", "g");
        opened(&setup, LEFT, PickerKind::History);
        assert!(gate.wait_until_reached());

        setup.engine.picker(PickerRequest::Close).unwrap();

        assert_eq!(next_picker(&setup), None);
        gate.open();
        assert!(gate.wait_until_left());
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().picker, None);
    }
}

mod positive {
    use super::*;

    #[test]
    fn clear_history_closes_a_list_of_the_history_alone() {
        for (list, closes) in [(PickerKind::History, true), (PickerKind::Recent, true), (PickerKind::Places, false)] {
            let setup = listed(TREE);
            opened(&setup, PanelId::Left, list);

            setup.engine.clear_history().unwrap();

            assert_eq!(setup.engine.snapshot().unwrap().picker.is_none(), closes, "{list:?}");
            if closes {
                assert_eq!(next_picker(&setup), None);
            }
        }
    }

    #[test]
    fn a_letter_with_command_picks_for_the_other_panel() {
        let setup = listed(TREE);
        open(&setup, RIGHT, "c");
        opened(&setup, LEFT, PickerKind::Places);

        setup.engine.picker(PickerRequest::Typed { text: "H".to_owned(), target: PickTarget::OtherPanel }).unwrap();

        assert_eq!(next_picker(&setup), None);
        ready_in(&setup, RIGHT, "home");
        let shown = setup.engine.snapshot().unwrap();
        assert_eq!((shown.active, shown.picker), (LEFT, None));
        assert_eq!(folder(&shown.left), "home");
    }

    #[test]
    fn places_list_the_zones_then_the_macs_folders() {
        let setup = listed(TREE);
        connect_stick(&setup, looked(&[], None));

        let places = opened(&setup, LEFT, PickerKind::Places);

        assert_eq!(places.title, PickerKind::Places.title());
        assert_eq!(letters(&places), [Some('a'), Some('b'), Some('h'), Some('d'), Some('o'), Some('w'), Some('p')]);
        let kinds: Vec<PickerItemKind> = places.items.iter().map(|item| item.kind).collect();
        assert_eq!(kinds[..2], [PickerItemKind::Zone, PickerItemKind::Zone]);
        assert!(kinds[2..].iter().all(|kind| *kind == PickerItemKind::Place));
        let labels: Vec<&Text> = places.items.iter().map(|item| &item.label).collect();
        assert_eq!(labels[..3], [&named("Disk"), &named("Stick"), &Place::Home.text()]);
        assert_eq!(
            details(&places),
            [
                None,
                None,
                Some("~"),
                Some("~/Desktop"),
                Some("~/Documents"),
                Some("~/Downloads"),
                Some("/disk/Applications")
            ]
        );
        let current: Vec<bool> = places.items.iter().map(|item| item.current).collect();
        assert_eq!(current, [true, false, true, false, false, false, false]);
        assert!(states(&places).iter().all(|state| *state == PlaceState::Here));
    }

    #[test]
    fn the_place_shown_is_current_in_either_panel() {
        let setup = listed(TREE);
        open(&setup, RIGHT, "Documents");

        let left = opened(&setup, LEFT, PickerKind::Places);
        let right = opened(&setup, RIGHT, PickerKind::Places);

        let current = |view: &PickerView| -> Vec<Option<String>> {
            view.items.iter().filter(|item| item.current).map(|item| item.detail.clone()).collect()
        };
        assert_eq!(current(&left), [None, Some("~".to_owned())]);
        assert_eq!(current(&right), [None, Some("~/Documents".to_owned())]);
    }

    #[test]
    fn a_place_is_found_by_the_name_it_shows() {
        let tree = [Node::Folder("user1/Desktop"), Node::Folder("Applications")];
        let zones = Arc::new(
            FakeZones::new()
                .with(startup_disk(&root(), "Disk"), Arc::new(FakeFolderSource::new(&root(), &tree).unwrap())),
        );
        let config = EngineConfig { home: root().join("user1"), applications: root().join("Applications") };
        let engine = Engine::new(Registry::new().unwrap(), ports(&zones), config).unwrap();
        engine.picker(PickerRequest::Open { panel: LEFT, list: PickerKind::Places }).unwrap();
        let typed = |text: &str| {
            engine.picker(PickerRequest::Typed { text: text.to_owned(), target: PickTarget::ThisPanel }).unwrap();
            engine.snapshot().unwrap().picker.unwrap()
        };

        // The label the user sees keeps the row; the home folder's own name, shown nowhere, does not.
        assert_eq!(details(&typed("hOmE")), [Some("~")]);
        assert_eq!(details(&typed("user1")), Vec::<Option<&str>>::new());
        assert_eq!(details(&typed("desk")), [Some("~/Desktop")]);
    }

    #[test]
    fn a_zone_picked_opens_as_its_tab() {
        let setup = listed(TREE);
        let stick = connect_stick(&setup, looked(&[], None));
        setup.engine.open_zone(RIGHT, stick).unwrap();
        ready_in(&setup, RIGHT, "");
        open(&setup, RIGHT, "sub");
        let places = opened(&setup, LEFT, PickerKind::Places);
        let picked = places.items.iter().find(|item| item.label == named("Stick")).unwrap().id;

        setup.engine.picker(PickerRequest::Pick { item: picked, target: PickTarget::ThisPanel }).unwrap();

        let view = ready_in(&setup, LEFT, "sub");
        assert_eq!(view.zone, stick);
        assert_eq!(setup.engine.snapshot().unwrap().picker, None);
    }

    #[test]
    fn history_items_found_gone_turn_missing() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        open(&setup, LEFT, "b");
        back(&setup, "a");
        back(&setup, "home");
        setup.source.remove("home/a/b");

        let first = opened(&setup, LEFT, PickerKind::History);
        let looked = next_picker(&setup).unwrap();

        assert_eq!(states(&first), [PlaceState::Here; 3]);
        assert_eq!(details(&looked), details(&first));
        assert_eq!(states(&looked), [PlaceState::Missing, PlaceState::Here, PlaceState::Here]);
    }

    #[test]
    fn a_link_or_a_file_in_the_history_stays_here() {
        let setup = listed(TREE);
        let answers = [("", Err(SourceError::PermissionDenied)), ("l", Ok(false)), ("g", Err(SourceError::NotFound))];
        let stick = connect_stick(&setup, looked(&answers, None));
        through_the_stick(&setup, stick, "l", "g");

        let first = opened(&setup, LEFT, PickerKind::History);
        let looked = next_picker(&setup).unwrap();

        let expected = ["~", "Stick", "Stick/l", "~", "Stick", "Stick/g", "~"].map(Some);
        assert_eq!(details(&first), expected.iter().rev().copied().collect::<Vec<_>>());
        let gone = looked.items.iter().filter(|item| item.state == PlaceState::Missing);
        assert_eq!(gone.map(|item| item.detail.as_deref()).collect::<Vec<_>>(), [Some("Stick/g")]);
        assert_eq!(looked.items.iter().filter(|item| item.state == PlaceState::Here).count(), 6);
    }

    #[test]
    fn history_lists_forward_current_then_back() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        open(&setup, LEFT, "b");
        back(&setup, "a");

        let history = opened(&setup, LEFT, PickerKind::History);

        assert_eq!(
            (history.kind, history.panel, history.title.clone()),
            (PickerKind::History, LEFT, PickerKind::History.title())
        );
        assert_eq!(details(&history), [Some("~/a/b"), Some("~/a"), Some("~")]);
        let labels: Vec<Text> = history.items.iter().map(|item| item.label.clone()).collect();
        assert_eq!(labels, [named("b"), named("a"), named("home")]);
        let current: Vec<bool> = history.items.iter().map(|item| item.current).collect();
        assert_eq!(current, [false, true, false]);
        assert!(history.items.iter().all(|item| item.kind == PickerItemKind::Folder && item.letter.is_none()));
    }

    #[test]
    fn a_pick_is_in_the_history() {
        let setup = listed(TREE);
        let places = opened(&setup, LEFT, PickerKind::Places);

        setup
            .engine
            .picker(PickerRequest::Pick { item: item(&places, "~/Desktop"), target: PickTarget::ThisPanel })
            .unwrap();

        ready_in(&setup, LEFT, "Desktop");
        back(&setup, "home");
        let recent = opened(&setup, RIGHT, PickerKind::Recent);
        assert_eq!(details(&recent), [Some("~"), Some("~/Desktop")]);
    }

    #[test]
    fn a_pick_for_this_panel_makes_it_active() {
        let setup = listed(TREE);
        let places = opened(&setup, RIGHT, PickerKind::Places);

        setup
            .engine
            .picker(PickerRequest::Pick { item: item(&places, "~/Documents"), target: PickTarget::ThisPanel })
            .unwrap();

        assert!(matches!(
            next_event(&setup.events, |event| matches!(event, Event::ActivePanelChanged { .. })),
            Event::ActivePanelChanged { panel: RIGHT }
        ));
        assert_eq!(next_picker(&setup), None);
        ready_in(&setup, RIGHT, "Documents");
        assert_eq!(setup.engine.snapshot().unwrap().active, RIGHT);
    }

    #[test]
    fn a_places_list_follows_the_zones() {
        let setup = listed(TREE);
        opened(&setup, LEFT, PickerKind::Places);
        setup.engine.picker(PickerRequest::Typed { text: "s".to_owned(), target: PickTarget::ThisPanel }).unwrap();
        let typed = next_picker(&setup).unwrap();
        assert!(!typed.items.iter().any(|item| item.label == named("Stick")));

        setup.zones.add(stick_info(), Arc::new(looked(&[], None)));

        let followed = next_picker(&setup).unwrap();
        assert_eq!(followed.typed, "s");
        let stick = followed.items.iter().find(|item| item.label == named("Stick")).unwrap();
        assert_eq!((stick.kind, stick.letter), (PickerItemKind::Zone, Some('b')));
        assert_eq!(followed.items.len(), typed.items.len() + 1);
    }
}
