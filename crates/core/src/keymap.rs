//! The default keymap as data: which key does what, before any module adds its own.

use serde::Serialize;
use ts_rs::TS;

use crate::ids::ActionId;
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
    /// Runs a module's action.
    RunAction {
        /// The action to run.
        action: ActionId,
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

/// The browsing keys: ArrowUp/ArrowDown (previous/next), Home/End (first/last), Enter (open), Tab (switch panel),
/// Space (toggle the selection). The engine adds the modules' declared keys.
pub fn default_keymap() -> Vec<KeyBinding> {
    // A literal key without whitespace always forms a chord; the length test below would catch a dropped binding.
    let browse =
        |key: &str, command: KeyCommand| KeyChord::new(key, &[]).ok().map(|chord| KeyBinding { chord, command });
    let go = |to: CursorMove| KeyCommand::MoveCursor { to };
    [
        browse("ArrowUp", go(CursorMove::Previous)),
        browse("ArrowDown", go(CursorMove::Next)),
        browse("Home", go(CursorMove::First)),
        browse("End", go(CursorMove::Last)),
        browse("Enter", KeyCommand::Open),
        browse("Tab", KeyCommand::SwitchPanel),
        browse("Space", KeyCommand::ToggleSelect),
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
            let chord = KeyChord::new(key, &[]).unwrap();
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
            assert_eq!(default_keymap().len(), 7);
        }

        #[test]
        fn key_command_serializes_internally_tagged() {
            let go = KeyCommand::MoveCursor { to: CursorMove::Next };
            assert_eq!(serde_json::to_string(&go).unwrap(), r#"{"kind":"move-cursor","to":{"kind":"next"}}"#);
            assert_eq!(serde_json::to_string(&KeyCommand::ToggleSelect).unwrap(), r#"{"kind":"toggle-select"}"#);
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
