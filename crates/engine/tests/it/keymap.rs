//! The engine's merged keymap through its public API: the preset setting changes it and the events follow.

use std::sync::Arc;

use crate::support::{
    KeyOwner, Setup, assert_no_event_before_the_barrier, engine_on, engine_with_keyboard, engine_with_settings,
    next_event, wait_both_ready,
};
use commander_core::{
    ActionId, CommandError, Event, FunctionKeys, KeyBinding, KeyChord, KeyCommand, KeyContext, KeyEditorView,
    KeymapEdit, LOCALE_SETTING, Modifier, SectionEditor, SettingProblem, SettingUpdate, SettingValue, Snapshot,
    StoreError, StoredSettings, Structured, UserCommandId, ViewerAct, core_commands, default_keymap,
    default_viewer_keymap, file_command_kinds,
};
use commander_testing::{FixedKeyboard, MemorySettingsStore, Node};

const TREE: &[Node<'_>] = &[Node::Folder("home")];

fn owned() -> Setup {
    let setup = engine_on(TREE, vec![Box::new(KeyOwner::new())]);
    wait_both_ready(&setup);
    setup
}

fn keys_of(bindings: &[KeyBinding]) -> Vec<&str> {
    bindings.iter().map(|binding| binding.chord.key()).collect()
}

fn peek_keys(snapshot: &Snapshot) -> Vec<&str> {
    snapshot.actions.iter().flat_map(|action| action.keys.iter().map(KeyChord::key)).collect()
}

#[cfg(test)]
fn chord(key: &str) -> KeyChord {
    KeyChord::new(key, &[]).unwrap()
}

#[cfg(test)]
fn peek() -> KeyCommand {
    KeyCommand::RunAction { action: ActionId::parse("keys.peek").unwrap() }
}

#[cfg(test)]
fn bind(key: &str, command: KeyCommand) -> KeymapEdit {
    KeymapEdit::Bind { context: KeyContext::Panels, chord: chord(key), command }
}

#[cfg(test)]
fn unbind(key: &str) -> KeymapEdit {
    KeymapEdit::Unbind { context: KeyContext::Panels, chord: chord(key) }
}

#[cfg(test)]
fn act(act: ViewerAct) -> KeyCommand {
    KeyCommand::Viewer { act }
}

#[cfg(test)]
fn bind_viewer(key: &str, command: KeyCommand) -> KeymapEdit {
    KeymapEdit::Bind { context: KeyContext::Viewer, chord: chord(key), command }
}

#[cfg(test)]
fn editor(setup: &Setup) -> KeyEditorView {
    setup.engine.key_editor().unwrap()
}

#[cfg(test)]
fn chords_of(view: &KeyEditorView, command: &KeyCommand) -> Vec<KeyChord> {
    let row = view.rows.iter().find(|row| row.command == *command).unwrap();
    row.chords.iter().map(|view| view.chord.clone()).collect()
}

#[cfg(test)]
mod negative {
    use super::*;

    #[test]
    fn a_viewer_command_bound_in_the_panels_is_refused() {
        let setup = owned();
        assert_eq!(setup.engine.edit_keymap(bind("F9", act(ViewerAct::Close))), Err(CommandError::Internal));
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn a_panel_command_bound_in_the_viewer_is_refused() {
        let setup = owned();
        assert_eq!(setup.engine.edit_keymap(bind_viewer("F9", KeyCommand::View)), Err(CommandError::Internal));
        assert_eq!(
            setup.engine.edit_keymap(bind_viewer("F9", peek())),
            Err(CommandError::UnknownAction { action: "keys.peek".to_owned() })
        );
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn a_stored_change_in_the_wrong_context_is_dropped() {
        let changes = serde_json::json!([
            {"context": "viewer", "chord": {"key": "F9", "modifiers": []}, "command": {"kind": "view"}},
            {"context": "panels", "chord": {"key": "F7", "modifiers": []},
             "command": {"kind": "viewer", "act": "close"}},
        ]);
        let mut stored = StoredSettings::default();
        stored.values.insert("keys.changes".to_owned(), SettingValue::Structured(Structured::new(changes)));
        let setup = engine_with_settings(TREE, vec![Box::new(KeyOwner::new())], MemorySettingsStore::with(stored));
        wait_both_ready(&setup);
        assert_eq!(editor(&setup).dropped.len(), 2);
        let snapshot = setup.engine.snapshot().unwrap();
        assert_eq!(keys_of(&snapshot.keymap), ["F3", "F8"]);
        assert_eq!(keys_of(&snapshot.viewer_keymap), ["Escape"]);
    }

    #[test]
    fn a_chord_taken_in_the_viewer_is_refused_there() {
        let setup = owned();
        let Err(CommandError::KeyTaken { chord: taken, command }) =
            setup.engine.edit_keymap(bind_viewer("Escape", act(ViewerAct::Text)))
        else {
            unreachable!("Escape closes the viewer")
        };
        assert_eq!((taken, command.key().as_str()), (chord("Escape"), "core.command.viewer-close.name"));
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn the_palette_lists_no_act_of_the_viewer() {
        let setup = owned();
        let lines = setup.engine.find_commands("").unwrap();
        assert!(lines.iter().any(|line| line.command == KeyCommand::View));
        assert!(!lines.iter().any(|line| matches!(line.command, KeyCommand::Viewer { .. })));
    }

    #[test]
    fn key_editor_without_a_provider_is_no_provider() {
        let setup = engine_on(TREE, Vec::new());
        assert_eq!(setup.engine.key_editor(), Err(CommandError::NotAProvider));
        assert_eq!(setup.engine.edit_keymap(KeymapEdit::Reset), Err(CommandError::NotAProvider));
    }

    #[test]
    fn bind_refuses_a_chord_of_another_command_as_key_taken() {
        let setup = owned();
        let Err(CommandError::KeyTaken { chord: taken, command }) =
            setup.engine.edit_keymap(bind("F8", KeyCommand::OpenSettings))
        else {
            unreachable!("the chord of Peek is refused")
        };
        assert_eq!((taken, command.key().as_str()), (chord("F8"), "keys.action.peek.name"));
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn bind_refuses_an_undeclared_action() {
        let setup = owned();
        let gone = KeyCommand::RunAction { action: ActionId::parse("keys.gone").unwrap() };
        assert_eq!(
            setup.engine.edit_keymap(bind("F9", gone)),
            Err(CommandError::UnknownAction { action: "keys.gone".to_owned() })
        );
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn bind_refuses_an_unknown_user_command() {
        let setup = owned();
        let command = KeyCommand::RunUserCommand { command: UserCommandId::new(9) };
        assert_eq!(setup.engine.edit_keymap(bind("F9", command)), Err(CommandError::UnknownCommand { command: 9 }));
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn bind_on_a_read_only_file_is_refused() {
        let store = MemorySettingsStore::failing_load(StoreError::NewerVersion { found: 9 });
        let setup = engine_with_settings(TREE, vec![Box::new(KeyOwner::new())], store);
        assert_eq!(setup.engine.edit_keymap(bind("F9", KeyCommand::Quit)), Err(CommandError::SettingsReadOnly));
        assert_eq!(setup.engine.edit_keymap(bind("F3", KeyCommand::OpenSettings)), Err(CommandError::SettingsReadOnly));
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn an_edit_over_a_changes_value_that_did_not_decode_is_refused_and_writes_nothing() {
        let bad = Structured::new(serde_json::json!([{"context": "panels", "chord": 7}]));
        let mut stored = StoredSettings::default();
        stored.values.insert("keys.changes".to_owned(), SettingValue::Structured(bad));
        let setup = engine_with_settings(TREE, vec![Box::new(KeyOwner::new())], MemorySettingsStore::with(stored));
        for edit in [bind("F9", KeyCommand::Quit), unbind("F8"), KeymapEdit::Reset] {
            assert_eq!(
                setup.engine.edit_keymap(edit),
                Err(CommandError::Setting(SettingProblem::WrongType { key: "keys.changes".to_owned() }))
            );
        }
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn bind_of_a_chord_already_on_the_command_writes_nothing() {
        let setup = owned();
        setup.engine.edit_keymap(bind("F3", KeyCommand::OpenSettings)).unwrap();
        setup.engine.edit_keymap(bind("F8", peek())).unwrap();
        assert_eq!(setup.store.saved(), []);
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn unbind_of_a_free_chord_writes_nothing() {
        let setup = owned();
        setup.engine.edit_keymap(unbind("F9")).unwrap();
        assert_eq!(setup.store.saved(), []);
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn an_update_of_another_setting_sends_no_keymap_changed() {
        let setup = owned();
        let locale = SettingUpdate { key: LOCALE_SETTING.to_owned(), value: SettingValue::Text("en".to_owned()) };
        setup.engine.update_setting(locale).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::SettingChanged { .. }));
        assert_no_event_before_the_barrier(&setup);
    }
}

#[cfg(test)]
mod positive {
    use super::*;

    #[test]
    fn a_chord_of_the_panels_is_free_in_the_viewer() {
        let setup = owned();
        setup.engine.edit_keymap(bind_viewer("F3", act(ViewerAct::Close))).unwrap();
        let snapshot = setup.engine.snapshot().unwrap();
        assert_eq!(keys_of(&snapshot.viewer_keymap), ["Escape", "F3"]);
        assert_eq!(keys_of(&snapshot.keymap), ["F3", "F8"]);
    }

    #[test]
    fn a_change_of_one_context_leaves_the_other() {
        let setup = owned();
        setup.engine.edit_keymap(bind_viewer("F9", act(ViewerAct::Hex))).unwrap();
        setup.engine.edit_keymap(bind("F9", KeyCommand::Quit)).unwrap();
        setup.engine.edit_keymap(bind_viewer("F10", act(ViewerAct::Text))).unwrap();
        let view = editor(&setup);
        assert_eq!(chords_of(&view, &KeyCommand::Quit), [chord("F9")]);
        assert_eq!(chords_of(&view, &act(ViewerAct::Hex)), [chord("F9")]);
        assert_eq!(chords_of(&view, &act(ViewerAct::Text)), [chord("F10")]);
        setup.engine.edit_keymap(KeymapEdit::Unbind { context: KeyContext::Viewer, chord: chord("F9") }).unwrap();
        assert_eq!(chords_of(&editor(&setup), &KeyCommand::Quit), [chord("F9")]);
        assert_eq!(keys_of(&setup.engine.snapshot().unwrap().viewer_keymap), ["Escape", "F10"]);
    }

    #[test]
    fn both_contexts_are_in_the_key_editor() {
        let setup = owned();
        let rows = editor(&setup).rows;
        let first = rows.iter().position(|row| row.context == KeyContext::Viewer).unwrap();
        assert!(rows[..first].iter().all(|row| row.context == KeyContext::Panels));
        assert!(rows[first..].iter().all(|row| row.context == KeyContext::Viewer));
        assert_eq!(rows.len() - first, 27);
        assert_eq!(chords_of(&editor(&setup), &act(ViewerAct::Close)), [chord("Escape")]);
    }

    #[test]
    fn reset_brings_both_contexts_back() {
        let setup = owned();
        setup.engine.edit_keymap(bind_viewer("F9", act(ViewerAct::Hex))).unwrap();
        setup.engine.edit_keymap(bind("F9", KeyCommand::Quit)).unwrap();
        setup.engine.edit_keymap(KeymapEdit::Reset).unwrap();
        let snapshot = setup.engine.snapshot().unwrap();
        assert_eq!(keys_of(&snapshot.keymap), ["F3", "F8"]);
        assert_eq!(keys_of(&snapshot.viewer_keymap), ["Escape"]);
    }

    #[test]
    fn without_a_preset_escape_closes_the_viewer() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().viewer_keymap, default_viewer_keymap());
    }

    #[test]
    fn the_snapshot_names_the_commands_that_work_on_files() {
        let setup = owned();
        assert_eq!(setup.engine.snapshot().unwrap().file_command_kinds, file_command_kinds());
    }

    #[test]
    fn both_keymaps_come_in_one_event() {
        let setup = owned();
        setup.engine.edit_keymap(bind_viewer("F9", act(ViewerAct::Hex))).unwrap();
        let Event::KeymapChanged { keymap, viewer_keymap, .. } =
            next_event(&setup.events, |event| matches!(event, Event::KeymapChanged { .. }))
        else {
            unreachable!("only a keymap change is awaited")
        };
        assert_eq!(keys_of(&keymap), ["F3", "F8"]);
        assert_eq!(keys_of(&viewer_keymap), ["Escape", "F9"]);
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn two_edits_in_flight_lose_neither() {
        let setup = owned();
        let edits = [bind("F9", KeyCommand::Quit), bind("F10", KeyCommand::OpenParent)];
        let start = std::sync::Barrier::new(edits.len());
        std::thread::scope(|scope| {
            for edit in edits {
                let (engine, start) = (&setup.engine, &start);
                scope.spawn(move || {
                    start.wait();
                    engine.edit_keymap(edit).unwrap();
                });
            }
        });
        let view = editor(&setup);
        assert_eq!(chords_of(&view, &KeyCommand::Quit), [chord("F9")]);
        assert_eq!(chords_of(&view, &KeyCommand::OpenParent), [chord("F10")]);
        assert_eq!(setup.store.saved().len(), 2);
    }

    #[test]
    fn two_edits_in_a_row_keep_both_changes() {
        let setup = owned();
        setup.engine.edit_keymap(bind("F9", KeyCommand::Quit)).unwrap();
        setup.engine.edit_keymap(bind("F10", KeyCommand::OpenParent)).unwrap();
        let view = editor(&setup);
        assert_eq!(chords_of(&view, &KeyCommand::Quit), [chord("F9")]);
        assert_eq!(chords_of(&view, &KeyCommand::OpenParent), [chord("F10")]);
    }

    #[test]
    fn bind_adds_a_chord_and_sends_keymap_changed() {
        let setup = owned();
        setup.engine.edit_keymap(bind("F9", KeyCommand::Quit)).unwrap();
        let Event::KeymapChanged { keymap, .. } =
            next_event(&setup.events, |event| matches!(event, Event::KeymapChanged { .. }))
        else {
            unreachable!("only a keymap change is awaited")
        };
        assert_eq!(keys_of(&keymap), ["F3", "F9", "F8"]);
        let saved = setup.store.saved();
        assert_eq!(saved.len(), 1);
        assert_eq!(chords_of(&editor(&setup), &KeyCommand::Quit), [chord("F9")]);
    }

    #[test]
    fn unbind_frees_a_preset_chord_and_marks_the_row_changed() {
        let setup = owned();
        let before = editor(&setup);
        let row = |view: &KeyEditorView| view.rows.iter().find(|row| row.command == KeyCommand::OpenSettings).cloned();
        assert!(!row(&before).unwrap().changed);
        setup.engine.edit_keymap(unbind("F3")).unwrap();
        let after = row(&editor(&setup)).unwrap();
        assert!(after.chords.is_empty() && after.changed);
        assert_eq!(editor(&setup).rows.iter().filter(|row| row.changed).count(), 1);
    }

    #[test]
    fn reset_brings_the_preset_back() {
        let setup = owned();
        setup.engine.edit_keymap(unbind("F3")).unwrap();
        setup.engine.edit_keymap(bind("F9", KeyCommand::Quit)).unwrap();
        setup.engine.edit_keymap(KeymapEdit::Reset).unwrap();
        assert_eq!(keys_of(&setup.engine.snapshot().unwrap().keymap), ["F3", "F8"]);
        let stored = setup.store.saved().pop().unwrap();
        let empty = SettingValue::Structured(Structured::empty());
        assert_eq!(stored.values.get("keys.changes"), Some(&empty));
        assert!(editor(&setup).rows.iter().all(|row| !row.changed));
    }

    #[test]
    fn a_reserved_chord_carries_its_warning() {
        let setup = owned();
        let reserved = KeyChord::new("Space", &[Modifier::Command]).unwrap();
        setup
            .engine
            .edit_keymap(KeymapEdit::Bind {
                context: KeyContext::Panels,
                chord: reserved.clone(),
                command: KeyCommand::Quit,
            })
            .unwrap();
        let view = editor(&setup);
        let row = view.rows.iter().find(|row| row.command == KeyCommand::Quit).unwrap();
        let warning = row.chords[0].warning.as_ref().unwrap();
        assert_eq!(warning.key().as_str(), "core.keys.reserved");
        assert_eq!(view.rows.iter().flat_map(|row| &row.chords).filter(|view| view.warning.is_some()).count(), 1);
    }

    #[test]
    fn the_notice_is_given_for_media_keys() {
        let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Media));
        let owner = Box::new(KeyOwner::new());
        let setup = engine_with_keyboard(TREE, vec![owner], MemorySettingsStore::new(), keyboard);
        wait_both_ready(&setup);
        let notice = editor(&setup).notice.unwrap();
        assert_eq!(notice.key().as_str(), "core.keys.function-keys.text");
        assert_eq!(editor(&owned()).notice, None);
    }

    #[test]
    fn the_rows_follow_the_described_order() {
        let view = editor(&owned());
        let of = |context| core_commands().into_iter().filter(move |core| core.at == context).map(|core| core.command);
        let mut expected: Vec<KeyCommand> = of(KeyContext::Panels).collect();
        expected.push(peek());
        expected.extend(of(KeyContext::Viewer));
        let commands: Vec<KeyCommand> = view.rows.iter().map(|row| row.command.clone()).collect();
        assert_eq!(commands, expected);
        assert_eq!(view.preset, "one");
        assert_eq!(chords_of(&view, &peek()), [chord("F8")]);
        assert_eq!(chords_of(&view, &KeyCommand::Quit), Vec::<KeyChord>::new());
        assert_eq!(view.dropped, Vec::new());
    }

    #[test]
    fn the_keys_section_names_its_editor() {
        let setup = owned();
        let editors: Vec<(String, Option<SectionEditor>)> =
            setup.engine.settings().unwrap().sections.into_iter().map(|section| (section.id, section.editor)).collect();
        assert!(editors.contains(&("module.keys".to_owned(), Some(SectionEditor::Keys))));
        assert_eq!(editors.iter().filter(|(_, editor)| editor.is_some()).count(), 1);
    }

    #[test]
    fn changes_survive_a_restart() {
        let setup = owned();
        setup.engine.edit_keymap(bind("F9", KeyCommand::Quit)).unwrap();
        let stored: StoredSettings = setup.store.saved().pop().unwrap();
        let again = engine_with_settings(TREE, vec![Box::new(KeyOwner::new())], MemorySettingsStore::with(stored));
        assert_eq!(keys_of(&again.engine.snapshot().unwrap().keymap), ["F3", "F9", "F8"]);
    }

    #[test]
    fn a_preset_change_sends_keymap_changed_and_the_snapshot_follows() {
        let setup = owned();
        assert_eq!(keys_of(&setup.engine.snapshot().unwrap().keymap), ["F3", "F8"]);
        let update = SettingUpdate { key: "keys.preset".to_owned(), value: SettingValue::Text("two".to_owned()) };
        setup.engine.update_setting(update).unwrap();
        let Event::KeymapChanged { keymap, actions, .. } =
            next_event(&setup.events, |event| matches!(event, Event::KeymapChanged { .. }))
        else {
            unreachable!("only a keymap change is awaited")
        };
        assert_eq!(keys_of(&keymap), ["F4", "F8"]);
        let snapshot = setup.engine.snapshot().unwrap();
        assert_eq!(snapshot.keymap, keymap);
        assert_eq!(snapshot.actions, actions);
    }

    #[test]
    fn the_actions_keys_follow_the_merged_keymap() {
        let setup = owned();
        let snapshot = setup.engine.snapshot().unwrap();
        let peek = ActionId::parse("keys.peek").unwrap();
        let expected =
            KeyBinding { chord: KeyChord::new("F8", &[]).unwrap(), command: KeyCommand::RunAction { action: peek } };
        assert!(snapshot.keymap.contains(&expected));
        assert_eq!(peek_keys(&snapshot), ["F8"]);
        assert!(!snapshot.keymap.starts_with(&default_keymap()));
    }
}
