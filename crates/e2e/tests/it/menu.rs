//! The menu bar of the release build's modules with each keymap preset: the snapshot's bar is compared with
//! `fixtures/golden/menu-bar-<preset>.json`. `UPDATE_GOLDEN=1 cargo nextest run -p commander-e2e` rewrites the files.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use crate::support::{assert_golden, settle};
use commander_core::{
    ActionId, ButtonDraft, EntryKind, Event, FunctionKeys, KeyChord, KeyCommand, KeyContext, KeymapEdit, MaskMode,
    MenuBar, MenuItem, Modifier, NoZoneOperations, NullTrace, PaletteEntry, PanelId, PreviewError, SelectHow,
    SelectRequest, SettingValue, Snapshot, StoredSettings, UserCommandsEdit,
};
use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_module_commands::CommandsModule;
use commander_module_file_operations::FileOperationsModule;
use commander_module_hotkeys::HotkeysModule;
use commander_system::{LocalContent, LocalFolderSource};
use commander_testing::{
    FakeClock, FakeDesktop, FakePreviews, FakePrograms, FakeZones, FixedKeyboard, FixtureTree, MemoryNavigation,
    MemoryRecent, MemorySelectionList, MemorySettingsStore, Node, RecordingOperations, startup_disk,
};
use serde_json::Value;

/// An engine over a fixture home of `tree`, with `preset` chosen in the settings; the home is kept alive with it.
fn started(tree: &[Node<'_>], preset: &str) -> (Engine, Receiver<Event>, FixtureTree) {
    let home = FixtureTree::build(tree).unwrap();
    let stored = StoredSettings {
        values: BTreeMap::from([("hotkeys.preset".to_owned(), SettingValue::Text(preset.to_owned()))]),
    };
    let zones = FakeZones::new().with(startup_disk(home.root(), "Disk"), Arc::new(LocalFolderSource));
    let ports = Ports {
        zones: Arc::new(zones),
        clock: Arc::new(FakeClock::at(0)),
        operations: Arc::new(RecordingOperations::new()),
        zone_operations: Arc::new(NoZoneOperations),
        settings: Arc::new(MemorySettingsStore::with(stored)),
        programs: Arc::new(FakePrograms::new()),
        selection_list: Arc::new(MemorySelectionList::new()),
        keyboard: Arc::new(FixedKeyboard::new(FunctionKeys::Standard)),
        recent: Arc::new(MemoryRecent::new()),
        navigation: Arc::new(MemoryNavigation::new()),
        content: Arc::new(LocalContent),
        previews: Arc::new(FakePreviews::refusing(PreviewError::Unreadable)),
        desktop: Arc::new(FakeDesktop::new()),
        journal: Arc::new(NullTrace),
    };
    let mut registry = Registry::new().unwrap();
    registry.register(Box::new(HotkeysModule::new().unwrap())).unwrap();
    registry.register(Box::new(FileOperationsModule::new().unwrap())).unwrap();
    registry.register(Box::new(CommandsModule::new().unwrap())).unwrap();
    let engine = Engine::new(
        registry,
        ports,
        EngineConfig { home: home.root().to_path_buf(), applications: home.root().join("Applications") },
    )
    .unwrap();
    let events = engine.subscribe();
    (engine, events, home)
}

/// The snapshot's bar as pretty JSON, with `preset` chosen in the settings.
fn bar_with(preset: &str) -> String {
    let (engine, events, _home) = started(&[Node::Folder("photos"), Node::File("notes.txt", 1)], preset);
    let snapshot = settle(&engine, &events);
    let mut json = serde_json::to_string_pretty(&snapshot.menu).unwrap();
    json.push('\n');
    json
}

/// The context menu of the left panel's `entry` (`None`: the background), the classic preset, over `tree`.
fn context_menu(tree: &[Node<'_>], entry: Option<&str>, selected: bool) -> Vec<MenuItem> {
    let (engine, events, _home) = started(tree, "classic");
    let snapshot = settle(&engine, &events);
    let id = entry.map(|name| {
        let row = snapshot.left.rows.entries.iter().find(|row| row.name == name && row.kind != EntryKind::Parent);
        row.unwrap().id
    });
    if let (Some(id), true) = (id, selected) {
        engine.select(PanelId::Left, SelectRequest::Toggle { entry: id }).unwrap();
    }
    engine.context_menu(PanelId::Left, id).unwrap()
}

const FILES: &[Node<'_>] = &[Node::Folder("photos"), Node::File("notes.txt", 1)];

/// The items as `(command, chord)`, a separator as `None`; the actions by their names.
fn shape(items: &[MenuItem]) -> Vec<Option<(String, Option<KeyChord>)>> {
    items
        .iter()
        .map(|item| match item {
            MenuItem::Command { command, chord, .. } => Some((name_of(command), chord.clone())),
            MenuItem::Separator => None,
            other => unreachable!("not in a context menu: {other:?}"),
        })
        .collect()
}

fn name_of(command: &KeyCommand) -> String {
    match command {
        KeyCommand::Open => "open".to_owned(),
        KeyCommand::View => "view".to_owned(),
        KeyCommand::RunAction { action } => action.name().to_owned(),
        KeyCommand::SelectByMask { mode: MaskMode::Add } => "select-by-mask add".to_owned(),
        KeyCommand::SelectByMask { mode: MaskMode::Remove } => "select-by-mask remove".to_owned(),
        KeyCommand::Select { how: SelectHow::All } => "select-all".to_owned(),
        KeyCommand::Select { how: SelectHow::None } => "unselect-all".to_owned(),
        KeyCommand::Select { how: SelectHow::Invert } => "invert-selection".to_owned(),
        KeyCommand::CountEntries => "count-entries".to_owned(),
        KeyCommand::ShowBreakdown => "show-breakdown".to_owned(),
        other => unreachable!("not in a context menu: {other:?}"),
    }
}

/// The names of the commands of `items`, a separator as `-`.
fn names(items: &[MenuItem]) -> Vec<String> {
    shape(items).into_iter().map(|item| item.map_or_else(|| "-".to_owned(), |(name, _)| name)).collect()
}

fn chord(key: &str, modifiers: &[Modifier]) -> KeyChord {
    KeyChord::new(key, modifiers).unwrap()
}

/// The command of the action `module.name`.
fn run(action: &str) -> KeyCommand {
    KeyCommand::RunAction { action: ActionId::parse(action).unwrap() }
}

/// Where the keymap, the bar, the buttons and the palette stand on one command: the chords each binds it to (the keymap
/// all of them, the menu and the palette the first), and whether the item, the button and the line allow it now.
#[derive(Debug, PartialEq, Eq)]
struct Standing {
    keymap: Vec<KeyChord>,
    item: Option<(Option<KeyChord>, bool)>,
    button: Option<(KeyCommand, bool)>,
    line: Option<(Option<KeyChord>, bool)>,
}

/// The items of `bar`'s menus and submenus, flattened.
fn items_of(bar: &MenuBar) -> Vec<&MenuItem> {
    fn walk<'a>(items: &'a [MenuItem], found: &mut Vec<&'a MenuItem>) {
        for item in items {
            match item {
                MenuItem::Submenu { items, .. } => walk(items, found),
                other => found.push(other),
            }
        }
    }
    let mut found = Vec::new();
    for menu in &bar.menus {
        walk(&menu.items, &mut found);
    }
    found
}

fn standing(engine: &Engine, snapshot: &Snapshot, command: &KeyCommand, query: &str) -> Standing {
    let keymap = snapshot.keymap.iter().filter(|b| &b.command == command).map(|b| b.chord.clone()).collect();
    let items: Vec<_> = items_of(&snapshot.menu)
        .into_iter()
        .filter_map(|item| match item {
            MenuItem::Command { command: found, chord, enabled, .. } if found == command => {
                Some((chord.clone(), *enabled))
            }
            _ => None,
        })
        .collect();
    assert!(items.len() <= 1, "the bar lists {command:?} {} times", items.len());
    let button = snapshot.buttons.buttons.iter().find(|b| &b.runs == command).map(|b| (b.runs.clone(), b.enabled));
    let lines: Vec<PaletteEntry> =
        engine.find_commands(query).unwrap().into_iter().filter(|line| &line.command == command).collect();
    assert_eq!(lines.len(), 1, "the palette's lines for {query:?}: {lines:?}");
    Standing {
        keymap,
        item: items.into_iter().next(),
        button,
        line: lines.first().map(|line| (line.chord.clone(), line.enabled)),
    }
}

/// The chord the bar's item of `command` shows with `preset` chosen (`None`: no item or no chord).
fn bar_chord(preset: &str, command: &KeyCommand) -> Option<KeyChord> {
    let (engine, events, _home) = started(FILES, preset);
    let snapshot = settle(&engine, &events);
    items_of(&snapshot.menu).into_iter().find_map(|item| match item {
        MenuItem::Command { command: found, chord, .. } if found == command => chord.clone(),
        _ => None,
    })
}

/// `preset` chosen, a button of `action` saved, and where `action` stands (the palette asked for `query`).
fn standing_with_button(tree: &[Node<'_>], preset: &str, action: &str, query: &str) -> Standing {
    let (engine, events, _home) = started(tree, preset);
    settle(&engine, &events);
    let runs = run(action);
    let button = ButtonDraft { id: None, label: String::new(), symbol: None, runs: runs.clone() };
    engine.edit_user_commands(UserCommandsEdit::SaveButton { button }).unwrap();
    let snapshot = engine.snapshot().unwrap();
    standing(&engine, &snapshot, &runs, query)
}

/// The same with every chord of `action` unbound by the user.
fn standing_after_unbinding(action: &str, query: &str) -> Standing {
    let (engine, events, _home) = started(FILES, "classic");
    let snapshot = settle(&engine, &events);
    let runs = run(action);
    for binding in snapshot.keymap.iter().filter(|binding| binding.command == runs) {
        let edit = KeymapEdit::Unbind { context: KeyContext::Panels, chord: binding.chord.clone() };
        engine.edit_keymap(edit).unwrap();
    }
    standing(&engine, &engine.snapshot().unwrap(), &runs, query)
}

fn golden_bar(preset: &str) -> Value {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../fixtures/golden/menu-bar-{preset}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The problems of `items`, and of the submenus in them: an empty list, a separator first or last.
fn problems(items: &[Value], at: &str, found: &mut Vec<String>) {
    let separator = |item: Option<&Value>| item.is_some_and(|item| item["kind"] == "separator");
    if items.is_empty() {
        found.push(format!("{at} is empty"));
    }
    if separator(items.first()) || separator(items.last()) {
        found.push(format!("{at} starts or ends with a separator"));
    }
    for item in items.iter().filter(|item| item["kind"] == "submenu") {
        problems(item["items"].as_array().unwrap(), &format!("{at}/submenu"), found);
    }
}

mod negative {
    use super::*;

    #[test]
    fn the_background_menu_lists_no_entry_command() {
        let items = context_menu(&[Node::Folder("empty")], None, false);
        let listed = names(&items);
        for name in ["open", "copy", "trash"] {
            assert!(!listed.iter().any(|item| item == name), "{name} in {listed:?}");
        }
    }

    #[test]
    fn the_bar_lists_no_menu_without_items() {
        for preset in ["classic", "mac"] {
            let bar = golden_bar(preset);
            let mut found = Vec::new();
            for menu in bar["menus"].as_array().unwrap() {
                problems(menu["items"].as_array().unwrap(), menu["id"].as_str().unwrap(), &mut found);
            }
            assert_eq!(found, Vec::<String>::new(), "{preset}");
        }
    }

    #[test]
    fn a_freed_chord_leaves_the_menu_item_and_the_palette_line_without_it() {
        let before = standing_with_button(FILES, "classic", "file-operations.make-folder", "New folder");
        assert_eq!(before.item.map(|item| item.0), Some(Some(chord("F7", &[]))), "F7 is shown before");
        let after = standing_after_unbinding("file-operations.make-folder", "New folder");
        assert_eq!(after.keymap, Vec::<KeyChord>::new());
        assert_eq!(after.item, Some((None, true)), "File's item keeps its place without a chord");
        assert_eq!(after.line, Some((None, true)), "the palette's line keeps its place without a chord");
    }

    #[test]
    fn an_entry_action_is_greyed_alike_in_the_menu_the_button_and_the_palette() {
        let greyed = standing_with_button(&[], "classic", "file-operations.rename", "Rename");
        assert_eq!(greyed.item.map(|item| item.1), Some(false), "the menu item");
        assert_eq!(greyed.button.map(|button| button.1), Some(false), "the button");
        assert_eq!(greyed.line.map(|line| line.1), Some(false), "the palette line");
        let allowed = standing_with_button(FILES, "classic", "file-operations.rename", "Rename");
        assert_eq!(allowed.item.map(|item| item.1), Some(true), "the same command with an entry: the menu item");
        assert_eq!(allowed.button.map(|button| button.1), Some(true), "the button");
        assert_eq!(allowed.line.map(|line| line.1), Some(true), "the palette line");
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_context_menu_of_an_entry() {
        let items = context_menu(FILES, Some("notes.txt"), false);
        let shift = [Modifier::Shift];
        let expected = [
            Some(("open", Some(chord("Enter", &[])))),
            Some(("view", Some(chord("F3", &[])))),
            None,
            Some(("copy", Some(chord("F5", &[])))),
            Some(("move", Some(chord("F6", &[])))),
            Some(("rename", Some(chord("F6", &shift)))),
            Some(("copy-as", Some(chord("F5", &shift)))),
            Some(("move-to-new-folder", None)),
            None,
            Some(("trash", Some(chord("F8", &[])))),
            Some(("delete", Some(chord("F8", &shift)))),
            None,
            Some(("count-entries", None)),
            Some(("show-breakdown", None)),
        ];
        let expected: Vec<_> =
            expected.into_iter().map(|item| item.map(|(name, chord)| (name.to_owned(), chord))).collect();
        assert_eq!(shape(&items), expected);
    }

    #[test]
    fn the_context_menu_of_the_selection() {
        let items = context_menu(FILES, Some("notes.txt"), true);
        assert_eq!(
            names(&items),
            ["copy", "move", "rename", "copy-as", "move-to-new-folder", "-", "trash", "delete", "-", "count-entries"]
        );
    }

    #[test]
    fn the_context_menu_of_the_background() {
        let items = context_menu(FILES, None, false);
        let expected = [
            "make-folder",
            "make-file",
            "-",
            "select-by-mask add",
            "select-by-mask remove",
            "-",
            "select-all",
            "unselect-all",
            "invert-selection",
        ];
        assert_eq!(names(&items), expected);
    }

    #[test]
    fn the_classic_bar_is_the_golden() {
        assert_golden(&bar_with("classic"), "golden/menu-bar-classic.json");
    }

    #[test]
    fn the_mac_bar_is_the_golden() {
        assert_golden(&bar_with("mac"), "golden/menu-bar-mac.json");
    }

    #[test]
    fn select_all_shows_command_a_in_the_selection_menu() {
        let all = KeyCommand::Select { how: SelectHow::All };
        for preset in ["classic", "mac"] {
            assert_eq!(bar_chord(preset, &all), Some(chord("a", &[Modifier::Command])), "{preset}");
        }
    }

    #[test]
    fn the_selection_menu_shows_the_chords_it_can() {
        let expected = [
            (KeyCommand::SelectByMask { mode: MaskMode::Add }, chord("=", &[Modifier::Command])),
            (KeyCommand::SelectByMask { mode: MaskMode::Remove }, chord("-", &[Modifier::Command])),
            (KeyCommand::Select { how: SelectHow::Invert }, chord("i", &[Modifier::Shift, Modifier::Command])),
        ];
        for preset in ["classic", "mac"] {
            for (command, shown) in &expected {
                assert_eq!(bar_chord(preset, command).as_ref(), Some(shown), "{preset} {command:?}");
            }
        }
    }

    #[test]
    fn a_key_its_menu_item_its_button_and_its_palette_line_run_the_same_command() {
        let found = standing_with_button(FILES, "classic", "file-operations.make-folder", "New folder");
        let f7 = chord("F7", &[]);
        assert_eq!(found.keymap.first(), Some(&f7), "the keymap binds F7 first");
        assert_eq!(found.item, Some((Some(f7.clone()), true)), "File's item");
        assert_eq!(found.button, Some((run("file-operations.make-folder"), true)), "the button's command");
        assert_eq!(found.line, Some((Some(f7), true)), "the palette's line");
    }

    #[test]
    fn the_mac_preset_moves_the_key_in_the_menu_and_the_palette_alike() {
        let found = standing_with_button(FILES, "mac", "file-operations.make-folder", "New folder");
        let keys = chord("n", &[Modifier::Shift, Modifier::Command]);
        assert_eq!(found.keymap.first(), Some(&keys), "the keymap binds the Mac chord first");
        assert!(!found.keymap.contains(&chord("F7", &[])), "F7 is not bound in the Mac preset: {found:?}");
        assert_eq!(found.item, Some((Some(keys.clone()), true)), "File's item");
        assert_eq!(found.button, Some((run("file-operations.make-folder"), true)), "the button's command");
        assert_eq!(found.line, Some((Some(keys), true)), "the palette's line");
    }
}
