use std::collections::BTreeMap;
use std::fmt;

use commander_core::{
    ActionDescriptor, ActionId, ActionView, Dictionary, DictionaryError, KeyBinding, KeyCommand, Locale, Module,
    ModuleId, SettingDescriptor, Text, TextProblem, core_dictionary, default_keymap, shipped_locales,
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
    /// An action's default key is already bound.
    #[error("the default key of an action of `{module}` is already bound: `{key}`")]
    KeyTaken {
        /// The module's id.
        module: String,
        /// The key chord, as its key name.
        key: String,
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

    /// Refuses a second module of one id, texts with problems (`ModuleDescriptor::check_texts`), and a default key
    /// already bound: by the default keymap, an earlier module or an earlier key of this module (its own action's
    /// included).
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
        let mut taken: Vec<_> = self.keymap().into_iter().map(|binding| binding.chord).collect();
        for chord in descriptor.actions().iter().flat_map(|action| action.default_keys.iter().cloned()) {
            if taken.contains(&chord) {
                return Err(RegistryError::KeyTaken { module: name, key: chord.key().to_owned() });
            }
            taken.push(chord);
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

    /// `default_keymap()` followed by one binding per default key of every action, in registration order.
    pub fn keymap(&self) -> Vec<KeyBinding> {
        let keys = self.modules().flat_map(|module| module.descriptor().actions()).flat_map(|action| {
            let command = KeyCommand::RunAction { action: action.id.clone() };
            action.default_keys.iter().map(move |chord| KeyBinding { chord: chord.clone(), command: command.clone() })
        });
        default_keymap().into_iter().chain(keys).collect()
    }

    /// Every action, as the action bar shows it, in registration order.
    pub fn actions(&self) -> Vec<ActionView> {
        let actions = self.modules().flat_map(|module| module.descriptor().actions());
        actions
            .map(|action| ActionView {
                id: action.id.clone(),
                applies: action.applies,
                keys: action.default_keys.clone(),
                name: Text::new(action.name_key()),
                description: Text::new(action.description_key()),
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
    use crate::testing::{TestModule, descriptor, with_keys};

    fn register_keys(registry: &mut Registry, action: &str, keys: &[&str]) -> Result<(), RegistryError> {
        let module = action.split('.').next().unwrap_or_default();
        let described = with_keys(&descriptor(module, &[(action, None)]), keys);
        registry.register(Box::new(TestModule::new(described)))
    }

    fn register(registry: &mut Registry, id: &str, actions: &[(&str, Option<&str>)]) -> Result<(), RegistryError> {
        registry.register(Box::new(TestModule::new(descriptor(id, actions))))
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
        fn refuses_a_default_key_bound_by_the_core() {
            let mut registry = Registry::new().unwrap();
            let error = register(&mut registry, "demo", &[("demo.peek", Some("Enter"))]).unwrap_err();
            assert_eq!(error, RegistryError::KeyTaken { module: "demo".to_owned(), key: "Enter".to_owned() });
        }

        #[test]
        fn refuses_a_default_key_bound_by_another_module() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "first", &[("first.peek", Some("F3"))]).unwrap();
            let error = register(&mut registry, "second", &[("second.look", Some("F3"))]).unwrap_err();
            assert_eq!(error, RegistryError::KeyTaken { module: "second".to_owned(), key: "F3".to_owned() });
        }

        #[test]
        fn a_key_bound_twice_by_one_action_is_refused() {
            let mut registry = Registry::new().unwrap();
            let error = register_keys(&mut registry, "demo.trash", &["F8", "F8"]).unwrap_err();
            assert_eq!(error, RegistryError::KeyTaken { module: "demo".to_owned(), key: "F8".to_owned() });
        }

        #[test]
        fn a_second_key_taken_by_the_keymap_is_refused() {
            let mut registry = Registry::new().unwrap();
            let error = register_keys(&mut registry, "demo.trash", &["F8", "Enter"]).unwrap_err();
            assert_eq!(error, RegistryError::KeyTaken { module: "demo".to_owned(), key: "Enter".to_owned() });
            assert_eq!(registry.keymap(), default_keymap());
        }

        #[test]
        fn a_refused_module_leaves_the_registry_unchanged() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "first", &[("first.peek", Some("F3"))]).unwrap();
            let before =
                (registry.modules().count(), registry.keymap(), registry.actions(), registry.english().clone());
            register(&mut registry, "second", &[("second.look", Some("F3"))]).unwrap_err();
            let after = (registry.modules().count(), registry.keymap(), registry.actions(), registry.english().clone());
            assert_eq!(before, after);
            assert!(registry.module(&ModuleId::new("second").unwrap()).is_none());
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
            let views = registry.actions();
            assert_eq!(views.len(), 2);
            assert_eq!(views[1].name.key().as_str(), "demo.action.look.name");
        }

        #[test]
        fn the_keymap_adds_module_keys_after_the_defaults() {
            let mut registry = Registry::new().unwrap();
            register(&mut registry, "demo", &[("demo.peek", Some("F3")), ("demo.look", None)]).unwrap();
            let keymap = registry.keymap();
            let defaults = default_keymap();
            assert_eq!(keymap.len(), defaults.len() + 1);
            assert_eq!(keymap[..defaults.len()], defaults[..]);
            let command = KeyCommand::RunAction { action: ActionId::parse("demo.peek").unwrap() };
            assert_eq!(keymap[defaults.len()].command, command);
            assert_eq!(keymap[defaults.len()].chord.key(), "F3");
        }

        #[test]
        fn every_default_key_is_a_binding() {
            let mut registry = Registry::new().unwrap();
            register_keys(&mut registry, "demo.trash", &["F8", "Delete"]).unwrap();
            let defaults = default_keymap();
            let added = &registry.keymap()[defaults.len()..];
            let keys: Vec<&str> = added.iter().map(|binding| binding.chord.key()).collect();
            assert_eq!(keys, ["F8", "Delete"]);
            let command = KeyCommand::RunAction { action: ActionId::parse("demo.trash").unwrap() };
            assert!(added.iter().all(|binding| binding.command == command));
        }

        #[test]
        fn the_action_view_lists_its_keys() {
            let mut registry = Registry::new().unwrap();
            register_keys(&mut registry, "demo.trash", &["F8", "Delete"]).unwrap();
            register(&mut registry, "other", &[("other.peek", None)]).unwrap();
            let actions = registry.actions();
            let keys: Vec<Vec<&str>> =
                actions.iter().map(|action| action.keys.iter().map(commander_core::KeyChord::key).collect()).collect();
            assert_eq!(keys, [vec!["F8", "Delete"], vec![]]);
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
