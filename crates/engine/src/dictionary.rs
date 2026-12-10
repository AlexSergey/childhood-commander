//! The dictionary the UI asks for: the core's texts and every module's, for a locale, over English.

use commander_core::{Dictionary, DictionaryError};

/// The core's translation, then every module's, each key missing in them filled from `english`.
pub(crate) fn merged(
    core: Option<Dictionary>,
    modules: Option<&Dictionary>,
    english: &Dictionary,
) -> Result<Dictionary, DictionaryError> {
    let mut merged = core.unwrap_or_default();
    if let Some(modules) = modules {
        merged.merge(modules.clone())?;
    }
    merged.fill_from(english);
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use commander_core::{
        ActionDescriptor, ActionId, Applies, Locale, Locales, ModuleId, TextProblem, TranslationProblem,
        core_dictionary,
    };

    use super::*;
    use crate::testing::TestModule;
    use crate::{Registry, RegistryError};

    const ENGLISH: &str = r#"{"demo.action.peek.name": "Peek", "demo.action.peek.description": "Look"}"#;

    fn ru() -> Locale {
        Locale::parse("ru").unwrap()
    }

    fn demo_module(translation: Option<&'static str>) -> Box<TestModule> {
        let id = ActionId::parse("demo.peek").unwrap();
        let actions = vec![ActionDescriptor {
            id,
            applies: Applies::Anywhere,
            default_keys: Vec::new(),
            menu: None,
            context: Vec::new(),
        }];
        let locales = match translation {
            Some(json) => Locales::new(ENGLISH).with(ru(), json),
            None => Locales::new(ENGLISH),
        };
        let descriptor =
            commander_core::ModuleDescriptor::new(ModuleId::new("demo").unwrap(), actions, vec![], &[], locales);
        Box::new(TestModule::new(descriptor.unwrap()))
    }

    fn registry(translation: Option<&'static str>) -> Registry {
        let mut registry = Registry::with_shipped(vec![Locale::english(), ru()]).unwrap();
        registry.register(demo_module(translation)).unwrap();
        registry
    }

    fn dictionary(registry: &Registry, locale: &Locale) -> Dictionary {
        let core = core_dictionary(locale).unwrap();
        merged(core, registry.translation(locale), registry.english()).unwrap()
    }

    mod negative {
        use super::*;

        #[test]
        fn refuses_a_module_whose_texts_have_problems() {
            let mut registry = Registry::new().unwrap();
            let translation = r#"{"demo.action.gone.name": "x"}"#;
            let error = registry.register(demo_module(Some(translation))).unwrap_err();
            let problem = TranslationProblem::UnknownKey { key: "demo.action.gone.name".to_owned() };
            let problems =
                vec![TextProblem::UnshippedLocale { locale: ru() }, TextProblem::Translation { locale: ru(), problem }];
            assert_eq!(error, RegistryError::Texts { module: "demo".to_owned(), problems });
        }

        #[test]
        fn an_unknown_locale_is_refused() {
            let setup = crate::testing::engine_on(&[], Vec::new());
            let error = setup.engine.dictionary("ru").unwrap_err();
            assert_eq!(error, commander_core::CommandError::UnknownLocale { locale: "ru".to_owned() });
        }

        #[test]
        fn a_malformed_locale_is_refused() {
            let setup = crate::testing::engine_on(&[], Vec::new());
            let error = setup.engine.dictionary("Russian").unwrap_err();
            assert_eq!(error, commander_core::CommandError::UnknownLocale { locale: "Russian".to_owned() });
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_english_dictionary_holds_core_and_module_keys() {
            let english = dictionary(&registry(None), &Locale::english());
            assert!(english.get("core.zone.kind.volume").is_some());
            assert_eq!(english.get("demo.action.peek.name"), Some("Peek"));
        }

        #[test]
        fn a_missing_translated_key_falls_back_to_english() {
            let translation = r#"{"demo.action.peek.name": "Смотр"}"#;
            let russian = dictionary(&registry(Some(translation)), &ru());
            assert_eq!(russian.get("demo.action.peek.name"), Some("Смотр"));
            assert_eq!(russian.get("demo.action.peek.description"), Some("Look"));
            assert!(russian.get("core.zone.kind.volume").is_some());
        }

        #[test]
        fn core_keys_come_first_and_stay_unchanged() {
            let registry = registry(None);
            let english = dictionary(&registry, &Locale::english());
            let core = core_dictionary(&Locale::english()).unwrap().unwrap();
            for key in core.text_keys() {
                assert_eq!(english.get(&key), core.get(&key));
            }
            assert!(core.get("demo.action.peek.name").is_none());
        }

        #[test]
        fn the_engine_serves_the_dictionary_of_a_shipped_locale() {
            let setup = crate::testing::engine_on(&[], vec![demo_module(None)]);
            let english = setup.engine.dictionary("en").unwrap();
            assert_eq!(english.get("demo.action.peek.name"), Some("Peek"));
            assert!(english.get("core.zone.kind.volume").is_some());
        }
    }
}
