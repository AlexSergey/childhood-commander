//! Key contexts, presets and the user's changes: the keymap as data, merged by pure functions.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::keymap::{KeyBinding, KeyChord, KeyCommand};
use crate::settings::SettingKey;
use crate::text::{Text, TextArg};
use crate::texts::{KEYS_DROPPED_TWICE, KEYS_DROPPED_UNKNOWN, core_text};

/// Where a keymap applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum KeyContext {
    /// The two panels.
    Panels,
    /// The viewer, while it is open.
    Viewer,
}

impl KeyContext {
    /// Every context, in the key editor's order.
    pub const ALL: [Self; 2] = [Self::Panels, Self::Viewer];
}

/// The bindings of one context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymap {
    /// Where the bindings apply.
    pub context: KeyContext,
    /// The bindings, in order.
    pub bindings: Vec<KeyBinding>,
}

/// A named set of keymaps, one per context at most.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    /// The id: an option of the preset setting.
    pub id: &'static str,
    /// The keymaps, one per context.
    pub keymaps: Vec<Keymap>,
}

impl Preset {
    /// The bindings of `context`; empty when the preset has none.
    pub fn bindings(&self, context: KeyContext) -> &[KeyBinding] {
        self.keymaps.iter().find(|keymap| keymap.context == context).map_or(&[], |keymap| keymap.bindings.as_slice())
    }
}

/// What a module provides when it owns the keymap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymaps {
    /// The presets the user picks from.
    pub presets: Vec<Preset>,
    /// The chords macOS keeps for itself; the app may never get them.
    pub reserved: Vec<KeyChord>,
    /// The setting that holds the chosen preset's id.
    pub preset_setting: SettingKey,
    /// The hidden setting that holds the user's changes.
    pub changes_setting: SettingKey,
    /// The hidden setting that says whether the one-time notice was shown.
    pub notice_setting: SettingKey,
}

/// One change of the user's: `command: None` frees the chord.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyChange {
    /// Where the change applies.
    pub context: KeyContext,
    /// The chord changed.
    pub chord: KeyChord,
    /// What the chord runs now; `None` frees it.
    pub command: Option<KeyCommand>,
}

/// A binding that was left out, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dropped {
    /// A change runs an action no module declares, or a user command that is gone.
    UnknownCommand {
        /// The chord of the change.
        chord: KeyChord,
        /// The command that is gone.
        command: KeyCommand,
    },
    /// Two changes bind the chord (a hand-edited file); the first is kept.
    Twice {
        /// The chord bound twice.
        chord: KeyChord,
    },
}

impl Dropped {
    /// `core.keys.dropped.unknown` or `core.keys.dropped.twice`, with the chord as `{chord}`.
    pub fn text(&self) -> Text {
        let (key, chord) = match self {
            Self::UnknownCommand { chord, .. } => (KEYS_DROPPED_UNKNOWN, chord),
            Self::Twice { chord } => (KEYS_DROPPED_TWICE, chord),
        };
        core_text(key).with("chord", TextArg::Text(chord.label()))
    }
}

/// The keymap of one context after the user's changes, and what was left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergedKeymap {
    /// The bindings, in order.
    pub bindings: Vec<KeyBinding>,
    /// What was left out of the changes.
    pub dropped: Vec<Dropped>,
}

/// Whether the system's function-key preference sends F1 to F12 to the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum FunctionKeys {
    /// F1 to F12 reach the app as they are.
    Standard,
    /// F1 to F12 are the media keys; the app gets them with Fn.
    Media,
}

/// Merges one context. `base` (the preset's bindings, or `default_keymap()`) in order, a base binding whose command
/// is not `known` left out silently; then `changes` (the user's, of the same context) in order: a second change of a
/// chord already changed is `Dropped::Twice` and skipped; a command not `known` is `Dropped::UnknownCommand` and
/// skipped; `Some(command)` replaces the chord's binding in place or appends it; `None` removes it. Then, for each
/// `(command, chords)` of `defaults` in order whose command is named by no base binding and no change, each chord
/// not yet bound and not named by a change is appended.
pub fn merge_keymap(
    base: &[KeyBinding],
    changes: &[KeyChange],
    defaults: &[(KeyCommand, Vec<KeyChord>)],
    known: &dyn Fn(&KeyCommand) -> bool,
) -> MergedKeymap {
    let mut bindings: Vec<KeyBinding> = base.iter().filter(|binding| known(&binding.command)).cloned().collect();
    let mut dropped = Vec::new();
    let mut seen: Vec<&KeyChord> = Vec::new();
    for change in changes {
        if seen.contains(&&change.chord) {
            dropped.push(Dropped::Twice { chord: change.chord.clone() });
            continue;
        }
        seen.push(&change.chord);
        let position = bindings.iter().position(|binding| binding.chord == change.chord);
        match (&change.command, position) {
            (Some(command), _) if !known(command) => {
                dropped.push(Dropped::UnknownCommand { chord: change.chord.clone(), command: command.clone() });
            }
            (Some(command), Some(at)) => bindings[at].command = command.clone(),
            (Some(command), None) => {
                bindings.push(KeyBinding { chord: change.chord.clone(), command: command.clone() });
            }
            (None, Some(at)) => {
                bindings.remove(at);
            }
            (None, None) => {}
        }
    }
    for (command, chords) in defaults {
        let named = base.iter().any(|binding| binding.command == *command)
            || changes.iter().any(|change| change.command.as_ref() == Some(command));
        if named {
            continue;
        }
        for chord in chords {
            let free = bindings.iter().all(|binding| binding.chord != *chord)
                && changes.iter().all(|change| change.chord != *chord);
            if free {
                bindings.push(KeyBinding { chord: chord.clone(), command: command.clone() });
            }
        }
    }
    MergedKeymap { bindings, dropped }
}

/// The command `chord` runs in `bindings` when it is not `command`; `None` when the chord is free or already runs
/// `command`.
pub fn chord_taken(bindings: &[KeyBinding], chord: &KeyChord, command: &KeyCommand) -> Option<KeyCommand> {
    bindings
        .iter()
        .find(|binding| binding.chord == *chord && binding.command != *command)
        .map(|binding| binding.command.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::core_commands;
    use crate::ids::ActionId;
    use crate::keymap::{Modifier, ViewerAct};
    use crate::mask_question::MaskMode;

    fn chord(key: &str) -> KeyChord {
        KeyChord::new(key, &[]).unwrap()
    }

    fn action(id: &str) -> KeyCommand {
        KeyCommand::RunAction { action: ActionId::parse(id).unwrap() }
    }

    fn bind(key: &str, command: KeyCommand) -> KeyBinding {
        KeyBinding { chord: chord(key), command }
    }

    fn change(key: &str, command: Option<KeyCommand>) -> KeyChange {
        KeyChange { context: KeyContext::Panels, chord: chord(key), command }
    }

    fn everything_known(_: &KeyCommand) -> bool {
        true
    }

    fn chords(merged: &MergedKeymap) -> Vec<&str> {
        merged.bindings.iter().map(|binding| binding.chord.key()).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_viewer_change_in_the_panels_context_is_left_out() {
            let close = KeyCommand::Viewer { act: ViewerAct::Close };
            let known = |command: &KeyCommand| {
                core_commands().iter().any(|core| core.command == *command && core.at == KeyContext::Panels)
            };
            let merged = merge_keymap(&[], &[change("F3", Some(close.clone()))], &[], &known);
            assert_eq!(merged.bindings, Vec::new());
            assert_eq!(merged.dropped, [Dropped::UnknownCommand { chord: chord("F3"), command: close }]);
        }

        #[test]
        fn a_change_to_an_unknown_action_is_dropped_and_reported() {
            let gone = action("demo.gone");
            let known = |command: &KeyCommand| *command != action("demo.gone");
            let merged =
                merge_keymap(&[bind("F2", action("demo.peek"))], &[change("F3", Some(gone.clone()))], &[], &known);
            assert_eq!(chords(&merged), ["F2"]);
            assert_eq!(merged.dropped, [Dropped::UnknownCommand { chord: chord("F3"), command: gone }]);
        }

        #[test]
        fn a_second_change_of_one_chord_is_dropped_as_twice() {
            let changes = [change("F2", Some(KeyCommand::Open)), change("F2", Some(KeyCommand::SwitchPanel))];
            let merged = merge_keymap(&[], &changes, &[], &everything_known);
            assert_eq!(merged.bindings, [bind("F2", KeyCommand::Open)]);
            assert_eq!(merged.dropped, [Dropped::Twice { chord: chord("F2") }]);
        }

        #[test]
        fn a_base_binding_to_an_unknown_action_is_left_out_silently() {
            let known = |command: &KeyCommand| *command != action("demo.gone");
            let base = [bind("F2", action("demo.gone")), bind("F3", KeyCommand::Open)];
            let merged = merge_keymap(&base, &[], &[], &known);
            assert_eq!(chords(&merged), ["F3"]);
            assert_eq!(merged.dropped, Vec::new());
        }

        #[test]
        fn a_default_key_already_bound_is_not_used() {
            let defaults = [(action("demo.peek"), vec![chord("F2"), chord("F4")])];
            let merged = merge_keymap(&[bind("F2", KeyCommand::Open)], &[], &defaults, &everything_known);
            assert_eq!(merged.bindings, [bind("F2", KeyCommand::Open), bind("F4", action("demo.peek"))]);
        }

        #[test]
        fn a_command_unbound_by_the_user_gets_no_default_key_back() {
            let base = [bind("F2", action("demo.peek"))];
            let defaults = [(action("demo.peek"), vec![chord("F2"), chord("F4")])];
            let merged = merge_keymap(&base, &[change("F2", None)], &defaults, &everything_known);
            assert_eq!(merged.bindings, Vec::new());
        }

        #[test]
        fn a_chord_unbound_by_the_user_is_not_given_to_another_default() {
            let base = [bind("F2", KeyCommand::Open)];
            let defaults = [(action("demo.peek"), vec![chord("F2")])];
            let merged = merge_keymap(&base, &[change("F2", None)], &defaults, &everything_known);
            assert_eq!(merged.bindings, Vec::new());
        }

        #[test]
        fn chord_taken_is_none_for_a_free_chord_and_for_the_same_command() {
            let bindings = [bind("F2", KeyCommand::Open)];
            assert_eq!(chord_taken(&bindings, &chord("F3"), &KeyCommand::Open), None);
            assert_eq!(chord_taken(&bindings, &chord("F2"), &KeyCommand::Open), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_preset_has_bindings_per_context() {
            let close = KeyCommand::Viewer { act: ViewerAct::Close };
            let preset = Preset {
                id: "one",
                keymaps: vec![
                    Keymap { context: KeyContext::Panels, bindings: vec![bind("F3", KeyCommand::View)] },
                    Keymap { context: KeyContext::Viewer, bindings: vec![bind("F3", close.clone())] },
                ],
            };
            assert_eq!(preset.bindings(KeyContext::Panels), [bind("F3", KeyCommand::View)]);
            assert_eq!(preset.bindings(KeyContext::Viewer), [bind("F3", close)]);
            assert_eq!(KeyContext::ALL, [KeyContext::Panels, KeyContext::Viewer]);
        }

        #[test]
        fn the_base_is_kept_in_order() {
            let base = [bind("F3", KeyCommand::Open), bind("F1", KeyCommand::SwitchPanel)];
            let merged = merge_keymap(&base, &[], &[], &everything_known);
            assert_eq!(merged.bindings, base);
            assert_eq!(merged.dropped, Vec::new());
        }

        #[test]
        fn a_change_rebinds_a_chord_in_place() {
            let base = [bind("F1", KeyCommand::Open), bind("F2", KeyCommand::SwitchPanel)];
            let merged = merge_keymap(&base, &[change("F1", Some(KeyCommand::Quit))], &[], &everything_known);
            assert_eq!(merged.bindings, [bind("F1", KeyCommand::Quit), bind("F2", KeyCommand::SwitchPanel)]);
        }

        #[test]
        fn a_change_binds_a_new_chord_at_the_end() {
            let base = [bind("F1", KeyCommand::Open)];
            let merged = merge_keymap(&base, &[change("F9", Some(KeyCommand::Quit))], &[], &everything_known);
            assert_eq!(chords(&merged), ["F1", "F9"]);
        }

        #[test]
        fn a_none_change_frees_the_chord() {
            let base = [bind("F1", KeyCommand::Open), bind("F2", KeyCommand::SwitchPanel)];
            let merged = merge_keymap(&base, &[change("F1", None)], &[], &everything_known);
            assert_eq!(merged.bindings, [bind("F2", KeyCommand::SwitchPanel)]);
        }

        #[test]
        fn a_free_default_key_is_appended_after_the_changes() {
            let defaults = [(action("demo.peek"), vec![chord("F4")])];
            let merged = merge_keymap(&[], &[change("F9", Some(KeyCommand::Quit))], &defaults, &everything_known);
            assert_eq!(merged.bindings, [bind("F9", KeyCommand::Quit), bind("F4", action("demo.peek"))]);
        }

        #[test]
        fn chord_taken_names_the_other_command() {
            let bindings = [bind("F2", KeyCommand::Open)];
            assert_eq!(chord_taken(&bindings, &chord("F2"), &KeyCommand::Quit), Some(KeyCommand::Open));
        }

        #[test]
        fn a_key_change_round_trips_through_json() {
            let json = r#"{"context":"panels","chord":{"key":"F5","modifiers":[]},"command":{"kind":"run-action","action":"file-operations.make-folder"}}"#;
            let parsed: KeyChange = serde_json::from_str(json).unwrap();
            assert_eq!(parsed, change("F5", Some(action("file-operations.make-folder"))));
            assert_eq!(serde_json::to_string(&parsed).unwrap(), json);
            let freed = serde_json::to_string(&change("F5", None)).unwrap();
            assert_eq!(serde_json::from_str::<KeyChange>(&freed).unwrap(), change("F5", None));
        }

        #[test]
        fn dropped_texts_name_the_chord() {
            let shifted = KeyChord::new("n", &[Modifier::Shift, Modifier::Command]).unwrap();
            let unknown = Dropped::UnknownCommand {
                chord: shifted.clone(),
                command: KeyCommand::SelectByMask { mode: MaskMode::Add },
            };
            let text = unknown.text();
            assert_eq!(text.key().as_str(), "core.keys.dropped.unknown");
            assert_eq!(text.args().get("chord"), Some(&TextArg::Text("⇧⌘N".to_owned())));
            let twice = Dropped::Twice { chord: shifted }.text();
            assert_eq!(twice.key().as_str(), "core.keys.dropped.twice");
        }
    }
}
