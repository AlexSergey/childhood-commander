use std::collections::BTreeMap;
use std::fmt;

use commander_core::{
    ActionDescriptor, ActionId, ActionView, Described, Dictionary, DictionaryError, KeyBinding, KeyChord, KeyCommand,
    KeyContext, Keymaps, Locale, Module, ModuleId, SettingDescriptor, Text, TextProblem, UserCommands, core_commands,
    core_dictionary, shipped_locales,
};

/// The modules of the app, checked as they are registered; a refused module leaves the registry as it was.
pub struct Registry {
    modules: Vec<Box<dyn Module>>,
    shipped: Vec<Locale>,
    /// The core's English dictionary, then every module's.
    english: Dictionary,
    /// Every module's translations, merged per locale.
    translations: BTreeMap<Locale, Dictionary>,
}

/// Why a module was refused, or the registry could not start.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RegistryError {
    /// A module of this id is already registered.
    #[error("a module `{id}` is already registered")]
    DuplicateModule {
        /// The module's id.
        id: String,
    },
    /// A second module owns what only one may own.
    #[error("`{module}` provides the {what}, which another module already provides")]
    ProvidedTwice {
        /// What is provided: `keymaps` or `user-commands`.
        what: &'static str,
        /// The module's id.
        module: String,
    },
    /// The core's own English dictionary is refused.
    #[error("the core's dictionary is refused: {0}")]
    CoreDictionary(DictionaryError),
    /// The module's texts have problems.
    #[error("the texts of `{module}` have {} problem(s)", problems.len())]
    Texts {
        /// The module's id.
        module: String,
        /// Every problem, as `ModuleDescriptor::check_texts` lists them.
        problems: Vec<TextProblem>,
    },
}

impl Registry {
    /// A registry with no modules, holding the core's English dictionary (`core` is reserved, so a module's key can
    /// never shadow one of the core's).
    pub fn new() -> Result<Self, RegistryError> {
        Self::with_shipped(shipped_locales())
    }

    /// `new` over another list of shipped locales: the seam for tests with a fixture translation.
    pub(crate) fn with_shipped(shipped: Vec<Locale>) -> Result<Self, RegistryError> {
        let english = core_dictionary(&Locale::english()).map_err(RegistryError::CoreDictionary)?;
        Ok(Self { modules: Vec::new(), shipped, english: english.unwrap_or_default(), translations: BTreeMap::new() })
    }

    /// Refuses a second module of one id, texts with problems (`ModuleDescriptor::check_texts`) and a second module
    /// that owns the keymap or the user commands. A default key already bound is not refused: the keymap's merge does
    /// not use it.
    pub fn register(&mut self, module: Box<dyn Module>) -> Result<(), RegistryError> {
        let descriptor = module.descriptor();
        let id = descriptor.id();
        let name = id.as_str().to_owned();
        if self.module(id).is_some() {
            return Err(RegistryError::DuplicateModule { id: name });
        }
        let problems = descriptor.check_texts(&self.shipped);
        if !problems.is_empty() {
            return Err(RegistryError::Texts { module: name, problems });
        }
        if descriptor.keymaps().is_some() && self.keymaps().is_some() {
            return Err(RegistryError::ProvidedTwice { what: "keymaps", module: name });
        }
        if descriptor.user_commands().is_some() && self.user_commands().is_some() {
            return Err(RegistryError::ProvidedTwice { what: "user-commands", module: name });
        }
        let texts = |locale: Locale, error| RegistryError::Texts {
            module: name.clone(),
            problems: vec![TextProblem::Dictionary { locale, error }],
        };
        let mut english = self.english.clone();
        let parsed = Dictionary::parse(id.as_str(), descriptor.locales().english());
        english
            .merge(parsed.map_err(|error| texts(Locale::english(), error))?)
            .map_err(|error| texts(Locale::english(), error))?;
        let mut translations = self.translations.clone();
        for (locale, json) in descriptor.locales().translations() {
            let parsed = Dictionary::parse(id.as_str(), json).map_err(|error| texts(locale.clone(), error))?;
            translations
                .entry(locale.clone())
                .or_default()
                .merge(parsed)
                .map_err(|error| texts(locale.clone(), error))?;
        }
        self.english = english;
        self.translations = translations;
        self.modules.push(module);
        Ok(())
    }

    /// The modules, in registration order.
    pub fn modules(&self) -> impl Iterator<Item = &dyn Module> {
        self.modules.iter().map(Box::as_ref)
    }

    /// The module of `id`.
    pub fn module(&self, id: &ModuleId) -> Option<&dyn Module> {
        self.modules().find(|module| module.descriptor().id() == id)
    }

    /// The action of `id` with the module that offers it.
    pub fn action(&self, id: &ActionId) -> Option<(&dyn Module, &ActionDescriptor)> {
        let module = self.module(id.module())?;
        let action = module.descriptor().actions().iter().find(|action| &action.id == id)?;
        Some((module, action))
    }

    /// The module that owns the keymap and its provision.
    pub fn keymaps(&self) -> Option<(&ModuleId, &Keymaps)> {
        self.modules()
            .find_map(|module| module.descriptor().keymaps().map(|keymaps| (module.descriptor().id(), keymaps)))
    }

    /// The one module that owns the user commands, with its provision; `None` without one.
    pub fn user_commands(&self) -> Option<(&ModuleId, &UserCommands)> {
        self.modules()
            .find_map(|module| module.descriptor().user_commands().map(|commands| (module.descriptor().id(), commands)))
    }

    /// The core's commands (`core_commands`, described), then every action in registration order (title
    /// `<module>.action.<name>.name`, description `.description`, its `applies`): the key editor's order.
    pub fn described(&self) -> Vec<Described> {
        let core = core_commands().into_iter().map(|command| command.described());
        let actions = self.modules().flat_map(|module| module.descriptor().actions()).map(|action| Described {
            command: KeyCommand::RunAction { action: action.id.clone() },
            title: Text::new(action.name_key()),
            description: Text::new(action.description_key()),
            applies: action.applies,
            menu: action.menu,
            context: action.context.clone(),
            at: KeyContext::Panels,
        });
        core.chain(actions).collect()
    }

    /// Every action's `RunAction` with its default keys, in registration order.
    pub fn default_keys(&self) -> Vec<(KeyCommand, Vec<KeyChord>)> {
        let actions = self.modules().flat_map(|module| module.descriptor().actions());
        actions
            .map(|action| (KeyCommand::RunAction { action: action.id.clone() }, action.default_keys.clone()))
            .collect()
    }

    /// Whether a command exists in `context`: a core command in its own one, an action a module declares in the
    /// panels; `RunUserCommand` is false (plan 04 asks the user commands).
    pub fn knows(&self, command: &KeyCommand, context: KeyContext) -> bool {
        match command {
            KeyCommand::RunAction { action } => context == KeyContext::Panels && self.action(action).is_some(),
            KeyCommand::RunUserCommand { .. } => false,
            other => core_commands().iter().any(|core| core.command == *other && core.at == context),
        }
    }

    /// Every action, as the action bar shows it; `keys` = every chord `keymap` binds to its `RunAction`, in order.
    pub fn actions(&self, keymap: &[KeyBinding]) -> Vec<ActionView> {
        let actions = self.modules().flat_map(|module| module.descriptor().actions());
        actions
            .map(|action| {
                let command = KeyCommand::RunAction { action: action.id.clone() };
                ActionView {
                    id: action.id.clone(),
                    applies: action.applies,
                    keys: keymap
                        .iter()
                        .filter(|binding| binding.command == command)
                        .map(|binding| binding.chord.clone())
                        .collect(),
                    name: Text::new(action.name_key()),
                    description: Text::new(action.description_key()),
                }
            })
            .collect()
    }

    /// Every module's setting descriptors, in registration order, for the schema.
    pub fn settings(&self) -> Vec<&[SettingDescriptor]> {
        self.modules().map(|module| module.descriptor().settings()).collect()
    }

    /// The locales the app ships, English first.
    pub(crate) fn shipped(&self) -> &[Locale] {
        &self.shipped
    }

    /// The core's English dictionary followed by every module's.
    pub(crate) fn english(&self) -> &Dictionary {
        &self.english
    }

    /// Every module's translation for `locale`, merged; `None` when no module has one.
    pub(crate) fn translation(&self, locale: &Locale) -> Option<&Dictionary> {
        self.translations.get(locale)
    }
}

impl fmt::Debug for Registry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Registry").field("modules", &self.modules().count()).finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TestModule, commands_provider, descriptor, keymap_provider, with_keys};
    use commander_core::{
        ActionDescriptor, Applies, ContextPlace, KeyChord, KeyContext, Keymap, MenuId, MenuPlace, ModuleDescriptor,
        Preset, UserCommandId, core_commands,
    };

    fn register_keys(registry: &mut Registry, action: &str, keys: &[&str]) -> Result<(), RegistryError> {
        let module = action.split('.').next().unwrap_or_default();
        let described = with_keys(&descriptor(module, &[(action, None)]), keys);
        registry.register(Box::new(TestModule::new(described)))
    }

    fn register(registry: &mut Registry, id: &str, actions: &[(&str, Option<&str>)]) -> Result<(), RegistryError> {
        registry.register(Box::new(TestModule::new(descriptor(id, actions))))
    }

    fn run_action(id: &str) -> KeyCommand {
        KeyCommand::RunAction { action: ActionId::parse(id).unwrap() }
    }

    fn preset(id: &'static str) -> Preset {
        Preset { id, keymaps: vec![Keymap { context: KeyContext::Panels, bindings: Vec::new() }] }
    }

    /// What a refused module must leave as it was.
    fn snapshot(registry: &Registry) -> String {
        let (actions, keys) = (registry.actions(&[]), registry.default_keys());
        format!("{} {actions:?} {keys:?} {:?}", registry.modules().count(), registry.english())
    }

    fn problem(error: DictionaryError) -> TextProblem {
        TextProblem::Dictionary { locale: Locale::english(), error }
    }

    mod negative {
        use super::*;
        use crate::testing::with_english;

        #[test]
        fn refuses_a_second_module_with_the_same_id() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "demo", &[]).unwrap();
            let error = register(&mut registry, "demo", &[]).unwrap_err();
            assert_eq!(error, RegistryError::DuplicateModule { id: "demo".to_owned() });
        }

        #[test]
        fn refuses_a_dictionary_key_outside_the_module_namespace() {
            let mut registry = Registry::new().unwrap();
            let module = TestModule::new(with_english(&descriptor("demo", &[]), r#"{"other.view.title": "x"}"#));
            let error = registry.register(Box::new(module)).unwrap_err();
            let expected = DictionaryError::OutsideNamespace { key: "other.view.title".to_owned() };
            assert_eq!(error, RegistryError::Texts { module: "demo".to_owned(), problems: vec![problem(expected)] });
        }

        #[test]
        fn refuses_a_dictionary_that_is_not_flat_json() {
            let mut registry = Registry::new().unwrap();
            let module = TestModule::new(with_english(&descriptor("demo", &[]), r#"{"demo.a.b": {"c": "d"}}"#));
            let error = registry.register(Box::new(module)).unwrap_err();
            let expected = DictionaryError::NotFlat { key: "demo.a.b".to_owned() };
            assert_eq!(error, RegistryError::Texts { module: "demo".to_owned(), problems: vec![problem(expected)] });
        }

        #[test]
        fn refuses_a_module_missing_an_action_name() {
            let mut registry = Registry::new().unwrap();
            let module = TestModule::new(with_english(&descriptor("demo", &[("demo.peek", None)]), "{}"));
            let error = registry.register(Box::new(module)).unwrap_err();
            let missing = |key: &str| TextProblem::MissingText { key: key.to_owned() };
            let problems = vec![missing("demo.action.peek.name"), missing("demo.action.peek.description")];
            assert_eq!(error, RegistryError::Texts { module: "demo".to_owned(), problems });
        }

        #[test]
        fn refuses_a_second_keymap_provider() {
            let mut registry = Registry::new().unwrap();
            registry.register(Box::new(TestModule::new(keymap_provider("first", vec![preset("one")])))).unwrap();
            let second = TestModule::new(keymap_provider("second", vec![preset("one")]));
            let error = registry.register(Box::new(second)).unwrap_err();
            assert_eq!(error, RegistryError::ProvidedTwice { what: "keymaps", module: "second".to_owned() });
            assert_eq!(registry.keymaps().map(|(id, _)| id.as_str()), Some("first"));
        }

        #[test]
        fn a_second_user_commands_provider_is_refused() {
            let mut registry = Registry::new().unwrap();
            registry.register(Box::new(TestModule::new(commands_provider("first")))).unwrap();
            let error = registry.register(Box::new(TestModule::new(commands_provider("second")))).unwrap_err();
            assert_eq!(error, RegistryError::ProvidedTwice { what: "user-commands", module: "second".to_owned() });
            assert_eq!(registry.user_commands().map(|(id, _)| id.as_str()), Some("first"));
        }

        #[test]
        fn a_refused_module_leaves_the_registry_unchanged() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "first", &[("first.peek", Some("F3"))]).unwrap();
            let before = snapshot(&registry);
            let module = TestModule::new(with_english(&descriptor("second", &[("second.look", Some("F4"))]), "{}"));
            registry.register(Box::new(module)).unwrap_err();
            assert_eq!(before, snapshot(&registry));
            assert!(registry.module(&ModuleId::new("second").unwrap()).is_none());
        }

        #[test]
        fn knows_no_undeclared_action() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "demo", &[("demo.peek", None)]).unwrap();
            assert!(!registry.knows(&run_action("demo.look"), KeyContext::Panels));
            assert!(!registry.knows(&run_action("other.peek"), KeyContext::Panels));
        }

        #[test]
        fn knows_no_user_command() {
            let registry = Registry::new().unwrap();
            let command = KeyCommand::RunUserCommand { command: UserCommandId::new(1) };
            assert!(!registry.knows(&command, KeyContext::Panels));
        }
    }

    mod positive {
        use super::*;

        fn id(text: &str) -> ModuleId {
            ModuleId::new(text).unwrap()
        }

        #[test]
        fn lists_modules_in_registration_order() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "zeta", &[]).unwrap();
            register(&mut registry, "alpha", &[]).unwrap();
            let ids: Vec<&str> = registry.modules().map(|module| module.descriptor().id().as_str()).collect();
            assert_eq!(ids, ["zeta", "alpha"]);
            assert!(registry.module(&id("alpha")).is_some());
        }

        #[test]
        fn finds_an_action_by_id() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "demo", &[("demo.peek", None), ("demo.look", Some("F3"))]).unwrap();
            let look = ActionId::parse("demo.look").unwrap();
            let (module, action) = registry.action(&look).unwrap();
            assert_eq!(module.descriptor().id(), &id("demo"));
            assert_eq!(action.id, look);
            assert!(registry.action(&ActionId::parse("demo.none").unwrap()).is_none());
            assert!(registry.action(&ActionId::parse("other.look").unwrap()).is_none());
            let views = registry.actions(&[]);
            assert_eq!(views.len(), 2);
            assert_eq!(views[1].name.key().as_str(), "demo.action.look.name");
        }

        #[test]
        fn a_default_key_bound_by_the_core_is_accepted() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "demo", &[("demo.peek", Some("Enter"))]).unwrap();
            assert_eq!(registry.default_keys().len(), 1);
        }

        #[test]
        fn described_lists_the_core_commands_then_the_actions() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "demo", &[("demo.peek", None), ("demo.look", None)]).unwrap();
            let described = registry.described();
            let core = core_commands().len();
            assert_eq!(described.len(), core + 2);
            assert_eq!(described[0], core_commands()[0].described());
            assert_eq!(described[core].command, run_action("demo.peek"));
            assert_eq!(described[core].title.key().as_str(), "demo.action.peek.name");
            assert_eq!(described[core + 1].description.key().as_str(), "demo.action.look.description");
            assert_eq!(described[core + 1].applies, Applies::Anywhere);
        }

        #[test]
        fn described_carries_the_actions_places() {
            let plain = descriptor("demo", &[("demo.peek", None), ("demo.look", None)]);
            let place = MenuPlace::new(MenuId::File, 2, 3);
            let actions = plain.actions().iter().map(|action| match action.id.name() {
                "peek" => ActionDescriptor {
                    menu: Some(place),
                    context: vec![ContextPlace::Entry, ContextPlace::Background],
                    ..action.clone()
                },
                _ => action.clone(),
            });
            let placed =
                ModuleDescriptor::new(plain.id().clone(), actions.collect(), Vec::new(), &[], plain.locales().clone());
            let mut registry = Registry::new().unwrap();
            registry.register(Box::new(TestModule::new(placed.unwrap()))).unwrap();
            let described = registry.described();
            let core = core_commands().len();
            assert_eq!(described[core].menu, Some(place));
            assert_eq!(described[core].context, [ContextPlace::Entry, ContextPlace::Background]);
            assert_eq!(described[core + 1].menu, None);
            assert_eq!(described[core + 1].context.len(), 0);
        }

        #[test]
        fn default_keys_follow_the_registration_order() {
            let mut registry = Registry::new().unwrap();
            register_keys(&mut registry, "demo.trash", &["F8", "Delete"]).unwrap();
            register(&mut registry, "other", &[("other.peek", None)]).unwrap();
            let defaults = registry.default_keys();
            let keys: Vec<(KeyCommand, Vec<&str>)> = defaults
                .iter()
                .map(|(command, chords)| (command.clone(), chords.iter().map(KeyChord::key).collect()))
                .collect();
            assert_eq!(keys, [(run_action("demo.trash"), vec!["F8", "Delete"]), (run_action("other.peek"), vec![])]);
        }

        #[test]
        fn knows_the_core_commands_and_the_declared_actions() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "demo", &[("demo.peek", None)]).unwrap();
            assert!(registry.knows(&KeyCommand::Open, KeyContext::Panels));
            assert!(registry.knows(&run_action("demo.peek"), KeyContext::Panels));
        }

        #[test]
        fn actions_take_their_keys_from_the_given_keymap() {
            let mut registry = Registry::new().unwrap();
            register_keys(&mut registry, "demo.trash", &["F8"]).unwrap();
            register(&mut registry, "other", &[("other.peek", None)]).unwrap();
            let bind = |key: &str, command: KeyCommand| KeyBinding { chord: KeyChord::new(key, &[]).unwrap(), command };
            let keymap = [
                bind("F5", run_action("demo.trash")),
                bind("Enter", KeyCommand::Open),
                bind("Delete", run_action("demo.trash")),
            ];
            let actions = registry.actions(&keymap);
            let keys: Vec<Vec<&str>> =
                actions.iter().map(|action| action.keys.iter().map(KeyChord::key).collect()).collect();
            assert_eq!(keys, [vec!["F5", "Delete"], vec![]]);
        }

        #[test]
        fn one_keymap_provider_is_accepted() {
            let mut registry = Registry::new().unwrap();
            registry.register(Box::new(TestModule::new(keymap_provider("keys", vec![preset("one")])))).unwrap();
            assert_eq!(registry.keymaps().map(|(id, keymaps)| (id.as_str(), keymaps.presets.len())), Some(("keys", 1)));
        }

        #[test]
        fn the_user_commands_provider_is_found() {
            let mut registry = Registry::new().unwrap();
            assert!(registry.user_commands().is_none());
            register(&mut registry, "demo", &[("demo.peek", None)]).unwrap();
            registry.register(Box::new(TestModule::new(commands_provider("commands")))).unwrap();
            let found = registry.user_commands().map(|(id, commands)| (id.as_str(), commands.list_setting.as_str()));
            assert_eq!(found, Some(("commands", "commands.list")));
        }

        #[test]
        fn merges_the_dictionaries_of_two_modules() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "first", &[("first.peek", None)]).unwrap();
            register(&mut registry, "second", &[("second.look", None)]).unwrap();
            let english = registry.english();
            assert!(english.get("core.zone.kind.volume").is_some());
            assert!(english.get("first.action.peek.name").is_some());
            assert!(english.get("second.action.look.description").is_some());
        }
    }
}
