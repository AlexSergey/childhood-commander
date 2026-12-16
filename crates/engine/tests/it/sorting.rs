//! The sort of each panel through the engine's public API: asked by a key, run on a worker, kept by every listing.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_denying, engine_on, engine_running, engine_with_settings,
    engine_with_source, events_until, next_event, root, store_with_commands, until_listed_again, wait_both_ready,
    zones_where,
};
use commander_core::{
    AnswerKey, ByteSize, CommandError, CursorMove, EntryId, Event, FOLDERS_FIRST_SETTING, FolderArg, KeyCommand,
    LEFT_SORT_SETTING, ListingState, MenuItem, Output, PANEL_COUNTED, PANEL_SUMMARY_AT_LEAST, PanelId, PanelView,
    RIGHT_SORT_SETTING, SelectRequest, SettingValue, SizeScope, SizeView, Sort, SortDirection, SortKey, SourceError,
    StoreError, StoredSettings, Text, UserCommand, UserCommandId, ZoneInfo, ZoneKey, ZoneKind, ZoneState, core_text,
};
use commander_testing::{FakeFolderSource, FakePrograms, Gate, MemorySelectionList, MemorySettingsStore, Node};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    /// By name: `a.txt`, `b.md`, `c.txt`; by size, the largest first: `b.md`, `a.txt`, `c.txt`.
    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/a.txt", 2),
        Node::File("home/b.md", 3),
        Node::File("home/c.txt", 1),
        Node::File("home/docs/x.txt", 1),
        Node::File("home/docs/y.txt", 2),
    ];

    pub(crate) const BY_NAME: [&str; 5] = ["..", "docs", "a.txt", "b.md", "c.txt"];
    pub(crate) const LARGEST_FIRST: [&str; 5] = ["..", "docs", "b.md", "a.txt", "c.txt"];
    pub(crate) const SMALLEST_FIRST: [&str; 5] = ["..", "docs", "c.txt", "a.txt", "b.md"];
    pub(crate) const BY_EXTENSION: [&str; 5] = ["..", "docs", "b.md", "a.txt", "c.txt"];

    pub(crate) const MIXED: [&str; 5] = ["..", "a.txt", "b.md", "c.txt", "docs"];

    pub(crate) const SIZE_DOWN: Sort = Sort { key: SortKey::Size, direction: SortDirection::Descending };
    pub(crate) const SIZE_UP: Sort = Sort { key: SortKey::Size, direction: SortDirection::Ascending };
    pub(crate) const EXTENSION_UP: Sort = Sort { key: SortKey::Extension, direction: SortDirection::Ascending };

    /// An engine on `TREE`, both panels listed.
    pub(crate) fn listed() -> Setup {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        setup
    }

    /// `listed` over the given settings store.
    pub(crate) fn listed_with(store: MemorySettingsStore) -> Setup {
        let setup = engine_with_settings(TREE, Vec::new(), store);
        wait_both_ready(&setup);
        setup
    }

    /// The rows of `sized_slowly` before a folder is sized, once all but `slow` are, and once all are.
    pub(crate) const NOT_SIZED: [&str; 5] = ["..", "alpha", "beta", "slow", "a.txt"];
    pub(crate) const PARTLY_SIZED: [&str; 5] = ["..", "beta", "alpha", "slow", "a.txt"];
    pub(crate) const ALL_SIZED: [&str; 5] = ["..", "slow", "beta", "alpha", "a.txt"];

    /// `alpha` (1), `beta` (5) and `slow` (9), whose listing waits on the gate, and `a.txt`; the left panel by size,
    /// the largest first, its cursor on `slow`.
    pub(crate) fn sized_slowly() -> (Setup, Arc<Gate>) {
        sized_slowly_denying(&[])
    }

    /// `sized_slowly` where listing the given folders is denied; `slow`, once its gate is open.
    pub(crate) fn sized_slowly_denying(denied: &[&str]) -> (Setup, Arc<Gate>) {
        let tree = [
            Node::File("home/a.txt", 2),
            Node::File("home/alpha/x", 1),
            Node::File("home/beta/x", 5),
            Node::File("home/slow/x", 9),
        ];
        let (source, gate) = FakeFolderSource::new(&root(), &tree).unwrap().with_denied(denied).with_held("home/slow");
        let setup = engine_with_source(source);
        wait_both_ready(&setup);
        assert_eq!(names(&sorted(&setup, PanelId::Left, SortKey::Size, SIZE_DOWN)), NOT_SIZED);
        let slow = entry(&setup, PanelId::Left, "slow");
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry: slow }).unwrap();
        next_view(&setup, PanelId::Left, |view| view.cursor.is_some_and(|at| at.entry == slow));
        (setup, gate)
    }

    /// Opens `slow` and waits for the panel shown loading.
    pub(crate) fn open_slow(setup: &Setup) {
        setup.engine.open_entry(PanelId::Left, entry(setup, PanelId::Left, "slow")).unwrap();
        next_view(setup, PanelId::Left, |view| view.listing == ListingState::Loading);
    }

    /// The panel an open that is denied leaves: published once, before the reason, its cursor still on `slow`; and
    /// nothing after it, once every worker is joined.
    pub(crate) fn left_by_a_denied_open(setup: &Setup) -> PanelView {
        let seen = seen_until(setup, |event| matches!(event, Event::OpenFailed { .. }));
        let view = view_of(setup, PanelId::Left);
        let reason = Text::new(SourceError::PermissionDenied.text());
        assert_eq!(
            seen,
            [
                Event::PanelChanged { panel: PanelId::Left, view: view.clone() },
                Event::OpenFailed { panel: PanelId::Left, reason },
            ]
        );
        assert_eq!((view.listing, view.sort), (ListingState::Ready, SIZE_DOWN));
        assert_eq!(view.cursor.map(|at| at.entry), Some(entry(setup, PanelId::Left, "slow")));
        setup.engine.shutdown();
        assert_no_event_before_the_barrier(setup);
        view
    }

    pub(crate) fn size_of(view: &PanelView, name: &str) -> SizeView {
        view.rows.entries.iter().find(|entry| entry.name == name).unwrap().size
    }

    pub(crate) fn counted(bytes: u64) -> SizeView {
        SizeView::Counted { bytes: ByteSize::new(bytes), partial: false }
    }

    pub(crate) fn text(value: &str) -> SettingValue {
        SettingValue::Text(value.to_owned())
    }

    /// The saved value of `key`, one per save.
    pub(crate) fn saved(setup: &Setup, key: &str) -> Vec<Option<SettingValue>> {
        setup.store.saved().iter().map(|saved| saved.values.get(key).cloned()).collect()
    }

    /// The events up to the first that `last` accepts, the menu bar's left out.
    pub(crate) fn seen_until(setup: &Setup, last: impl Fn(&Event) -> bool) -> Vec<Event> {
        let mut seen = events_until(&setup.events, last);
        seen.retain(|event| !matches!(event, Event::MenuChanged { .. }));
        seen
    }

    pub(crate) fn names(view: &PanelView) -> Vec<&str> {
        view.rows.entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    pub(crate) fn selected_names(view: &PanelView) -> Vec<&str> {
        view.rows.entries.iter().filter(|entry| entry.selected).map(|entry| entry.name.as_str()).collect()
    }

    pub(crate) fn view_of(setup: &Setup, panel: PanelId) -> PanelView {
        let shown = setup.engine.snapshot().unwrap();
        if panel == PanelId::Left { shown.left } else { shown.right }
    }

    pub(crate) fn entry(setup: &Setup, panel: PanelId, name: &str) -> EntryId {
        view_of(setup, panel).rows.entries.iter().find(|entry| entry.name == name).unwrap().id
    }

    /// The next view of `panel` that `wanted` accepts.
    pub(crate) fn next_view(setup: &Setup, panel: PanelId, wanted: impl Fn(&PanelView) -> bool) -> PanelView {
        let event = next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: changed, view } if *changed == panel && wanted(view)),
        );
        let Event::PanelChanged { view, .. } = event else { unreachable!("only panels are awaited") };
        view
    }

    /// Presses `key` on `panel` and waits for the panel sorted by `sort`.
    pub(crate) fn sorted(setup: &Setup, panel: PanelId, key: SortKey, sort: Sort) -> PanelView {
        setup.engine.sort_by(panel, key).unwrap();
        next_view(setup, panel, |view| view.sort == sort)
    }

    /// Opens the folder `name` listed in `panel` and waits for its listing.
    pub(crate) fn opened(setup: &Setup, panel: PanelId, name: &str) -> PanelView {
        setup.engine.open_entry(panel, entry(setup, panel, name)).unwrap();
        next_view(setup, panel, |view| {
            view.listing == ListingState::Ready && view.folder.segments.last().is_some_and(|last| last == name)
        })
    }
}

mod negative {
    use super::*;

    #[test]
    fn after_shutdown_nothing_is_sorted() {
        let setup = listed();
        let before = view_of(&setup, PanelId::Left);
        setup.engine.shutdown();
        assert_eq!(setup.engine.sort_by(PanelId::Left, SortKey::Size), Ok(()));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(view_of(&setup, PanelId::Left), before);
    }

    #[test]
    fn sorting_one_panel_leaves_the_other() {
        let setup = listed();
        let before = view_of(&setup, PanelId::Right);
        setup.engine.sort_by(PanelId::Left, SortKey::Size).unwrap();
        let seen = events_until(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.sort == SIZE_DOWN),
        );
        assert!(!seen.iter().any(|event| matches!(event, Event::PanelChanged { panel: PanelId::Right, .. })));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(view_of(&setup, PanelId::Right), before);
    }

    #[test]
    fn a_failed_open_keeps_the_rows_sorted() {
        let setup = engine_denying(TREE, &["home/docs"]);
        wait_both_ready(&setup);
        let before = sorted(&setup, PanelId::Left, SortKey::Size, SIZE_DOWN);
        setup.engine.open_entry(PanelId::Left, entry(&setup, PanelId::Left, "docs")).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::OpenFailed { panel: PanelId::Left, .. }));

        let after = view_of(&setup, PanelId::Left);
        assert_eq!(names(&after), LARGEST_FIRST);
        assert_eq!(after, before);
    }

    #[test]
    fn after_shutdown_folders_first_is_not_turned_over() {
        let setup = listed();
        setup.engine.shutdown();
        assert_eq!(setup.engine.toggle_folders_first(), Ok(()));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn a_read_only_file_still_sorts_and_saves_nothing() {
        let setup = listed_with(MemorySettingsStore::failing_load(StoreError::NewerVersion { found: 9 }));
        setup.engine.sort_by(PanelId::Left, SortKey::Size).unwrap();
        let seen = seen_until(&setup, |event| matches!(event, Event::PanelChanged { .. }));
        assert_eq!(seen.len(), 1);
        assert_eq!(names(&view_of(&setup, PanelId::Left)), LARGEST_FIRST);
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn a_failed_save_still_sorts() {
        let setup = listed_with(MemorySettingsStore::failing_save(StoreError::Io { kind: ErrorKind::StorageFull }));
        setup.engine.sort_by(PanelId::Left, SortKey::Size).unwrap();
        let seen = seen_until(&setup, |event| matches!(event, Event::PanelChanged { .. }));
        assert_eq!(seen.len(), 1);
        assert_eq!(names(&view_of(&setup, PanelId::Left)), LARGEST_FIRST);
    }

    #[test]
    fn two_quick_presses_save_the_last_order() {
        let setup = listed();
        setup.engine.sort_by(PanelId::Left, SortKey::Size).unwrap();
        setup.engine.sort_by(PanelId::Left, SortKey::Size).unwrap();
        assert_eq!(saved(&setup, LEFT_SORT_SETTING).last(), Some(&Some(text("size-ascending"))));
        let view = next_view(&setup, PanelId::Left, |view| view.sort == SIZE_UP);
        assert_eq!(names(&view), SMALLEST_FIRST);
    }

    #[test]
    fn turning_folders_first_over_is_refused_on_a_read_only_file() {
        let setup = listed_with(MemorySettingsStore::failing_load(StoreError::NewerVersion { found: 9 }));
        assert_eq!(setup.engine.toggle_folders_first(), Err(CommandError::SettingsReadOnly));
        assert_no_event_before_the_barrier(&setup);
        for panel in [PanelId::Left, PanelId::Right] {
            assert_eq!(names(&view_of(&setup, panel)), BY_NAME);
        }
    }

    #[test]
    fn a_failed_open_during_a_sizing_orders_the_folders_already_sized() {
        let (setup, gate) = sized_slowly_denying(&["home/slow"]);
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        assert!(gate.wait_until_reached());
        open_slow(&setup);

        gate.open();
        let kept = left_by_a_denied_open(&setup);
        assert_eq!(names(&kept), PARTLY_SIZED);
        assert_eq!(["beta", "alpha"].map(|name| size_of(&kept, name)), [counted(5), counted(1)]);
        assert_eq!(size_of(&kept, "slow"), SizeView::Unknown);
    }

    #[test]
    fn an_open_that_fails_after_another_was_cancelled_orders_the_folders_already_sized() {
        let (setup, gate) = sized_slowly_denying(&["home/alpha"]);
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        assert!(gate.wait_until_reached());
        open_slow(&setup);

        setup.engine.open_entry(PanelId::Left, entry(&setup, PanelId::Left, "alpha")).unwrap();
        next_view(&setup, PanelId::Left, |view| view.listing == ListingState::Loading);
        assert_eq!(names(&left_by_a_denied_open(&setup)), PARTLY_SIZED);
    }

    #[test]
    fn a_failed_open_during_a_count_orders_the_folders_and_brings_the_summary_back() {
        let (setup, gate) = sized_slowly_denying(&["home/slow"]);
        setup.engine.select(PanelId::Left, SelectRequest::All).unwrap();
        setup.engine.count_entries(PanelId::Left).unwrap();
        assert!(gate.wait_until_reached());
        open_slow(&setup);

        gate.open();
        let kept = left_by_a_denied_open(&setup);
        assert_eq!(names(&kept), PARTLY_SIZED);
        assert_eq!(kept.status.key().as_str(), core_text(PANEL_SUMMARY_AT_LEAST).key().as_str());
    }

    #[test]
    fn rows_stay_while_a_folder_is_sized() {
        let (setup, gate) = sized_slowly();
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        let started = next_view(&setup, PanelId::Left, |_| true);
        assert_eq!((names(&started), size_of(&started, "slow")), (NOT_SIZED.to_vec(), SizeView::Counting));

        // The folders before `slow` are sized once the walk has come to it.
        assert!(gate.wait_until_reached());
        let halfway = view_of(&setup, PanelId::Left);
        assert_eq!(["alpha", "beta"].map(|name| size_of(&halfway, name)), [counted(1), counted(5)]);
        assert_eq!((names(&halfway), size_of(&halfway, "slow")), (NOT_SIZED.to_vec(), SizeView::Counting));
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_key_sorts_the_panel_and_the_same_key_reverses_it() {
        let setup = listed();
        assert_eq!(names(&view_of(&setup, PanelId::Left)), BY_NAME);
        assert_eq!(names(&sorted(&setup, PanelId::Left, SortKey::Size, SIZE_DOWN)), LARGEST_FIRST);
        assert_eq!(names(&sorted(&setup, PanelId::Left, SortKey::Size, SIZE_UP)), SMALLEST_FIRST);
        assert_eq!(names(&sorted(&setup, PanelId::Left, SortKey::Name, Sort::default())), BY_NAME);
    }

    #[test]
    fn another_folder_opens_in_the_panels_order() {
        let setup = listed();
        sorted(&setup, PanelId::Left, SortKey::Size, SIZE_DOWN);
        let docs = opened(&setup, PanelId::Left, "docs");
        assert_eq!((docs.sort, names(&docs)), (SIZE_DOWN, vec!["..", "y.txt", "x.txt"]));

        setup.engine.open_parent(PanelId::Left).unwrap();
        let home = next_view(&setup, PanelId::Left, |view| {
            view.listing == ListingState::Ready && view.folder.segments.last().is_some_and(|last| last == "home")
        });
        assert_eq!((home.sort, names(&home)), (SIZE_DOWN, LARGEST_FIRST.to_vec()));
        assert_eq!(home.cursor.unwrap().index, 1);
    }

    #[test]
    fn a_sort_asked_while_a_folder_is_read_orders_its_listing() {
        let (source, gate) = FakeFolderSource::new(&root(), TREE).unwrap().with_held("home/docs");
        let setup = engine_with_source(source);
        wait_both_ready(&setup);
        setup.engine.open_entry(PanelId::Left, entry(&setup, PanelId::Left, "docs")).unwrap();
        next_view(&setup, PanelId::Left, |view| view.listing == ListingState::Loading);

        // The rows still shown are sorted at once, while the folder is read.
        let waiting = sorted(&setup, PanelId::Left, SortKey::Size, SIZE_DOWN);
        assert_eq!((waiting.listing, names(&waiting)), (ListingState::Loading, LARGEST_FIRST.to_vec()));

        gate.open();
        let docs = next_view(&setup, PanelId::Left, |view| view.listing == ListingState::Ready);
        assert_eq!((docs.sort, names(&docs)), (SIZE_DOWN, vec!["..", "y.txt", "x.txt"]));
    }

    #[test]
    fn a_refresh_after_a_run_keeps_the_order() {
        let command = UserCommand {
            id: UserCommandId::new(1),
            name: "Touch".to_owned(),
            program: "/disk/home/bin/touch.sh".into(),
            args: Vec::new(),
            folder: FolderArg::ActiveFolder,
            output: Output::Hidden,
            group: None,
        };
        let store = store_with_commands(std::slice::from_ref(&command), &[command.definition()]);
        let setup = engine_running(TREE, store, FakePrograms::new(), MemorySelectionList::new());
        wait_both_ready(&setup);
        sorted(&setup, PanelId::Left, SortKey::Size, SIZE_DOWN);
        sorted(&setup, PanelId::Right, SortKey::Extension, EXTENSION_UP);

        setup.engine.run_user_command(command.id, PanelId::Left).unwrap();
        until_listed_again(&setup);
        let (left, right) = (view_of(&setup, PanelId::Left), view_of(&setup, PanelId::Right));
        assert_eq!((left.sort, names(&left)), (SIZE_DOWN, LARGEST_FIRST.to_vec()));
        assert_eq!((right.sort, names(&right)), (EXTENSION_UP, BY_EXTENSION.to_vec()));
    }

    #[test]
    fn a_panel_whose_zone_is_gone_keeps_its_order_at_home() {
        let setup = listed();
        let root = Path::new("/Volumes/Stick");
        let stick = ZoneInfo {
            key: ZoneKey::new("/Volumes/Stick"),
            kind: ZoneKind::Volume,
            name: "Stick".to_owned(),
            root: root.into(),
            space: None,
            state: ZoneState::Ready,
            parts: None,
            epoch: 0,
            volume: None,
        };
        let key = stick.key.clone();
        let source = FakeFolderSource::new(root, &[Node::File("photo.jpg", 9)]).unwrap();
        setup.zones.add(stick, Arc::new(source));
        let zones = zones_where(&setup.events, |zones| zones.len() == 2);
        let zone = zones.iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id;
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        next_view(&setup, PanelId::Left, |view| view.zone == zone && view.listing == ListingState::Ready);
        sorted(&setup, PanelId::Left, SortKey::Size, SIZE_DOWN);

        setup.zones.remove(&key);
        let home = next_view(&setup, PanelId::Left, |view| view.zone != zone && view.listing == ListingState::Ready);
        assert_eq!(home.status.key().as_str(), "core.panel.zone-gone");
        assert_eq!((home.sort, names(&home)), (SIZE_DOWN, LARGEST_FIRST.to_vec()));
    }

    #[test]
    fn comparing_panels_of_two_orders_selects_by_name() {
        let tree = [
            Node::File("home/left/both.txt", 5),
            Node::File("home/left/left.txt", 9),
            Node::File("home/left/same.txt", 7),
            Node::File("home/right/both.txt", 5),
            Node::File("home/right/right.txt", 1),
            Node::File("home/right/same.txt", 7),
        ];
        let setup = engine_on(&tree, Vec::new());
        wait_both_ready(&setup);
        opened(&setup, PanelId::Left, "left");
        opened(&setup, PanelId::Right, "right");
        let left = sorted(&setup, PanelId::Left, SortKey::Size, SIZE_DOWN);
        assert_eq!(names(&left), ["..", "left.txt", "same.txt", "both.txt"]);

        setup.engine.compare_panels().unwrap();
        let asked = next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));
        let Event::QuestionAsked { question } = asked else { unreachable!("only a question is awaited") };
        setup.engine.answer_question(question.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
        assert_eq!(selected_names(&view_of(&setup, PanelId::Left)), ["left.txt"]);
        assert_eq!(selected_names(&view_of(&setup, PanelId::Right)), ["right.txt"]);
    }

    #[test]
    fn each_panel_starts_in_its_stored_order() {
        let values = [
            (LEFT_SORT_SETTING.to_owned(), text("size-descending")),
            (RIGHT_SORT_SETTING.to_owned(), text("extension-ascending")),
            (FOLDERS_FIRST_SETTING.to_owned(), SettingValue::Toggle(false)),
        ];
        let setup = listed_with(MemorySettingsStore::with(StoredSettings { values: values.into() }));
        let (left, right) = (view_of(&setup, PanelId::Left), view_of(&setup, PanelId::Right));
        assert_eq!((left.sort, names(&left)), (SIZE_DOWN, vec!["..", "b.md", "a.txt", "c.txt", "docs"]));
        assert_eq!((right.sort, names(&right)), (EXTENSION_UP, vec!["..", "b.md", "a.txt", "c.txt", "docs"]));
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn a_sort_is_saved_for_its_own_panel() {
        let setup = listed();
        sorted(&setup, PanelId::Left, SortKey::Size, SIZE_DOWN);
        sorted(&setup, PanelId::Right, SortKey::Extension, EXTENSION_UP);
        let (down, by_name, extension) = (text("size-descending"), text("name-ascending"), text("extension-ascending"));
        assert_eq!(saved(&setup, LEFT_SORT_SETTING), [Some(down.clone()), Some(down)]);
        assert_eq!(saved(&setup, RIGHT_SORT_SETTING), [Some(by_name), Some(extension)]);
    }

    #[test]
    fn the_setting_comes_before_the_panel() {
        let setup = listed();
        setup.engine.sort_by(PanelId::Left, SortKey::Size).unwrap();
        let seen = seen_until(&setup, |event| matches!(event, Event::PanelChanged { .. }));
        let view = view_of(&setup, PanelId::Left);
        assert_eq!(view.sort, SIZE_DOWN);
        let changed = Event::SettingChanged { key: LEFT_SORT_SETTING.to_owned(), value: text("size-descending") };
        assert_eq!(seen, [changed, Event::PanelChanged { panel: PanelId::Left, view }]);
    }

    #[test]
    fn folders_first_off_mixes_both_panels_left_then_right() {
        let setup = listed();
        for (on, expected) in [(false, MIXED), (true, BY_NAME)] {
            setup.engine.toggle_folders_first().unwrap();
            let seen = seen_until(&setup, |event| matches!(event, Event::PanelChanged { panel: PanelId::Right, .. }));
            let (left, right) = (view_of(&setup, PanelId::Left), view_of(&setup, PanelId::Right));
            assert_eq!((names(&left), names(&right)), (expected.to_vec(), expected.to_vec()));
            let value = SettingValue::Toggle(on);
            assert_eq!(saved(&setup, FOLDERS_FIRST_SETTING).last(), Some(&Some(value.clone())));
            assert_eq!(
                seen,
                [
                    Event::SettingChanged { key: FOLDERS_FIRST_SETTING.to_owned(), value },
                    Event::PanelChanged { panel: PanelId::Left, view: left },
                    Event::PanelChanged { panel: PanelId::Right, view: right },
                ]
            );
        }
    }

    #[test]
    fn turning_folders_first_over_sends_the_menu() {
        let setup = listed();
        for checked in [false, true] {
            setup.engine.toggle_folders_first().unwrap();
            let Event::MenuChanged { menu } =
                next_event(&setup.events, |event| matches!(event, Event::MenuChanged { .. }))
            else {
                unreachable!("a menu is awaited")
            };
            let item = menu.menus.iter().flat_map(|menu| &menu.items).find_map(|item| match item {
                MenuItem::Command { command: KeyCommand::ToggleFoldersFirst, checked, .. } => Some(*checked),
                _ => None,
            });
            assert_eq!(item, Some(Some(checked)));
        }
    }

    #[test]
    fn a_sizings_end_puts_the_folder_in_its_place() {
        let (setup, gate) = sized_slowly();
        let slow = entry(&setup, PanelId::Left, "slow");
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        next_view(&setup, PanelId::Left, |view| size_of(view, "slow") == SizeView::Counting);

        gate.open();
        let ended = next_view(&setup, PanelId::Left, |_| true);
        assert_eq!((names(&ended), size_of(&ended, "slow")), (ALL_SIZED.to_vec(), counted(9)));
        assert_eq!(ended.cursor.map(|at| (at.entry, at.index)), Some((slow, 1)));
        // Shutdown joins the worker: anything more it published would come before the barrier.
        setup.engine.shutdown();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_counts_end_puts_the_folder_in_its_place() {
        let (setup, gate) = sized_slowly();
        setup.engine.count_entries(PanelId::Left).unwrap();
        assert_eq!(names(&next_view(&setup, PanelId::Left, |_| true)), NOT_SIZED);

        gate.open();
        let ended = next_view(&setup, PanelId::Left, |_| true);
        assert_eq!(
            (names(&ended), size_of(&ended, "slow")),
            (vec!["..", "slow", "alpha", "beta", "a.txt"], counted(9))
        );
        assert_eq!(ended.status.key().as_str(), core_text(PANEL_COUNTED).key().as_str());
        // Shutdown joins the worker: anything more it published would come before the barrier.
        setup.engine.shutdown();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn cancelling_a_sizing_orders_the_folders_already_sized() {
        let (setup, gate) = sized_slowly();
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        next_view(&setup, PanelId::Left, |view| size_of(view, "slow") == SizeView::Counting);
        assert!(gate.wait_until_reached());

        setup.engine.cancel_sizing(PanelId::Left).unwrap();
        let stopped = next_view(&setup, PanelId::Left, |_| true);
        assert_eq!((names(&stopped), size_of(&stopped, "slow")), (NOT_SIZED.to_vec(), SizeView::Unknown));
        let ordered = next_view(&setup, PanelId::Left, |_| true);
        assert_eq!(names(&ordered), PARTLY_SIZED);
        assert_eq!(["beta", "alpha"].map(|name| size_of(&ordered, name)), [counted(5), counted(1)]);
        // Shutdown joins the cancelled worker: anything it published would come before the barrier.
        setup.engine.shutdown();
        assert_no_event_before_the_barrier(&setup);
    }
}
