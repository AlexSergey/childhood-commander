//! The favourites as tabs and in their picker, through the engine's public API: the list loaded at the start, opened,
//! added, renamed, moved and removed; the name dialog; the tab's menu; the picker's levels, letters and edits; a
//! favourite following its folder through the app's operations, the look at its folders, a phone's open.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::history::{folder, open, ready_in, view_of};
use crate::pickers::{next_picker, opened};
use crate::support::{
    Favoured, Requesting, Setup, assert_no_event_before_the_barrier, connect_phone, engine_with_favourites,
    engine_with_navigation, next_event, phone_key, root, until_listed_again, wait_both_ready, zones_where,
};
use commander_core::{
    AgentPlace, AgentSessionId, AnswerKey, Answerer, CommandError, ConflictPair, CopyOptions, CursorMove, DeleteMode,
    Destination, EntryKind, Event, FAVOURITES_BROKEN, FAVOURITES_REMOVED, FavouriteAct, FavouriteEdit, FavouriteId,
    FavouriteItem, FavouriteKind, FavouritePlace, FavouriteTabView, Favourites, FavouritesView, FieldAnswer,
    FieldValue, FieldViewKind, FolderSource, ItemFacts, KeptFolder, Location, MenuItem, Module, Operation,
    OperationOutcome, OperationReport, PICKER_NAME, PanelId, PickTarget, PickerItemId, PickerItemKind, PickerKind,
    PickerRequest, PickerView, Place, PlaceState, Prefix, Question, QuestionView, SourceError, StoreError, Target,
    TextArg, VolumeInfo, VolumeKind, ZoneInfo, ZoneKey, ZoneKind, ZoneState, conflict_question, core_text, name_field,
};
use commander_testing::{FakeFolderSource, MemoryNavigation, Node, RecordingOperations, not_mounted};

const LEFT: PanelId = PanelId::Left;
const RIGHT: PanelId = PanelId::Right;

/// The home folder: `docs` holding `a.txt`, and `work`.
const TREE: &[Node<'_>] = &[Node::File("home/docs/a.txt", 1), Node::Folder("home/work")];

/// A volume's UUID.
const ONE: &str = "6F9619FF-8B86-D011-B42D-00C04FC964FF";

/// Another volume's UUID.
const OTHER: &str = "0E984725-C51C-4BF4-9960-E1C80E27ABA0";

/// `path` (under the root) of the startup disk, as it is kept.
fn kept(path: &str) -> KeptFolder {
    KeptFolder { zone: ZoneKey::new(root().to_string_lossy()), volume: None, path: root().join(path) }
}

fn one(path: &str) -> FavouritePlace {
    FavouritePlace::One(kept(path))
}

fn id(number: u32) -> FavouriteId {
    FavouriteId::new(number)
}

/// `Docs` (1, the home's `docs`) and `Work` (2, the home's `work`).
fn two() -> Favourites {
    let mut list = Favourites::default();
    list.add("Docs", one("home/docs"), None).unwrap();
    list.add("Work", one("home/work"), None).unwrap();
    list
}

/// An engine started over `navigation`, both panels listed in the home folder.
fn started(navigation: MemoryNavigation) -> Setup {
    let setup = engine_with_navigation(TREE, navigation);
    wait_both_ready(&setup);
    setup
}

fn started_with(list: Favourites) -> Setup {
    started(MemoryNavigation::new().with_favourites(list))
}

fn favourites(setup: &Setup) -> FavouritesView {
    setup.engine.snapshot().unwrap().favourites
}

fn names(view: &FavouritesView) -> Vec<&str> {
    view.tabs.iter().map(|tab| tab.name.as_str()).collect()
}

fn tab(number: u32, name: &str, kind: FavouriteKind, available: bool) -> FavouriteTabView {
    FavouriteTabView { id: id(number), name: name.to_owned(), kind, available }
}

/// The next `FavouritesChanged`: its view and its notice.
fn changed(setup: &Setup) -> (FavouritesView, Option<commander_core::Text>) {
    let Event::FavouritesChanged { favourites, removed } =
        next_event(&setup.events, |event| matches!(event, Event::FavouritesChanged { .. }))
    else {
        unreachable!("only favourites are awaited")
    };
    (favourites, removed)
}

/// The next question asked.
fn asked(setup: &Setup) -> QuestionView {
    let Event::QuestionAsked { question } =
        next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }))
    else {
        unreachable!("only asked questions are awaited")
    };
    *question
}

/// The text the name field shows.
fn proposal(question: &QuestionView) -> &str {
    match &question.fields[0].kind {
        FieldViewKind::Text { value, .. } => value,
        other => unreachable!("the name dialog's field is a text: {other:?}"),
    }
}

fn named(text: &str) -> Vec<FieldAnswer> {
    vec![FieldAnswer { field: name_field(), value: FieldValue::Text(text.to_owned()) }]
}

/// Turns the control on and opens a session; waits for its `AgentConnected`.
fn connect(setup: &Setup) -> AgentSessionId {
    setup.engine.set_agent_listening(true).unwrap();
    let session = setup.engine.agent_connected(AgentPlace::Sandbox).unwrap();
    next_event(&setup.events, |event| matches!(event, Event::AgentConnected { .. }));
    session
}

/// A stick whose volume says `ONE`, mounted at `/Volumes/STICK`.
fn stick() -> ZoneInfo {
    let volume = VolumeInfo {
        kind: VolumeKind::Removable,
        read_only: false,
        device: "disk4".to_owned(),
        acts: Vec::new(),
        uuid: Some(ONE.to_owned()),
    };
    ZoneInfo {
        key: ZoneKey::new("/Volumes/STICK"),
        kind: ZoneKind::Volume,
        name: "STICK".to_owned(),
        root: "/Volumes/STICK".into(),
        space: None,
        state: ZoneState::Ready,
        parts: None,
        epoch: 0,
        volume: Some(volume),
    }
}

/// `Docs` (1, `d`), `Work` (2, `w`) and the group `Projects` (3, `p`) holding `Home` (4, the home folder).
fn with_a_group() -> Favourites {
    let mut list = two();
    let group = list.group("Projects").unwrap();
    list.add("Home", one("home"), Some(group)).unwrap();
    list
}

/// The favourites picker opened for `panel`.
fn picker_of(setup: &Setup, panel: PanelId) -> PickerView {
    opened(setup, panel, PickerKind::Favourites)
}

/// The names the items show (their label's `name`).
fn item_names(view: &PickerView) -> Vec<String> {
    let name = |item: &commander_core::PickerItemView| match item.label.args().get("name") {
        Some(TextArg::Text(name)) => name.clone(),
        other => unreachable!("a favourite's label names it: {other:?}"),
    };
    view.items.iter().map(name).collect()
}

/// The id of the item named `name`.
fn item_named(view: &PickerView, name: &str) -> PickerItemId {
    let at = item_names(view).iter().position(|shown| shown == name).unwrap();
    view.items[at].id
}

fn request(setup: &Setup, request: PickerRequest) -> Result<(), CommandError> {
    setup.engine.picker(request)
}

fn typed(text: &str, target: PickTarget) -> PickerRequest {
    PickerRequest::Typed { text: text.to_owned(), target }
}

/// The home folder of the follow: `docs` holding the folder `deep`, and `work` holding its own `docs`.
const FOLLOWED: &[Node<'_>] =
    &[Node::Folder("home/docs/deep"), Node::Folder("home/work/docs"), Node::Folder("home/yonder")];

/// The name of a favourite whose folder is not there: the start's look removes it, so its event says the look ended.
const WITNESS: &str = "Gone";

/// `list` with the witness at its end.
fn witnessed(mut list: Favourites) -> Favourites {
    list.add(WITNESS, one("home/gone"), None).unwrap();
    list
}

/// `Docs` (1, the home's `docs`) and `Deep` (2, the `deep` inside it).
fn docs_and_deep() -> Favourites {
    let mut list = Favourites::default();
    list.add("Docs", one("home/docs"), None).unwrap();
    list.add("Deep", one("home/docs/deep"), None).unwrap();
    list
}

fn one_of(list: &Favourites, number: u32) -> FavouritePlace {
    list.favourite(id(number)).unwrap().place.clone()
}

/// The list as last saved.
fn last_saved(setup: &Setup) -> Favourites {
    setup.navigation.favourites_saves().pop().expect("a saved list")
}

/// The names of the top level of the list as last saved.
fn saved_names(setup: &Setup) -> Vec<String> {
    let name = |item: &FavouriteItem| match item {
        FavouriteItem::Folder(favourite) => favourite.name.clone(),
        FavouriteItem::Group { name, .. } => name.clone(),
    };
    last_saved(setup).items().iter().map(name).collect()
}

/// `core.favourites.removed` naming `names`.
fn removed_notice(names: &[&str]) -> commander_core::Text {
    let labels = names.iter().map(|name| core_text(PICKER_NAME).with("name", TextArg::Text((*name).to_owned())));
    core_text(FAVOURITES_REMOVED).with("names", TextArg::List(labels.collect()))
}

/// The next `FavouritesChanged` whose tabs are named `expected`.
fn changed_to(setup: &Setup, expected: &[&str]) -> Option<commander_core::Text> {
    let Event::FavouritesChanged { removed, .. } = next_event(
        &setup.events,
        |event| matches!(event, Event::FavouritesChanged { favourites, .. } if names(favourites) == expected),
    ) else {
        unreachable!("only favourites are awaited")
    };
    removed
}

/// An engine over `list` with `zones` beside the startup disk, returned once the start's look changed the list (its
/// view) and both panels are listed.
fn looked(list: Favourites, zones: Vec<(ZoneInfo, Arc<dyn FolderSource>)>) -> (Setup, FavouritesView) {
    let navigation = MemoryNavigation::new().with_favourites(list);
    let operations = Arc::new(RecordingOperations::new());
    let (setup, listings) =
        engine_with_favourites(Favoured { tree: FOLLOWED, navigation, operations, modules: Vec::new(), zones });
    let (view, removed) = changed(&setup);
    assert_eq!(removed, None, "no notice before the first hello");
    listings.open();
    wait_both_ready(&setup);
    (setup, view)
}

/// An engine over `navigation` whose action `request.go` runs what `build` makes, answered `Ok(report)`; both panels
/// listed, the left one's cursor on `docs`.
fn operated(navigation: MemoryNavigation, report: OperationReport, build: Build) -> Setup {
    operated_over(navigation, RecordingOperations::new().answering(Ok(report)), build)
}

/// `operated` whose runs go to `operations`.
fn operated_over(navigation: MemoryNavigation, operations: RecordingOperations, build: Build) -> Setup {
    let operations = Arc::new(operations);
    let modules: Vec<Box<dyn Module>> = vec![Box::new(Requesting::building(build))];
    let (setup, listings) =
        engine_with_favourites(Favoured { tree: FOLLOWED, navigation, operations, modules, zones: Vec::new() });
    listings.open();
    wait_both_ready(&setup);
    setup.engine.move_cursor(LEFT, CursorMove::Next).unwrap();
    setup
}

fn operated_on(list: Favourites, report: OperationReport, build: Build) -> Setup {
    operated(MemoryNavigation::new().with_favourites(list), report, build)
}

/// A conflict of an incoming folder `docs` with an existing item of `existing` kind.
fn conflict_with(existing: EntryKind) -> Question {
    let facts = |kind| ItemFacts { name: "docs".to_owned(), kind, size: None, modified: None };
    let pair =
        ConflictPair { existing: facts(existing), incoming: facts(EntryKind::Folder), prefix: Prefix::NotChecked };
    conflict_question(&pair, false)
}

/// `docs` and `deep` moved into `work`, whose run asks `conflict` and gets `answer`; the events until both panels are
/// listed again.
fn moved_answering(conflict: Question, answer: AnswerKey) -> (Setup, Option<FavouritesView>) {
    let report = if answer == AnswerKey::KeepBoth {
        kept_beside(done(&["home/docs"]), &["home/docs"])
    } else {
        done(&["home/docs"])
    };
    let operations = RecordingOperations::new().answering(Ok(report)).asking(vec![conflict]);
    let navigation = MemoryNavigation::new().with_favourites(docs_and_deep());
    let setup = operated_over(navigation, operations, move_to_other);
    open(&setup, RIGHT, "work");
    setup.engine.run_action(&Requesting::action(), LEFT).unwrap();
    setup.engine.answer_question(asked(&setup).id, answer, false, Vec::new()).unwrap();
    let followed = follow_of(&setup).map(|(view, _)| view);
    (setup, followed)
}

/// Runs `request.go` in the left panel; its outcome.
fn run(setup: &Setup) -> OperationOutcome {
    setup.engine.run_action(&Requesting::action(), LEFT).unwrap();
    let Event::OperationFinished { outcome, .. } =
        next_event(&setup.events, |event| matches!(event, Event::OperationFinished { .. }))
    else {
        unreachable!("only ends are awaited")
    };
    outcome
}

/// The `FavouritesChanged` among the events until both panels are listed again after a run (the follow comes before
/// the listings begin), with its notice.
fn follow_of(setup: &Setup) -> Option<(FavouritesView, Option<commander_core::Text>)> {
    until_listed_again(setup).into_iter().find_map(|event| match event {
        Event::FavouritesChanged { favourites, removed } => Some((favourites, removed)),
        _ => None,
    })
}

/// What an action makes of its target.
type Build = fn(&Target) -> Operation;

/// The entry under the cursor.
fn cursor_item(target: &Target) -> Vec<Location> {
    target.cursor.iter().map(|entry| entry.location.clone()).collect()
}

fn rename_to_papers(target: &Target) -> Operation {
    let to = Destination::As { folder: target.folder.clone(), name: "papers".into() };
    Operation::Move { items: cursor_item(target), to, options: CopyOptions::default() }
}

fn move_to_other(target: &Target) -> Operation {
    let to = Destination::Into(target.other_folder.clone());
    Operation::Move { items: cursor_item(target), to, options: CopyOptions::default() }
}

fn copy_to_other(target: &Target) -> Operation {
    let to = Destination::Into(target.other_folder.clone());
    Operation::Copy { items: cursor_item(target), to, options: CopyOptions::default() }
}

fn into_new_folder(target: &Target) -> Operation {
    Operation::MoveToNewFolder { items: cursor_item(target), parent: target.folder.clone(), name: "New".to_owned() }
}

fn trash(target: &Target) -> Operation {
    Operation::Delete { items: cursor_item(target), mode: DeleteMode::Trash }
}

fn delete_permanently(target: &Target) -> Operation {
    Operation::Delete { items: cursor_item(target), mode: DeleteMode::Permanent }
}

/// A path of the startup disk.
fn on_disk(path: &str) -> PathBuf {
    root().join(path)
}

/// A report whose items done are `done`.
fn done(done: &[&str]) -> OperationReport {
    OperationReport { done: done.iter().map(|path| on_disk(path)).collect(), ..OperationReport::default() }
}

/// `report` naming `paths` as kept beside the items at their destinations by a Keep both.
fn kept_beside(mut report: OperationReport, paths: &[&str]) -> OperationReport {
    for path in paths {
        report.kept_beside(&on_disk(path));
    }
    report
}

/// A stick at `/Volumes/STICK` whose volume says `uuid`, read through a source holding `nodes` (under its root).
fn stick_with(uuid: Option<&str>, nodes: &[Node<'_>]) -> (ZoneInfo, Arc<FakeFolderSource>) {
    let info = stick();
    let volume = info.volume.map(|volume| VolumeInfo { uuid: uuid.map(str::to_owned), ..volume });
    let source = FakeFolderSource::new(Path::new("/Volumes/STICK"), nodes).unwrap();
    (ZoneInfo { volume, ..stick() }, Arc::new(source))
}

/// `path` on the stick, kept with the UUID `uuid`.
fn on_stick(uuid: Option<&str>, path: &str) -> FavouritePlace {
    let path = Path::new("/Volumes/STICK").join(path);
    FavouritePlace::One(KeptFolder { zone: ZoneKey::new("/Volumes/STICK"), volume: uuid.map(str::to_owned), path })
}

/// `Photos` (1) on the stick whose volume is `ONE`.
fn photos() -> Favourites {
    let mut list = Favourites::default();
    list.add("Photos", on_stick(Some(ONE), "Photos"), None).unwrap();
    list
}

/// The languages of `hello`.
fn english() -> [String; 1] {
    ["en".to_owned()]
}

mod negative {
    use super::*;

    #[test]
    fn a_favourite_not_available_is_refused_with_its_reason() {
        let mut list = Favourites::default();
        let photos = KeptFolder {
            zone: ZoneKey::new("/Volumes/STICK"),
            volume: Some(ONE.to_owned()),
            path: "/Volumes/STICK/Photos".into(),
        };
        list.add("Photos", FavouritePlace::One(photos), None).unwrap();
        let setup = started_with(list);
        let shown = picker_of(&setup, LEFT);
        assert_eq!(shown.items[0].state, PlaceState::ZoneAbsent);
        assert_eq!(shown.items[0].detail.as_deref(), Some("/Volumes/STICK/Photos"));

        let picked = request(&setup, PickerRequest::Pick { item: shown.items[0].id, target: PickTarget::ThisPanel });
        let lettered = request(&setup, typed("p", PickTarget::ThisPanel));

        assert_eq!(picked, Err(CommandError::PlaceMissing));
        assert_eq!(lettered, Err(CommandError::PlaceMissing));
        assert_eq!(setup.engine.snapshot().unwrap().picker, Some(shown), "the picker stays open");
        assert_eq!(folder(&view_of(&setup, LEFT)), "home");
    }

    #[test]
    fn a_read_only_list_is_not_editable() {
        for refused in [StoreError::NewerVersion { found: 2 }, StoreError::Io { kind: ErrorKind::Other }] {
            let setup = started(MemoryNavigation::new().answering_favourites(refused));

            let shown = picker_of(&setup, LEFT);

            assert!(!shown.editable);
            assert_eq!(shown.items, []);
        }
        let setup = started_with(two());
        assert!(picker_of(&setup, LEFT).editable);
        assert!(!opened(&setup, LEFT, PickerKind::History).editable, "only the favourites are edited");
    }

    #[test]
    fn a_letter_after_typing_filters_the_favourites() {
        let setup = started_with(two());
        picker_of(&setup, LEFT);

        request(&setup, typed("k", PickTarget::ThisPanel)).unwrap();
        let filtered = next_picker(&setup).unwrap();
        request(&setup, typed("kw", PickTarget::ThisPanel)).unwrap();
        let none = next_picker(&setup).unwrap();

        assert_eq!(item_names(&filtered), ["Work"]);
        assert_eq!(none.items, []);
        assert_eq!(none.typed, "kw");
        assert_eq!(folder(&view_of(&setup, LEFT)), "home", "nothing was opened");
    }

    #[test]
    fn a_removed_group_shown_goes_back_to_the_top_level() {
        let setup = started_with(with_a_group());
        let top = picker_of(&setup, LEFT);
        request(&setup, PickerRequest::Enter { group: Some(item_named(&top, "Projects")) }).unwrap();
        assert_eq!(next_picker(&setup).unwrap().group.as_deref(), Some("Projects"));

        setup.engine.edit_favourites(FavouriteEdit::Remove { favourite: id(3) }).unwrap();
        let after = next_picker(&setup).unwrap();

        assert_eq!(after.group, None);
        assert_eq!(item_names(&after), ["Docs", "Work"]);
    }

    #[test]
    fn a_space_or_a_control_is_no_letter() {
        let setup = started_with(two());

        for letter in [' ', '\u{7}'] {
            let refused =
                setup.engine.edit_favourites(FavouriteEdit::SetLetter { favourite: id(1), letter: Some(letter) });
            assert_eq!(refused, Err(CommandError::FavouriteLetterInvalid), "{letter:?}");
        }
        let unknown = setup.engine.edit_favourites(FavouriteEdit::SetLetter { favourite: id(9), letter: Some(' ') });
        assert_eq!(unknown, Err(CommandError::UnknownFavourite { favourite: id(9) }));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn going_back_with_no_list_open_is_refused() {
        let setup = started_with(with_a_group());

        let back = request(&setup, PickerRequest::Enter { group: None });

        assert_eq!(back, Err(CommandError::NoPicker));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_folder_is_entered_as_no_group() {
        let setup = started_with(with_a_group());
        let top = picker_of(&setup, LEFT);

        let entered = request(&setup, PickerRequest::Enter { group: Some(item_named(&top, "Docs")) });

        assert_eq!(entered, Err(CommandError::UnknownPickerItem { item: item_named(&top, "Docs") }));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn another_volume_at_the_favourites_mount_point_is_no_reason_to_wait() {
        let mut list = Favourites::default();
        let photos = KeptFolder {
            zone: ZoneKey::new("/Volumes/STICK"),
            volume: Some(ONE.to_owned()),
            path: "/Volumes/STICK/Photos".into(),
        };
        list.add("Photos", FavouritePlace::One(photos), None).unwrap();
        let setup = started_with(list);
        let other = stick().volume.map(|volume| VolumeInfo { uuid: Some(OTHER.to_owned()), ..volume });
        let unmounted = ZoneInfo { root: "".into(), state: ZoneState::NotMounted, volume: other, ..stick() };
        setup.zones.add(unmounted, Arc::new(FakeFolderSource::new(&root(), &[]).unwrap()));
        zones_where(&setup.events, |zones| zones.len() == 2);

        let refused = setup.engine.open_favourite(LEFT, id(1), PickTarget::ThisPanel);

        assert_eq!(refused, Err(CommandError::Source(SourceError::Gone)));
    }

    #[test]
    fn a_favourites_file_not_read_is_never_written() {
        let navigation =
            MemoryNavigation::new().answering_favourites(StoreError::Io { kind: ErrorKind::PermissionDenied });
        let setup = started(navigation);

        assert_eq!(favourites(&setup), FavouritesView { tabs: Vec::new(), read_only: true });
        let refused = setup.engine.edit_favourites(FavouriteEdit::Add { panel: LEFT, both: false });
        assert_eq!(refused, Err(CommandError::FavouritesReadOnly));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
    }

    #[test]
    fn a_save_that_finds_a_newer_file_makes_the_list_read_only() {
        let navigation =
            MemoryNavigation::new().with_favourites(two()).failing_favourites(StoreError::NewerVersion { found: 2 });
        let setup = started(navigation);

        let refused = setup.engine.edit_favourites(FavouriteEdit::Remove { favourite: id(1) });

        assert_eq!(refused, Err(CommandError::FavouritesReadOnly));
        let (view, removed) = changed(&setup);
        assert!(view.read_only);
        assert_eq!(names(&view), ["Docs", "Work"], "the list as it was");
        assert_eq!(removed, None);
        let again = setup.engine.edit_favourites(FavouriteEdit::Move { favourite: id(2), group: None, index: 0 });
        assert_eq!(again, Err(CommandError::FavouritesReadOnly));
    }

    #[test]
    fn an_edit_that_cannot_be_saved_changes_nothing() {
        let navigation = MemoryNavigation::new()
            .with_favourites(two())
            .failing_favourites(StoreError::Io { kind: ErrorKind::Other });
        let setup = started(navigation);
        let before = favourites(&setup);

        let refused = setup.engine.edit_favourites(FavouriteEdit::Remove { favourite: id(1) });

        assert!(matches!(refused, Err(CommandError::FavouritesUnwritable { .. })), "{refused:?}");
        assert_eq!(favourites(&setup), before);
        assert_eq!(names(&before), ["Docs", "Work"]);
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_newer_favourites_file_refuses_every_edit() {
        let setup = started(MemoryNavigation::new().answering_favourites(StoreError::NewerVersion { found: 2 }));

        assert_eq!(favourites(&setup), FavouritesView { tabs: Vec::new(), read_only: true });
        let edits = [
            FavouriteEdit::Add { panel: LEFT, both: false },
            FavouriteEdit::Add { panel: LEFT, both: true },
            FavouriteEdit::Rename { favourite: id(1) },
            FavouriteEdit::SetLetter { favourite: id(1), letter: Some('d') },
            FavouriteEdit::Move { favourite: id(1), group: None, index: 0 },
            FavouriteEdit::NewGroup,
            FavouriteEdit::Remove { favourite: id(1) },
        ];
        for edit in edits {
            assert_eq!(setup.engine.edit_favourites(edit.clone()), Err(CommandError::FavouritesReadOnly), "{edit:?}");
        }
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
    }

    #[test]
    fn a_broken_favourites_file_is_said_once() {
        let setup = started(MemoryNavigation::new().answering_favourites(StoreError::Broken));
        let languages = ["en".to_owned()];

        setup.engine.hello(&languages).unwrap();
        let (view, removed) = changed(&setup);

        assert_eq!(view, FavouritesView::default());
        assert_eq!(removed, Some(core_text(FAVOURITES_BROKEN)));
        setup.engine.hello(&languages).unwrap();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_favourite_on_a_volume_not_mounted_stays_greyed() {
        let mut list = Favourites::default();
        let photos = KeptFolder {
            zone: ZoneKey::new("/Volumes/STICK"),
            volume: Some(ONE.to_owned()),
            path: "/Volumes/STICK/Photos".into(),
        };
        list.add("Photos", FavouritePlace::One(photos), None).unwrap();
        let setup = started_with(list);
        assert_eq!(favourites(&setup).tabs, [tab(1, "Photos", FavouriteKind::Folder, false)]);
        let gone = setup.engine.open_favourite(LEFT, id(1), PickTarget::ThisPanel);
        assert_eq!(gone, Err(CommandError::Source(SourceError::Gone)));

        let source = FakeFolderSource::new(&root(), &[]).unwrap();
        setup.zones.add(not_mounted(&stick()), Arc::new(source));
        zones_where(&setup.events, |zones| zones.len() == 2);

        assert_eq!(favourites(&setup).tabs, [tab(1, "Photos", FavouriteKind::Folder, false)]);
        let refused = setup.engine.open_favourite(LEFT, id(1), PickTarget::ThisPanel);
        assert_eq!(refused, Err(CommandError::Source(SourceError::NotMounted)));
        assert_eq!(folder(&view_of(&setup, LEFT)), "home", "nothing moved");
    }

    #[test]
    fn an_unknown_favourite_is_refused() {
        let mut list = two();
        list.group("Group").unwrap();
        let setup = started_with(list);
        let unknown = CommandError::UnknownFavourite { favourite: id(9) };

        assert_eq!(setup.engine.open_favourite(LEFT, id(9), PickTarget::ThisPanel), Err(unknown.clone()));
        let group = setup.engine.open_favourite(LEFT, id(3), PickTarget::ThisPanel);
        assert_eq!(group, Err(CommandError::UnknownFavourite { favourite: id(3) }));
        assert_eq!(setup.engine.favourite_menu(LEFT, id(9)), Err(unknown.clone()));
        let edits = [
            FavouriteEdit::Rename { favourite: id(9) },
            FavouriteEdit::SetLetter { favourite: id(9), letter: None },
            FavouriteEdit::Move { favourite: id(9), group: None, index: 0 },
            FavouriteEdit::Remove { favourite: id(9) },
        ];
        for edit in edits {
            assert_eq!(setup.engine.edit_favourites(edit.clone()), Err(unknown.clone()), "{edit:?}");
        }
        let into_a_folder = FavouriteEdit::Move { favourite: id(1), group: Some(id(2)), index: 0 };
        assert_eq!(
            setup.engine.edit_favourites(into_a_folder),
            Err(CommandError::UnknownFavourite { favourite: id(1) })
        );
        let group_in_group = FavouriteEdit::Move { favourite: id(3), group: Some(id(3)), index: 0 };
        assert_eq!(setup.engine.edit_favourites(group_in_group), Err(CommandError::GroupInGroup));
        let taken = FavouriteEdit::SetLetter { favourite: id(1), letter: Some('w') };
        assert_eq!(setup.engine.edit_favourites(taken), Err(CommandError::FavouriteLetterTaken { letter: 'w' }));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
    }

    #[test]
    fn an_agent_cannot_confirm_a_favourites_name() {
        let setup = started_with(Favourites::default());
        let session = connect(&setup);
        setup.engine.edit_favourites(FavouriteEdit::Add { panel: LEFT, both: false }).unwrap();
        let shown = asked(&setup);
        let agent = Answerer::Agent { session };

        let refused = setup.engine.answer_as(agent, shown.id, AnswerKey::Confirm, false, named("Mine"));

        assert_eq!(refused, Err(CommandError::NeedsTheUser { question: shown.id }));
        assert_eq!(setup.engine.snapshot().unwrap().question.map(|question| question.id), Some(shown.id));
        setup.engine.answer_as(agent, shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
    }

    #[test]
    fn a_cancelled_name_adds_nothing() {
        let setup = started_with(two());
        setup.engine.edit_favourites(FavouriteEdit::Add { panel: LEFT, both: false }).unwrap();
        let shown = asked(&setup);

        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();

        next_event(&setup.events, |event| matches!(event, Event::QuestionClosed { .. }));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(names(&favourites(&setup)), ["Docs", "Work"]);
        assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
    }

    #[test]
    fn a_favourite_of_another_volume_of_the_same_name_is_kept() {
        let (info, source) = stick_with(Some(OTHER), &[]);

        let (_setup, view) = looked(witnessed(photos()), vec![(info, source as _)]);

        assert_eq!(names(&view), ["Photos"], "only the witness went");
    }

    #[test]
    fn a_favourite_on_a_volume_not_mounted_is_kept() {
        let (info, source) = stick_with(Some(ONE), &[]);

        let (_setup, view) = looked(witnessed(photos()), vec![(not_mounted(&info), source as _)]);

        assert_eq!(view.tabs, [tab(1, "Photos", FavouriteKind::Folder, false)], "kept, greyed");
    }

    #[test]
    fn a_look_that_fails_keeps_the_favourite() {
        let (info, source) = stick_with(Some(ONE), &[]);
        source.disappear();

        let (_setup, view) = looked(witnessed(photos()), vec![(info, source as _)]);

        assert_eq!(names(&view), ["Photos"]);
    }

    #[test]
    fn a_favourite_whose_path_is_a_link_or_a_file_is_kept() {
        let (info, _) = stick_with(None, &[]);
        let source = FakeFolderSource::new(Path::new("/Volumes/STICK"), &[Node::File("notes.txt", 1)])
            .unwrap()
            .with_links(&["link"]);
        let mut list = Favourites::default();
        list.add("Notes", on_stick(None, "notes.txt"), None).unwrap();
        list.add("Link", on_stick(None, "link"), None).unwrap();

        let (_setup, view) = looked(witnessed(list), vec![(info, Arc::new(source) as _)]);

        assert_eq!(names(&view), ["Notes", "Link"]);
    }

    #[test]
    fn a_favourite_of_a_volume_whose_uuid_is_not_known_yet_is_not_looked_at() {
        let (unknown, source) = stick_with(None, &[]);

        let (setup, view) = looked(witnessed(photos()), vec![(unknown, Arc::clone(&source) as _)]);

        assert_eq!(names(&view), ["Photos"], "not removed on a guess");
        let (known, _) = stick_with(Some(ONE), &[]);
        setup.zones.add(known, source);
        assert_eq!(changed_to(&setup, &[]), None, "removed once its UUID came in, without a hello yet");
    }

    #[test]
    fn a_dry_run_carries_nothing() {
        let report = OperationReport { dry_run: true, land_on: Some("papers".into()), ..done(&["home/docs"]) };
        let setup = operated_on(docs_and_deep(), report, rename_to_papers);

        run(&setup);

        let events = until_listed_again(&setup);
        assert!(!events.iter().any(|event| matches!(event, Event::FavouritesChanged { .. })), "{events:?}");
        assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
    }

    #[test]
    fn a_refused_move_carries_nothing() {
        let setup = operated_on(docs_and_deep(), done(&["home/docs"]), |target| Operation::Move {
            items: vec![Location { zone: target.folder.zone, path: on_disk("home/ghost") }],
            to: Destination::Into(target.other_folder.clone()),
            options: CopyOptions::default(),
        });

        let outcome = run(&setup);

        assert!(matches!(outcome, OperationOutcome::Refused { .. }), "{outcome:?}");
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
    }

    #[test]
    fn a_copy_carries_nothing() {
        let setup = operated_on(docs_and_deep(), done(&["home/docs"]), copy_to_other);
        open(&setup, RIGHT, "work");

        run(&setup);

        let events = until_listed_again(&setup);
        assert!(!events.iter().any(|event| matches!(event, Event::FavouritesChanged { .. })), "{events:?}");
        assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
    }

    #[test]
    fn a_conflicts_rename_is_not_carried() {
        // `docs` moved into `work`, whose own `docs` the conflict's answer renamed `docs 2`: no report names it.
        let mut list = Favourites::default();
        list.add("Moved", one("home/docs"), None).unwrap();
        list.add("Existing", one("home/work/docs"), None).unwrap();
        let setup = operated_on(list, done(&["home/docs"]), move_to_other);
        open(&setup, RIGHT, "work");

        run(&setup);

        follow_of(&setup).expect("the follow");
        let saved = last_saved(&setup);
        assert_eq!(one_of(&saved, 1), one("home/work/docs"));
        assert_eq!(one_of(&saved, 2), one("home/work/docs"), "the known risk: not carried to `docs 2`");
    }

    #[test]
    fn a_keep_both_move_is_not_carried() {
        for existing in [EntryKind::Folder, EntryKind::File] {
            let (setup, followed) = moved_answering(conflict_with(existing), AnswerKey::KeepBoth);

            assert_eq!(followed, None, "{existing:?}: the moved folder is `docs 2`, which no report names");
            assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
        }
    }

    #[test]
    fn only_the_item_kept_beside_is_not_carried() {
        // `docs` landed as `docs 2` beside the `docs` already in `work`; `yonder` moved as told.
        let mut list = docs_and_deep();
        list.add("Yonder", one("home/yonder"), None).unwrap();
        let report = kept_beside(done(&["home/docs", "home/yonder"]), &["home/docs"]);
        let setup = operated_on(list, report, move_to_other);
        open(&setup, RIGHT, "work");

        run(&setup);

        follow_of(&setup).expect("the follow");
        let saved = last_saved(&setup);
        assert_eq!(one_of(&saved, 1), one("home/docs"), "not onto the `docs` that was there");
        assert_eq!(one_of(&saved, 2), one("home/docs/deep"));
        assert_eq!(one_of(&saved, 3), one("home/work/yonder"));
    }

    #[test]
    fn items_kept_beside_for_all_are_not_carried() {
        let mut list = docs_and_deep();
        list.add("Yonder", one("home/yonder"), None).unwrap();
        let report = kept_beside(done(&["home/docs", "home/yonder"]), &["home/docs", "home/yonder"]);
        let setup = operated_on(list, report, move_to_other);
        open(&setup, RIGHT, "work");

        run(&setup);

        let events = until_listed_again(&setup);
        assert!(!events.iter().any(|event| matches!(event, Event::FavouritesChanged { .. })), "{events:?}");
        assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
    }

    #[test]
    fn a_folder_kept_beside_inside_a_merged_one_is_not_carried() {
        // `docs` merged into `work/docs`; its `deep` landed as `deep 2` beside the `deep` already there.
        let report = kept_beside(done(&["home/docs"]), &["home/docs/deep"]);
        let setup = operated_on(docs_and_deep(), report, move_to_other);
        open(&setup, RIGHT, "work");

        run(&setup);

        follow_of(&setup).expect("the follow");
        let saved = last_saved(&setup);
        assert_eq!(one_of(&saved, 1), one("home/work/docs"), "the merged folder is carried");
        assert_eq!(one_of(&saved, 2), one("home/docs/deep"), "the one kept beside is not");
    }

    #[test]
    fn a_folder_kept_beside_inside_a_merge_that_did_not_finish_is_not_carried() {
        let inside = OperationReport { moved_inside: vec![on_disk("home/docs/deep")], ..OperationReport::default() };
        let setup = operated_on(docs_and_deep(), kept_beside(inside, &["home/docs/deep"]), move_to_other);
        open(&setup, RIGHT, "work");

        run(&setup);

        let events = until_listed_again(&setup);
        assert!(!events.iter().any(|event| matches!(event, Event::FavouritesChanged { .. })), "{events:?}");
        assert_eq!(setup.navigation.favourites_saves(), Vec::<Favourites>::new());
    }

    #[test]
    fn a_failed_save_of_a_follow_is_silent() {
        let navigation = MemoryNavigation::new()
            .with_favourites(docs_and_deep())
            .failing_favourites(StoreError::Io { kind: ErrorKind::Other });
        let setup = operated(navigation, done(&["home/docs"]), trash);

        let outcome = run(&setup);

        assert!(matches!(outcome, OperationOutcome::Done { .. }), "{outcome:?}");
        let events = until_listed_again(&setup);
        assert!(!events.iter().any(|event| matches!(event, Event::FavouritesChanged { .. })), "{events:?}");
        assert_eq!(names(&favourites(&setup)), ["Docs", "Deep"], "the list as it was");
    }

    #[test]
    fn a_restore_from_the_trash_does_not_bring_the_favourite_back() {
        let setup = operated_on(docs_and_deep(), done(&["home/docs"]), trash);

        run(&setup);
        follow_of(&setup).expect("the follow");

        // The fake's `docs` was never taken away: it is the folder put back from the Trash, listed again.
        assert!(view_of(&setup, LEFT).rows.entries.iter().any(|entry| entry.name == "docs"));
        assert_eq!(names(&favourites(&setup)), Vec::<&str>::new());
        assert_eq!(setup.navigation.favourites_saves().len(), 1);
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_favourite_whose_folder_is_gone_is_removed_with_a_notice() {
        let mut list = Favourites::default();
        list.add("Docs", one("home/docs"), None).unwrap();

        let (setup, view) = looked(witnessed(list), Vec::new());

        assert_eq!(names(&view), ["Docs"]);
        assert_eq!(saved_names(&setup), ["Docs"]);
        setup.engine.hello(&english()).unwrap();
        let (after_hello, removed) = changed(&setup);
        assert_eq!(names(&after_hello), ["Docs"]);
        assert_eq!(removed, Some(removed_notice(&[WITNESS])));
        setup.engine.hello(&english()).unwrap();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_delete_by_the_app_removes_the_favourite() {
        for build in [trash as Build, delete_permanently] {
            let mut list = docs_and_deep();
            list.add("Work", one("home/work"), None).unwrap();
            let setup = operated_on(list, done(&["home/docs"]), build);
            setup.engine.hello(&english()).unwrap();

            run(&setup);

            let (view, removed) = follow_of(&setup).expect("the follow");
            assert_eq!(names(&view), ["Work"], "the folder and the one inside it");
            assert_eq!(removed, Some(removed_notice(&["Docs", "Deep"])));
            assert_eq!(saved_names(&setup), ["Work"]);
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_folder_moved_inside_a_merge_that_did_not_finish_is_carried() {
        // `docs` merged into `work/docs`, one file of it skipped: `docs` stays, its `deep` went.
        let inside = OperationReport { moved_inside: vec![on_disk("home/docs/deep")], ..OperationReport::default() };
        let setup = operated_on(docs_and_deep(), inside, move_to_other);
        open(&setup, RIGHT, "work");

        run(&setup);

        follow_of(&setup).expect("the follow");
        let saved = last_saved(&setup);
        assert_eq!(one_of(&saved, 1), one("home/docs"), "it is still there");
        assert_eq!(one_of(&saved, 2), one("home/work/docs/deep"));
    }

    #[test]
    fn quitting_during_a_move_carries_what_it_moved_already() {
        let navigation = MemoryNavigation::new().with_favourites(docs_and_deep());
        let (held, gate) = RecordingOperations::new().cancelled_with(done(&["home/docs"])).held();
        let setup = operated_over(navigation, held, move_to_other);
        open(&setup, RIGHT, "work");
        setup.engine.run_action(&Requesting::action(), LEFT).unwrap();
        assert!(gate.wait_until_reached());

        setup.engine.shutdown();

        let saved = last_saved(&setup);
        assert_eq!(one_of(&saved, 1), one("home/work/docs"));
        assert_eq!(one_of(&saved, 2), one("home/work/docs/deep"));
        let told = |event: &Event| matches!(event, Event::FavouritesChanged { .. } | Event::OperationFinished { .. });
        assert!(!setup.events.try_iter().any(|event| told(&event)), "no one is told after the shutdown");
    }

    #[test]
    fn the_favourites_picker_lists_the_top_level_with_letters() {
        let setup = started_with(with_a_group());

        let shown = picker_of(&setup, LEFT);

        assert_eq!(shown.title, PickerKind::Favourites.title());
        assert_eq!((shown.group.as_deref(), shown.typed.as_str(), shown.editable), (None, "", true));
        assert_eq!(item_names(&shown), ["Docs", "Work", "Projects"]);
        let kinds: Vec<PickerItemKind> = shown.items.iter().map(|item| item.kind).collect();
        assert_eq!(kinds, [PickerItemKind::Folder, PickerItemKind::Folder, PickerItemKind::Group]);
        let letters: Vec<Option<char>> = shown.items.iter().map(|item| item.letter).collect();
        assert_eq!(letters, [Some('d'), Some('w'), Some('p')]);
        let details: Vec<Option<&str>> = shown.items.iter().map(|item| item.detail.as_deref()).collect();
        assert_eq!(details, [Some("~/docs"), Some("~/work"), None]);
        let favourites: Vec<Option<FavouriteId>> = shown.items.iter().map(|item| item.favourite).collect();
        assert_eq!(favourites, [Some(id(1)), Some(id(2)), Some(id(3))]);
        assert!(shown.items.iter().all(|item| item.state == PlaceState::Here && !item.current));
        assert_eq!(shown.items[0].label, core_text(PICKER_NAME).with("name", TextArg::Text("Docs".to_owned())));
    }

    #[test]
    fn a_letter_opens_its_favourite() {
        let setup = started_with(two());
        picker_of(&setup, RIGHT);

        request(&setup, typed("W", PickTarget::ThisPanel)).unwrap();

        assert_eq!(next_picker(&setup), None);
        ready_in(&setup, RIGHT, "work");
        assert_eq!(setup.engine.snapshot().unwrap().active, RIGHT);
        assert_eq!(folder(&view_of(&setup, LEFT)), "home");
    }

    #[test]
    fn a_letter_with_command_opens_it_in_the_other_panel() {
        let setup = started_with(two());
        picker_of(&setup, LEFT);

        request(&setup, typed("d", PickTarget::OtherPanel)).unwrap();

        ready_in(&setup, RIGHT, "docs");
        assert_eq!(folder(&view_of(&setup, LEFT)), "home");
        assert_eq!(setup.engine.snapshot().unwrap().picker, None);
    }

    #[test]
    fn picking_a_group_enters_it() {
        let setup = started_with(with_a_group());
        let top = picker_of(&setup, LEFT);

        request(&setup, PickerRequest::Pick { item: item_named(&top, "Projects"), target: PickTarget::ThisPanel })
            .unwrap();
        let group = next_picker(&setup).unwrap();

        assert_eq!(group.group.as_deref(), Some("Projects"));
        assert_eq!(group.group_favourite, Some(id(3)));
        let titled =
            core_text(commander_core::PICKER_FAVOURITES_GROUP).with("group", TextArg::Text("Projects".to_owned()));
        assert_eq!(group.title, titled, "the title names the group entered");
        assert_eq!(item_names(&group), ["Home"]);
        assert_eq!(group.items[0].favourite, Some(id(4)));
        assert!(group.items[0].current, "the panel shows its folder, inside a group too");
        request(&setup, typed("h", PickTarget::OtherPanel)).unwrap();
        ready_in(&setup, RIGHT, "home");
        assert_eq!(setup.engine.snapshot().unwrap().picker, None);
    }

    #[test]
    fn back_from_a_group_is_the_top_level() {
        let setup = started_with(with_a_group());
        picker_of(&setup, LEFT);
        request(&setup, typed("p", PickTarget::ThisPanel)).unwrap();
        assert_eq!(next_picker(&setup).unwrap().group.as_deref(), Some("Projects"), "its letter enters it");

        request(&setup, PickerRequest::Enter { group: None }).unwrap();
        let back = next_picker(&setup).unwrap();

        assert_eq!((back.group.as_deref(), back.group_favourite), (None, None));
        assert_eq!(item_names(&back), ["Docs", "Work", "Projects"]);
    }

    #[test]
    fn the_picker_follows_an_edit() {
        let setup = started_with(with_a_group());
        let before = picker_of(&setup, LEFT);

        setup.engine.edit_favourites(FavouriteEdit::Move { favourite: id(2), group: None, index: 0 }).unwrap();
        let moved = next_picker(&setup).unwrap();
        setup.engine.edit_favourites(FavouriteEdit::Remove { favourite: id(1) }).unwrap();
        let removed = next_picker(&setup).unwrap();

        assert_eq!(item_names(&moved), ["Work", "Docs", "Projects"]);
        assert_eq!(moved.items[0].id, before.items[1].id, "an item keeps its id");
        assert_eq!(item_names(&removed), ["Work", "Projects"]);
        assert_eq!(setup.engine.snapshot().unwrap().picker, Some(removed));
    }

    #[test]
    fn a_both_panels_item_details_both_folders() {
        let mut list = Favourites::default();
        list.add("Pair", FavouritePlace::Both { left: kept("home/docs"), right: kept("home/work") }, None).unwrap();
        let setup = started_with(list);

        let shown = picker_of(&setup, RIGHT);

        assert_eq!(shown.items[0].kind, PickerItemKind::Both);
        assert_eq!(shown.items[0].detail.as_deref(), Some("~/docs · ~/work"));
        request(&setup, PickerRequest::Pick { item: shown.items[0].id, target: PickTarget::ThisPanel }).unwrap();
        until_listed_again(&setup);
        assert_eq!(folder(&view_of(&setup, LEFT)), "docs");
        assert_eq!(folder(&view_of(&setup, RIGHT)), "work");
    }

    #[test]
    fn plus_asks_the_name_with_the_folders_name() {
        let setup = started_with(Favourites::default());

        setup.engine.edit_favourites(FavouriteEdit::Add { panel: LEFT, both: false }).unwrap();
        let shown = asked(&setup);

        assert_eq!(shown.title.key().as_str(), "core.question.favourite.add.title");
        assert_eq!(proposal(&shown), "home");
        setup.engine.answer_question(shown.id, AnswerKey::Confirm, false, named("  My\nhome ")).unwrap();
        let (view, removed) = changed(&setup);
        assert_eq!(view.tabs, [tab(1, "My home", FavouriteKind::Folder, true)]);
        assert_eq!(removed, None);
        let saved = setup.navigation.favourites_saves();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].favourite(id(1)).map(|favourite| favourite.place.clone()), Some(one("home")));

        setup.engine.open_place(RIGHT, Place::Root).unwrap();
        ready_in(&setup, RIGHT, "");
        setup.engine.edit_favourites(FavouriteEdit::Add { panel: RIGHT, both: false }).unwrap();
        assert_eq!(proposal(&asked(&setup)), "Disk", "the zone's name at its root");
    }

    #[test]
    fn a_both_panels_favourite_sets_both() {
        let mut list = Favourites::default();
        list.add("Pair", FavouritePlace::Both { left: kept("home/docs"), right: kept("home/work") }, None).unwrap();
        let setup = started_with(list);
        assert_eq!(favourites(&setup).tabs, [tab(1, "Pair", FavouriteKind::Both, true)]);

        setup.engine.open_favourite(RIGHT, id(1), PickTarget::OtherPanel).unwrap();

        until_listed_again(&setup);
        assert_eq!(folder(&view_of(&setup, LEFT)), "docs");
        assert_eq!(folder(&view_of(&setup, RIGHT)), "work");
    }

    #[test]
    fn a_favourite_opens_in_the_panel_clicked() {
        let setup = started_with(two());

        setup.engine.open_favourite(RIGHT, id(2), PickTarget::ThisPanel).unwrap();

        ready_in(&setup, RIGHT, "work");
        assert_eq!(folder(&view_of(&setup, LEFT)), "home");
        setup.engine.go_back(RIGHT).unwrap();
        ready_in(&setup, RIGHT, "home");
    }

    #[test]
    fn open_in_other_opens_in_the_other_panel() {
        let setup = started_with(two());
        let menu = setup.engine.favourite_menu(LEFT, id(1)).unwrap();
        let Some(MenuItem::Favourite { act, panel, favourite, .. }) = menu.first().cloned() else {
            unreachable!("a folder's menu begins with Open in the other panel: {menu:?}")
        };
        assert_eq!((act, panel, favourite), (FavouriteAct::OpenInOther, LEFT, id(1)));

        setup.engine.open_favourite(panel, favourite, PickTarget::OtherPanel).unwrap();

        ready_in(&setup, RIGHT, "docs");
        assert_eq!(folder(&view_of(&setup, LEFT)), "home");
    }

    #[test]
    fn the_panel_marks_its_favourite() {
        let mut list = two();
        list.add("Home", one("home"), None).unwrap();
        let setup = started_with(list);
        let shown = setup.engine.snapshot().unwrap();
        assert_eq!((shown.left.favourite, shown.right.favourite), (Some(id(3)), Some(id(3))));

        let opened = open(&setup, LEFT, "docs");

        assert_eq!(opened.favourite, Some(id(1)));
        assert_eq!(view_of(&setup, RIGHT).favourite, Some(id(3)));
    }

    #[test]
    fn rename_asks_the_current_name_and_saves() {
        let setup = started_with(two());

        setup.engine.edit_favourites(FavouriteEdit::Rename { favourite: id(2) }).unwrap();
        let shown = asked(&setup);

        assert_eq!(shown.title.key().as_str(), "core.question.favourite.rename.title");
        assert_eq!(proposal(&shown), "Work");
        setup.engine.answer_question(shown.id, AnswerKey::Confirm, false, named("Office")).unwrap();
        assert_eq!(names(&changed(&setup).0), ["Docs", "Office"]);
        assert_eq!(setup.navigation.favourites_saves().last().and_then(|list| list.name_of(id(2))), Some("Office"));
    }

    #[test]
    fn a_drag_moves_the_tab() {
        let setup = started_with(two());

        setup.engine.edit_favourites(FavouriteEdit::Move { favourite: id(2), group: None, index: 0 }).unwrap();

        assert_eq!(names(&changed(&setup).0), ["Work", "Docs"]);
        assert_eq!(names(&favourites(&setup)), ["Work", "Docs"]);
        assert_eq!(setup.navigation.favourites_saves().len(), 1);
    }

    #[test]
    fn remove_asks_nothing() {
        let setup = started_with(two());

        setup.engine.edit_favourites(FavouriteEdit::Remove { favourite: id(1) }).unwrap();

        let (view, removed) = changed(&setup);
        assert_eq!(view.tabs, [tab(2, "Work", FavouriteKind::Folder, true)]);
        assert_eq!(removed, None);
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
        assert_eq!(setup.navigation.favourites_saves().len(), 1);
    }

    #[test]
    fn a_groups_menu_lists_its_folders() {
        let mut list = Favourites::default();
        let group = list.group("Projects").unwrap();
        list.add("Docs", one("home/docs"), Some(group)).unwrap();
        list.add("Work", one("home/work"), Some(group)).unwrap();
        let setup = started_with(list);
        assert_eq!(favourites(&setup).tabs, [tab(1, "Projects", FavouriteKind::Group, true)]);

        let menu = setup.engine.favourite_menu(RIGHT, group).unwrap();

        let item = |act, favourite: u32, title| MenuItem::Favourite {
            act,
            panel: RIGHT,
            favourite: id(favourite),
            title,
            enabled: true,
        };
        let picked = |name: &str| core_text(PICKER_NAME).with("name", TextArg::Text(name.to_owned()));
        assert_eq!(
            menu,
            [
                item(FavouriteAct::Open, 2, picked("Docs")),
                item(FavouriteAct::Open, 3, picked("Work")),
                MenuItem::Separator,
                item(FavouriteAct::Rename, 1, core_text(commander_core::MENU_FAVOURITE_RENAME)),
                item(FavouriteAct::Remove, 1, core_text(commander_core::MENU_FAVOURITE_REMOVE)),
            ]
        );
        setup.engine.open_favourite(RIGHT, id(3), PickTarget::ThisPanel).unwrap();
        ready_in(&setup, RIGHT, "work");
    }

    #[test]
    fn a_rename_by_the_app_carries_the_favourite() {
        let report = OperationReport { land_on: Some("papers".into()), ..OperationReport::default() };
        let setup = operated_on(docs_and_deep(), report, rename_to_papers);

        let outcome = run(&setup);

        assert!(matches!(outcome, OperationOutcome::Done { .. }), "{outcome:?}");
        let (view, removed) = follow_of(&setup).expect("the follow");
        assert_eq!(names(&view), ["Docs", "Deep"]);
        assert_eq!(removed, None);
        let saved = last_saved(&setup);
        assert_eq!(one_of(&saved, 1), one("home/papers"));
        assert_eq!(one_of(&saved, 2), one("home/papers/deep"));
    }

    #[test]
    fn a_move_by_the_app_carries_the_favourites_below() {
        let setup = operated_on(docs_and_deep(), done(&["home/docs"]), move_to_other);
        open(&setup, RIGHT, "work");

        run(&setup);

        follow_of(&setup).expect("the follow");
        let saved = last_saved(&setup);
        assert_eq!(one_of(&saved, 1), one("home/work/docs"));
        assert_eq!(one_of(&saved, 2), one("home/work/docs/deep"));
    }

    #[test]
    fn a_move_whose_conflict_renamed_the_existing_is_carried() {
        let (setup, followed) = moved_answering(conflict_with(EntryKind::Folder), AnswerKey::RenameExisting);

        assert!(followed.is_some());
        assert_eq!(one_of(&last_saved(&setup), 1), one("home/work/docs"), "the moved folder took the name");
    }

    #[test]
    fn a_move_to_a_typed_destination_carries_it() {
        let report = OperationReport { written_to: Some(on_disk("home/work")), ..done(&["home/docs"]) };
        let setup = operated_on(docs_and_deep(), report, move_to_other);

        run(&setup);

        follow_of(&setup).expect("the follow");
        let saved = last_saved(&setup);
        assert_eq!(one_of(&saved, 1), one("home/work/docs"), "where it went, not the panel's folder");
        assert_eq!(one_of(&saved, 2), one("home/work/docs/deep"));
    }

    #[test]
    fn a_move_into_a_new_folder_carries_it() {
        let report = OperationReport { land_on: Some("Bundle".into()), ..done(&["home/docs"]) };
        let setup = operated_on(docs_and_deep(), report, into_new_folder);

        run(&setup);

        follow_of(&setup).expect("the follow");
        let saved = last_saved(&setup);
        assert_eq!(one_of(&saved, 1), one("home/Bundle/docs"));
        assert_eq!(one_of(&saved, 2), one("home/Bundle/docs/deep"));
    }

    #[test]
    fn a_both_panels_favourite_follows_each_half() {
        let mut list = Favourites::default();
        list.add("Pair", FavouritePlace::Both { left: kept("home/docs"), right: kept("home/work") }, None).unwrap();
        // The report names both folders moved into `elsewhere`.
        let report = OperationReport { written_to: Some(on_disk("elsewhere")), ..done(&["home/docs", "home/work"]) };
        let setup = operated_on(list, report, move_to_other);

        run(&setup);

        follow_of(&setup).expect("the follow");
        let moved = FavouritePlace::Both { left: kept("elsewhere/docs"), right: kept("elsewhere/work") };
        assert_eq!(one_of(&last_saved(&setup), 1), moved);
    }

    #[test]
    fn a_zone_that_comes_is_looked_at() {
        let navigation = MemoryNavigation::new().with_favourites(photos());
        let setup = operated(navigation, OperationReport::default(), trash);
        setup.engine.hello(&english()).unwrap();
        let (info, source) = stick_with(Some(ONE), &[Node::Folder("Videos")]);

        setup.zones.add(info, source);

        assert_eq!(changed_to(&setup, &[]), Some(removed_notice(&["Photos"])));
        assert_eq!(saved_names(&setup), Vec::<String>::new());
    }

    #[test]
    fn a_phones_favourite_goes_when_its_open_finds_nothing() {
        let on_phone =
            |path: &str| FavouritePlace::One(KeptFolder { zone: phone_key(), volume: None, path: root().join(path) });
        let mut list = Favourites::default();
        list.add("Lost", on_phone("home/lost"), None).unwrap();
        list.add("Below", on_phone("home/lost/below"), None).unwrap();
        list.add("Here", on_phone("home/docs"), None).unwrap();
        let setup = operated(MemoryNavigation::new().with_favourites(list), OperationReport::default(), trash);
        setup.engine.hello(&english()).unwrap();
        connect_phone(&setup, FOLLOWED);

        setup.engine.open_favourite(LEFT, id(1), PickTarget::ThisPanel).unwrap();

        assert_eq!(changed_to(&setup, &["Here"]), Some(removed_notice(&["Lost", "Below"])));
        assert_eq!(saved_names(&setup), ["Here"]);
    }
}
