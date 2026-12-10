//! The default keymap as data: which key does what, before any module adds its own.

use serde::Serialize;
use ts_rs::TS;

use crate::ids::ActionId;
use crate::mask_question::MaskMode;
use crate::panel::CursorMove;

/// A modifier key, in the order macOS writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, TS)]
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
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyChord {
    key: String,
    modifiers: Vec<Modifier>,
}

impl KeyChord {
    /// Checks the key, then sorts and deduplicates the modifiers.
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
        Ok(Self { key: key.to_owned(), modifiers })
    }

    /// The key.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The modifiers, sorted and unique.
    pub fn modifiers(&self) -> &[Modifier] {
        &self.modifiers
    }
}

/// What a key does. The UI turns it into the matching command on the active panel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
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
}

/// A key chord and what it does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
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
        fn rejects_an_empty_key() {
            assert_eq!(KeyChord::new("", &[]), Err(KeyChordError::EmptyKey));
        }

        #[test]
        fn rejects_a_key_with_whitespace() {
            assert_eq!(KeyChord::new(" ", &[]), Err(KeyChordError::Whitespace { key: " ".to_owned() }));
            assert!(KeyChord::new("a b", &[Modifier::Shift]).is_err());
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
    }
}
