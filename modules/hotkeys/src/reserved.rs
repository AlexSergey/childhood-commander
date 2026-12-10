//! The chords macOS keeps for itself.

use commander_core::{DescriptorError, KeyChord, Modifier};

const COMMAND: &[Modifier] = &[Modifier::Command];
const SHIFT_COMMAND: &[Modifier] = &[Modifier::Shift, Modifier::Command];
const OPTION_COMMAND: &[Modifier] = &[Modifier::Option, Modifier::Command];
const CONTROL: &[Modifier] = &[Modifier::Control];

/// The chords the system takes before the app sees them: switching apps, Spotlight, input sources, spaces, the
/// screenshots, hide, minimize and quit.
pub(crate) fn reserved() -> Result<Vec<KeyChord>, DescriptorError> {
    let chords: [(&str, &[Modifier]); 16] = [
        ("Tab", COMMAND),
        ("Tab", SHIFT_COMMAND),
        ("Space", COMMAND),
        ("Space", CONTROL),
        ("ArrowLeft", CONTROL),
        ("ArrowRight", CONTROL),
        ("ArrowUp", CONTROL),
        ("ArrowDown", CONTROL),
        ("3", SHIFT_COMMAND),
        ("4", SHIFT_COMMAND),
        ("5", SHIFT_COMMAND),
        ("h", COMMAND),
        ("h", OPTION_COMMAND),
        ("m", COMMAND),
        ("q", COMMAND),
        ("`", COMMAND),
    ];
    chords
        .into_iter()
        .map(|(key, modifiers)| {
            KeyChord::new(key, modifiers).map_err(|_| DescriptorError::Provision { key: key.to_owned() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn no_reserved_chord_is_repeated() {
            let list = reserved().unwrap();
            for (at, chord) in list.iter().enumerate() {
                assert!(list[..at].iter().all(|earlier| earlier != chord), "{} is listed twice", chord.label());
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_reserved_chords_are_the_list() {
            let labels: Vec<String> = reserved().unwrap().iter().map(KeyChord::label).collect();
            assert_eq!(
                labels,
                [
                    "⌘Tab",
                    "⇧⌘Tab",
                    "⌘Space",
                    "⌃Space",
                    "⌃ArrowLeft",
                    "⌃ArrowRight",
                    "⌃ArrowUp",
                    "⌃ArrowDown",
                    "⇧⌘3",
                    "⇧⌘4",
                    "⇧⌘5",
                    "⌘H",
                    "⌥⌘H",
                    "⌘M",
                    "⌘Q",
                    "⌘`"
                ]
            );
        }
    }
}
