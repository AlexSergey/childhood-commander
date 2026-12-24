use commander_core::{KeyChord, MenuId, Modifier, Module, NativeItem, NativeMenu, NativeMenuBar, SystemItem};
use commander_module_hotkeys::HotkeysModule;

use super::accelerator::accelerator;
use super::{Planned, checked_in, plan_bar, plan_items, same_shape};

fn chord(key: &str, modifiers: &[Modifier]) -> KeyChord {
    KeyChord::new(key, modifiers).unwrap()
}

fn command(id: &str, title: &str, enabled: bool, checked: Option<bool>) -> NativeItem {
    let chord = Some(chord("n", &[Modifier::Shift, Modifier::Command]));
    NativeItem::Command { id: id.to_owned(), title: title.to_owned(), chord, enabled, checked }
}

fn menu(id: MenuId, title: &str, items: Vec<NativeItem>) -> NativeMenu {
    NativeMenu { id, title: title.to_owned(), items }
}

/// A bar of four menus: File with a command, View with a toggle, Window and Help.
fn bar(file_title: &str, enabled: bool, checked: bool) -> NativeMenuBar {
    NativeMenuBar {
        menus: vec![
            menu(MenuId::File, "File", vec![command("m1", file_title, enabled, None)]),
            menu(MenuId::View, "View", vec![command("m2", "Show the button bar", true, Some(checked))]),
            menu(MenuId::Window, "Window", vec![NativeItem::System { item: SystemItem::Minimise }]),
            menu(MenuId::Help, "Help", vec![command("m3", "Keyboard shortcuts", true, None)]),
        ],
    }
}

/// Every chord of the two presets that has a modifier or is a function key, by its label, with its accelerator.
const EXPECTED: &[(&str, Option<&str>)] = &[
    ("⌘ArrowDown", Some("Cmd+Down")),
    ("⌘ArrowUp", Some("Cmd+Up")),
    ("⌘O", Some("Cmd+O")),
    ("⌘[", Some("Cmd+BracketLeft")),
    ("⌘]", Some("Cmd+BracketRight")),
    ("⌘\\", Some("Cmd+Backslash")),
    ("⇧⌘H", Some("Shift+Cmd+H")),
    ("⇧⌘D", Some("Shift+Cmd+D")),
    ("⇧⌘O", Some("Shift+Cmd+O")),
    ("⌥⌘ArrowRight", Some("Alt+Cmd+Right")),
    ("⌥⌘ArrowLeft", Some("Alt+Cmd+Left")),
    ("⌘U", Some("Cmd+U")),
    ("⌘0", Some("Cmd+0")),
    ("⌘9", Some("Cmd+9")),
    ("⇧R", None),
    ("⌥⌘ArrowDown", Some("Alt+Cmd+Down")),
    ("⌃⌘L", Some("Ctrl+Cmd+L")),
    ("⌃⌘T", Some("Ctrl+Cmd+T")),
    ("⌃⌘V", Some("Ctrl+Cmd+V")),
    ("⇧F3", Some("Shift+F3")),
    ("⌘B", Some("Cmd+B")),
    ("⇧⌘G", Some("Shift+Cmd+G")),
    ("⌥ArrowDown", None),
    ("⇧⌘R", Some("Shift+Cmd+R")),
    ("⌥F1", Some("Alt+F1")),
    ("⌥F2", Some("Alt+F2")),
    ("⌘=", Some("Cmd+Equal")),
    ("⇧+", None),
    ("⌘-", Some("Cmd+Minus")),
    ("⇧-", None),
    ("⇧ArrowUp", None),
    ("⇧ArrowDown", None),
    ("⌘A", Some("Cmd+A")),
    ("⇧⌘A", Some("Shift+Cmd+A")),
    ("⇧⌘I", Some("Shift+Cmd+I")),
    ("⌃⌘=", Some("Ctrl+Cmd+Equal")),
    ("⌃⌘R", Some("Ctrl+Cmd+R")),
    ("⌥⇧Enter", None),
    ("⌃⌥⌘1", Some("Ctrl+Alt+Cmd+1")),
    ("⌃⌥⌘2", Some("Ctrl+Alt+Cmd+2")),
    ("⌃⌥⌘6", Some("Ctrl+Alt+Cmd+6")),
    ("⌃⌥⌘5", Some("Ctrl+Alt+Cmd+5")),
    ("⌘,", Some("Cmd+Comma")),
    ("F2", Some("F2")),
    ("F3", Some("F3")),
    ("⌘Y", Some("Cmd+Y")),
    ("⇧⌘U", Some("Shift+Cmd+U")),
    ("⇧F4", Some("Shift+F4")),
    ("⌃⌘N", Some("Ctrl+Cmd+N")),
    ("F5", Some("F5")),
    ("⇧⌘C", Some("Shift+Cmd+C")),
    ("⇧F5", Some("Shift+F5")),
    ("⌘D", Some("Cmd+D")),
    ("⌘E", Some("Cmd+E")),
    ("F6", Some("F6")),
    ("⇧⌘M", Some("Shift+Cmd+M")),
    ("⇧F6", Some("Shift+F6")),
    ("⌘R", Some("Cmd+R")),
    ("F7", Some("F7")),
    ("⇧⌘N", Some("Shift+Cmd+N")),
    ("F8", Some("F8")),
    ("⌘Backspace", Some("Cmd+Backspace")),
    ("⇧F8", Some("Shift+F8")),
    ("⇧Delete", None),
    ("⌥⌘Backspace", Some("Alt+Cmd+Backspace")),
    ("F9", Some("F9")),
    ("F10", Some("F10")),
    ("⇧F10", Some("Shift+F10")),
    ("⌃Enter", None),
    ("⇧⌘P", Some("Shift+Cmd+P")),
    ("⌘G", Some("Cmd+G")),
    ("⌘L", Some("Cmd+L")),
    ("⌘A", Some("Cmd+A")),
    ("⌘C", Some("Cmd+C")),
    ("⇧⌘.", Some("Shift+Cmd+Period")),
    ("⌘F", Some("Cmd+F")),
];

mod negative {
    use super::*;

    #[test]
    fn a_command_that_is_no_check_has_no_state_to_restore() {
        assert_eq!(checked_in(&bar("Open", true, true), "m1"), None);
    }

    #[test]
    fn an_item_the_bar_does_not_hold_has_no_state_to_restore() {
        let bar = bar("Open", true, true);

        assert_eq!(checked_in(&bar, "p:1"), None);
        assert_eq!(checked_in(&bar, ""), None);
    }

    #[test]
    fn a_system_item_has_no_state_to_restore() {
        assert_eq!(checked_in(&bar("Open", true, true), "Window"), None);
    }

    #[test]
    fn a_popup_plans_no_window_or_help_menu() {
        let popup = menu(MenuId::Window, "", vec![NativeItem::System { item: SystemItem::Minimise }]);

        assert_eq!(plan_items(&popup.items), vec![Planned::System(SystemItem::Minimise)]);
    }

    #[test]
    fn plain_chords_get_no_accelerator() {
        for key in ["Enter", "+", "a", "Space"] {
            assert_eq!(accelerator(&chord(key, &[])), None, "{key}");
        }
    }

    #[test]
    fn a_shift_only_letter_gets_no_accelerator() {
        assert_eq!(accelerator(&chord("a", &[Modifier::Shift])), None);
    }

    #[test]
    fn a_shift_only_typing_key_gets_no_accelerator() {
        for key in ["Delete", "Space", "Tab", "Enter"] {
            assert_eq!(accelerator(&chord(key, &[Modifier::Shift])), None, "{key}");
        }
    }

    #[test]
    fn an_option_shift_or_plain_chord_on_a_typing_key_gets_no_accelerator() {
        let chords = [
            chord("a", &[Modifier::Option]),
            chord("a", &[Modifier::Option, Modifier::Shift]),
            chord("Delete", &[Modifier::Shift]),
            chord("a", &[]),
        ];
        for chord in chords {
            assert_eq!(accelerator(&chord), None, "{}", chord.label());
        }
    }

    #[test]
    fn a_control_chord_without_command_on_a_typing_key_gets_no_accelerator() {
        let chords = [
            chord("a", &[Modifier::Control]),
            chord("k", &[Modifier::Control]),
            chord("e", &[Modifier::Control, Modifier::Shift]),
            chord("Enter", &[Modifier::Control]),
        ];
        for chord in chords {
            assert_eq!(accelerator(&chord), None, "{}", chord.label());
        }
    }

    #[test]
    fn a_function_key_beyond_f20_gets_no_accelerator() {
        assert_eq!(accelerator(&chord("F21", &[Modifier::Command])), None);
        assert_eq!(accelerator(&chord("F24", &[])), None);
    }

    #[test]
    fn an_unnamed_key_gets_no_accelerator() {
        assert_eq!(accelerator(&chord("+", &[Modifier::Shift])), None);
        assert_eq!(accelerator(&chord("+", &[Modifier::Command])), None);
    }

    #[test]
    fn a_bar_that_changes_a_title_is_not_the_same_shape() {
        assert!(!same_shape(&bar("New folder", true, false), &bar("New file", true, false)));
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_check_is_what_the_last_bar_says() {
        let nested =
            NativeItem::Submenu { title: "More".to_owned(), items: vec![command("m4", "Wrap", true, Some(false))] };
        let mut bar = bar("Open", true, true);
        bar.menus[0].items.push(nested);

        assert_eq!(checked_in(&bar, "m2"), Some(true));
        assert_eq!(checked_in(&bar, "m4"), Some(false));
    }

    #[test]
    fn a_popup_plans_its_items_as_the_bar_does() {
        let items = vec![
            command("p:1", "Open", true, None),
            NativeItem::Submenu { title: "More".to_owned(), items: vec![command("p:2", "Wrap", true, Some(true))] },
        ];
        let accelerator = Some("Shift+Cmd+N".to_owned());

        assert_eq!(
            plan_items(&items),
            vec![
                Planned::Item { id: "p:1".to_owned(), title: "Open".to_owned(), enabled: true, accelerator },
                Planned::Submenu {
                    title: "More".to_owned(),
                    items: vec![Planned::Check {
                        id: "p:2".to_owned(),
                        title: "Wrap".to_owned(),
                        enabled: true,
                        checked: true,
                        accelerator: Some("Shift+Cmd+N".to_owned()),
                    }],
                },
            ]
        );
    }

    #[test]
    fn every_preset_chord_gets_its_expected_accelerator() {
        let module = HotkeysModule::new().unwrap();
        let presets = &module.descriptor().keymaps().unwrap().presets;
        let chords: Vec<&KeyChord> = presets
            .iter()
            .flat_map(|preset| preset.keymaps.iter())
            .flat_map(|keymap| keymap.bindings.iter())
            .map(|binding| &binding.chord)
            .filter(|chord| !chord.is_plain())
            .collect();

        for chord in &chords {
            let label = chord.label();
            let expected = EXPECTED.iter().find(|(known, _)| *known == label);
            let Some((_, expected)) = expected else { unreachable!("{label} is not in the table") };
            assert_eq!(accelerator(chord).as_deref(), *expected, "{label}");
        }
        let labels: Vec<String> = chords.iter().map(|chord| chord.label()).collect();
        let unused: Vec<&str> =
            EXPECTED.iter().map(|(label, _)| *label).filter(|label| !labels.iter().any(|seen| seen == label)).collect();
        assert_eq!(unused, Vec::<&str>::new(), "the table names chords no preset binds");
    }

    #[test]
    fn a_command_or_function_key_chord_gets_its_accelerator() {
        let expected = [
            (chord("a", &[Modifier::Command]), "Cmd+A"),
            (chord("a", &[Modifier::Control, Modifier::Command]), "Ctrl+Cmd+A"),
            (chord("F5", &[Modifier::Control]), "Ctrl+F5"),
            (chord("F5", &[Modifier::Option]), "Alt+F5"),
            (chord("F5", &[]), "F5"),
        ];
        for (chord, accelerator_of) in expected {
            assert_eq!(accelerator(&chord).as_deref(), Some(accelerator_of), "{}", chord.label());
        }
    }

    #[test]
    fn a_shift_only_function_key_gets_its_accelerator() {
        assert_eq!(accelerator(&chord("F6", &[Modifier::Shift])).as_deref(), Some("Shift+F6"));
    }

    #[test]
    fn the_keys_are_named_as_tauri_names_them() {
        let named = [
            ("7", "Cmd+7"),
            ("F20", "Cmd+F20"),
            ("Tab", "Cmd+Tab"),
            ("Space", "Cmd+Space"),
            ("Insert", "Cmd+Insert"),
            ("Home", "Cmd+Home"),
            ("End", "Cmd+End"),
            ("PageUp", "Cmd+PageUp"),
            ("PageDown", "Cmd+PageDown"),
            ("ArrowLeft", "Cmd+Left"),
            ("ArrowRight", "Cmd+Right"),
            ("Escape", "Cmd+Escape"),
            (".", "Cmd+Period"),
            ("-", "Cmd+Minus"),
            ("=", "Cmd+Equal"),
            ("/", "Cmd+Slash"),
            (";", "Cmd+Semicolon"),
            ("'", "Cmd+Quote"),
            ("[", "Cmd+BracketLeft"),
            ("]", "Cmd+BracketRight"),
            ("\\", "Cmd+Backslash"),
            ("`", "Cmd+Backquote"),
        ];

        for (key, expected) in named {
            assert_eq!(accelerator(&chord(key, &[Modifier::Command])).as_deref(), Some(expected), "{key}");
        }
        let all = [Modifier::Command, Modifier::Shift, Modifier::Option, Modifier::Control];
        assert_eq!(accelerator(&chord("k", &all)).as_deref(), Some("Ctrl+Alt+Shift+Cmd+K"));
    }

    #[test]
    fn a_bar_with_every_system_item_plans_each_as_predefined() {
        let every = [
            SystemItem::About,
            SystemItem::Services,
            SystemItem::Hide,
            SystemItem::HideOthers,
            SystemItem::ShowAll,
            SystemItem::Quit,
            SystemItem::Undo,
            SystemItem::Redo,
            SystemItem::Cut,
            SystemItem::Copy,
            SystemItem::Paste,
            SystemItem::SelectAll,
            SystemItem::Minimise,
            SystemItem::Zoom,
            SystemItem::BringAllToFront,
            SystemItem::EnterFullScreen,
        ];
        let items = every.iter().map(|&item| NativeItem::System { item }).collect();
        let native = NativeMenuBar { menus: vec![menu(MenuId::App, "Childhood Commander", items)] };

        let plan = plan_bar(&native);

        let planned: Vec<Planned> = every.iter().map(|&item| Planned::System(item)).collect();
        assert_eq!(plan.menus[0].title, "Childhood Commander");
        assert_eq!(plan.menus[0].items, planned);
    }

    #[test]
    fn a_toggle_is_planned_as_a_check_item() {
        let plan = plan_bar(&bar("New folder", false, true));

        assert_eq!(
            plan.menus[0].items,
            [Planned::Item {
                id: "m1".to_owned(),
                title: "New folder".to_owned(),
                enabled: false,
                accelerator: Some("Shift+Cmd+N".to_owned()),
            }]
        );
        assert_eq!(
            plan.menus[1].items,
            [Planned::Check {
                id: "m2".to_owned(),
                title: "Show the button bar".to_owned(),
                enabled: true,
                checked: true,
                accelerator: Some("Shift+Cmd+N".to_owned()),
            }]
        );
    }

    #[test]
    fn a_submenu_and_a_separator_are_planned_as_they_are() {
        let items = vec![
            NativeItem::Separator,
            NativeItem::Submenu { title: "User commands".to_owned(), items: vec![NativeItem::Separator] },
        ];
        let native = NativeMenuBar { menus: vec![menu(MenuId::Commands, "Commands", items)] };

        let plan = plan_bar(&native);

        let submenu = Planned::Submenu { title: "User commands".to_owned(), items: vec![Planned::Separator] };
        assert_eq!(plan.menus[0].items, [Planned::Separator, submenu]);
    }

    #[test]
    fn window_and_help_are_marked() {
        let plan = plan_bar(&bar("New folder", true, false));

        assert_eq!(plan.window, Some(2));
        assert_eq!(plan.help, Some(3));
    }

    #[test]
    fn enabled_and_checked_changes_keep_the_shape() {
        assert!(same_shape(&bar("New folder", true, false), &bar("New folder", false, true)));
    }
}
