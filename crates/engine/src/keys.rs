//! The keymap in use: the owner module's preset, the user's changes and the free default keys, merged.

use commander_core::{
    COMMAND_USER_DESCRIPTION, COMMAND_USER_NAME, ChordView, CommandError, Event, FunctionKeys, KEYS_FUNCTION_KEYS_TEXT,
    KEYS_FUNCTION_KEYS_TITLE, KEYS_RESERVED, KeyBinding, KeyChange, KeyChord, KeyCommand, KeyContext, KeyEditorView,
    KeyRow, KeymapEdit, Keymaps, MergedKeymap, ModuleView, Preset, SettingValue, Text, TextArg, UserCommand, ViewBody,
    ViewId, chord_taken, core_text, default_keymap, default_viewer_keymap, merge_keymap,
};

use crate::menus::menu_bar_of;
use crate::programs::{commands_in, user_commands_of};
use crate::registry::Registry;
use crate::settings::SettingsState;
use crate::state::State;

/// The keymaps in use, one per context. The editor's page is computed on demand, so only the merges are kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Keys {
    pub(crate) panels: MergedKeymap,
    pub(crate) viewer: MergedKeymap,
}

impl Keys {
    pub(crate) fn of(&self, context: KeyContext) -> &MergedKeymap {
        match context {
            KeyContext::Panels => &self.panels,
            KeyContext::Viewer => &self.viewer,
        }
    }

    /// What was left out of the changes, of both contexts.
    fn dropped(&self) -> impl Iterator<Item = &commander_core::Dropped> {
        self.panels.dropped.iter().chain(&self.viewer.dropped)
    }
}

/// The preset the preset setting names; a value that is no preset id falls back to the first preset.
fn chosen_preset<'a>(keymaps: &'a Keymaps, settings: &SettingsState) -> Option<&'a Preset> {
    let chosen = match settings.value(keymaps.preset_setting.as_str()) {
        Some(SettingValue::Text(id)) => Some(id.as_str()),
        _ => None,
    };
    keymaps.presets.iter().find(|preset| Some(preset.id) == chosen).or(keymaps.presets.first())
}

/// The changes setting's `KeyChange`s of every context (a value that does not parse is no change: the schema has
/// already replaced it by its default).
fn stored_changes(keymaps: &Keymaps, settings: &SettingsState) -> Vec<KeyChange> {
    let stored = match settings.value(keymaps.changes_setting.as_str()) {
        Some(SettingValue::Structured(list)) => list.key_changes(),
        _ => None,
    };
    stored.unwrap_or_default()
}

/// The base bindings of `context`: the chosen preset's, or the core's default ones without a provider.
fn base_bindings(registry: &Registry, settings: &SettingsState, context: KeyContext) -> Vec<KeyBinding> {
    match registry.keymaps() {
        Some((_, keymaps)) => {
            chosen_preset(keymaps, settings).map(|preset| preset.bindings(context).to_vec()).unwrap_or_default()
        }
        None => match context {
            KeyContext::Panels => default_keymap(),
            KeyContext::Viewer => default_viewer_keymap(),
        },
    }
}

/// `changes` may hold those of both contexts: only `context`'s are applied. The actions' default keys are the panels'.
fn merged_with(
    registry: &Registry,
    settings: &SettingsState,
    context: KeyContext,
    changes: &[KeyChange],
) -> MergedKeymap {
    let users = commands_in(registry, settings);
    let changes: Vec<KeyChange> = changes.iter().filter(|change| change.context == context).cloned().collect();
    let defaults = match context {
        KeyContext::Panels => registry.default_keys(),
        KeyContext::Viewer => Vec::new(),
    };
    merge_keymap(&base_bindings(registry, settings, context), &changes, &defaults, &|command| {
        known(registry, &users, command, context)
    })
}

/// Whether `command` exists in `context`: what the registry knows, and in the panels a user command of `users`.
fn known(registry: &Registry, users: &[UserCommand], command: &KeyCommand, context: KeyContext) -> bool {
    match command {
        KeyCommand::RunUserCommand { command } => {
            context == KeyContext::Panels && users.iter().any(|user| user.id == *command)
        }
        other => registry.knows(other, context),
    }
}

/// The key editor's title and description of a user command.
fn user_row_texts(user: &UserCommand) -> (Text, Text) {
    let title = core_text(COMMAND_USER_NAME).with("name", TextArg::Text(user.name.clone()));
    let program = TextArg::Path(user.program.to_string_lossy().into_owned());
    (title, core_text(COMMAND_USER_DESCRIPTION).with("program", program))
}

/// The merge of `context`'s keymap: the base is the provider's preset named by its preset setting, or the core's
/// default one without a provider; the changes are the stored ones.
pub(crate) fn merged_keymap(registry: &Registry, settings: &SettingsState, context: KeyContext) -> MergedKeymap {
    let changes = registry.keymaps().map(|(_, keymaps)| stored_changes(keymaps, settings)).unwrap_or_default();
    merged_with(registry, settings, context, &changes)
}

/// Both contexts' merges.
pub(crate) fn merged_keys(registry: &Registry, settings: &SettingsState) -> Keys {
    Keys {
        panels: merged_keymap(registry, settings, KeyContext::Panels),
        viewer: merged_keymap(registry, settings, KeyContext::Viewer),
    }
}

/// At `hello`: when `function_keys` is `Media`, a provider owns the keymap, the merged keymap binds a function key
/// and the provider's notice setting is off, queues `ModuleShows` of the provider (a new view id from
/// `State.view_ids`, kept in `State.views`; title `core.keys.function-keys.title`, body `ViewBody::Text` of
/// `core.keys.function-keys.text`) and returns the notice setting's key to set to `Toggle(true)` after the lock.
pub(crate) fn function_keys_notice(registry: &Registry, state: &mut State) -> Option<String> {
    if state.function_keys != FunctionKeys::Media {
        return None;
    }
    let (module, keymaps) = registry.keymaps()?;
    let notice = keymaps.notice_setting.as_str();
    if matches!(state.settings.value(notice), Some(SettingValue::Toggle(true)))
        || !state.keys.panels.bindings.iter().any(|binding| binding.chord.is_function_key())
    {
        return None;
    }
    let view = ViewId::new(state.view_ids.next().ok()?);
    state.views.insert(view);
    let title = core_text(KEYS_FUNCTION_KEYS_TITLE);
    let body = ViewBody::Text { text: core_text(KEYS_FUNCTION_KEYS_TEXT) };
    state.queue(Event::ModuleShows { view, module: module.clone(), content: ModuleView { title, body } });
    Some(notice.to_owned())
}

/// The key editor's page: the panels' rows (a row per described command of theirs, then a row per user command in the
/// list's order), then the viewer's; each with the chords its context's merged keymap binds to it.
pub(crate) fn key_editor_view(registry: &Registry, state: &State) -> Result<KeyEditorView, CommandError> {
    let (_, keymaps) = registry.keymaps().ok_or(CommandError::NotAProvider)?;
    let preset = chosen_preset(keymaps, &state.settings);
    let stored = stored_changes(keymaps, &state.settings);
    let row = |context: KeyContext, command: KeyCommand, title: Text, description: Text| {
        let chords = state
            .keys
            .of(context)
            .bindings
            .iter()
            .filter(|binding| binding.command == command)
            .map(|binding| ChordView {
                chord: binding.chord.clone(),
                warning: keymaps
                    .reserved
                    .contains(&binding.chord)
                    .then(|| core_text(KEYS_RESERVED).with("chord", TextArg::Text(binding.chord.label()))),
            })
            .collect();
        let frees_preset_chord = |change: &KeyChange| {
            change.command.is_none()
                && preset.is_some_and(|preset| {
                    preset
                        .bindings(context)
                        .iter()
                        .any(|binding| binding.chord == change.chord && binding.command == command)
                })
        };
        let changed = stored
            .iter()
            .filter(|change| change.context == context)
            .any(|change| change.command.as_ref() == Some(&command) || frees_preset_chord(change));
        KeyRow { command, context, title, description, chords, changed }
    };
    let described = registry.described();
    let rows_of = |context: KeyContext| {
        described
            .iter()
            .filter(move |described| described.at == context)
            .map(move |found| row(context, found.command.clone(), found.title.clone(), found.description.clone()))
    };
    let users = user_commands_of(registry, state).into_iter().map(|user| {
        let (title, description) = user_row_texts(&user);
        row(KeyContext::Panels, KeyCommand::RunUserCommand { command: user.id }, title, description)
    });
    Ok(KeyEditorView {
        preset: preset.map(|preset| preset.id.to_owned()).unwrap_or_default(),
        rows: rows_of(KeyContext::Panels).chain(users).chain(rows_of(KeyContext::Viewer)).collect(),
        dropped: state.keys.dropped().map(commander_core::Dropped::text).collect(),
        notice: (state.function_keys == FunctionKeys::Media).then(|| core_text(KEYS_FUNCTION_KEYS_TEXT)),
    })
}

/// What `command` being unknown is called: an undeclared action or a user command that is not defined.
fn unknown(command: &KeyCommand) -> CommandError {
    match command {
        KeyCommand::RunAction { action } => CommandError::UnknownAction { action: String::from(action.clone()) },
        KeyCommand::RunUserCommand { command } => CommandError::UnknownCommand { command: command.get() },
        _ => CommandError::Internal,
    }
}

/// The changes after `edit`, or `None` when nothing is to be written; the stored changes stay compact: a change of
/// the chord already stored is replaced, and an unbind is stored only while the merge without it binds the chord.
pub(crate) fn edit(
    registry: &Registry,
    state: &State,
    edit: &KeymapEdit,
) -> Result<Option<Vec<KeyChange>>, CommandError> {
    let (_, keymaps) = registry.keymaps().ok_or(CommandError::NotAProvider)?;
    let stored = stored_changes(keymaps, &state.settings);
    let without = |context: KeyContext, chord: &KeyChord| -> Vec<KeyChange> {
        stored.iter().filter(|change| change.context != context || change.chord != *chord).cloned().collect()
    };
    match edit {
        KeymapEdit::Reset => Ok(Some(Vec::new())),
        KeymapEdit::Bind { context, chord, command } => {
            let users = user_commands_of(registry, state);
            if !known(registry, &users, command, *context) {
                return Err(unknown(command));
            }
            let bindings = &state.keys.of(*context).bindings;
            if let Some(taken) = chord_taken(bindings, chord, command) {
                let described = registry.described().into_iter().find(|described| described.command == taken);
                let title = described.map(|described| described.title).or_else(|| match taken {
                    KeyCommand::RunUserCommand { command } => {
                        users.iter().find(|user| user.id == command).map(|user| user_row_texts(user).0)
                    }
                    _ => None,
                });
                return Err(title.map_or(CommandError::Internal, |title| CommandError::KeyTaken {
                    chord: chord.clone(),
                    command: title,
                }));
            }
            let runs_it = bindings.iter().any(|binding| binding.chord == *chord && binding.command == *command);
            if runs_it {
                return Ok(None);
            }
            let mut changes = without(*context, chord);
            changes.push(KeyChange { context: *context, chord: chord.clone(), command: Some(command.clone()) });
            Ok(Some(changes))
        }
        KeymapEdit::Unbind { context, chord } => {
            if state.keys.of(*context).bindings.iter().all(|binding| binding.chord != *chord) {
                return Ok(None);
            }
            let mut changes = without(*context, chord);
            let merged = merged_with(registry, &state.settings, *context, &changes);
            let still_bound = merged.bindings.iter().any(|binding| binding.chord == *chord);
            if still_bound {
                changes.push(KeyChange { context: *context, chord: chord.clone(), command: None });
            }
            Ok(Some(changes))
        }
    }
}

/// After a setting changed: when `key` is the keymap provider's preset or changes setting, or the user-commands
/// provider's list, merges both contexts again and, when the bindings of either differ or the list changed (the user
/// menu follows it), stores them and queues `KeymapChanged` with `registry.actions` of the new keymap.
pub(crate) fn refresh_keys(registry: &Registry, state: &mut State, key: &str) {
    let is_keymap = registry
        .keymaps()
        .is_some_and(|(_, keymaps)| key == keymaps.preset_setting.as_str() || key == keymaps.changes_setting.as_str());
    let is_list = registry.user_commands().is_some_and(|(_, commands)| key == commands.list_setting.as_str());
    if !is_keymap && !is_list {
        return;
    }
    let keys = merged_keys(registry, &state.settings);
    let changed = is_list
        || keys.panels.bindings != state.keys.panels.bindings
        || keys.viewer.bindings != state.keys.viewer.bindings;
    state.keys = keys;
    if changed {
        let keymap: Vec<KeyBinding> = state.keys.panels.bindings.clone();
        let viewer_keymap = state.keys.viewer.bindings.clone();
        let actions = registry.actions(&keymap);
        let menu = menu_bar_of(registry, state);
        state.queue(Event::KeymapChanged { keymap, viewer_keymap, actions, menu });
    }
}

#[cfg(test)]
mod tests {
    use commander_core::{
        KeyBinding, KeyChord, KeyCommand, KeyContext, Keymap, Preset, SettingValue, SettingsSchema, Structured,
        default_keymap,
    };
    use commander_testing::MemorySettingsStore;

    use super::*;
    use crate::registry::Registry;
    use crate::settings::SettingsState;
    use crate::state::State;
    use crate::testing::{TestModule, descriptor, keymap_provider};

    fn chord(key: &str) -> KeyChord {
        KeyChord::new(key, &[]).unwrap()
    }

    fn bind(key: &str, command: KeyCommand) -> KeyBinding {
        KeyBinding { chord: chord(key), command }
    }

    fn preset(id: &'static str, bindings: Vec<KeyBinding>) -> Preset {
        Preset { id, keymaps: vec![Keymap { context: KeyContext::Panels, bindings }] }
    }

    fn registry(modules: Vec<commander_core::ModuleDescriptor>) -> Registry {
        let mut registry = Registry::new().unwrap();
        for module in modules {
            registry.register(Box::new(TestModule::new(module))).unwrap();
        }
        registry
    }

    fn settings_of(registry: &Registry, stored: &[(&str, SettingValue)]) -> SettingsState {
        let schema = SettingsSchema::new(&registry.settings()).unwrap();
        let values = stored.iter().map(|(key, value)| ((*key).to_owned(), value.clone())).collect();
        let store = MemorySettingsStore::with(commander_core::StoredSettings { values });
        SettingsState::load(&schema, &store)
    }

    fn two_presets() -> Vec<Preset> {
        vec![
            preset("one", vec![bind("F3", KeyCommand::OpenSettings)]),
            preset("two", vec![bind("F4", KeyCommand::OpenSettings)]),
        ]
    }

    fn state_of(registry: &Registry, stored: &[(&str, SettingValue)]) -> State {
        let settings = settings_of(registry, stored);
        let keys = merged_keys(registry, &settings);
        let loading = || {
            crate::panels::Panel::loading(
                commander_core::Location { zone: commander_core::ZoneId::new(1), path: "/".into() },
                "/".into(),
            )
        };
        State::new(
            crate::zones::ZoneTable::default(),
            crate::ids::IdCounter::new(),
            crate::panels::Panels::new(loading(), loading()),
            "/".into(),
            settings,
            keys,
            FunctionKeys::Standard,
        )
    }

    fn keys_of(bindings: &[KeyBinding]) -> Vec<&str> {
        bindings.iter().map(|binding| binding.chord.key()).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_preset_value_that_is_no_preset_falls_back_to_the_first() {
            let registry = registry(vec![keymap_provider("keys", two_presets())]);
            let settings = settings_of(&registry, &[("keys.preset", SettingValue::Text("nope".to_owned()))]);
            assert_eq!(keys_of(&merged_keymap(&registry, &settings, KeyContext::Panels).bindings), ["F3"]);
        }

        #[test]
        fn a_default_key_taken_by_the_core_is_not_used() {
            let registry = registry(vec![descriptor("demo", &[("demo.peek", Some("Enter"))])]);
            let settings = settings_of(&registry, &[]);
            let merged = merged_keymap(&registry, &settings, KeyContext::Panels);
            let enter: Vec<_> = merged.bindings.iter().filter(|binding| binding.chord.key() == "Enter").collect();
            assert_eq!(enter.len(), 1);
            assert_eq!(enter[0].command, KeyCommand::Open);
        }

        #[test]
        fn another_setting_changes_nothing() {
            let registry = registry(vec![keymap_provider("keys", two_presets())]);
            let mut state = state_of(&registry, &[]);
            refresh_keys(&registry, &mut state, "core.ui.theme");
            assert_eq!(state.take_outbox(), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn without_a_provider_the_keymap_is_the_default_and_the_keys() {
            let registry = registry(vec![descriptor("demo", &[("demo.peek", Some("F3")), ("demo.look", None)])]);
            let merged = merged_keymap(&registry, &settings_of(&registry, &[]), KeyContext::Panels);
            let mut expected = default_keymap();
            expected.push(bind(
                "F3",
                KeyCommand::RunAction { action: commander_core::ActionId::parse("demo.peek").unwrap() },
            ));
            assert_eq!(merged.bindings, expected);
        }

        #[test]
        fn the_chosen_preset_is_the_base() {
            let registry = registry(vec![keymap_provider("keys", two_presets())]);
            let settings = settings_of(&registry, &[("keys.preset", SettingValue::Text("two".to_owned()))]);
            assert_eq!(keys_of(&merged_keymap(&registry, &settings, KeyContext::Panels).bindings), ["F4"]);
        }

        #[test]
        fn stored_changes_apply_over_the_preset() {
            let registry = registry(vec![keymap_provider("keys", two_presets())]);
            let changes = serde_json::json!([
                {"context": "panels", "chord": {"key": "F3", "modifiers": []}, "command": {"kind": "open"}},
                {"context": "panels", "chord": {"key": "F7", "modifiers": []}, "command": {"kind": "switch-panel"}},
            ]);
            let stored = [("keys.changes", SettingValue::Structured(Structured::new(changes)))];
            let merged = merged_keymap(&registry, &settings_of(&registry, &stored), KeyContext::Panels);
            assert_eq!(merged.bindings, [bind("F3", KeyCommand::Open), bind("F7", KeyCommand::SwitchPanel)]);
        }
    }
}
