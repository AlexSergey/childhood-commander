//! The module contract: what a feature implements and the engine drives.

use std::fmt;

use serde::Serialize;
use ts_rs::TS;

use crate::cancel::CancelToken;
use crate::clock::Clock;
use crate::form::Reply;
use crate::ids::{ActionId, ModuleId};
use crate::keymap::KeyChord;
use crate::locale::Locale;
use crate::question::Question;
use crate::questions::{Questions, Unanswered};
use crate::settings::{ModuleSettings, SettingDescriptor, SettingSection};
use crate::source::{FolderSource, SourceError};
use crate::target::Target;
use crate::text::{Text, TextKey};
use crate::texts::{MODULE_FAILED, core_text};
use crate::view::Outcomes;

/// A feature the engine drives.
pub trait Module: Send + Sync {
    /// What the module declares: its actions, settings, texts and dictionaries.
    fn descriptor(&self) -> &ModuleDescriptor;

    /// Runs `action` on `target`, reporting what it wants to `out`.
    fn run(
        &self,
        action: &ActionId,
        target: &Target,
        cx: &ModuleContext<'_>,
        out: &mut dyn Outcomes,
    ) -> Result<(), ModuleError>;
}

/// Where an action applies: anywhere in a panel, on the entry under the cursor, or on the selection (the cursor's
/// entry when nothing is selected).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Applies {
    /// Anywhere in a panel.
    Anywhere,
    /// On the entry under the cursor.
    Entry,
    /// On the selection.
    Selection,
}

/// An action a module offers. Its texts by convention: `<module>.action.<name>.name` and `.description`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDescriptor {
    /// The action's id.
    pub id: ActionId,
    /// Where the action applies.
    pub applies: Applies,
    /// The keys bound to the action until the user rebinds them, in order; the action bar shows the first.
    pub default_keys: Vec<KeyChord>,
}

impl ActionDescriptor {
    /// The text key of the action's name.
    pub fn name_key(&self) -> TextKey {
        self.text_key("name")
    }

    /// The text key of the action's description.
    pub fn description_key(&self) -> TextKey {
        self.text_key("description")
    }

    fn text_key(&self, part: &str) -> TextKey {
        // Both parts of an action id are kebab-case, so the key is well formed.
        TextKey::derived(format!("{}.action.{}.{part}", self.id.module().as_str(), self.id.name()))
    }
}

/// A module's dictionaries, embedded with `include_str!`: English always, translations by locale.
#[derive(Clone, Debug)]
pub struct Locales {
    english: &'static str,
    translations: Vec<(Locale, &'static str)>,
}

impl Locales {
    /// Dictionaries holding only the English one.
    pub fn new(english: &'static str) -> Self {
        Self { english, translations: Vec::new() }
    }

    /// Adds the translation for `locale`.
    #[must_use]
    pub fn with(mut self, locale: Locale, json: &'static str) -> Self {
        self.translations.push((locale, json));
        self
    }

    /// The English dictionary.
    pub fn english(&self) -> &'static str {
        self.english
    }

    /// The translations, in the order they were added.
    pub fn translations(&self) -> impl Iterator<Item = (&Locale, &'static str)> {
        self.translations.iter().map(|(locale, json)| (locale, *json))
    }

    /// The dictionary for `locale`: the English one for `en`, none when there is no translation.
    pub fn get(&self, locale: &Locale) -> Option<&'static str> {
        if *locale == Locale::english() {
            return Some(self.english);
        }
        self.translations.iter().find(|(known, _)| known == locale).map(|(_, json)| *json)
    }
}

/// Why a descriptor was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DescriptorError {
    /// An action, setting or text belongs to another module.
    #[error("`{id}` is outside the module's namespace")]
    OutsideNamespace {
        /// The offending id or key.
        id: String,
    },
    /// An action, setting or text is declared twice.
    #[error("`{id}` is declared twice")]
    Duplicate {
        /// The offending id or key.
        id: String,
    },
    /// A text key is malformed.
    #[error("`{key}` is not a valid text key")]
    BadText {
        /// The offending key.
        key: String,
    },
    /// A module's setting placed in a core section.
    #[error("`{key}` is placed in a core section")]
    CoreSection {
        /// The offending key.
        key: String,
    },
}

/// What a module declares about itself.
#[derive(Clone, Debug)]
pub struct ModuleDescriptor {
    id: ModuleId,
    actions: Vec<ActionDescriptor>,
    settings: Vec<SettingDescriptor>,
    texts: Vec<TextKey>,
    locales: Locales,
}

impl ModuleDescriptor {
    /// `texts`: the keys the module emits besides its actions' and settings' derived ones. Refuses an action, a
    /// setting or a text outside the module's namespace, and a duplicate of any.
    pub fn new(
        id: ModuleId,
        actions: Vec<ActionDescriptor>,
        settings: Vec<SettingDescriptor>,
        texts: &[&str],
        locales: Locales,
    ) -> Result<Self, DescriptorError> {
        let outside = |id: &str| DescriptorError::OutsideNamespace { id: id.to_owned() };
        let mut action_ids = Vec::new();
        for action in &actions {
            let name = String::from(action.id.clone());
            if action.id.module() != &id {
                return Err(outside(&name));
            }
            if action_ids.contains(&name) {
                return Err(DescriptorError::Duplicate { id: name });
            }
            action_ids.push(name);
        }
        let mut setting_keys = Vec::new();
        for setting in &settings {
            let key = setting.key().as_str();
            if setting.key().module() != id.as_str() {
                return Err(outside(key));
            }
            if setting.section().is_some() {
                return Err(DescriptorError::CoreSection { key: key.to_owned() });
            }
            if setting_keys.contains(&key) {
                return Err(DescriptorError::Duplicate { id: key.to_owned() });
            }
            setting_keys.push(key);
        }
        let mut parsed = Vec::new();
        for text in texts {
            let key = TextKey::new(text).map_err(|_| DescriptorError::BadText { key: (*text).to_owned() })?;
            if key.namespace() != id.as_str() {
                return Err(outside(text));
            }
            parsed.push(key);
        }
        let descriptor = Self { id, actions, settings, texts: parsed, locales };
        let mut seen = Vec::new();
        for key in descriptor.required_keys() {
            if seen.contains(&key) {
                return Err(DescriptorError::Duplicate { id: key.as_str().to_owned() });
            }
            seen.push(key);
        }
        Ok(descriptor)
    }

    /// The module's id.
    pub fn id(&self) -> &ModuleId {
        &self.id
    }

    /// The module's actions.
    pub fn actions(&self) -> &[ActionDescriptor] {
        &self.actions
    }

    /// The module's settings.
    pub fn settings(&self) -> &[SettingDescriptor] {
        &self.settings
    }

    /// The extra text keys the module emits.
    pub fn texts(&self) -> &[TextKey] {
        &self.texts
    }

    /// The module's dictionaries.
    pub fn locales(&self) -> &Locales {
        &self.locales
    }

    /// Every key the module's English dictionary must hold: its actions', its settings' labels and descriptions, its
    /// name and description when a setting is shown, its texts.
    pub fn required_keys(&self) -> Vec<TextKey> {
        let actions = self.actions.iter().flat_map(|action| [action.name_key(), action.description_key()]);
        let settings = self.settings.iter().flat_map(|setting| [setting.label_key(), setting.description_key()]);
        let section = SettingSection::Module(self.id.clone());
        let own = self
            .settings
            .iter()
            .any(SettingDescriptor::shown)
            .then(|| [section.title_key(), section.description_key()]);
        actions.chain(settings).chain(own.into_iter().flatten()).chain(self.texts.iter().cloned()).collect()
    }
}

/// What a module gets to work with; grows without breaking modules.
#[non_exhaustive]
pub struct ModuleContext<'a> {
    /// The current time.
    pub clock: &'a dyn Clock,
    /// Reads folders.
    pub folders: &'a dyn FolderSource,
    /// The module's own settings.
    pub settings: &'a ModuleSettings,
    /// Cancelled when the user stops the action.
    pub cancel: &'a CancelToken,
    /// Asks the user; the action waits for the answer.
    pub questions: &'a dyn Questions,
    /// The user's language, in which a module words a name it proposes.
    pub locale: &'a Locale,
}

impl<'a> ModuleContext<'a> {
    /// A context over the given ports.
    pub fn new(
        clock: &'a dyn Clock,
        folders: &'a dyn FolderSource,
        settings: &'a ModuleSettings,
        cancel: &'a CancelToken,
        questions: &'a dyn Questions,
        locale: &'a Locale,
    ) -> Self {
        Self { clock, folders, settings, cancel, questions, locale }
    }

    /// Asks `question` (a form of the module's own texts) and waits for the answer. `Cancelled` and `ShutDown` →
    /// `ModuleError::Cancelled`; `Refused` → `ModuleError::Failed` with the core's `MODULE_FAILED`.
    pub fn ask(&self, question: Question) -> Result<Reply, ModuleError> {
        self.questions.ask(question).map_err(|why| match why {
            Unanswered::Cancelled | Unanswered::ShutDown => ModuleError::Cancelled,
            Unanswered::Refused => ModuleError::Failed { reason: core_text(MODULE_FAILED) },
        })
    }
}

impl fmt::Debug for ModuleContext<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModuleContext").finish_non_exhaustive()
    }
}

/// Why an action did not finish.
#[derive(Debug, thiserror::Error)]
pub enum ModuleError {
    /// The user cancelled.
    #[error("the action was cancelled")]
    Cancelled,
    /// The action failed; `reason` is for the user.
    #[error("the action failed")]
    Failed {
        /// Why, as a text for the user.
        reason: Text,
    },
    /// A folder source failed; the module passes the port's failure through and the engine words it.
    #[error("the folder could not be read")]
    Source(SourceError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::Clock;
    use crate::entry::EntryKind;
    use crate::ids::{EntryId, PanelId, ZoneId};
    use crate::location::Location;
    use crate::settings::{CoreSection, SettingKey, SettingKind, SettingValue};
    use crate::size::Timestamp;
    use crate::target::EntryRef;
    use crate::view::{ModuleView, Outcome, ViewBody};

    fn module_id(id: &str) -> ModuleId {
        ModuleId::new(id).unwrap()
    }

    fn action(id: &str, applies: Applies) -> ActionDescriptor {
        ActionDescriptor { id: ActionId::parse(id).unwrap(), applies, default_keys: Vec::new() }
    }

    fn toggle(key: &str) -> SettingDescriptor {
        SettingDescriptor::new(SettingKey::new(key).unwrap(), SettingKind::Toggle, SettingValue::Toggle(false)).unwrap()
    }

    /// A questions port that gives every question the same answer.
    struct Answering(Result<Reply, Unanswered>);

    impl Questions for Answering {
        fn ask(&self, _: Question) -> Result<Reply, Unanswered> {
            self.0.clone()
        }
    }

    fn form() -> Question {
        let text = |key: &str| Text::new(TextKey::new(key).unwrap());
        crate::form::form_question(text("demo.form.title"), None, Vec::new(), text("demo.form.confirm")).unwrap()
    }

    /// What `ModuleContext::ask` returns when the port answers `answer`.
    fn asked(answer: Result<Reply, Unanswered>) -> Result<Reply, ModuleError> {
        let (settings, cancel, questions) = (ModuleSettings::default(), CancelToken::new(), Answering(answer));
        let locale = Locale::english();
        let cx =
            ModuleContext::new(&positive::FixedClock, &positive::NoFolders, &settings, &cancel, &questions, &locale);
        cx.ask(form())
    }

    fn demo(
        actions: Vec<ActionDescriptor>,
        settings: Vec<SettingDescriptor>,
        texts: &[&str],
    ) -> Result<ModuleDescriptor, DescriptorError> {
        ModuleDescriptor::new(module_id("demo"), actions, settings, texts, Locales::new("{}"))
    }

    mod negative {
        use super::*;

        #[test]
        fn rejects_a_module_setting_in_a_core_section() {
            let placed = toggle("demo.flag").in_section(CoreSection::General);
            let result = demo(vec![], vec![placed], &[]);
            assert_eq!(result.unwrap_err(), DescriptorError::CoreSection { key: "demo.flag".to_owned() });
        }

        #[test]
        fn rejects_an_action_of_another_module() {
            let result = demo(vec![action("other.peek", Applies::Entry)], vec![], &[]);
            assert_eq!(result.unwrap_err(), DescriptorError::OutsideNamespace { id: "other.peek".to_owned() });
        }

        #[test]
        fn rejects_a_setting_of_another_module() {
            let result = demo(vec![], vec![toggle("other.flag")], &[]);
            assert_eq!(result.unwrap_err(), DescriptorError::OutsideNamespace { id: "other.flag".to_owned() });
        }

        #[test]
        fn rejects_a_text_outside_the_namespace() {
            let result = demo(vec![], vec![], &["other.view.title"]);
            assert_eq!(result.unwrap_err(), DescriptorError::OutsideNamespace { id: "other.view.title".to_owned() });
        }

        #[test]
        fn rejects_a_malformed_text() {
            let result = demo(vec![], vec![], &["demo.Title"]);
            assert_eq!(result.unwrap_err(), DescriptorError::BadText { key: "demo.Title".to_owned() });
        }

        #[test]
        fn rejects_a_duplicate_action() {
            let result =
                demo(vec![action("demo.peek", Applies::Entry), action("demo.peek", Applies::Anywhere)], vec![], &[]);
            assert_eq!(result.unwrap_err(), DescriptorError::Duplicate { id: "demo.peek".to_owned() });
        }

        #[test]
        fn rejects_a_duplicate_setting_and_a_duplicate_text() {
            let settings = demo(vec![], vec![toggle("demo.flag"), toggle("demo.flag")], &[]);
            assert_eq!(settings.unwrap_err(), DescriptorError::Duplicate { id: "demo.flag".to_owned() });
            let texts = demo(vec![], vec![], &["demo.view.title", "demo.view.title"]);
            assert_eq!(texts.unwrap_err(), DescriptorError::Duplicate { id: "demo.view.title".to_owned() });
        }

        #[test]
        fn a_missing_translation_gives_none() {
            assert_eq!(Locales::new("{}").get(&Locale::parse("ru").unwrap()), None);
        }

        #[test]
        fn a_refused_ask_fails_the_action() {
            let Err(ModuleError::Failed { reason }) = asked(Err(Unanswered::Refused)) else {
                unreachable!("a refused question fails the action")
            };
            assert_eq!(reason.key().as_str(), "core.module.failed");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_action_may_declare_several_keys() {
            let keys = vec![KeyChord::new("F8", &[]).unwrap(), KeyChord::new("Delete", &[]).unwrap()];
            let trash = ActionDescriptor { default_keys: keys.clone(), ..action("demo.trash", Applies::Selection) };
            let english = r#"{"demo.action.trash.name": "a", "demo.action.trash.description": "b"}"#;
            let descriptor = ModuleDescriptor::new(module_id("demo"), vec![trash], vec![], &[], Locales::new(english));
            assert_eq!(descriptor.unwrap().actions()[0].default_keys, keys);
        }

        #[test]
        fn derives_the_action_text_keys() {
            let peek = action("demo.peek", Applies::Entry);
            assert_eq!(peek.name_key().as_str(), "demo.action.peek.name");
            assert_eq!(peek.description_key().as_str(), "demo.action.peek.description");
        }

        #[test]
        fn the_action_text_keys_are_well_formed_for_hyphenated_names() {
            let open = action("demo-two.open-in-new-tab", Applies::Anywhere);
            for key in [open.name_key(), open.description_key()] {
                assert_eq!(TextKey::new(key.as_str()).as_ref(), Ok(&key));
            }
            assert_eq!(open.name_key().as_str(), "demo-two.action.open-in-new-tab.name");
        }

        fn required(descriptor: &ModuleDescriptor) -> Vec<String> {
            descriptor.required_keys().iter().map(|key| key.as_str().to_owned()).collect()
        }

        #[test]
        fn required_keys_list_actions_settings_and_texts() {
            let descriptor =
                demo(vec![action("demo.peek", Applies::Entry)], vec![toggle("demo.flag")], &["demo.view.title"])
                    .unwrap();
            assert_eq!(
                required(&descriptor),
                [
                    "demo.action.peek.name",
                    "demo.action.peek.description",
                    "demo.flag.label",
                    "demo.flag.description",
                    "demo.module.name",
                    "demo.module.description",
                    "demo.view.title"
                ]
            );
        }

        #[test]
        fn required_keys_hold_each_settings_description() {
            let descriptor = demo(vec![], vec![toggle("demo.a"), toggle("demo.b")], &[]).unwrap();
            let keys = required(&descriptor);
            assert_eq!(keys[..4], ["demo.a.label", "demo.a.description", "demo.b.label", "demo.b.description"]);
        }

        #[test]
        fn a_module_with_a_shown_setting_needs_its_name_and_description() {
            let descriptor = demo(vec![], vec![toggle("demo.flag")], &[]).unwrap();
            let keys = required(&descriptor);
            assert!(keys.contains(&"demo.module.name".to_owned()));
            assert!(keys.contains(&"demo.module.description".to_owned()));
        }

        #[test]
        fn a_module_without_settings_needs_no_name() {
            let descriptor = demo(vec![action("demo.peek", Applies::Entry)], vec![], &[]).unwrap();
            assert!(!required(&descriptor).iter().any(|key| key.starts_with("demo.module.")));
        }

        #[test]
        fn locales_give_english_for_en() {
            let locales = Locales::new("english").with(Locale::parse("ru").unwrap(), "russian");
            assert_eq!(locales.get(&Locale::english()), Some("english"));
            assert_eq!(locales.get(&Locale::parse("ru").unwrap()), Some("russian"));
            assert_eq!(locales.english(), "english");
        }

        #[test]
        fn the_core_keys_parse() {
            assert!(TextKey::new("core.action.text.invalid").is_ok());
        }

        #[test]
        fn a_cancelled_or_shut_down_ask_cancels_the_action() {
            for why in [Unanswered::Cancelled, Unanswered::ShutDown] {
                assert!(matches!(asked(Err(why)), Err(ModuleError::Cancelled)), "{why:?}");
            }
        }

        #[test]
        fn ask_returns_the_reply() {
            let reply = Reply { answer: crate::AnswerKey::Confirm, for_all: false, values: crate::Values::default() };
            assert_eq!(asked(Ok(reply.clone())).unwrap(), reply);
        }

        pub(super) struct FixedClock;

        impl Clock for FixedClock {
            fn now(&self) -> Timestamp {
                Timestamp::from_secs(0)
            }
        }

        pub(super) struct NoFolders;

        impl FolderSource for NoFolders {
            fn capabilities(&self) -> crate::source::Capabilities {
                crate::source::Capabilities::none()
            }

            fn list(
                &self,
                _: &std::path::Path,
                _: &CancelToken,
                _: &mut dyn crate::source::ListingSink,
            ) -> Result<(), SourceError> {
                Ok(())
            }
        }

        struct Peek {
            descriptor: ModuleDescriptor,
        }

        impl Module for Peek {
            fn descriptor(&self) -> &ModuleDescriptor {
                &self.descriptor
            }

            fn run(
                &self,
                action: &ActionId,
                target: &Target,
                cx: &ModuleContext<'_>,
                out: &mut dyn Outcomes,
            ) -> Result<(), ModuleError> {
                if cx.cancel.is_cancelled() {
                    return Err(ModuleError::Cancelled);
                }
                let name = target.cursor.as_ref().map(|entry| entry.name.clone()).unwrap_or_default();
                let title = Text::new(TextKey::new(&format!("demo.action.{}.name", action.name())).unwrap());
                let body =
                    Text::new(TextKey::new("demo.view.body").unwrap()).with("name", crate::text::TextArg::Text(name));
                out.show(ModuleView { title, body: ViewBody::Text { text: body } });
                out.navigate(target.panel.other(), target.folder.clone());
                Ok(())
            }
        }

        #[test]
        fn a_module_runs_end_to_end_as_a_trait_object() {
            let descriptor = demo(vec![action("demo.peek", Applies::Entry)], vec![], &["demo.view.body"]).unwrap();
            let module: Box<dyn Module> = Box::new(Peek { descriptor });
            let folder = Location { zone: ZoneId::new(1), path: "/tmp".into() };
            let cursor = EntryRef {
                id: EntryId::new(1),
                location: folder.clone(),
                name: "a.txt".to_owned(),
                kind: EntryKind::File,
                size: None,
            };
            let target = Target {
                panel: PanelId::Left,
                folder: folder.clone(),
                other_folder: folder.clone(),
                cursor: Some(cursor),
                selected: vec![],
            };
            let settings = ModuleSettings::default();
            let cancel = CancelToken::new();
            let questions = Answering(Err(Unanswered::Cancelled));
            let locale = Locale::english();
            let cx = ModuleContext::new(&FixedClock, &NoFolders, &settings, &cancel, &questions, &locale);
            let mut out: Vec<Outcome> = Vec::new();

            let action_id = module.descriptor().actions()[0].id.clone();
            assert!(target.applies(module.descriptor().actions()[0].applies));
            module.run(&action_id, &target, &cx, &mut out).unwrap();
            assert_eq!(out.len(), 2);
            assert!(matches!(&out[1], Outcome::Navigate { panel: PanelId::Right, to } if *to == folder));

            cancel.cancel();
            assert!(matches!(module.run(&action_id, &target, &cx, &mut out), Err(ModuleError::Cancelled)));
        }
    }
}
