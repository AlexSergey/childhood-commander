//! The module contract: what a feature implements and the engine drives.

use std::fmt;

use serde::Serialize;
use ts_rs::TS;

use crate::cancel::CancelToken;
use crate::clock::Clock;
use crate::form::Reply;
use crate::ids::{ActionId, ModuleId};
use crate::keymap::KeyChord;
use crate::keymaps::Keymaps;
use crate::locale::Locale;
use crate::menu::{ContextPlace, MenuPlace};
use crate::question::Question;
use crate::questions::{Questions, Unanswered};
use crate::settings::{ModuleSettings, SettingDescriptor, SettingKind, SettingSection, Shape};
use crate::source::{FolderSource, SourceError};
use crate::target::Target;
use crate::text::{Text, TextKey};
use crate::texts::{MODULE_FAILED, core_text};
use crate::user_command::UserCommands;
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
    /// Its place in the menu bar; `None` keeps it out of the bar (the palette still lists it).
    pub menu: Option<MenuPlace>,
    /// The right-click menus it is in.
    pub context: Vec<ContextPlace>,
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
    /// A provision names a setting that is not the module's own of the right kind, or a preset id that is not an
    /// option of the preset setting.
    #[error("`{key}` does not fit the module's provision")]
    Provision {
        /// The offending key or id.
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
    keymaps: Option<Keymaps>,
    user_commands: Option<UserCommands>,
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
        let descriptor = Self { id, actions, settings, texts: parsed, locales, keymaps: None, user_commands: None };
        let mut seen = Vec::new();
        for key in descriptor.required_keys() {
            if seen.contains(&key) {
                return Err(DescriptorError::Duplicate { id: key.as_str().to_owned() });
            }
            seen.push(key);
        }
        Ok(descriptor)
    }

    /// Declares that the module owns the keymap. Refused `Provision { key }` when: `presets` is empty; a preset has
    /// two keymaps of one context; the preset setting is not one of the module's settings, not a shown `Choice`, or
    /// its options are not exactly the presets' ids in order; the changes setting is not the module's hidden
    /// `Structured { shape: KeyChanges }`; the notice setting is not the module's hidden `Toggle`.
    pub fn with_keymaps(mut self, keymaps: Keymaps) -> Result<Self, DescriptorError> {
        let refused = |key: &str| DescriptorError::Provision { key: key.to_owned() };
        let own = |key: &crate::settings::SettingKey| self.settings.iter().find(|setting| setting.key() == key);
        let preset_key = keymaps.preset_setting.as_str();
        let ids: Vec<&str> = keymaps.presets.iter().map(|preset| preset.id).collect();
        let options_fit = own(&keymaps.preset_setting).is_some_and(|setting| {
            setting.shown()
                && matches!(setting.kind(), SettingKind::Choice { options } if options.iter().map(String::as_str).eq(ids.iter().copied()))
        });
        if keymaps.presets.is_empty() || !options_fit {
            return Err(refused(preset_key));
        }
        for preset in &keymaps.presets {
            let twice = preset
                .keymaps
                .iter()
                .enumerate()
                .any(|(at, keymap)| preset.keymaps[..at].iter().any(|earlier| earlier.context == keymap.context));
            if twice {
                return Err(refused(preset.id));
            }
        }
        let changes_key = keymaps.changes_setting.as_str();
        let changes_fit = own(&keymaps.changes_setting).is_some_and(|setting| {
            !setting.shown() && matches!(setting.kind(), SettingKind::Structured { shape: Shape::KeyChanges })
        });
        if !changes_fit {
            return Err(refused(changes_key));
        }
        let notice_key = keymaps.notice_setting.as_str();
        let notice_fit = own(&keymaps.notice_setting)
            .is_some_and(|setting| !setting.shown() && matches!(setting.kind(), SettingKind::Toggle));
        if !notice_fit {
            return Err(refused(notice_key));
        }
        self.keymaps = Some(keymaps);
        Ok(self)
    }

    /// Declares that the module owns the user commands. Refused `Provision { key }` (the failing key) when a setting it
    /// names is not the module's own, `list_setting`, `buttons_setting` or `trusted_setting` is not a hidden
    /// `Structured` of `Shape::UserCommands`, `Buttons`, `Trusted`, or `button_bar_setting` is not a shown `Toggle`.
    pub fn with_user_commands(mut self, commands: UserCommands) -> Result<Self, DescriptorError> {
        let own = |key: &crate::settings::SettingKey| self.settings.iter().find(|setting| setting.key() == key);
        let structured = |key: &crate::settings::SettingKey, shape: Shape| {
            own(key).is_some_and(|setting| {
                !setting.shown()
                    && matches!(setting.kind(), SettingKind::Structured { shape: found } if *found == shape)
            })
        };
        let fits = [
            (&commands.list_setting, structured(&commands.list_setting, Shape::UserCommands)),
            (&commands.buttons_setting, structured(&commands.buttons_setting, Shape::Buttons)),
            (&commands.trusted_setting, structured(&commands.trusted_setting, Shape::Trusted)),
            (
                &commands.button_bar_setting,
                own(&commands.button_bar_setting)
                    .is_some_and(|setting| setting.shown() && matches!(setting.kind(), SettingKind::Toggle)),
            ),
        ];
        if let Some((key, _)) = fits.iter().find(|(_, fit)| !fit) {
            return Err(DescriptorError::Provision { key: key.as_str().to_owned() });
        }
        self.user_commands = Some(commands);
        Ok(self)
    }

    /// The user commands the module owns, when it does.
    pub fn user_commands(&self) -> Option<&UserCommands> {
        self.user_commands.as_ref()
    }

    /// The keymap the module owns, when it does.
    pub fn keymaps(&self) -> Option<&Keymaps> {
        self.keymaps.as_ref()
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
    use crate::keymaps::{KeyContext, Keymap, Keymaps, Preset};
    use crate::location::Location;
    use crate::settings::{CoreSection, SettingKey, SettingKind, SettingValue, Structured};
    use crate::size::Timestamp;
    use crate::target::EntryRef;
    use crate::view::{ModuleView, Outcome, ViewBody};

    fn module_id(id: &str) -> ModuleId {
        ModuleId::new(id).unwrap()
    }

    fn action(id: &str, applies: Applies) -> ActionDescriptor {
        ActionDescriptor {
            id: ActionId::parse(id).unwrap(),
            applies,
            default_keys: Vec::new(),
            menu: None,
            context: Vec::new(),
        }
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

    fn choice(key: &str, options: &[&str]) -> SettingDescriptor {
        let kind = SettingKind::Choice { options: options.iter().map(|option| (*option).to_owned()).collect() };
        SettingDescriptor::new(SettingKey::new(key).unwrap(), kind, SettingValue::Text(options[0].to_owned())).unwrap()
    }

    fn changes(key: &str) -> SettingDescriptor {
        SettingDescriptor::new(
            SettingKey::new(key).unwrap(),
            SettingKind::Structured { shape: Shape::KeyChanges },
            SettingValue::Structured(Structured::empty()),
        )
        .unwrap()
        .hidden()
    }

    fn preset(id: &'static str) -> Preset {
        Preset { id, keymaps: vec![Keymap { context: KeyContext::Panels, bindings: Vec::new() }] }
    }

    fn provision(presets: Vec<Preset>) -> Keymaps {
        let key = |key: &str| SettingKey::new(key).unwrap();
        Keymaps {
            presets,
            reserved: Vec::new(),
            preset_setting: key("demo.preset"),
            changes_setting: key("demo.changes"),
            notice_setting: key("demo.notice"),
        }
    }

    /// A descriptor with the usual three settings; each argument replaces one of them.
    fn keyed(settings: Vec<SettingDescriptor>, keymaps: Keymaps) -> Result<ModuleDescriptor, DescriptorError> {
        demo(vec![], settings, &[])?.with_keymaps(keymaps)
    }

    fn usual() -> Vec<SettingDescriptor> {
        vec![choice("demo.preset", &["one", "two"]), changes("demo.changes"), toggle("demo.notice").hidden()]
    }

    fn refused(key: &str) -> DescriptorError {
        DescriptorError::Provision { key: key.to_owned() }
    }

    fn hidden_list(key: &str, shape: Shape) -> SettingDescriptor {
        SettingDescriptor::new(
            SettingKey::new(key).unwrap(),
            SettingKind::Structured { shape },
            SettingValue::Structured(Structured::empty()),
        )
        .unwrap()
        .hidden()
    }

    fn commands_provision() -> UserCommands {
        let key = |key: &str| SettingKey::new(key).unwrap();
        UserCommands {
            list_setting: key("demo.list"),
            buttons_setting: key("demo.buttons"),
            trusted_setting: key("demo.trusted"),
            button_bar_setting: key("demo.bar"),
        }
    }

    fn command_settings() -> Vec<SettingDescriptor> {
        vec![
            hidden_list("demo.list", Shape::UserCommands),
            hidden_list("demo.buttons", Shape::Buttons),
            hidden_list("demo.trusted", Shape::Trusted),
            toggle("demo.bar"),
        ]
    }

    fn with_commands(
        settings: Vec<SettingDescriptor>,
        provision: UserCommands,
    ) -> Result<ModuleDescriptor, DescriptorError> {
        demo(vec![], settings, &[])?.with_user_commands(provision)
    }

    mod negative {
        use super::*;

        #[test]
        fn a_provision_naming_another_modules_setting_is_refused() {
            let mut provision = commands_provision();
            provision.trusted_setting = SettingKey::new("other.trusted").unwrap();
            assert_eq!(with_commands(command_settings(), provision).unwrap_err(), refused("other.trusted"));
        }

        #[test]
        fn a_list_setting_of_the_wrong_shape_is_refused() {
            let mut settings = command_settings();
            settings[0] = hidden_list("demo.list", Shape::Buttons);
            assert_eq!(with_commands(settings, commands_provision()).unwrap_err(), refused("demo.list"));
        }

        #[test]
        fn a_shown_list_setting_is_refused() {
            let mut settings = command_settings();
            settings[1] = SettingDescriptor::new(
                SettingKey::new("demo.buttons").unwrap(),
                SettingKind::Structured { shape: Shape::Buttons },
                SettingValue::Structured(Structured::empty()),
            )
            .unwrap();
            assert_eq!(with_commands(settings, commands_provision()).unwrap_err(), refused("demo.buttons"));
        }

        #[test]
        fn a_hidden_button_bar_toggle_is_refused() {
            let mut settings = command_settings();
            settings[3] = toggle("demo.bar").hidden();
            assert_eq!(with_commands(settings, commands_provision()).unwrap_err(), refused("demo.bar"));
        }

        #[test]
        fn with_keymaps_refuses_a_preset_setting_of_another_module() {
            let mut keymaps = provision(vec![preset("one"), preset("two")]);
            keymaps.preset_setting = SettingKey::new("other.preset").unwrap();
            assert_eq!(keyed(usual(), keymaps).unwrap_err(), refused("other.preset"));
        }

        #[test]
        fn with_keymaps_refuses_options_that_are_not_the_presets() {
            let keymaps = provision(vec![preset("one"), preset("three")]);
            assert_eq!(keyed(usual(), keymaps).unwrap_err(), refused("demo.preset"));
            let reordered = provision(vec![preset("two"), preset("one")]);
            assert_eq!(keyed(usual(), reordered).unwrap_err(), refused("demo.preset"));
        }

        #[test]
        fn with_keymaps_refuses_a_shown_changes_setting() {
            let shown = SettingDescriptor::new(
                SettingKey::new("demo.changes").unwrap(),
                SettingKind::Structured { shape: Shape::KeyChanges },
                SettingValue::Structured(Structured::empty()),
            )
            .unwrap();
            let settings = vec![choice("demo.preset", &["one", "two"]), shown, toggle("demo.notice").hidden()];
            let keymaps = provision(vec![preset("one"), preset("two")]);
            assert_eq!(keyed(settings, keymaps).unwrap_err(), refused("demo.changes"));
        }

        #[test]
        fn with_keymaps_refuses_a_changes_setting_of_another_shape() {
            let other = SettingDescriptor::new(
                SettingKey::new("demo.changes").unwrap(),
                SettingKind::Structured { shape: Shape::Buttons },
                SettingValue::Structured(Structured::empty()),
            )
            .unwrap()
            .hidden();
            let settings = vec![choice("demo.preset", &["one", "two"]), other, toggle("demo.notice").hidden()];
            let keymaps = provision(vec![preset("one"), preset("two")]);
            assert_eq!(keyed(settings, keymaps).unwrap_err(), refused("demo.changes"));
        }

        #[test]
        fn with_keymaps_refuses_no_preset() {
            assert_eq!(keyed(usual(), provision(Vec::new())).unwrap_err(), refused("demo.preset"));
        }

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
        fn a_module_keeps_its_user_commands() {
            let descriptor = with_commands(command_settings(), commands_provision()).unwrap();
            assert_eq!(descriptor.user_commands(), Some(&commands_provision()));
            assert_eq!(demo(vec![], vec![], &[]).unwrap().user_commands(), None);
        }

        #[test]
        fn with_keymaps_keeps_the_provision() {
            let keymaps = provision(vec![preset("one"), preset("two")]);
            let descriptor = keyed(usual(), keymaps.clone()).unwrap();
            assert_eq!(descriptor.keymaps(), Some(&keymaps));
            assert_eq!(demo(vec![], vec![], &[]).unwrap().keymaps(), None);
        }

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
