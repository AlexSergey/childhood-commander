//! The engine's settings: the values in use, what became of the file, and the commands that change them.

use std::sync::{Arc, PoisonError};

use commander_core::{
    CommandError, DEFAULT_THEME, Event, FOLDERS_FIRST_SETTING, KEEP_HISTORY_SETTING, LOCALE_SETTING, Locale, ModuleId,
    ModuleSettings, Order, PanelId, ResolvedSettings, SYSTEM_LOCALE, SectionEditor, SettingKind, SettingProblem,
    SettingUpdate, SettingValue, SettingsFile, SettingsSchema, SettingsStore, SettingsView, Sort, StoreError,
    StoredSettings, THEME_SETTING, always_asked_views, shipped_locales, sort_setting,
};

use crate::engine::Inner;
use crate::keys;
use crate::locale::resolve_locale;
use crate::sorting::{after_setting, spawn_sorts};
use crate::state::State;

/// The resolved values, the file's state and the system's languages, inside the engine's state.
#[derive(Debug)]
pub(crate) struct SettingsState {
    resolved: ResolvedSettings,
    file: SettingsFile,
    /// The languages the UI reported with `hello`; empty until then.
    languages: Vec<String>,
}

impl SettingsState {
    /// Reads the store once: a damaged file gives defaults and stays writable; a newer or unreadable one gives
    /// defaults and read-only.
    pub(crate) fn load(schema: &SettingsSchema, store: &dyn SettingsStore) -> Self {
        let (stored, file) = match store.load() {
            Ok(stored) => (stored, SettingsFile::Loaded),
            Err(StoreError::Broken) => (StoredSettings::default(), SettingsFile::Broken),
            Err(StoreError::NewerVersion { .. }) => (StoredSettings::default(), SettingsFile::NewerVersion),
            Err(StoreError::Io { .. }) => (StoredSettings::default(), SettingsFile::Unreadable),
        };
        Self { resolved: schema.resolve(&stored), file, languages: Vec::new() }
    }

    /// The current language: the setting, or the system's.
    pub(crate) fn locale(&self, shipped: &[Locale]) -> Locale {
        let setting = match self.resolved.value(LOCALE_SETTING) {
            Some(SettingValue::Text(setting)) => setting.as_str(),
            _ => SYSTEM_LOCALE,
        };
        resolve_locale(setting, &self.languages, shipped)
    }

    /// The current theme.
    pub(crate) fn theme(&self) -> String {
        match self.resolved.value(THEME_SETTING) {
            Some(SettingValue::Text(theme)) => theme.clone(),
            _ => DEFAULT_THEME.to_owned(),
        }
    }

    /// The resolved value of `key`.
    pub(crate) fn value(&self, key: &str) -> Option<&SettingValue> {
        self.resolved.value(key)
    }

    /// Why the stored value of `key` was refused and replaced by its default; `None` when it fit.
    pub(crate) fn problem(&self, key: &str) -> Option<&SettingProblem> {
        self.resolved.problem(key)
    }

    /// `panel`'s order as stored; a value that does not read is the default.
    pub(crate) fn order(&self, panel: PanelId) -> Order {
        let sort = match self.resolved.value(sort_setting(panel)) {
            Some(SettingValue::Text(stored)) => Sort::from_stored(stored).unwrap_or_default(),
            _ => Sort::default(),
        };
        Order { sort, folders_first: self.is_on(FOLDERS_FIRST_SETTING) }
    }

    /// The values under the module's namespace.
    pub(crate) fn module(&self, module: &ModuleId) -> ModuleSettings {
        self.resolved.for_module(module)
    }

    /// The settings page.
    pub(crate) fn view(&self, schema: &SettingsSchema) -> SettingsView {
        SettingsView {
            file: self.file,
            read_only: self.file.is_read_only(),
            notice: self.file.notice(),
            sections: schema.sections(),
            settings: self.resolved.views(schema),
            always_asked: always_asked_views(),
        }
    }

    /// Whether the toggle `key` is on: anything but `Toggle(false)` (a missing value is the default, on).
    pub(crate) fn is_on(&self, key: &str) -> bool {
        !matches!(self.resolved.value(key), Some(SettingValue::Toggle(false)))
    }

    /// False only when `setting` resolves to `Toggle(false)`; a missing or damaged value asks.
    pub(crate) fn confirms(&self, setting: &str) -> bool {
        self.is_on(setting)
    }

    /// What the file holds once each key takes its value; nothing changes yet.
    pub(crate) fn stored_with(&self, values: &[(String, SettingValue)]) -> StoredSettings {
        let mut next = self.resolved.clone();
        for (key, value) in values {
            next.set(key, value.clone());
        }
        next.to_stored()
    }

    /// Takes a saved value: the events to publish are `SettingChanged`, then `ThemeChanged` when the theme changed
    /// and `LocaleChanged` when the resolved locale changed.
    pub(crate) fn apply(&mut self, key: &str, value: SettingValue, shipped: &[Locale]) -> Vec<Event> {
        let (theme, locale) = (self.theme(), self.locale(shipped));
        self.resolved.set(key, value.clone());
        let mut events = vec![Event::SettingChanged { key: key.to_owned(), value }];
        if self.theme() != theme {
            events.push(Event::ThemeChanged { theme: self.theme() });
        }
        if self.locale(shipped) != locale {
            events.push(Event::LocaleChanged { locale: self.locale(shipped) });
        }
        events
    }

    /// Replaces the system's languages; the new locale when it differs from the one in use.
    pub(crate) fn set_languages(&mut self, languages: &[String], shipped: &[Locale]) -> Option<Locale> {
        let before = self.locale(shipped);
        self.languages = languages.to_vec();
        let after = self.locale(shipped);
        (after != before).then_some(after)
    }
}

/// The settings page.
pub(crate) fn view(inner: &Inner) -> Result<SettingsView, CommandError> {
    let mut view = inner.state.lock()?.settings.view(&inner.schema);
    let editors = [
        (inner.registry.keymaps().map(|(provider, _)| provider), SectionEditor::Keys),
        (inner.registry.user_commands().map(|(provider, _)| provider), SectionEditor::Commands),
    ];
    for (provider, editor) in editors {
        let Some(provider) = provider else { continue };
        let section = format!("module.{}", provider.as_str());
        if let Some(section) = view.sections.iter_mut().find(|candidate| candidate.id == section) {
            section.editor = Some(editor);
        }
    }
    Ok(view)
}

/// Checks the update, saves the file with it, then takes it and publishes. Updates run one at a time, so the file
/// is written in the order the updates were accepted and each save holds every earlier value; the state lock is
/// not held while the store writes. A failed save changes nothing.
pub(crate) fn update(inner: &Arc<Inner>, update: SettingUpdate) -> Result<(), CommandError> {
    let SettingUpdate { key, value } = update;
    let refuse_structured = |schema: &SettingsSchema| {
        let structured = schema
            .descriptor(&key)
            .is_some_and(|descriptor| matches!(descriptor.kind(), SettingKind::Structured { .. }));
        if structured { Err(CommandError::Setting(SettingProblem::WrongType { key: key.clone() })) } else { Ok(()) }
    };
    save_then_apply(inner, &key, refuse_structured, |_| Ok(Some(value)))
}

/// The engine's own write of `key`: `update` without its refusal of a structured key, for a hidden setting the
/// engine keeps (the function-key notice) or a structured one it changes.
pub(crate) fn write(inner: &Arc<Inner>, key: &str, value: SettingValue) -> Result<(), CommandError> {
    save_then_apply(inner, key, |_| Ok(()), |_| Ok(Some(value)))
}

/// `write` of a value computed from the state under the same one-at-a-time lock, so that what it reads is what it
/// saves over; `None` writes nothing.
pub(crate) fn write_computed(
    inner: &Arc<Inner>,
    key: &str,
    compute: impl FnOnce(&State) -> Result<Option<SettingValue>, CommandError>,
) -> Result<(), CommandError> {
    save_then_apply(inner, key, |_| Ok(()), compute)
}

/// `write_computed` of several keys in one save: `compute` returns the key and value pairs (none writes nothing); each
/// is checked by the schema, the file is saved once with all of them, and each is then taken and published in order.
pub(crate) fn write_computed_many(
    inner: &Arc<Inner>,
    compute: impl FnOnce(&State) -> Result<Vec<(String, SettingValue)>, CommandError>,
) -> Result<(), CommandError> {
    save_many(inner, |_| Ok(()), compute)
}

fn save_then_apply(
    inner: &Arc<Inner>,
    key: &str,
    admit: impl FnOnce(&SettingsSchema) -> Result<(), CommandError>,
    produce: impl FnOnce(&State) -> Result<Option<SettingValue>, CommandError>,
) -> Result<(), CommandError> {
    save_many(inner, admit, |state| Ok(produce(state)?.map(|value| (key.to_owned(), value)).into_iter().collect()))
}

/// Under the one-at-a-time lock: refuses a read-only file, then what `admit` refuses, then a value the schema
/// refuses; saves once, takes the values, publishes, and starts the sorts that follow from them.
fn save_many(
    inner: &Arc<Inner>,
    admit: impl FnOnce(&SettingsSchema) -> Result<(), CommandError>,
    produce: impl FnOnce(&State) -> Result<Vec<(String, SettingValue)>, CommandError>,
) -> Result<(), CommandError> {
    let _one_at_a_time = inner.settings_updates.lock().unwrap_or_else(PoisonError::into_inner);
    let (values, stored) = {
        let state = inner.state.lock()?;
        if state.settings.file.is_read_only() {
            return Err(CommandError::SettingsReadOnly);
        }
        admit(&inner.schema)?;
        let values = produce(&state)?;
        if values.is_empty() {
            return Ok(());
        }
        for (key, value) in &values {
            inner.schema.check(key, value).map_err(CommandError::Setting)?;
        }
        let stored = state.settings.stored_with(&values);
        (values, stored)
    };
    inner.ports.settings.save(&stored).map_err(|_| CommandError::Internal)?;
    let keeps_history = values.iter().any(|(key, _)| key == KEEP_HISTORY_SETTING);
    let mut state = inner.state.lock()?;
    let mut sorts = Vec::new();
    for (key, value) in values {
        for event in state.settings.apply(&key, value, &shipped_locales()) {
            state.queue(event);
        }
        keys::refresh_keys(&inner.registry, &mut state, &key);
        crate::menus::refresh_check(&inner.registry, &mut state, &key);
        crate::navigation::after_setting(&inner.registry, &mut state, &key);
        sorts.extend(after_setting(&mut state, &key));
    }
    drop(state);
    inner.send_events();
    spawn_sorts(inner, sorts);
    // Turned off, the file loses the history at once.
    if keeps_history {
        crate::navigation::kept::remember(inner);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;
    use std::sync::Mutex;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use commander_core::{
        ActionDescriptor, ActionId, Applies, DIVIDER_SETTING, LEFT_SORT_SETTING, Locales, ModuleDescriptor,
        SettingDescriptor, SettingKey, SettingSectionKind, Shape, Structured,
    };
    use commander_testing::{MemorySettingsStore, Node};

    use super::*;
    use crate::testing::{Setup, TestModule, engine_on, engine_with_settings, next_event};

    fn update(key: &str, value: SettingValue) -> SettingUpdate {
        SettingUpdate { key: key.to_owned(), value }
    }

    fn setting(setup: &Setup, key: &str) -> SettingValue {
        let view = setup.engine.settings().unwrap();
        view.settings.into_iter().find(|setting| setting.key == key).map(|setting| setting.value).unwrap()
    }

    fn ru_and_en() -> Vec<Locale> {
        vec![Locale::english(), Locale::parse("ru").unwrap()]
    }

    fn text(value: &str) -> SettingValue {
        SettingValue::Text(value.to_owned())
    }

    fn defaults() -> SettingsState {
        let schema = SettingsSchema::new(&[]).unwrap();
        SettingsState {
            resolved: schema.resolve(&StoredSettings::default()),
            file: SettingsFile::Loaded,
            languages: vec![],
        }
    }

    /// The `demo` module with one toggle, `demo.flag`, and one action, `demo.peek`.
    fn flag_descriptor() -> ModuleDescriptor {
        let flag = SettingDescriptor::new(
            SettingKey::new("demo.flag").unwrap(),
            SettingKind::Toggle,
            SettingValue::Toggle(false),
        )
        .unwrap();
        let english: &'static str = r#"{"demo.action.peek.name":"a","demo.action.peek.description":"b","demo.flag.label":"c","demo.flag.description":"d","demo.module.name":"e","demo.module.description":"f"}"#;
        let actions = vec![ActionDescriptor {
            id: ActionId::parse("demo.peek").unwrap(),
            applies: Applies::Anywhere,
            default_keys: Vec::new(),
            menu: None,
            context: Vec::new(),
        }];
        let module_id = ModuleId::new("demo").unwrap();
        ModuleDescriptor::new(module_id, actions, vec![flag], &[], Locales::new(english)).unwrap()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_read_only_file_still_lists_the_always_asked() {
            let setup = engine_with_settings(
                &[Node::Folder("home")],
                Vec::new(),
                MemorySettingsStore::failing_load(StoreError::NewerVersion { found: 99 }),
            );
            let view = setup.engine.settings().unwrap();
            assert!(view.read_only);
            assert_eq!(view.always_asked.len(), 3);
        }

        #[test]
        fn a_wrong_type_is_refused_and_nothing_is_saved() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let error = setup.engine.update_setting(update(THEME_SETTING, SettingValue::Toggle(true))).unwrap_err();
            assert_eq!(error, CommandError::Setting(SettingProblem::WrongType { key: THEME_SETTING.to_owned() }));
            assert_eq!(setup.store.saved(), []);
            assert_eq!(setting(&setup, THEME_SETTING), text(DEFAULT_THEME));
        }

        #[test]
        fn update_refuses_a_structured_key_as_wrong_type() {
            let list = SettingDescriptor::new(
                SettingKey::new("demo.list").unwrap(),
                SettingKind::Structured { shape: Shape::KeyChanges },
                SettingValue::Structured(Structured::empty()),
            )
            .unwrap()
            .hidden();
            let english: &'static str = r#"{"demo.list.label":"a","demo.list.description":"b","demo.module.name":"e","demo.module.description":"f"}"#;
            let module_id = ModuleId::new("demo").unwrap();
            let described =
                ModuleDescriptor::new(module_id, Vec::new(), vec![list], &[], Locales::new(english)).unwrap();
            let setup = engine_on(&[Node::Folder("home")], vec![Box::new(TestModule::new(described))]);
            let result =
                setup.engine.update_setting(update("demo.list", SettingValue::Structured(Structured::empty())));
            assert_eq!(result, Err(CommandError::Setting(SettingProblem::WrongType { key: "demo.list".to_owned() })));
            assert_eq!(setup.store.saved(), []);
            assert!(!setup.events.try_iter().any(|event| matches!(event, Event::SettingChanged { .. })));
        }

        #[test]
        fn a_value_outside_the_choice_is_refused() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let error = setup.engine.update_setting(update(THEME_SETTING, text("neon"))).unwrap_err();
            let problem = SettingProblem::NotAnOption { key: THEME_SETTING.to_owned(), value: "neon".to_owned() };
            assert_eq!(error, CommandError::Setting(problem));
            assert_eq!(setup.store.saved(), []);
        }

        #[test]
        fn updating_the_divider_out_of_range_is_refused() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let error = setup.engine.update_setting(update(DIVIDER_SETTING, SettingValue::Number(801))).unwrap_err();
            assert_eq!(error, CommandError::Setting(SettingProblem::OutOfRange { key: DIVIDER_SETTING.to_owned() }));
            assert_eq!(setup.store.saved(), []);
        }

        #[test]
        fn an_unknown_setting_is_refused() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let error = setup.engine.update_setting(update("demo.missing", text("x"))).unwrap_err();
            assert_eq!(error, CommandError::Setting(SettingProblem::UnknownKey { key: "demo.missing".to_owned() }));
            assert_eq!(setup.store.saved(), []);
        }

        #[test]
        fn a_newer_settings_file_makes_settings_read_only() {
            let store = MemorySettingsStore::failing_load(StoreError::NewerVersion { found: 9 });
            let setup = engine_with_settings(&[Node::Folder("home")], Vec::new(), store);
            assert_eq!(setup.engine.settings().unwrap().file, SettingsFile::NewerVersion);
            let result = setup.engine.update_setting(update(THEME_SETTING, text(DEFAULT_THEME)));
            assert_eq!(result, Err(CommandError::SettingsReadOnly));
            assert_eq!(setup.store.saved(), []);
            assert_eq!(setting(&setup, THEME_SETTING), text(DEFAULT_THEME));
        }

        #[test]
        fn an_unreadable_settings_file_makes_settings_read_only() {
            let store = MemorySettingsStore::failing_load(StoreError::Io { kind: ErrorKind::PermissionDenied });
            let setup = engine_with_settings(&[Node::Folder("home")], Vec::new(), store);
            assert_eq!(setup.engine.settings().unwrap().file, SettingsFile::Unreadable);
            let result = setup.engine.update_setting(update(THEME_SETTING, text(DEFAULT_THEME)));
            assert_eq!(result, Err(CommandError::SettingsReadOnly));
            assert_eq!(setup.store.saved(), []);
        }

        #[test]
        fn a_broken_file_gives_defaults_and_stays_writable() {
            let store = MemorySettingsStore::failing_load(StoreError::Broken);
            let setup = engine_with_settings(&[Node::Folder("home")], Vec::new(), store);
            let view = setup.engine.settings().unwrap();
            assert_eq!(view.file, SettingsFile::Broken);
            assert!(!view.file.is_read_only());
            assert_eq!(setting(&setup, THEME_SETTING), text(DEFAULT_THEME));
            // The fake keeps failing its load, but a save is a separate act and goes through.
            assert_eq!(setup.engine.update_setting(update(THEME_SETTING, text(DEFAULT_THEME))), Ok(()));
            assert_eq!(setup.store.saved().len(), 1);
        }

        #[test]
        fn a_read_only_file_is_sent_read_only_with_its_notice() {
            let store = MemorySettingsStore::failing_load(StoreError::NewerVersion { found: 9 });
            let setup = engine_with_settings(&[Node::Folder("home")], Vec::new(), store);
            let view = setup.engine.settings().unwrap();
            assert!(view.read_only);
            let title = view.notice.map(|notice| notice.title.key().as_str().to_owned());
            assert_eq!(title.as_deref(), Some("core.setting.file.newer-version.title"));
        }

        #[test]
        fn a_damaged_stored_sort_is_by_name_and_kept_in_the_file() {
            let stored = StoredSettings { values: [(LEFT_SORT_SETTING.to_owned(), text("kind-up"))].into() };
            let setup = engine_with_settings(&[Node::Folder("home")], Vec::new(), MemorySettingsStore::with(stored));
            assert_eq!(setup.engine.snapshot().unwrap().left.sort, Sort::default());
            let problem =
                SettingProblem::NotAnOption { key: LEFT_SORT_SETTING.to_owned(), value: "kind-up".to_owned() };
            let inner = setup.engine.inner();
            assert_eq!(inner.state.lock_lenient().settings.problem(LEFT_SORT_SETTING), Some(&problem));

            setup.engine.update_setting(update(LOCALE_SETTING, text("en"))).unwrap();
            assert_eq!(setup.store.saved()[0].values.get(LEFT_SORT_SETTING), Some(&text("kind-up")));
        }

        #[test]
        fn a_failed_save_keeps_the_old_value() {
            let store = MemorySettingsStore::failing_save(StoreError::Io { kind: ErrorKind::StorageFull });
            let setup = engine_with_settings(&[Node::Folder("home")], Vec::new(), store);
            let result = setup.engine.update_setting(update(LOCALE_SETTING, text("en")));
            assert_eq!(result, Err(CommandError::Internal));
            assert_eq!(setting(&setup, LOCALE_SETTING), text(SYSTEM_LOCALE));
            assert!(!setup.events.try_iter().any(|event| matches!(event, Event::SettingChanged { .. })));
        }

        #[test]
        fn a_locale_that_resolves_to_the_same_language_publishes_no_locale_change() {
            let mut state = defaults();
            let events = state.apply(LOCALE_SETTING, text("en"), &ru_and_en());
            assert_eq!(events, [Event::SettingChanged { key: LOCALE_SETTING.to_owned(), value: text("en") }]);
        }

        #[test]
        fn the_same_languages_publish_no_locale_change() {
            let mut state = defaults();
            let languages = vec!["en-US".to_owned()];
            assert_eq!(state.set_languages(&languages, &ru_and_en()), None);
            assert_eq!(state.set_languages(&languages, &ru_and_en()), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_view_lists_the_always_asked() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let view = setup.engine.settings().unwrap();
            let ids: Vec<&str> = view.always_asked.iter().map(|asked| asked.id.as_str()).collect();
            assert_eq!(ids, ["permanent-delete", "conflict", "protected"]);
            assert!(view.always_asked.iter().all(|asked| asked.section == "confirmations"));
        }

        #[test]
        fn confirms_is_false_only_for_an_off_toggle() {
            let schema = SettingsSchema::new(&[]).unwrap();
            let with = |value: Option<SettingValue>| {
                let mut stored = StoredSettings::default();
                stored.values.extend(value.map(|value| ("core.confirm.trash".to_owned(), value)));
                SettingsState { resolved: schema.resolve(&stored), file: SettingsFile::Loaded, languages: vec![] }
            };
            assert!(with(None).confirms("core.confirm.trash"));
            assert!(with(Some(SettingValue::Toggle(true))).confirms("core.confirm.trash"));
            assert!(with(Some(text("no"))).confirms("core.confirm.trash"));
            assert!(!with(Some(SettingValue::Toggle(false))).confirms("core.confirm.trash"));
            assert!(defaults().confirms("core.confirm.unknown"));
        }

        #[test]
        fn stored_values_are_applied_at_start() {
            let stored = StoredSettings { values: [(LOCALE_SETTING.to_owned(), text("en"))].into() };
            let setup = engine_with_settings(&[Node::Folder("home")], Vec::new(), MemorySettingsStore::with(stored));
            let view = setup.engine.settings().unwrap();
            assert_eq!(view.file, SettingsFile::Loaded);
            assert_eq!(setting(&setup, LOCALE_SETTING), text("en"));
            assert_eq!(setting(&setup, THEME_SETTING), text(DEFAULT_THEME));
        }

        #[test]
        fn updating_the_theme_saves_and_publishes_setting_changed() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            // `modern` is the only shipped theme: `ThemeChanged` is covered on the state with another value.
            setup.engine.update_setting(update(THEME_SETTING, text(DEFAULT_THEME))).unwrap();
            let event = next_event(&setup.events, |e| matches!(e, Event::SettingChanged { .. }));
            assert_eq!(event, Event::SettingChanged { key: THEME_SETTING.to_owned(), value: text(DEFAULT_THEME) });
            assert_eq!(setup.store.saved().len(), 1);
            assert_eq!(setup.store.saved()[0].values.get(THEME_SETTING), Some(&text(DEFAULT_THEME)));
        }

        #[test]
        fn a_saved_update_keeps_the_values_the_schema_does_not_know() {
            let stored = StoredSettings { values: [("later.mode".to_owned(), text("x"))].into() };
            let setup = engine_with_settings(&[Node::Folder("home")], Vec::new(), MemorySettingsStore::with(stored));
            setup.engine.update_setting(update(LOCALE_SETTING, text("en"))).unwrap();
            let saved = setup.store.saved();
            assert_eq!(saved[0].values.get("later.mode"), Some(&text("x")));
            assert_eq!(saved[0].values.get(LOCALE_SETTING), Some(&text("en")));
        }

        #[test]
        fn updating_the_locale_publishes_locale_changed_only_when_it_changes() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            setup.engine.update_setting(update(LOCALE_SETTING, text("en"))).unwrap();
            setup.engine.activate_panel(PanelId::Right).unwrap();
            let seen: Vec<Event> = std::iter::from_fn(|| Some(next_event(&setup.events, |_| true)))
                .take_while(|event| !matches!(event, Event::ActivePanelChanged { .. }))
                .filter(|event| !matches!(event, Event::PanelChanged { .. }))
                .collect();
            assert_eq!(seen, [Event::SettingChanged { key: LOCALE_SETTING.to_owned(), value: text("en") }]);
        }

        #[test]
        fn hello_returns_the_snapshot_with_locale_and_theme() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let snapshot = setup.engine.hello(&["ru-RU".to_owned(), "en-US".to_owned()]).unwrap();
            assert_eq!((snapshot.locale, snapshot.theme.as_str()), (Locale::english(), DEFAULT_THEME));
            assert_eq!(snapshot.keymap, setup.engine.snapshot().unwrap().keymap);
        }

        #[test]
        fn a_module_sees_its_own_settings() {
            let described = flag_descriptor();
            let (seen, heard) = channel();
            let seen = Mutex::new(seen);
            let module = TestModule::with_run(described, move |_, _, cx, _| {
                let own = (cx.settings.toggle("demo.flag"), cx.settings.text(THEME_SETTING).map(str::to_owned));
                seen.lock().unwrap().send(own).unwrap();
                Ok(())
            });
            let stored = StoredSettings { values: [("demo.flag".to_owned(), SettingValue::Toggle(true))].into() };
            let setup = engine_with_settings(
                &[Node::Folder("home")],
                vec![Box::new(module)],
                MemorySettingsStore::with(stored),
            );

            setup.engine.run_action(&ActionId::parse("demo.peek").unwrap(), PanelId::Left).unwrap();
            assert_eq!(heard.recv_timeout(Duration::from_secs(10)).unwrap(), (Some(true), None));
            assert_eq!(setting(&setup, "demo.flag"), SettingValue::Toggle(true));
        }

        #[test]
        fn the_view_lists_the_sections_of_the_core() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let view = setup.engine.settings().unwrap();
            let ids: Vec<String> = view.sections.into_iter().map(|section| section.id).collect();
            assert_eq!(ids, ["general", "panels", "confirmations", "viewer"]);
            assert!(!view.read_only);
            assert_eq!(view.notice, None);
        }

        #[test]
        fn a_module_setting_brings_its_section_after_the_core() {
            let module = TestModule::new(flag_descriptor());
            let setup = engine_on(&[Node::Folder("home")], vec![Box::new(module)]);
            let sections = setup.engine.settings().unwrap().sections;
            let ids: Vec<&str> = sections.iter().map(|section| section.id.as_str()).collect();
            assert_eq!(ids, ["general", "panels", "confirmations", "viewer", "module.demo"]);
            assert_eq!(sections[4].kind, SettingSectionKind::Module);
            assert_eq!(sections[4].title.key().as_str(), "demo.module.name");
        }

        #[test]
        fn a_new_locale_is_published_after_the_setting() {
            let mut state = defaults();
            let events = state.apply(LOCALE_SETTING, text("ru"), &ru_and_en());
            assert_eq!(
                events,
                [
                    Event::SettingChanged { key: LOCALE_SETTING.to_owned(), value: text("ru") },
                    Event::LocaleChanged { locale: Locale::parse("ru").unwrap() },
                ]
            );
        }

        #[test]
        fn the_system_languages_change_the_locale_while_the_setting_is_system() {
            let mut state = defaults();
            let languages = vec!["ru-RU".to_owned()];
            assert_eq!(state.set_languages(&languages, &ru_and_en()), Some(Locale::parse("ru").unwrap()));
            state.apply(LOCALE_SETTING, text("en"), &ru_and_en());
            assert_eq!(state.locale(&ru_and_en()), Locale::english());
        }

        #[test]
        fn updating_the_theme_publishes_setting_and_theme_changed() {
            let mut state = defaults();
            let events = state.apply(THEME_SETTING, text("classic"), &ru_and_en());
            assert_eq!(
                events,
                [
                    Event::SettingChanged { key: THEME_SETTING.to_owned(), value: text("classic") },
                    Event::ThemeChanged { theme: "classic".to_owned() },
                ]
            );
        }
    }
}
