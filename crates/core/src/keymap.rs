//! The default keymap as data: which key does what, before any module adds its own.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{ActionId, PanelId};
use crate::mask_question::MaskMode;
use crate::panel::{CursorMove, SortKey};
use crate::picker::PickerKind;
use crate::place::Place;
use crate::selection::{SelectHow, SizeScope};
use crate::user_command::UserCommandId;

/// A modifier key, in the order macOS writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Modifier {
    /// The Control key.
    Control,
    /// The Option key.
    Option,
    /// The Shift key.
    Shift,
    /// The Command key.
    Command,
}

impl Modifier {
    fn symbol(self) -> char {
        match self {
            Self::Control => '⌃',
            Self::Option => '⌥',
            Self::Shift => '⇧',
            Self::Command => '⌘',
        }
    }
}

/// Why a key chord was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum KeyChordError {
    /// The key has no name.
    #[error("a key must not be empty")]
    EmptyKey,
    /// The key contains whitespace; `Space` is written as the word.
    #[error("`{key}` contains whitespace; write the space key as `Space`")]
    Whitespace {
        /// The refused key.
        key: String,
    },
}

/// A key as `KeyboardEvent.key` names it (`ArrowDown`, `Enter`, `F2`, `a`) with its modifiers, sorted and unique.
/// A stored or sent chord is read through `KeyChord::new`, so it is checked and its modifiers are sorted.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", try_from = "ChordParts")]
pub struct KeyChord {
    key: String,
    modifiers: Vec<Modifier>,
}

#[derive(Deserialize)]
struct ChordParts {
    key: String,
    modifiers: Vec<Modifier>,
}

impl TryFrom<ChordParts> for KeyChord {
    type Error = KeyChordError;

    fn try_from(parts: ChordParts) -> Result<Self, Self::Error> {
        Self::new(&parts.key, &parts.modifiers)
    }
}

impl KeyChord {
    /// Checks the key, then sorts and deduplicates the modifiers. A one-character key that is a letter is stored
    /// lower-case (`N` is `n`).
    pub fn new(key: &str, modifiers: &[Modifier]) -> Result<Self, KeyChordError> {
        if key.is_empty() {
            return Err(KeyChordError::EmptyKey);
        }
        if key.chars().any(char::is_whitespace) {
            return Err(KeyChordError::Whitespace { key: key.to_owned() });
        }
        let mut modifiers = modifiers.to_vec();
        modifiers.sort();
        modifiers.dedup();
        let mut letters = key.chars();
        let key = match (letters.next(), letters.next()) {
            (Some(letter), None) if letter.is_alphabetic() => key.to_lowercase(),
            _ => key.to_owned(),
        };
        Ok(Self { key, modifiers })
    }

    /// The key.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The modifiers, sorted and unique.
    pub fn modifiers(&self) -> &[Modifier] {
        &self.modifiers
    }

    /// Whether the chord has no modifier and is not a function key: it types into a field and is never a menu's key
    /// equivalent.
    pub fn is_plain(&self) -> bool {
        self.modifiers.is_empty() && !self.is_function_key()
    }

    /// Whether the key is F1 to F20.
    pub fn is_function_key(&self) -> bool {
        let number = self.key.strip_prefix('F').filter(|digits| !digits.starts_with('0'));
        number
            .filter(|digits| digits.chars().all(|digit| digit.is_ascii_digit()))
            .and_then(|digits| digits.parse::<u8>().ok())
            .is_some_and(|number| (1..=20).contains(&number))
    }

    /// The chord as the UI's `keyLabel` writes it: the modifiers in the order of macOS, then the key, a
    /// one-character key upper-cased (`⇧⌘N`, `⇧F6`, `Space`).
    pub fn label(&self) -> String {
        let mut label: String = self.modifiers.iter().map(|modifier| modifier.symbol()).collect();
        if self.key.chars().count() == 1 {
            label.push_str(&self.key.to_uppercase());
        } else {
            label.push_str(&self.key);
        }
        label
    }
}

/// What a key does. The UI turns it into the matching command on the active panel.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum KeyCommand {
    /// Moves the cursor.
    MoveCursor {
        /// Where it goes.
        to: CursorMove,
    },
    /// Selects or deselects the entry under the cursor.
    ToggleSelect,
    /// Opens the entry under the cursor.
    Open,
    /// Makes the other panel the active one.
    SwitchPanel,
    /// Lists the folder above the one the panel shows.
    OpenParent,
    /// Lists the folder the active panel showed before, by its history.
    GoBack,
    /// Lists again the folder Back left.
    GoForward,
    /// Lists a place in the active panel.
    OpenPlace {
        /// Which.
        place: Place,
    },
    /// Forgets both panels' back and forward and the recent folders.
    ClearHistory,
    /// Lists in the other panel the folder under the active panel's cursor (`..`: the parent).
    OpenInOther,
    /// Each panel lists the folder the other shows.
    SwapPanels,
    /// The other panel lists the active panel's folder.
    MirrorPanel,
    /// Links the panels, or unlinks them: a folder, the parent or the root opened in one opens in the other too.
    ToggleLinked,
    /// Asks a folder's path for the active panel and lists it.
    GoToFolder,
    /// Opens a picker: `list`, for `panel` (`None`: the active one).
    ShowPicker {
        /// The list it shows.
        list: PickerKind,
        /// The panel it is for; `None`: the active one.
        panel: Option<PanelId>,
    },
    /// Asks a name and adds the active panel's folder to the favourites; `both`: both panels' folders as one.
    AddFavourite {
        /// Both panels' folders, as one favourite.
        both: bool,
    },
    /// The UI opens its settings screen; the engine never receives it.
    OpenSettings,
    /// Runs a module's action.
    RunAction {
        /// The action to run.
        action: ActionId,
    },
    /// Asks for a mask and selects (Add) or unselects (Remove) what it matches in the active panel.
    SelectByMask {
        /// Whether the matches are added or taken away.
        mode: MaskMode,
    },
    /// Runs a selection command on the active panel.
    Select {
        /// What it does.
        how: SelectHow,
    },
    /// Computes the sizes of the active panel's folders.
    SizeFolders {
        /// Which folders.
        which: SizeScope,
    },
    /// Stops the sizing of the active panel's folders.
    CancelSizing,
    /// Sorts the active panel by a column; again, the other way round.
    SortBy {
        /// The column.
        key: SortKey,
    },
    /// Lists folders before files in both panels, or sorts them together.
    ToggleFoldersFirst,
    /// Shows or leaves out the hidden files and folders in both panels (the setting `core.panels.show-hidden`).
    ToggleHidden,
    /// The UI opens the active panel's quick filter and puts the focus in it; the engine never receives it.
    QuickFilter,
    /// Asks a mask and shows only the files of the active panel it matches.
    FilterByMask,
    /// Clears the active panel's quick filter and mask.
    ClearFilters,
    /// Counts what the selection (or the cursor's entry) holds.
    CountEntries,
    /// Lists what the folder under the cursor holds, the largest first.
    ShowBreakdown,
    /// Selects in each panel what the other lacks or holds otherwise.
    ComparePanels,
    /// Writes the names or paths of the selected entries to a text file.
    SaveSelection,
    /// Selects the entries named in the text file under the cursor.
    LoadSelection,
    /// Runs a user command on the active panel.
    RunUserCommand {
        /// The command to run.
        command: UserCommandId,
    },
    /// The UI pops up the user menu at the active panel.
    UserMenu,
    /// The UI pops up the whole menu bar as one menu at the active panel (F9).
    ShowMenu,
    /// The UI asks for the context menu of the cursor's entry and pops it up.
    ContextMenu,
    /// The UI ejects the active panel's zone (`act_on_zone`); the engine never receives it.
    EjectZone,
    /// The UI opens the command palette.
    OpenPalette,
    /// The UI opens the settings at the keys' section.
    ShowKeys,
    /// The UI turns "Let an agent control this window" on or off (`set_agent_control`); the engine never receives it.
    ToggleAgentControl,
    /// The UI turns "Write a debug journal of operations" on or off (`set_debug_journal`); the engine never receives
    /// it.
    ToggleDebugJournal,
    /// Shows or hides the button bar (the setting `commands.button-bar`).
    ToggleButtonBar,
    /// Asks whether to quit (F10); the system's Quit (⌘Q) does not ask.
    Quit,
    /// Opens the entry under the cursor in the viewer.
    View,
    /// Shows the entry under the cursor over the other panel, or stops showing it.
    QuickView,
    /// An act of the open viewer.
    Viewer {
        /// What it does.
        act: ViewerAct,
    },
}

impl KeyCommand {
    /// Whether the command starts, or asks for, an operation on the files. Chosen over the viewer, such a command only
    /// closes it: the entries it would act on were covered. A new kind must answer here.
    pub fn works_on_files(&self) -> bool {
        match self {
            // Whether an action starts an operation is its module's to know, so every action counts.
            Self::RunAction { .. } | Self::RunUserCommand { .. } | Self::SaveSelection => true,
            Self::MoveCursor { .. }
            | Self::ToggleSelect
            | Self::Open
            | Self::SwitchPanel
            | Self::OpenParent
            | Self::GoBack
            | Self::GoForward
            | Self::OpenPlace { .. }
            | Self::ClearHistory
            | Self::OpenInOther
            | Self::SwapPanels
            | Self::MirrorPanel
            | Self::ToggleLinked
            | Self::GoToFolder
            | Self::ShowPicker { .. }
            | Self::AddFavourite { .. }
            | Self::OpenSettings
            | Self::SelectByMask { .. }
            | Self::Select { .. }
            | Self::SizeFolders { .. }
            | Self::CancelSizing
            | Self::SortBy { .. }
            | Self::ToggleFoldersFirst
            | Self::ToggleHidden
            | Self::QuickFilter
            | Self::FilterByMask
            | Self::ClearFilters
            | Self::CountEntries
            | Self::ShowBreakdown
            | Self::ComparePanels
            | Self::LoadSelection
            | Self::UserMenu
            | Self::ShowMenu
            | Self::ContextMenu
            | Self::EjectZone
            | Self::OpenPalette
            | Self::ShowKeys
            | Self::ToggleAgentControl
            | Self::ToggleDebugJournal
            | Self::ToggleButtonBar
            | Self::Quit
            | Self::View
            | Self::QuickView
            | Self::Viewer { .. } => false,
        }
    }
}

/// What a key does to the open viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ViewerAct {
    /// Goes back to the panels.
    Close,
    /// Shows the file as it is meant to look.
    Rendered,
    /// Shows the file as text.
    Text,
    /// Shows the bytes of the file.
    Hex,
    /// Shows what the system knows of the file.
    Info,
    /// Reads the file from the disk again.
    Reload,
    /// Shows the picture larger.
    ZoomIn,
    /// Shows the picture smaller.
    ZoomOut,
    /// Shows a point of the picture as a point of the screen.
    ActualSize,
    /// Shows the whole picture.
    Fit,
    /// Turns the picture on the screen to the right.
    RotateRight,
    /// Turns the picture on the screen to the left.
    RotateLeft,
    /// Shows the next picture of the folder.
    Next,
    /// Shows the picture before it in the folder.
    Previous,
    /// Selects the picture shown in its panel, or takes the mark off.
    Mark,
    /// Shows the pictures of the folder one after the other.
    Slideshow,
    /// Wraps the long lines of a text, or lets them run to the side.
    Wrap,
    /// Goes to the list of the encodings a text may be read in.
    Encoding,
    /// Opens the field of the search in a text.
    Find,
    /// Goes to the next place found.
    FindNext,
    /// Goes to the place found before.
    FindPrevious,
    /// Opens the field that goes to a line, a part or an offset of a text.
    GoTo,
    /// Selects all that the mode shows.
    SelectAll,
    /// Copies what is selected to the clipboard.
    Copy,
    /// Shows the headings of a document, or hides them.
    Outline,
    /// Shows the file whose link led to the one shown.
    Back,
    /// Opens the Quick Look panel of macOS on the file shown.
    QuickLook,
}

/// The viewer's keys where no module gives a keymap: Escape closes it.
pub fn default_viewer_keymap() -> Vec<KeyBinding> {
    let close = KeyCommand::Viewer { act: ViewerAct::Close };
    KeyChord::new("Escape", &[]).ok().map(|chord| KeyBinding { chord, command: close }).into_iter().collect()
}

/// A key chord and what it does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyBinding {
    /// The keys.
    pub chord: KeyChord,
    /// What they do.
    pub command: KeyCommand,
}

/// The browsing keys: ArrowUp/ArrowDown (previous/next), Home/End (first/last), PageUp/PageDown (a page), Enter (open), Tab (switch panel),
/// Space (toggle the selection), + and Shift+ (select by mask), - and Shift- (unselect by mask), Backspace and Command+ArrowUp (go up),
/// Command+ArrowDown (open), Command+Comma (the settings screen). The engine adds the modules' declared keys.
pub fn default_keymap() -> Vec<KeyBinding> {
    // A literal key without whitespace always forms a chord; the length test below would catch a dropped binding.
    let browse =
        |key: &str, command: KeyCommand| KeyChord::new(key, &[]).ok().map(|chord| KeyBinding { chord, command });
    let with_modifiers = |key: &str, modifiers: &[Modifier], command: KeyCommand| {
        KeyChord::new(key, modifiers).ok().map(|chord| KeyBinding { chord, command })
    };
    let go = |to: CursorMove| KeyCommand::MoveCursor { to };
    [
        browse("ArrowUp", go(CursorMove::Previous)),
        browse("ArrowDown", go(CursorMove::Next)),
        browse("Home", go(CursorMove::First)),
        browse("End", go(CursorMove::Last)),
        browse("PageUp", go(CursorMove::PageUp)),
        browse("PageDown", go(CursorMove::PageDown)),
        browse("Enter", KeyCommand::Open),
        browse("Tab", KeyCommand::SwitchPanel),
        browse("Space", KeyCommand::ToggleSelect),
        browse("+", KeyCommand::SelectByMask { mode: MaskMode::Add }),
        with_modifiers("+", &[Modifier::Shift], KeyCommand::SelectByMask { mode: MaskMode::Add }),
        browse("-", KeyCommand::SelectByMask { mode: MaskMode::Remove }),
        with_modifiers("-", &[Modifier::Shift], KeyCommand::SelectByMask { mode: MaskMode::Remove }),
        browse("Backspace", KeyCommand::OpenParent),
        with_modifiers("ArrowUp", &[Modifier::Command], KeyCommand::OpenParent),
        with_modifiers("ArrowDown", &[Modifier::Command], KeyCommand::Open),
        with_modifiers(",", &[Modifier::Command], KeyCommand::OpenSettings),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn a_command_that_starts_no_operation_works_on_no_file() {
            let commands = [
                KeyCommand::MoveCursor { to: CursorMove::Next },
                KeyCommand::ToggleSelect,
                KeyCommand::Open,
                KeyCommand::SwitchPanel,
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
                KeyCommand::AddFavourite { both: false },
                KeyCommand::OpenSettings,
                KeyCommand::SelectByMask { mode: MaskMode::Add },
                KeyCommand::Select { how: SelectHow::All },
                KeyCommand::SizeFolders { which: SizeScope::All },
                KeyCommand::CancelSizing,
                KeyCommand::SortBy { key: SortKey::Name },
                KeyCommand::ToggleFoldersFirst,
                KeyCommand::ToggleHidden,
                KeyCommand::QuickFilter,
                KeyCommand::FilterByMask,
                KeyCommand::ClearFilters,
                KeyCommand::CountEntries,
                KeyCommand::ShowBreakdown,
                KeyCommand::ComparePanels,
                KeyCommand::LoadSelection,
                KeyCommand::UserMenu,
                KeyCommand::ShowMenu,
                KeyCommand::ContextMenu,
                KeyCommand::EjectZone,
                KeyCommand::OpenPalette,
                KeyCommand::ShowKeys,
                KeyCommand::ToggleAgentControl,
                KeyCommand::ToggleDebugJournal,
                KeyCommand::ToggleButtonBar,
                KeyCommand::Quit,
                KeyCommand::QuickView,
                KeyCommand::View,
                KeyCommand::Viewer { act: ViewerAct::Reload },
            ];
            for command in commands {
                assert!(!command.works_on_files(), "{command:?}");
            }
        }

        #[test]
        fn rejects_an_empty_key() {
            assert_eq!(KeyChord::new("", &[]), Err(KeyChordError::EmptyKey));
        }

        #[test]
        fn rejects_a_key_with_whitespace() {
            assert_eq!(KeyChord::new(" ", &[]), Err(KeyChordError::Whitespace { key: " ".to_owned() }));
            assert!(KeyChord::new("a b", &[Modifier::Shift]).is_err());
        }

        #[test]
        fn a_chord_with_whitespace_does_not_deserialize() {
            let result = serde_json::from_str::<KeyChord>(r#"{"key":"a b","modifiers":[]}"#);
            assert!(result.is_err());
        }

        #[test]
        fn a_sort_by_without_its_key_does_not_deserialize() {
            assert!(serde_json::from_str::<KeyCommand>(r#"{"kind":"sort-by"}"#).is_err());
        }

        #[test]
        fn the_default_keymap_binds_no_chord_twice() {
            let keymap = default_keymap();
            for (index, binding) in keymap.iter().enumerate() {
                assert!(
                    keymap[index + 1..].iter().all(|other| other.chord != binding.chord),
                    "{} is bound twice",
                    binding.chord.key()
                );
            }
        }
    }

    mod positive {
        use super::super::*;

        #[test]
        fn an_action_a_users_command_and_saving_the_selection_work_on_files() {
            let commands = [
                KeyCommand::RunAction { action: ActionId::parse("demo.peek").unwrap() },
                KeyCommand::RunUserCommand { command: UserCommandId::new(3) },
                KeyCommand::SaveSelection,
            ];
            for command in commands {
                assert!(command.works_on_files(), "{command:?}");
            }
        }

        fn command_of(key: &str) -> Option<KeyCommand> {
            command_with(key, &[])
        }

        fn command_with(key: &str, modifiers: &[Modifier]) -> Option<KeyCommand> {
            let chord = KeyChord::new(key, modifiers).unwrap();
            default_keymap().into_iter().find(|binding| binding.chord == chord).map(|binding| binding.command)
        }

        #[test]
        fn sorts_and_deduplicates_modifiers() {
            let chord = KeyChord::new("F2", &[Modifier::Command, Modifier::Shift, Modifier::Command]).unwrap();
            assert_eq!(chord.key(), "F2");
            assert_eq!(chord.modifiers(), &[Modifier::Shift, Modifier::Command]);
        }

        #[test]
        fn the_default_keymap_binds_the_browsing_keys() {
            let to = |to: CursorMove| Some(KeyCommand::MoveCursor { to });
            assert_eq!(command_of("ArrowUp"), to(CursorMove::Previous));
            assert_eq!(command_of("ArrowDown"), to(CursorMove::Next));
            assert_eq!(command_of("Home"), to(CursorMove::First));
            assert_eq!(command_of("End"), to(CursorMove::Last));
            assert_eq!(command_of("Enter"), Some(KeyCommand::Open));
            assert_eq!(command_of("Tab"), Some(KeyCommand::SwitchPanel));
            assert_eq!(command_of("Space"), Some(KeyCommand::ToggleSelect));
            assert_eq!(default_keymap().len(), 17);
        }

        #[test]
        fn plus_and_shift_plus_select_by_mask() {
            let add = Some(KeyCommand::SelectByMask { mode: MaskMode::Add });
            assert_eq!(command_of("+"), add);
            assert_eq!(command_with("+", &[Modifier::Shift]), add);
        }

        #[test]
        fn minus_and_shift_minus_unselect_by_mask() {
            let remove = Some(KeyCommand::SelectByMask { mode: MaskMode::Remove });
            assert_eq!(command_of("-"), remove);
            assert_eq!(command_with("-", &[Modifier::Shift]), remove);
        }

        #[test]
        fn select_by_mask_is_tagged_on_the_wire() {
            let add = KeyCommand::SelectByMask { mode: MaskMode::Add };
            assert_eq!(serde_json::to_string(&add).unwrap(), r#"{"kind":"select-by-mask","mode":"add"}"#);
        }

        #[test]
        fn backspace_and_command_up_open_the_parent() {
            assert_eq!(command_of("Backspace"), Some(KeyCommand::OpenParent));
            assert_eq!(command_with("ArrowUp", &[Modifier::Command]), Some(KeyCommand::OpenParent));
        }

        #[test]
        fn command_down_opens() {
            assert_eq!(command_with("ArrowDown", &[Modifier::Command]), Some(KeyCommand::Open));
            assert_eq!(command_of("ArrowDown"), Some(KeyCommand::MoveCursor { to: CursorMove::Next }));
        }

        #[test]
        fn the_default_keymap_binds_command_comma_to_open_settings() {
            assert_eq!(command_with(",", &[Modifier::Command]), Some(KeyCommand::OpenSettings));
            assert_eq!(command_of(","), None);
        }

        #[test]
        fn page_up_and_page_down_are_bound() {
            let to = |to: CursorMove| Some(KeyCommand::MoveCursor { to });
            assert_eq!(command_of("PageUp"), to(CursorMove::PageUp));
            assert_eq!(command_of("PageDown"), to(CursorMove::PageDown));
        }

        #[test]
        fn key_command_serializes_internally_tagged() {
            let go = KeyCommand::MoveCursor { to: CursorMove::Next };
            assert_eq!(serde_json::to_string(&go).unwrap(), r#"{"kind":"move-cursor","to":{"kind":"next"}}"#);
            assert_eq!(serde_json::to_string(&KeyCommand::ToggleSelect).unwrap(), r#"{"kind":"toggle-select"}"#);
            assert_eq!(serde_json::to_string(&KeyCommand::OpenSettings).unwrap(), r#"{"kind":"open-settings"}"#);
            let run = KeyCommand::RunAction { action: ActionId::parse("demo.peek").unwrap() };
            assert_eq!(serde_json::to_string(&run).unwrap(), r#"{"kind":"run-action","action":"demo.peek"}"#);
        }

        #[test]
        fn the_default_viewer_keymap_closes_with_escape() {
            let close = KeyCommand::Viewer { act: ViewerAct::Close };
            let expected = KeyBinding { chord: chord("Escape", &[]), command: close.clone() };
            assert_eq!(default_viewer_keymap(), [expected]);
            assert_eq!(serde_json::to_string(&close).unwrap(), r#"{"kind":"viewer","act":"close"}"#);
            assert_eq!(serde_json::to_string(&KeyCommand::View).unwrap(), r#"{"kind":"view"}"#);
        }

        #[test]
        fn the_same_key_with_different_modifiers_is_a_different_chord() {
            let plain = KeyChord::new("F2", &[]).unwrap();
            let shifted = KeyChord::new("F2", &[Modifier::Shift]).unwrap();
            let commanded = KeyChord::new("F2", &[Modifier::Command]).unwrap();
            assert_ne!(plain, shifted);
            assert_ne!(shifted, commanded);
            assert_eq!(shifted, KeyChord::new("F2", &[Modifier::Shift, Modifier::Shift]).unwrap());
        }

        #[test]
        fn key_chord_serializes_with_lowercase_modifiers() {
            let chord = KeyChord::new("F2", &[Modifier::Shift]).unwrap();
            assert_eq!(serde_json::to_string(&chord).unwrap(), r#"{"key":"F2","modifiers":["shift"]}"#);
        }

        fn chord(key: &str, modifiers: &[Modifier]) -> KeyChord {
            KeyChord::new(key, modifiers).unwrap()
        }

        #[test]
        fn a_letter_key_is_stored_lower_case() {
            assert_eq!(chord("N", &[Modifier::Shift, Modifier::Command]).key(), "n");
            assert_eq!(chord("F5", &[]).key(), "F5");
        }

        #[test]
        fn a_chord_deserializes_with_its_modifiers_sorted() {
            let chord: KeyChord = serde_json::from_str(r#"{"key":"N","modifiers":["command","shift"]}"#).unwrap();
            assert_eq!(chord.key(), "n");
            assert_eq!(chord.modifiers(), &[Modifier::Shift, Modifier::Command]);
        }

        #[test]
        fn every_command_round_trips_through_json() {
            let action = ActionId::parse("demo.peek").unwrap();
            let commands = [
                KeyCommand::MoveCursor { to: CursorMove::Next },
                KeyCommand::ToggleSelect,
                KeyCommand::Open,
                KeyCommand::SwitchPanel,
                KeyCommand::OpenParent,
                KeyCommand::GoBack,
                KeyCommand::GoForward,
                KeyCommand::OpenPlace { place: Place::Home },
                KeyCommand::OpenInOther,
                KeyCommand::SwapPanels,
                KeyCommand::MirrorPanel,
                KeyCommand::ToggleLinked,
                KeyCommand::GoToFolder,
                KeyCommand::OpenSettings,
                KeyCommand::RunAction { action },
                KeyCommand::SelectByMask { mode: MaskMode::Remove },
                KeyCommand::RunUserCommand { command: UserCommandId::new(3) },
                KeyCommand::UserMenu,
                KeyCommand::ShowMenu,
                KeyCommand::ContextMenu,
                KeyCommand::EjectZone,
                KeyCommand::OpenPalette,
                KeyCommand::ShowKeys,
                KeyCommand::ToggleAgentControl,
                KeyCommand::ToggleDebugJournal,
                KeyCommand::ToggleButtonBar,
                KeyCommand::Quit,
                KeyCommand::Select { how: SelectHow::All },
                KeyCommand::SizeFolders { which: SizeScope::Selection },
                KeyCommand::CancelSizing,
                KeyCommand::SortBy { key: SortKey::Modified },
                KeyCommand::ToggleFoldersFirst,
                KeyCommand::ToggleHidden,
                KeyCommand::QuickFilter,
                KeyCommand::FilterByMask,
                KeyCommand::ClearFilters,
                KeyCommand::CountEntries,
                KeyCommand::ShowBreakdown,
                KeyCommand::ComparePanels,
                KeyCommand::SaveSelection,
                KeyCommand::LoadSelection,
                KeyCommand::View,
                KeyCommand::QuickView,
                KeyCommand::Viewer { act: ViewerAct::Close },
                KeyCommand::Viewer { act: ViewerAct::Rendered },
                KeyCommand::Viewer { act: ViewerAct::Text },
                KeyCommand::Viewer { act: ViewerAct::Hex },
                KeyCommand::Viewer { act: ViewerAct::Info },
                KeyCommand::Viewer { act: ViewerAct::Reload },
            ];
            for command in commands {
                let json = serde_json::to_string(&command).unwrap();
                assert_eq!(serde_json::from_str::<KeyCommand>(&json).unwrap(), command, "{json}");
            }
        }

        #[test]
        fn the_selection_commands_are_tagged_on_the_wire() {
            let json = |command: KeyCommand| serde_json::to_string(&command).unwrap();
            assert_eq!(json(KeyCommand::Select { how: SelectHow::All }), r#"{"kind":"select","how":{"kind":"all"}}"#);
            assert_eq!(
                json(KeyCommand::SizeFolders { which: SizeScope::All }),
                r#"{"kind":"size-folders","which":"all"}"#
            );
            assert_eq!(json(KeyCommand::CancelSizing), r#"{"kind":"cancel-sizing"}"#);
            assert_eq!(json(KeyCommand::EjectZone), r#"{"kind":"eject-zone"}"#);
        }

        #[test]
        fn the_sort_commands_are_tagged_on_the_wire() {
            let json = |command: KeyCommand| serde_json::to_string(&command).unwrap();
            assert_eq!(json(KeyCommand::SortBy { key: SortKey::Size }), r#"{"kind":"sort-by","key":"size"}"#);
            assert_eq!(json(KeyCommand::ToggleFoldersFirst), r#"{"kind":"toggle-folders-first"}"#);
            assert_eq!(json(KeyCommand::ToggleHidden), r#"{"kind":"toggle-hidden"}"#);
            assert_eq!(json(KeyCommand::QuickFilter), r#"{"kind":"quick-filter"}"#);
            assert_eq!(json(KeyCommand::FilterByMask), r#"{"kind":"filter-by-mask"}"#);
            assert_eq!(json(KeyCommand::ClearFilters), r#"{"kind":"clear-filters"}"#);
        }

        #[test]
        fn the_agent_switch_is_tagged_on_the_wire() {
            let json = serde_json::to_string(&KeyCommand::ToggleAgentControl).unwrap();
            assert_eq!(json, r#"{"kind":"toggle-agent-control"}"#);
        }

        #[test]
        fn the_journal_switch_is_tagged_on_the_wire() {
            let json = serde_json::to_string(&KeyCommand::ToggleDebugJournal).unwrap();
            assert_eq!(json, r#"{"kind":"toggle-debug-journal"}"#);
        }

        #[test]
        fn run_user_command_is_tagged_on_the_wire() {
            let command = KeyCommand::RunUserCommand { command: UserCommandId::new(3) };
            assert_eq!(serde_json::to_string(&command).unwrap(), r#"{"kind":"run-user-command","command":3}"#);
            assert_eq!(serde_json::to_string(&KeyCommand::UserMenu).unwrap(), r#"{"kind":"user-menu"}"#);
        }

        #[test]
        fn plain_and_function_keys() {
            for key in ["a", "+", "Enter"] {
                assert!(chord(key, &[]).is_plain(), "{key}");
            }
            assert!(!chord("F5", &[]).is_plain());
            assert!(!chord("a", &[Modifier::Shift]).is_plain());
            assert!(!chord("a", &[Modifier::Command]).is_plain());
            for key in ["F1", "F5", "F20"] {
                assert!(chord(key, &[]).is_function_key(), "{key}");
            }
            for key in ["F21", "F0", "Fn", "f5", "F", "F05", "a"] {
                assert!(!chord(key, &[]).is_function_key(), "{key}");
            }
        }

        #[test]
        fn labels_follow_the_order_of_macos() {
            assert_eq!(chord("N", &[Modifier::Command, Modifier::Shift]).label(), "⇧⌘N");
            assert_eq!(chord("F6", &[Modifier::Shift]).label(), "⇧F6");
            assert_eq!(chord("Space", &[]).label(), "Space");
            let all = [Modifier::Command, Modifier::Shift, Modifier::Option, Modifier::Control];
            assert_eq!(chord("k", &all).label(), "⌃⌥⇧⌘K");
        }
    }
}
