//! Each panel's sort and "Folders before files" across a restart, on the real settings file in a data folder.

use std::path::Path;
use std::sync::mpsc::Receiver;

use crate::support::{engine, settle, view_of, wait_for};
use commander_core::{
    Event, FOLDERS_FIRST_SETTING, LOCALE_SETTING, PanelId, PanelView, SettingUpdate, SettingValue, Sort, SortDirection,
    SortKey,
};
use commander_engine::Engine;
use commander_testing::{FixtureTree, Node};

const TREE: &[Node<'_>] = &[Node::File("a.txt", 9), Node::File("z.txt", 1), Node::Folder("mid")];

/// `TREE` by name, folders among the files.
const MIXED: [&str; 3] = ["a.txt", "mid", "z.txt"];

const SIZE_DESCENDING: Sort = Sort { key: SortKey::Size, direction: SortDirection::Descending };
const NAME_DESCENDING: Sort = Sort { key: SortKey::Name, direction: SortDirection::Descending };

/// A home with `TREE` and a data folder beside it, not yet created.
fn folders() -> (FixtureTree, FixtureTree) {
    (FixtureTree::build(TREE).unwrap(), FixtureTree::build(&[]).unwrap())
}

/// The names of the rows of `view`, in the order shown.
fn row_names(view: &PanelView) -> Vec<&str> {
    view.rows.entries.iter().map(|entry| entry.name.as_str()).collect()
}

/// The names of `panel`'s rows, in the order shown.
fn names(engine: &Engine, panel: PanelId) -> Vec<String> {
    row_names(view_of(&engine.snapshot().unwrap(), panel)).into_iter().map(str::to_owned).collect()
}

/// A started engine, both panels listed, and the events it sends from now on.
fn started(home: &Path, data: &Path) -> (Engine, Receiver<Event>) {
    let engine = engine(home, data);
    let events = engine.subscribe();
    settle(&engine, &events);
    (engine, events)
}

/// Waits until `panel` is published as `wanted` accepts it.
fn shown(events: &Receiver<Event>, panel: PanelId, wanted: impl Fn(&PanelView) -> bool) {
    wait_for(
        events,
        |event| matches!(event, Event::PanelChanged { panel: changed, view } if *changed == panel && wanted(view)),
    );
}

/// Waits until `panel` is published sorted by `sort`.
fn sorted_by(events: &Receiver<Event>, panel: PanelId, sort: Sort) {
    shown(events, panel, |view| view.sort == sort);
}

mod negative {
    use super::*;

    #[test]
    fn a_damaged_stored_sort_starts_by_name() {
        let (home, data) = folders();
        let data = data.root().join("data");
        std::fs::create_dir(&data).unwrap();
        let stored = "{\n  \"format\": \"settings\",\n  \"version\": 1,\n  \"values\": { \"core.panels.left-sort\": \"kind-up\" }\n}\n";
        std::fs::write(data.join("settings.json"), stored).unwrap();

        let (first, _events) = started(home.root(), &data);

        assert_eq!(first.snapshot().unwrap().left.sort, Sort::default());
        assert_eq!(names(&first, PanelId::Left), ["mid", "a.txt", "z.txt"]);
        let update = SettingUpdate { key: LOCALE_SETTING.to_owned(), value: SettingValue::Text("en".to_owned()) };
        first.update_setting(update).unwrap();
        drop(first);
        let saved = std::fs::read_to_string(data.join("settings.json")).unwrap();
        assert!(saved.contains("\"core.panels.left-sort\": \"kind-up\""), "{saved}");
    }
}

mod positive {
    use super::*;

    #[test]
    fn each_panels_sort_survives_a_restart() {
        let (home, data) = folders();
        let data = data.root().join("data");
        let (first, events) = started(home.root(), &data);
        first.sort_by(PanelId::Left, SortKey::Size).unwrap();
        sorted_by(&events, PanelId::Left, SIZE_DESCENDING);
        first.sort_by(PanelId::Right, SortKey::Name).unwrap();
        sorted_by(&events, PanelId::Right, NAME_DESCENDING);
        drop(first);

        let (second, _events) = started(home.root(), &data);

        let snapshot = second.snapshot().unwrap();
        assert_eq!((snapshot.left.sort, snapshot.right.sort), (SIZE_DESCENDING, NAME_DESCENDING));
        assert_eq!(names(&second, PanelId::Left), ["mid", "a.txt", "z.txt"]);
        assert_eq!(names(&second, PanelId::Right), ["mid", "z.txt", "a.txt"]);
    }

    #[test]
    fn folders_mixed_survive_a_restart() {
        let (home, data) = folders();
        let data = data.root().join("data");
        let (first, events) = started(home.root(), &data);
        let update = SettingUpdate { key: FOLDERS_FIRST_SETTING.to_owned(), value: SettingValue::Toggle(false) };
        first.update_setting(update).unwrap();
        // The right panel is sorted last.
        shown(&events, PanelId::Right, |view| row_names(view) == MIXED);
        drop(first);

        let (second, _events) = started(home.root(), &data);

        assert_eq!(names(&second, PanelId::Left), MIXED);
        assert_eq!(names(&second, PanelId::Right), MIXED);
    }
}
