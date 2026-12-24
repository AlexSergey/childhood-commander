//! The two presets: the classic two-panel layout and the Mac layout.

use commander_core::{
    ActionId, CursorMove, DescriptorError, KeyBinding, KeyChord, KeyCommand, KeyContext, Keymap, MaskMode, Modifier,
    PanelId, PickerKind, Place, Preset, SelectHow, SizeScope, SortKey, ViewerAct,
};

pub(crate) const CLASSIC: &str = "classic";
pub(crate) const MAC: &str = "mac";

/// A key and its modifiers, as `KeyboardEvent.key` names it.
type Key = (&'static str, &'static [Modifier]);

const SHIFT: &[Modifier] = &[Modifier::Shift];
const COMMAND: &[Modifier] = &[Modifier::Command];
const CONTROL: &[Modifier] = &[Modifier::Control];
const SHIFT_COMMAND: &[Modifier] = &[Modifier::Shift, Modifier::Command];
const CONTROL_COMMAND: &[Modifier] = &[Modifier::Control, Modifier::Command];
const CONTROL_OPTION_COMMAND: &[Modifier] = &[Modifier::Control, Modifier::Option, Modifier::Command];
const OPTION: &[Modifier] = &[Modifier::Option];
const OPTION_COMMAND: &[Modifier] = &[Modifier::Option, Modifier::Command];
const OPTION_SHIFT: &[Modifier] = &[Modifier::Option, Modifier::Shift];

/// One command and the keys each layout binds to it.
struct Row {
    context: KeyContext,
    command: KeyCommand,
    classic: &'static [Key],
    mac: &'static [Key],
}

fn row(command: KeyCommand, classic: &'static [Key], mac: &'static [Key]) -> Row {
    Row { context: KeyContext::Panels, command, classic, mac }
}

/// A row of the viewer's keys, which count while it is open.
fn viewer_row(act: ViewerAct, classic: &'static [Key], mac: &'static [Key]) -> Row {
    Row { context: KeyContext::Viewer, command: KeyCommand::Viewer { act }, classic, mac }
}

fn go(to: CursorMove) -> KeyCommand {
    KeyCommand::MoveCursor { to }
}

fn mask(mode: MaskMode) -> KeyCommand {
    KeyCommand::SelectByMask { mode }
}

fn place(place: Place) -> KeyCommand {
    KeyCommand::OpenPlace { place }
}

fn picker(list: PickerKind, panel: Option<PanelId>) -> KeyCommand {
    KeyCommand::ShowPicker { list, panel }
}

fn select(how: SelectHow) -> KeyCommand {
    KeyCommand::Select { how }
}

/// A file operation's action; the id is a literal of this crate's table, so a refusal names it.
fn operation(name: &str) -> Result<KeyCommand, DescriptorError> {
    let id = format!("file-operations.{name}");
    ActionId::parse(&id)
        .map(|action| KeyCommand::RunAction { action })
        .map_err(|_| DescriptorError::Provision { key: id })
}

/// The table of the two layouts, in the order the bindings are listed.
fn table() -> Result<Vec<Row>, DescriptorError> {
    Ok(vec![
        row(go(CursorMove::Previous), &[("ArrowUp", &[])], &[("ArrowUp", &[])]),
        row(go(CursorMove::Next), &[("ArrowDown", &[])], &[("ArrowDown", &[])]),
        row(go(CursorMove::First), &[("Home", &[])], &[("Home", &[])]),
        row(go(CursorMove::Last), &[("End", &[])], &[("End", &[])]),
        row(go(CursorMove::PageUp), &[("PageUp", &[])], &[("PageUp", &[])]),
        row(go(CursorMove::PageDown), &[("PageDown", &[])], &[("PageDown", &[])]),
        row(
            KeyCommand::Open,
            &[("Enter", &[]), ("ArrowDown", COMMAND)],
            &[("Enter", &[]), ("ArrowDown", COMMAND), ("o", COMMAND)],
        ),
        row(KeyCommand::View, &[("F3", &[]), ("y", COMMAND)], &[("y", COMMAND)]),
        row(KeyCommand::QuickView, &[("v", CONTROL_COMMAND), ("F3", SHIFT)], &[("v", CONTROL_COMMAND)]),
        row(KeyCommand::OpenParent, &[("Backspace", &[]), ("ArrowUp", COMMAND)], &[("ArrowUp", COMMAND)]),
        row(KeyCommand::SwitchPanel, &[("Tab", &[])], &[("Tab", &[])]),
        row(KeyCommand::GoBack, &[("[", COMMAND)], &[("[", COMMAND)]),
        row(KeyCommand::GoForward, &[("]", COMMAND)], &[("]", COMMAND)]),
        row(place(Place::Root), &[("\\", COMMAND)], &[("\\", COMMAND)]),
        row(place(Place::Home), &[("h", SHIFT_COMMAND)], &[("h", SHIFT_COMMAND)]),
        row(place(Place::Desktop), &[("d", SHIFT_COMMAND)], &[("d", SHIFT_COMMAND)]),
        row(place(Place::Documents), &[("o", SHIFT_COMMAND)], &[("o", SHIFT_COMMAND)]),
        row(
            KeyCommand::OpenInOther,
            &[("ArrowRight", OPTION_COMMAND), ("ArrowLeft", OPTION_COMMAND)],
            &[("ArrowRight", OPTION_COMMAND), ("ArrowLeft", OPTION_COMMAND)],
        ),
        row(KeyCommand::SwapPanels, &[("u", COMMAND)], &[("u", COMMAND)]),
        row(KeyCommand::MirrorPanel, &[("ArrowDown", OPTION_COMMAND)], &[("ArrowDown", OPTION_COMMAND)]),
        row(KeyCommand::ToggleLinked, &[("l", CONTROL_COMMAND)], &[("l", CONTROL_COMMAND)]),
        row(KeyCommand::GoToFolder, &[("g", SHIFT_COMMAND)], &[("g", SHIFT_COMMAND)]),
        row(picker(PickerKind::History, None), &[("ArrowDown", OPTION)], &[("ArrowDown", OPTION)]),
        row(picker(PickerKind::Recent, None), &[("r", SHIFT_COMMAND)], &[("r", SHIFT_COMMAND)]),
        row(picker(PickerKind::Places, Some(PanelId::Left)), &[("F1", OPTION)], &[]),
        row(picker(PickerKind::Places, Some(PanelId::Right)), &[("F2", OPTION)], &[]),
        row(KeyCommand::AddFavourite { both: false }, &[("t", CONTROL_COMMAND)], &[("t", CONTROL_COMMAND)]),
        row(picker(PickerKind::Favourites, None), &[("b", COMMAND)], &[("b", COMMAND)]),
        row(KeyCommand::ToggleSelect, &[("Space", &[]), ("Insert", &[])], &[("Space", &[])]),
        row(
            mask(MaskMode::Add),
            &[("=", COMMAND), ("+", &[]), ("+", SHIFT)],
            &[("=", COMMAND), ("+", &[]), ("+", SHIFT)],
        ),
        row(
            mask(MaskMode::Remove),
            &[("-", COMMAND), ("-", &[]), ("-", SHIFT)],
            &[("-", COMMAND), ("-", &[]), ("-", SHIFT)],
        ),
        row(select(SelectHow::Sweep { to: CursorMove::Previous }), &[("ArrowUp", SHIFT)], &[("ArrowUp", SHIFT)]),
        row(select(SelectHow::Sweep { to: CursorMove::Next }), &[("ArrowDown", SHIFT)], &[("ArrowDown", SHIFT)]),
        row(select(SelectHow::All), &[("a", COMMAND)], &[("a", COMMAND)]),
        row(select(SelectHow::None), &[("a", SHIFT_COMMAND)], &[("a", SHIFT_COMMAND)]),
        row(select(SelectHow::Invert), &[("i", SHIFT_COMMAND), ("*", &[])], &[("i", SHIFT_COMMAND)]),
        row(select(SelectHow::SameExtension), &[("=", CONTROL_COMMAND)], &[("=", CONTROL_COMMAND)]),
        row(select(SelectHow::Restore), &[("r", CONTROL_COMMAND)], &[("r", CONTROL_COMMAND)]),
        row(KeyCommand::SizeFolders { which: SizeScope::All }, &[("Enter", OPTION_SHIFT)], &[("Enter", OPTION_SHIFT)]),
        row(KeyCommand::CancelSizing, &[("Escape", &[])], &[("Escape", &[])]),
        row(
            KeyCommand::SortBy { key: SortKey::Name },
            &[("1", CONTROL_OPTION_COMMAND)],
            &[("1", CONTROL_OPTION_COMMAND)],
        ),
        row(
            KeyCommand::SortBy { key: SortKey::Extension },
            &[("2", CONTROL_OPTION_COMMAND)],
            &[("2", CONTROL_OPTION_COMMAND)],
        ),
        row(
            KeyCommand::SortBy { key: SortKey::Size },
            &[("6", CONTROL_OPTION_COMMAND)],
            &[("6", CONTROL_OPTION_COMMAND)],
        ),
        row(
            KeyCommand::SortBy { key: SortKey::Modified },
            &[("5", CONTROL_OPTION_COMMAND)],
            &[("5", CONTROL_OPTION_COMMAND)],
        ),
        row(KeyCommand::OpenSettings, &[(",", COMMAND)], &[(",", COMMAND)]),
        row(KeyCommand::UserMenu, &[("F2", &[]), ("u", SHIFT_COMMAND)], &[("u", SHIFT_COMMAND)]),
        row(operation("make-file")?, &[("F4", SHIFT), ("n", CONTROL_COMMAND)], &[("n", CONTROL_COMMAND)]),
        row(operation("copy")?, &[("F5", &[]), ("c", SHIFT_COMMAND)], &[("c", SHIFT_COMMAND)]),
        row(operation("copy-as")?, &[("F5", SHIFT), ("d", COMMAND)], &[("d", COMMAND)]),
        row(operation("move")?, &[("F6", &[]), ("m", SHIFT_COMMAND)], &[("m", SHIFT_COMMAND)]),
        row(operation("rename")?, &[("F6", SHIFT), ("r", COMMAND)], &[("r", COMMAND)]),
        row(operation("make-folder")?, &[("F7", &[]), ("n", SHIFT_COMMAND)], &[("n", SHIFT_COMMAND)]),
        row(operation("trash")?, &[("F8", &[]), ("Delete", &[]), ("Backspace", COMMAND)], &[("Backspace", COMMAND)]),
        row(
            operation("delete")?,
            &[("F8", SHIFT), ("Delete", SHIFT), ("Backspace", OPTION_COMMAND)],
            &[("Backspace", OPTION_COMMAND)],
        ),
        row(KeyCommand::ShowMenu, &[("F9", &[])], &[]),
        row(KeyCommand::Quit, &[("F10", &[])], &[]),
        row(KeyCommand::ContextMenu, &[("F10", SHIFT)], &[("Enter", CONTROL)]),
        row(KeyCommand::EjectZone, &[("e", COMMAND)], &[("e", COMMAND)]),
        row(KeyCommand::OpenPalette, &[("p", SHIFT_COMMAND)], &[("p", SHIFT_COMMAND)]),
        row(KeyCommand::ToggleHidden, &[(".", SHIFT_COMMAND)], &[(".", SHIFT_COMMAND)]),
        row(KeyCommand::QuickFilter, &[("f", COMMAND)], &[("f", COMMAND)]),
    ])
}

/// The keys of the two layouts while the viewer is open.
fn viewer_table() -> Vec<Row> {
    vec![
        viewer_row(
            ViewerAct::Close,
            &[("Escape", &[]), ("F3", &[]), ("y", COMMAND)],
            &[("Escape", &[]), ("y", COMMAND)],
        ),
        viewer_row(ViewerAct::Rendered, &[("1", &[])], &[("1", &[])]),
        viewer_row(ViewerAct::Text, &[("2", &[])], &[("2", &[])]),
        viewer_row(ViewerAct::Hex, &[("3", &[])], &[("3", &[])]),
        viewer_row(ViewerAct::Info, &[("4", &[])], &[("4", &[])]),
        viewer_row(ViewerAct::Reload, &[("r", COMMAND)], &[("r", COMMAND)]),
        viewer_row(
            ViewerAct::ZoomIn,
            &[("=", COMMAND), ("+", &[]), ("+", SHIFT)],
            &[("=", COMMAND), ("+", &[]), ("+", SHIFT)],
        ),
        viewer_row(ViewerAct::ZoomOut, &[("-", COMMAND), ("-", &[])], &[("-", COMMAND), ("-", &[])]),
        viewer_row(ViewerAct::ActualSize, &[("0", COMMAND)], &[("0", COMMAND)]),
        viewer_row(ViewerAct::Fit, &[("9", COMMAND)], &[("9", COMMAND)]),
        viewer_row(ViewerAct::RotateRight, &[("r", &[])], &[("r", &[])]),
        viewer_row(ViewerAct::RotateLeft, &[("r", SHIFT)], &[("r", SHIFT)]),
        viewer_row(ViewerAct::Next, &[("n", &[])], &[("n", &[])]),
        viewer_row(ViewerAct::Previous, &[("p", &[])], &[("p", &[])]),
        viewer_row(ViewerAct::Mark, &[("m", &[]), ("Insert", &[])], &[("m", &[])]),
        viewer_row(ViewerAct::Slideshow, &[("s", &[])], &[("s", &[])]),
        viewer_row(ViewerAct::Wrap, &[("w", &[])], &[("w", &[])]),
        viewer_row(ViewerAct::Encoding, &[("e", &[])], &[("e", &[])]),
        viewer_row(ViewerAct::Find, &[("f", COMMAND), ("F7", &[])], &[("f", COMMAND)]),
        viewer_row(ViewerAct::FindNext, &[("g", COMMAND)], &[("g", COMMAND)]),
        viewer_row(ViewerAct::FindPrevious, &[("g", SHIFT_COMMAND)], &[("g", SHIFT_COMMAND)]),
        viewer_row(ViewerAct::GoTo, &[("l", COMMAND)], &[("l", COMMAND)]),
        viewer_row(ViewerAct::SelectAll, &[("a", COMMAND)], &[("a", COMMAND)]),
        viewer_row(ViewerAct::Copy, &[("c", COMMAND)], &[("c", COMMAND)]),
        viewer_row(ViewerAct::Outline, &[("o", &[])], &[("o", &[])]),
        viewer_row(ViewerAct::Back, &[("[", COMMAND)], &[("[", COMMAND)]),
        viewer_row(ViewerAct::QuickLook, &[("Space", &[])], &[("Space", &[])]),
    ]
}

/// One preset: the table's keys of one layout, as a keymap of each context.
fn preset(id: &'static str, keys: fn(&Row) -> &'static [Key]) -> Result<Preset, DescriptorError> {
    let mut table = table()?;
    table.extend(viewer_table());
    let mut keymaps = Vec::new();
    for context in KeyContext::ALL {
        let mut bindings = Vec::new();
        for row in table.iter().filter(|row| row.context == context) {
            for (key, modifiers) in keys(row) {
                let chord =
                    KeyChord::new(key, modifiers).map_err(|_| DescriptorError::Provision { key: (*key).to_owned() })?;
                bindings.push(KeyBinding { chord, command: row.command.clone() });
            }
        }
        keymaps.push(Keymap { context, bindings });
    }
    Ok(Preset { id, keymaps })
}

/// The classic two-panel layout: the function keys and their command-key twins.
pub(crate) fn classic() -> Result<Preset, DescriptorError> {
    preset(CLASSIC, |row| row.classic)
}

/// The Mac layout: the command-key chords only, and `⌃Enter` for the context menu.
pub(crate) fn mac() -> Result<Preset, DescriptorError> {
    preset(MAC, |row| row.mac)
}

#[cfg(test)]
mod tests {
    use commander_core::{KeyContext, ViewerAct, core_commands};

    use super::*;
    use crate::reserved::reserved;

    fn bindings(preset: &Preset) -> &[KeyBinding] {
        preset.bindings(KeyContext::Panels)
    }

    /// The preset as `(label, command)` pairs.
    fn pairs(preset: &Preset) -> Vec<(String, KeyCommand)> {
        bindings(preset).iter().map(|binding| (binding.chord.label(), binding.command.clone())).collect()
    }

    fn pair(label: &str, command: &KeyCommand) -> (String, KeyCommand) {
        (label.to_owned(), command.clone())
    }

    fn sort(key: SortKey) -> KeyCommand {
        KeyCommand::SortBy { key }
    }

    fn run(name: &str) -> KeyCommand {
        operation(name).unwrap()
    }

    mod negative {
        use super::*;

        fn presets() -> [Preset; 2] {
            [classic().unwrap(), mac().unwrap()]
        }

        #[test]
        fn no_preset_binds_a_chord_twice_in_a_context() {
            for (preset, context) in presets().iter().flat_map(|preset| KeyContext::ALL.map(|at| (preset, at))) {
                let list = preset.bindings(context);
                for (at, binding) in list.iter().enumerate() {
                    assert!(
                        list[..at].iter().all(|earlier| earlier.chord != binding.chord),
                        "{} binds {} twice",
                        preset.id,
                        binding.chord.label()
                    );
                }
            }
        }

        #[test]
        fn no_preset_binds_a_reserved_chord() {
            let reserved = reserved().unwrap();
            for preset in presets() {
                for binding in KeyContext::ALL.iter().flat_map(|context| preset.bindings(*context)) {
                    assert!(!reserved.contains(&binding.chord), "{} binds {}", preset.id, binding.chord.label());
                }
            }
        }

        #[test]
        fn no_preset_binds_option_with_a_character_that_is_not_a_digit() {
            for preset in presets() {
                for binding in bindings(&preset) {
                    let mut key = binding.chord.key().chars();
                    let typed = matches!((key.next(), key.next()), (Some(only), None) if !only.is_ascii_digit());
                    let option = binding.chord.modifiers().contains(&Modifier::Option);
                    assert!(!(typed && option), "{} binds {}", preset.id, binding.chord.label());
                }
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_classic_preset_is_the_table() {
            let add = mask(MaskMode::Add);
            let remove = mask(MaskMode::Remove);
            let expected = [
                pair("ArrowUp", &go(CursorMove::Previous)),
                pair("ArrowDown", &go(CursorMove::Next)),
                pair("Home", &go(CursorMove::First)),
                pair("End", &go(CursorMove::Last)),
                pair("PageUp", &go(CursorMove::PageUp)),
                pair("PageDown", &go(CursorMove::PageDown)),
                pair("Enter", &KeyCommand::Open),
                pair("⌘ArrowDown", &KeyCommand::Open),
                pair("F3", &KeyCommand::View),
                pair("⌘Y", &KeyCommand::View),
                pair("⌃⌘V", &KeyCommand::QuickView),
                pair("⇧F3", &KeyCommand::QuickView),
                pair("Backspace", &KeyCommand::OpenParent),
                pair("⌘ArrowUp", &KeyCommand::OpenParent),
                pair("Tab", &KeyCommand::SwitchPanel),
                pair("⌘[", &KeyCommand::GoBack),
                pair("⌘]", &KeyCommand::GoForward),
                pair("⌘\\", &KeyCommand::OpenPlace { place: Place::Root }),
                pair("⇧⌘H", &KeyCommand::OpenPlace { place: Place::Home }),
                pair("⇧⌘D", &KeyCommand::OpenPlace { place: Place::Desktop }),
                pair("⇧⌘O", &KeyCommand::OpenPlace { place: Place::Documents }),
                pair("⌥⌘ArrowRight", &KeyCommand::OpenInOther),
                pair("⌥⌘ArrowLeft", &KeyCommand::OpenInOther),
                pair("⌘U", &KeyCommand::SwapPanels),
                pair("⌥⌘ArrowDown", &KeyCommand::MirrorPanel),
                pair("⌃⌘L", &KeyCommand::ToggleLinked),
                pair("⇧⌘G", &KeyCommand::GoToFolder),
                pair("⌥ArrowDown", &picker(PickerKind::History, None)),
                pair("⇧⌘R", &picker(PickerKind::Recent, None)),
                pair("⌥F1", &picker(PickerKind::Places, Some(PanelId::Left))),
                pair("⌥F2", &picker(PickerKind::Places, Some(PanelId::Right))),
                pair("⌃⌘T", &KeyCommand::AddFavourite { both: false }),
                pair("⌘B", &picker(PickerKind::Favourites, None)),
                pair("Space", &KeyCommand::ToggleSelect),
                pair("Insert", &KeyCommand::ToggleSelect),
                pair("⌘=", &add),
                pair("+", &add),
                pair("⇧+", &add),
                pair("⌘-", &remove),
                pair("-", &remove),
                pair("⇧-", &remove),
                pair("⇧ArrowUp", &select(SelectHow::Sweep { to: CursorMove::Previous })),
                pair("⇧ArrowDown", &select(SelectHow::Sweep { to: CursorMove::Next })),
                pair("⌘A", &select(SelectHow::All)),
                pair("⇧⌘A", &select(SelectHow::None)),
                pair("⇧⌘I", &select(SelectHow::Invert)),
                pair("*", &select(SelectHow::Invert)),
                pair("⌃⌘=", &select(SelectHow::SameExtension)),
                pair("⌃⌘R", &select(SelectHow::Restore)),
                pair("⌥⇧Enter", &KeyCommand::SizeFolders { which: SizeScope::All }),
                pair("Escape", &KeyCommand::CancelSizing),
                pair("⌃⌥⌘1", &sort(SortKey::Name)),
                pair("⌃⌥⌘2", &sort(SortKey::Extension)),
                pair("⌃⌥⌘6", &sort(SortKey::Size)),
                pair("⌃⌥⌘5", &sort(SortKey::Modified)),
                pair("⌘,", &KeyCommand::OpenSettings),
                pair("F2", &KeyCommand::UserMenu),
                pair("⇧⌘U", &KeyCommand::UserMenu),
                pair("⇧F4", &run("make-file")),
                pair("⌃⌘N", &run("make-file")),
                pair("F5", &run("copy")),
                pair("⇧⌘C", &run("copy")),
                pair("⇧F5", &run("copy-as")),
                pair("⌘D", &run("copy-as")),
                pair("F6", &run("move")),
                pair("⇧⌘M", &run("move")),
                pair("⇧F6", &run("rename")),
                pair("⌘R", &run("rename")),
                pair("F7", &run("make-folder")),
                pair("⇧⌘N", &run("make-folder")),
                pair("F8", &run("trash")),
                pair("Delete", &run("trash")),
                pair("⌘Backspace", &run("trash")),
                pair("⇧F8", &run("delete")),
                pair("⇧Delete", &run("delete")),
                pair("⌥⌘Backspace", &run("delete")),
                pair("F9", &KeyCommand::ShowMenu),
                pair("F10", &KeyCommand::Quit),
                pair("⇧F10", &KeyCommand::ContextMenu),
                pair("⌘E", &KeyCommand::EjectZone),
                pair("⇧⌘P", &KeyCommand::OpenPalette),
                pair("⇧⌘.", &KeyCommand::ToggleHidden),
                pair("⌘F", &KeyCommand::QuickFilter),
            ];
            assert_eq!(pairs(&classic().unwrap()), expected);
        }

        #[test]
        fn the_mac_preset_is_the_table() {
            let add = mask(MaskMode::Add);
            let remove = mask(MaskMode::Remove);
            let expected = [
                pair("ArrowUp", &go(CursorMove::Previous)),
                pair("ArrowDown", &go(CursorMove::Next)),
                pair("Home", &go(CursorMove::First)),
                pair("End", &go(CursorMove::Last)),
                pair("PageUp", &go(CursorMove::PageUp)),
                pair("PageDown", &go(CursorMove::PageDown)),
                pair("Enter", &KeyCommand::Open),
                pair("⌘ArrowDown", &KeyCommand::Open),
                pair("⌘O", &KeyCommand::Open),
                pair("⌘Y", &KeyCommand::View),
                pair("⌃⌘V", &KeyCommand::QuickView),
                pair("⌘ArrowUp", &KeyCommand::OpenParent),
                pair("Tab", &KeyCommand::SwitchPanel),
                pair("⌘[", &KeyCommand::GoBack),
                pair("⌘]", &KeyCommand::GoForward),
                pair("⌘\\", &KeyCommand::OpenPlace { place: Place::Root }),
                pair("⇧⌘H", &KeyCommand::OpenPlace { place: Place::Home }),
                pair("⇧⌘D", &KeyCommand::OpenPlace { place: Place::Desktop }),
                pair("⇧⌘O", &KeyCommand::OpenPlace { place: Place::Documents }),
                pair("⌥⌘ArrowRight", &KeyCommand::OpenInOther),
                pair("⌥⌘ArrowLeft", &KeyCommand::OpenInOther),
                pair("⌘U", &KeyCommand::SwapPanels),
                pair("⌥⌘ArrowDown", &KeyCommand::MirrorPanel),
                pair("⌃⌘L", &KeyCommand::ToggleLinked),
                pair("⇧⌘G", &KeyCommand::GoToFolder),
                pair("⌥ArrowDown", &picker(PickerKind::History, None)),
                pair("⇧⌘R", &picker(PickerKind::Recent, None)),
                pair("⌃⌘T", &KeyCommand::AddFavourite { both: false }),
                pair("⌘B", &picker(PickerKind::Favourites, None)),
                pair("Space", &KeyCommand::ToggleSelect),
                pair("⌘=", &add),
                pair("+", &add),
                pair("⇧+", &add),
                pair("⌘-", &remove),
                pair("-", &remove),
                pair("⇧-", &remove),
                pair("⇧ArrowUp", &select(SelectHow::Sweep { to: CursorMove::Previous })),
                pair("⇧ArrowDown", &select(SelectHow::Sweep { to: CursorMove::Next })),
                pair("⌘A", &select(SelectHow::All)),
                pair("⇧⌘A", &select(SelectHow::None)),
                pair("⇧⌘I", &select(SelectHow::Invert)),
                pair("⌃⌘=", &select(SelectHow::SameExtension)),
                pair("⌃⌘R", &select(SelectHow::Restore)),
                pair("⌥⇧Enter", &KeyCommand::SizeFolders { which: SizeScope::All }),
                pair("Escape", &KeyCommand::CancelSizing),
                pair("⌃⌥⌘1", &sort(SortKey::Name)),
                pair("⌃⌥⌘2", &sort(SortKey::Extension)),
                pair("⌃⌥⌘6", &sort(SortKey::Size)),
                pair("⌃⌥⌘5", &sort(SortKey::Modified)),
                pair("⌘,", &KeyCommand::OpenSettings),
                pair("⇧⌘U", &KeyCommand::UserMenu),
                pair("⌃⌘N", &run("make-file")),
                pair("⇧⌘C", &run("copy")),
                pair("⌘D", &run("copy-as")),
                pair("⇧⌘M", &run("move")),
                pair("⌘R", &run("rename")),
                pair("⇧⌘N", &run("make-folder")),
                pair("⌘Backspace", &run("trash")),
                pair("⌥⌘Backspace", &run("delete")),
                pair("⌃Enter", &KeyCommand::ContextMenu),
                pair("⌘E", &KeyCommand::EjectZone),
                pair("⇧⌘P", &KeyCommand::OpenPalette),
                pair("⇧⌘.", &KeyCommand::ToggleHidden),
                pair("⌘F", &KeyCommand::QuickFilter),
            ];
            assert_eq!(pairs(&mac().unwrap()), expected);
        }

        fn act(act: ViewerAct) -> KeyCommand {
            KeyCommand::Viewer { act }
        }

        #[test]
        fn the_viewers_keys_are_the_table() {
            let keys = |preset: &Preset| -> Vec<(String, KeyCommand)> {
                let bindings = preset.bindings(KeyContext::Viewer).iter();
                bindings.map(|binding| (binding.chord.label(), binding.command.clone())).collect()
            };
            let close = act(ViewerAct::Close);
            let mark = act(ViewerAct::Mark);
            let rest = [
                pair("1", &act(ViewerAct::Rendered)),
                pair("2", &act(ViewerAct::Text)),
                pair("3", &act(ViewerAct::Hex)),
                pair("4", &act(ViewerAct::Info)),
                pair("⌘R", &act(ViewerAct::Reload)),
                pair("⌘=", &act(ViewerAct::ZoomIn)),
                pair("+", &act(ViewerAct::ZoomIn)),
                pair("⇧+", &act(ViewerAct::ZoomIn)),
                pair("⌘-", &act(ViewerAct::ZoomOut)),
                pair("-", &act(ViewerAct::ZoomOut)),
                pair("⌘0", &act(ViewerAct::ActualSize)),
                pair("⌘9", &act(ViewerAct::Fit)),
                pair("R", &act(ViewerAct::RotateRight)),
                pair("⇧R", &act(ViewerAct::RotateLeft)),
                pair("N", &act(ViewerAct::Next)),
                pair("P", &act(ViewerAct::Previous)),
                pair("M", &mark),
            ];
            let last = [
                pair("S", &act(ViewerAct::Slideshow)),
                pair("W", &act(ViewerAct::Wrap)),
                pair("E", &act(ViewerAct::Encoding)),
                pair("⌘F", &act(ViewerAct::Find)),
            ];
            let again = [
                pair("⌘G", &act(ViewerAct::FindNext)),
                pair("⇧⌘G", &act(ViewerAct::FindPrevious)),
                pair("⌘L", &act(ViewerAct::GoTo)),
                pair("⌘A", &act(ViewerAct::SelectAll)),
                pair("⌘C", &act(ViewerAct::Copy)),
                pair("O", &act(ViewerAct::Outline)),
                pair("⌘[", &act(ViewerAct::Back)),
                pair("Space", &act(ViewerAct::QuickLook)),
            ];
            let mut classic_keys = vec![pair("Escape", &close), pair("F3", &close), pair("⌘Y", &close)];
            classic_keys.extend(rest.clone());
            classic_keys.push(pair("Insert", &mark));
            classic_keys.extend(last.clone());
            classic_keys.push(pair("F7", &act(ViewerAct::Find)));
            classic_keys.extend(again.clone());
            let mut mac_keys = vec![pair("Escape", &close), pair("⌘Y", &close)];
            mac_keys.extend(rest);
            mac_keys.extend(last);
            mac_keys.extend(again);
            assert_eq!(keys(&classic().unwrap()), classic_keys);
            assert_eq!(keys(&mac().unwrap()), mac_keys);
        }

        #[test]
        fn every_act_of_the_viewer_has_a_key_in_both_presets() {
            let acts = core_commands().into_iter().filter(|command| command.at == KeyContext::Viewer);
            let presets = [classic().unwrap(), mac().unwrap()];
            for command in acts {
                for preset in &presets {
                    let bound = preset.bindings(KeyContext::Viewer).iter().any(|key| key.command == command.command);
                    assert!(bound, "{} binds no key to {}", preset.id, command.id);
                }
            }
        }

        #[test]
        fn no_preset_binds_a_plain_slash() {
            for preset in [classic().unwrap(), mac().unwrap()] {
                assert!(bindings(&preset).iter().all(|binding| binding.chord.label() != "/"), "{} binds /", preset.id);
            }
        }

        #[test]
        fn every_classic_function_key_command_but_five_has_a_command_chord() {
            let preset = classic().unwrap();
            // The places of one panel are the classic layout's alone: Places… opens them for the active panel.
            let excepted = ["F9", "F10", "⇧F10", "⌥F1", "⌥F2"];
            for binding in bindings(&preset).iter().filter(|binding| binding.chord.is_function_key()) {
                if excepted.contains(&binding.chord.label().as_str()) {
                    continue;
                }
                let twin = bindings(&preset).iter().any(|other| {
                    other.command == binding.command && other.chord.modifiers().contains(&Modifier::Command)
                });
                assert!(twin, "{} has no command chord", binding.chord.label());
            }
        }
    }
}
