//! The user's own commands: a program with its arguments, the user menu, the trust and the button bar.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use commander_core::{
    ActionId, DescriptorError, Locales, Module, ModuleContext, ModuleDescriptor, ModuleError, ModuleId, Outcomes,
    SettingDescriptor, SettingKey, SettingKind, SettingValue, Shape, Structured, Target, Text, TextKey, UserCommands,
};

/// The shown toggle of the button bar.
pub const BUTTON_BAR_SETTING: &str = "commands.button-bar";
/// The hidden list of the user commands.
pub const LIST_SETTING: &str = "commands.list";
/// The hidden list of the buttons.
pub const BUTTONS_SETTING: &str = "commands.buttons";
/// The hidden list of the trusted definitions.
pub const TRUSTED_SETTING: &str = "commands.trusted";
const FAILED: &str = "commands.module.failed";

/// Owns the user commands, the trust and the buttons; runs nothing itself.
#[derive(Debug)]
pub struct CommandsModule {
    descriptor: ModuleDescriptor,
}

impl CommandsModule {
    /// The id `commands`, no actions, four settings (`commands.button-bar` a shown toggle, default off;
    /// `commands.list`, `commands.buttons` and `commands.trusted` hidden structured values of `Shape::UserCommands`,
    /// `Buttons` and `Trusted`, each defaulting to the empty list), the text `commands.module.failed` and the
    /// user-commands provision of the four keys.
    pub fn new() -> Result<Self, DescriptorError> {
        let id =
            ModuleId::new("commands").map_err(|_| DescriptorError::OutsideNamespace { id: "commands".to_owned() })?;
        let locales = Locales::new(include_str!("../locales/en.json"));
        let list = |key: &str, shape: Shape| {
            let kind = SettingKind::Structured { shape };
            Ok::<_, DescriptorError>(setting(key, kind, SettingValue::Structured(Structured::empty()))?.hidden())
        };
        let settings = vec![
            setting(BUTTON_BAR_SETTING, SettingKind::Toggle, SettingValue::Toggle(false))?,
            list(LIST_SETTING, Shape::UserCommands)?,
            list(BUTTONS_SETTING, Shape::Buttons)?,
            list(TRUSTED_SETTING, Shape::Trusted)?,
        ];
        let provision = UserCommands {
            list_setting: key(LIST_SETTING)?,
            buttons_setting: key(BUTTONS_SETTING)?,
            trusted_setting: key(TRUSTED_SETTING)?,
            button_bar_setting: key(BUTTON_BAR_SETTING)?,
        };
        let descriptor =
            ModuleDescriptor::new(id, Vec::new(), settings, &[FAILED], locales)?.with_user_commands(provision)?;
        Ok(Self { descriptor })
    }
}

fn key(key: &str) -> Result<SettingKey, DescriptorError> {
    SettingKey::new(key).map_err(|_| DescriptorError::Provision { key: key.to_owned() })
}

fn setting(name: &str, kind: SettingKind, default: SettingValue) -> Result<SettingDescriptor, DescriptorError> {
    SettingDescriptor::new(key(name)?, kind, default).map_err(|_| DescriptorError::Provision { key: name.to_owned() })
}

impl Module for CommandsModule {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    /// Never called, the module has no action: fails with `commands.module.failed`.
    fn run(
        &self,
        _action: &ActionId,
        _target: &Target,
        _cx: &ModuleContext<'_>,
        _out: &mut dyn Outcomes,
    ) -> Result<(), ModuleError> {
        let reason = TextKey::new(FAILED).map(Text::new).map_err(|_| ModuleError::Cancelled)?;
        Err(ModuleError::Failed { reason })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use commander_core::{CancelToken, Locale, Location, ModuleSettings, Outcome, PanelId, ZoneId};
    use commander_testing::{FakeClock, FakeFolderSource, Node, ScriptedQuestions, check_module};

    use super::*;

    fn module() -> CommandsModule {
        CommandsModule::new().unwrap()
    }

    fn setting(module: &CommandsModule, key: &str) -> SettingDescriptor {
        let found = module.descriptor().settings().iter().find(|setting| setting.key().as_str() == key);
        found.cloned().unwrap_or_else(|| unreachable!("`{key}` is declared"))
    }

    mod negative {
        use super::*;

        #[test]
        fn run_fails_with_its_own_text() {
            let module = module();
            let root = PathBuf::from("/fixture");
            let folders = FakeFolderSource::new(&root, &[Node::File("a.txt", 1)]).unwrap();
            let (clock, settings, cancel) = (FakeClock::at(0), ModuleSettings::default(), CancelToken::new());
            let (questions, locale) = (ScriptedQuestions::new(Vec::new()), Locale::english());
            let cx = ModuleContext::new(&clock, &folders, &settings, &cancel, &questions, &locale);
            let here = Location { zone: ZoneId::new(1), path: root };
            let target = Target {
                panel: PanelId::Left,
                folder: here.clone(),
                other_folder: here,
                cursor: None,
                selected: Vec::new(),
            };
            let action = ActionId::parse("commands.anything").unwrap();
            let mut outcomes: Vec<Outcome> = Vec::new();

            let result = module.run(&action, &target, &cx, &mut outcomes);

            let Err(ModuleError::Failed { reason }) = &result else { unreachable!("expected a failure: {result:?}") };
            assert_eq!(reason.key().as_str(), "commands.module.failed");
            assert_eq!(outcomes, []);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn check_module_finds_no_problem() {
            assert_eq!(check_module(&module()), []);
        }

        #[test]
        fn it_provides_the_user_commands_of_its_four_settings() {
            let module = module();
            let provision = module.descriptor().user_commands().unwrap();
            assert_eq!(provision.list_setting.as_str(), LIST_SETTING);
            assert_eq!(provision.buttons_setting.as_str(), BUTTONS_SETTING);
            assert_eq!(provision.trusted_setting.as_str(), TRUSTED_SETTING);
            assert_eq!(provision.button_bar_setting.as_str(), BUTTON_BAR_SETTING);
            assert_eq!(module.descriptor().actions(), []);
        }

        #[test]
        fn the_list_settings_are_hidden_and_the_toggle_shown() {
            let module = module();
            let bar = setting(&module, BUTTON_BAR_SETTING);
            assert!(bar.shown());
            assert_eq!(bar.default(), &SettingValue::Toggle(false));
            let shapes = [
                (LIST_SETTING, Shape::UserCommands),
                (BUTTONS_SETTING, Shape::Buttons),
                (TRUSTED_SETTING, Shape::Trusted),
            ];
            for (key, shape) in shapes {
                let list = setting(&module, key);
                assert!(!list.shown(), "{key}");
                assert_eq!(list.kind(), &SettingKind::Structured { shape }, "{key}");
                assert_eq!(list.default(), &SettingValue::Structured(Structured::empty()), "{key}");
            }
        }
    }
}
