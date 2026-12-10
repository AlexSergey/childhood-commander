//! The keymap: which key runs which command, the classic and the Mac layouts and the user's changes.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod presets;
mod reserved;

use commander_core::{
    ActionId, DescriptorError, Keymaps, Locales, Module, ModuleContext, ModuleDescriptor, ModuleError, ModuleId,
    Outcomes, SettingDescriptor, SettingKey, SettingKind, SettingValue, Shape, Structured, Target, Text, TextKey,
};

use crate::presets::{CLASSIC, MAC, classic, mac};
use crate::reserved::reserved;

const PRESET: &str = "hotkeys.preset";
const CHANGES: &str = "hotkeys.changes";
const NOTICE: &str = "hotkeys.function-keys-notice";
const FAILED: &str = "hotkeys.module.failed";
const TEXTS: [&str; 3] = [FAILED, "hotkeys.preset.option.classic", "hotkeys.preset.option.mac"];

/// The keymap's owner: no action, the two presets, the reserved chords, three settings.
#[derive(Debug)]
pub struct HotkeysModule {
    descriptor: ModuleDescriptor,
}

impl HotkeysModule {
    /// The id `hotkeys`; settings `hotkeys.preset` (a shown choice `classic`, `mac`; default `classic`),
    /// `hotkeys.changes` (hidden, `Structured { shape: KeyChanges }`, default `[]`), `hotkeys.function-keys-notice`
    /// (a hidden toggle, default off); the texts `hotkeys.module.failed` and the two preset options; the keymap
    /// provision of the classic and the Mac presets and the reserved chords.
    pub fn new() -> Result<Self, DescriptorError> {
        let id =
            ModuleId::new("hotkeys").map_err(|_| DescriptorError::OutsideNamespace { id: "hotkeys".to_owned() })?;
        let locales = Locales::new(include_str!("../locales/en.json"));
        let preset = SettingKind::Choice { options: vec![CLASSIC.to_owned(), MAC.to_owned()] };
        let changes = SettingKind::Structured { shape: Shape::KeyChanges };
        let settings = vec![
            setting(PRESET, preset, SettingValue::Text(CLASSIC.to_owned()))?,
            setting(CHANGES, changes, SettingValue::Structured(Structured::empty()))?.hidden(),
            setting(NOTICE, SettingKind::Toggle, SettingValue::Toggle(false))?.hidden(),
        ];
        let keymaps = Keymaps {
            presets: vec![classic()?, mac()?],
            reserved: reserved()?,
            preset_setting: key(PRESET)?,
            changes_setting: key(CHANGES)?,
            notice_setting: key(NOTICE)?,
        };
        let descriptor = ModuleDescriptor::new(id, Vec::new(), settings, &TEXTS, locales)?.with_keymaps(keymaps)?;
        Ok(Self { descriptor })
    }
}

fn key(key: &str) -> Result<SettingKey, DescriptorError> {
    SettingKey::new(key).map_err(|_| DescriptorError::Provision { key: key.to_owned() })
}

fn setting(name: &str, kind: SettingKind, default: SettingValue) -> Result<SettingDescriptor, DescriptorError> {
    SettingDescriptor::new(key(name)?, kind, default).map_err(|_| DescriptorError::Provision { key: name.to_owned() })
}

impl Module for HotkeysModule {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    /// Never called, the module has no action: fails with `hotkeys.module.failed`.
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

    fn module() -> HotkeysModule {
        HotkeysModule::new().unwrap()
    }

    fn setting(module: &HotkeysModule, key: &str) -> SettingDescriptor {
        let found = module.descriptor().settings().iter().find(|setting| setting.key().as_str() == key);
        found.cloned().unwrap_or_else(|| unreachable!("`{key}` is declared"))
    }

    mod negative {
        use super::*;

        #[test]
        fn run_fails_with_its_text() {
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
            let action = ActionId::parse("hotkeys.anything").unwrap();
            let mut outcomes: Vec<Outcome> = Vec::new();

            let result = module.run(&action, &target, &cx, &mut outcomes);

            let Err(ModuleError::Failed { reason }) = &result else { unreachable!("expected a failure: {result:?}") };
            assert_eq!(reason.key().as_str(), "hotkeys.module.failed");
            assert_eq!(outcomes, []);
        }

        #[test]
        fn the_module_passes_the_contract() {
            assert_eq!(check_module(&module()), []);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_preset_choice_lists_classic_then_mac() {
            let preset = setting(&module(), "hotkeys.preset");
            assert!(preset.shown());
            assert_eq!(preset.kind(), &SettingKind::Choice { options: vec!["classic".to_owned(), "mac".to_owned()] });
            assert_eq!(preset.default(), &SettingValue::Text("classic".to_owned()));
        }

        #[test]
        fn the_changes_are_hidden_and_empty() {
            let changes = setting(&module(), "hotkeys.changes");
            assert!(!changes.shown());
            assert_eq!(changes.kind(), &SettingKind::Structured { shape: Shape::KeyChanges });
            assert_eq!(changes.default(), &SettingValue::Structured(Structured::empty()));
        }

        #[test]
        fn the_notice_is_a_hidden_toggle_that_is_off() {
            let notice = setting(&module(), "hotkeys.function-keys-notice");
            assert!(!notice.shown());
            assert_eq!(notice.kind(), &SettingKind::Toggle);
            assert_eq!(notice.default(), &SettingValue::Toggle(false));
        }

        #[test]
        fn the_provision_names_the_three_settings() {
            let module = module();
            let keymaps = module.descriptor().keymaps().unwrap();
            assert_eq!(keymaps.preset_setting.as_str(), "hotkeys.preset");
            assert_eq!(keymaps.changes_setting.as_str(), "hotkeys.changes");
            assert_eq!(keymaps.notice_setting.as_str(), "hotkeys.function-keys-notice");
            let ids: Vec<&str> = keymaps.presets.iter().map(|preset| preset.id).collect();
            assert_eq!(ids, ["classic", "mac"]);
            assert_eq!(module.descriptor().actions(), []);
        }
    }
}
