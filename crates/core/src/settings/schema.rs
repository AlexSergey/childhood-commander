//! The schema: every declared setting, and the stored values resolved against it.

use std::collections::BTreeMap;

use super::{
    ModuleSettings, SettingDescriptor, SettingKind, SettingProblem, SettingSection, SettingValue, StoredSettings,
    core_settings,
};
use crate::command::{SettingOption, SettingProblemView, SettingSectionKind, SettingSectionView, SettingView};
use crate::ids::ModuleId;
use crate::text::Text;

/// Why the schema could not be built.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SchemaError {
    /// Two settings declare the same key.
    #[error("the setting `{key}` is declared twice")]
    Duplicate {
        /// The repeated key.
        key: String,
    },
    /// A core setting declares no section.
    #[error("`{key}` has no section")]
    NoSection {
        /// The key without a section.
        key: String,
    },
    /// A structured setting that is not hidden.
    #[error("the structured setting `{key}` must be hidden")]
    StructuredShown {
        /// The shown structured setting.
        key: String,
    },
}

/// Every setting the app knows: the core's, then each module's, in declaration order.
#[derive(Clone, Debug)]
pub struct SettingsSchema {
    descriptors: Vec<SettingDescriptor>,
}

impl SettingsSchema {
    /// The core's settings, then each module's; refuses a key declared twice.
    pub fn new(modules: &[&[SettingDescriptor]]) -> Result<Self, SchemaError> {
        let mut descriptors: Vec<SettingDescriptor> = core_settings();
        for descriptor in modules.iter().flat_map(|module| module.iter()) {
            descriptors.push(descriptor.clone());
        }
        for (at, descriptor) in descriptors.iter().enumerate() {
            if descriptors[..at].iter().any(|earlier| earlier.key() == descriptor.key()) {
                return Err(SchemaError::Duplicate { key: descriptor.key().as_str().to_owned() });
            }
        }
        if let Some(descriptor) =
            descriptors.iter().find(|descriptor| descriptor.key().module() == "core" && descriptor.section().is_none())
        {
            return Err(SchemaError::NoSection { key: descriptor.key().as_str().to_owned() });
        }
        if let Some(descriptor) = descriptors
            .iter()
            .find(|descriptor| matches!(descriptor.kind(), SettingKind::Structured { .. }) && descriptor.shown())
        {
            return Err(SchemaError::StructuredShown { key: descriptor.key().as_str().to_owned() });
        }
        Ok(Self { descriptors })
    }

    /// The descriptor of `key`, if any setting has it.
    pub fn descriptor(&self, key: &str) -> Option<&SettingDescriptor> {
        self.descriptors.iter().find(|descriptor| descriptor.key().as_str() == key)
    }

    /// Every known key gets its stored value when it fits, its default otherwise (with a problem, and the stored
    /// value kept for the next save until the key is set); unknown stored keys are kept for the next save.
    pub fn resolve(&self, stored: &StoredSettings) -> ResolvedSettings {
        let mut resolved = ResolvedSettings::default();
        for descriptor in &self.descriptors {
            let key = descriptor.key().as_str();
            let value = match stored.values.get(key) {
                Some(value) => match descriptor.check(value) {
                    Ok(()) => value.clone(),
                    Err(problem) => {
                        resolved.problems.insert(key.to_owned(), problem);
                        resolved.refused.insert(key.to_owned(), value.clone());
                        descriptor.default().clone()
                    }
                },
                None => descriptor.default().clone(),
            };
            resolved.values.insert(key.to_owned(), value);
        }
        for (key, value) in &stored.values {
            if self.descriptor(key).is_none() {
                resolved.unknown.insert(key.clone(), value.clone());
            }
        }
        resolved
    }

    /// The sections that list at least one shown setting, in order: the core's (`CoreSection` order), then each
    /// module's in the order the modules were given.
    pub fn sections(&self) -> Vec<SettingSectionView> {
        let mut sections: Vec<SettingSection> = Vec::new();
        for section in self.descriptors.iter().filter(|descriptor| descriptor.shown()).filter_map(SettingSection::of) {
            if !sections.contains(&section) {
                sections.push(section);
            }
        }
        // A stable sort: the core's sections come first in their own order, the modules keep theirs.
        sections.sort_by_key(|section| match section {
            SettingSection::Core(core) => (0, Some(*core)),
            SettingSection::Module(_) => (1, None),
        });
        sections
            .into_iter()
            .map(|section| SettingSectionView {
                id: section.id(),
                kind: match section {
                    SettingSection::Core(_) => SettingSectionKind::Core,
                    SettingSection::Module(_) => SettingSectionKind::Module,
                },
                title: Text::new(section.title_key()),
                description: Text::new(section.description_key()),
                editor: None,
            })
            .collect()
    }

    /// Checks an update: `UnknownKey`, `WrongType`, `NotAnOption`.
    pub fn check(&self, key: &str, value: &SettingValue) -> Result<(), SettingProblem> {
        match self.descriptor(key) {
            Some(descriptor) => descriptor.check(value),
            None => Err(SettingProblem::UnknownKey { key: key.to_owned() }),
        }
    }
}

/// The settings after resolving: a value for every known key, the problems found, the stored values refused and the
/// unknown keys kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedSettings {
    values: BTreeMap<String, SettingValue>,
    problems: BTreeMap<String, SettingProblem>,
    /// The stored value of each key that failed its check: written back as it was until the key is set.
    refused: BTreeMap<String, SettingValue>,
    unknown: BTreeMap<String, SettingValue>,
}

impl ResolvedSettings {
    /// The value of `key`; `None` for a key the schema does not know.
    pub fn value(&self, key: &str) -> Option<&SettingValue> {
        self.values.get(key)
    }

    /// What was wrong with the stored value of `key`, if anything.
    pub fn problem(&self, key: &str) -> Option<&SettingProblem> {
        self.problems.get(key)
    }

    /// Sets a value the schema has already checked; the key's problem and refused stored value, if any, are cleared.
    pub fn set(&mut self, key: &str, value: SettingValue) {
        self.problems.remove(key);
        self.refused.remove(key);
        self.values.insert(key.to_owned(), value);
    }

    /// The values under `<module>.`.
    pub fn for_module(&self, module: &ModuleId) -> ModuleSettings {
        let prefix = format!("{}.", module.as_str());
        ModuleSettings::new(
            self.values
                .iter()
                .filter(|(key, _)| key.starts_with(&prefix))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        )
    }

    /// What to store: the known values (a refused stored value as it was, not its default) and the unknown values.
    pub fn to_stored(&self) -> StoredSettings {
        let values =
            self.values.iter().chain(&self.refused).chain(&self.unknown).map(|(k, v)| (k.clone(), v.clone())).collect();
        StoredSettings { values }
    }

    /// The settings page rows, in schema order.
    pub fn views(&self, schema: &SettingsSchema) -> Vec<SettingView> {
        schema
            .descriptors
            .iter()
            .filter_map(|descriptor| {
                let key = descriptor.key().as_str();
                Some(SettingView {
                    key: key.to_owned(),
                    kind: descriptor.kind().clone(),
                    value: self.values.get(key)?.clone(),
                    label: Text::new(descriptor.label_key()),
                    description: Text::new(descriptor.description_key()),
                    section: SettingSection::of(descriptor)?.id(),
                    options: match descriptor.kind() {
                        SettingKind::Choice { options } => options
                            .iter()
                            .map(|option| SettingOption {
                                value: option.clone(),
                                label: Text::new(descriptor.option_key(option)),
                            })
                            .collect(),
                        SettingKind::Toggle | SettingKind::Number { .. } | SettingKind::Structured { .. } => Vec::new(),
                    },
                    problem: self.problems.get(key).map(|problem| SettingProblemView {
                        code: problem.code().to_owned(),
                        text: Text::new(problem.text()),
                    }),
                    shown: descriptor.shown(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::SettingSectionKind;
    use crate::settings::{
        DEFAULT_THEME, DIVIDER_SETTING, LOCALE_SETTING, SYSTEM_LOCALE, SettingKey, SettingKind, Shape, Structured,
        THEME_SETTING,
    };

    fn toggle(key: &str, default: bool) -> SettingDescriptor {
        let key = SettingKey::new(key).unwrap();
        SettingDescriptor::new(key, SettingKind::Toggle, SettingValue::Toggle(default)).unwrap()
    }

    fn structured(key: &str, shown: bool) -> SettingDescriptor {
        let descriptor = SettingDescriptor::new(
            SettingKey::new(key).unwrap(),
            SettingKind::Structured { shape: Shape::KeyChanges },
            SettingValue::Structured(Structured::empty()),
        )
        .unwrap();
        if shown { descriptor } else { descriptor.hidden() }
    }

    fn stored(entries: &[(&str, SettingValue)]) -> StoredSettings {
        StoredSettings { values: entries.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect() }
    }

    fn text(value: &str) -> SettingValue {
        SettingValue::Text(value.to_owned())
    }

    mod negative {
        use super::*;

        #[test]
        fn a_refused_value_is_stored_back_unchanged() {
            let module = [toggle("demo.flag", true), toggle("demo.other", true)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let mut resolved = schema.resolve(&stored(&[("demo.flag", text("yes"))]));
            assert_eq!(resolved.value("demo.flag"), Some(&SettingValue::Toggle(true)));
            resolved.set("demo.other", SettingValue::Toggle(false));
            assert_eq!(resolved.to_stored().values.get("demo.flag"), Some(&text("yes")));
        }

        #[test]
        fn rejects_a_core_setting_without_a_section() {
            let extra = [toggle("core.ui.extra", false)];
            let result = SettingsSchema::new(&[&extra]);
            assert_eq!(result.unwrap_err(), SchemaError::NoSection { key: "core.ui.extra".to_owned() });
        }

        #[test]
        fn refuses_a_shown_structured_setting() {
            let module = [structured("demo.list", true)];
            assert_eq!(
                SettingsSchema::new(&[&module]).unwrap_err(),
                SchemaError::StructuredShown { key: "demo.list".to_owned() }
            );
        }

        #[test]
        fn a_stored_object_for_a_structured_setting_falls_back_to_the_empty_list() {
            let module = [structured("demo.list", false)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let object = SettingValue::Structured(Structured::new(serde_json::json!({"a": 1})));
            let resolved = schema.resolve(&stored(&[("demo.list", object)]));
            assert_eq!(resolved.value("demo.list"), Some(&SettingValue::Structured(Structured::empty())));
            assert_eq!(resolved.problem("demo.list"), Some(&SettingProblem::WrongType { key: "demo.list".to_owned() }));
        }

        #[test]
        fn a_value_of_the_wrong_type_falls_back_and_is_reported() {
            let module = [toggle("demo.flag", true)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let resolved = schema.resolve(&stored(&[("demo.flag", text("yes"))]));
            assert_eq!(resolved.value("demo.flag"), Some(&SettingValue::Toggle(true)));
            assert_eq!(resolved.problem("demo.flag"), Some(&SettingProblem::WrongType { key: "demo.flag".to_owned() }));
        }

        #[test]
        fn a_choice_outside_its_options_falls_back() {
            let schema = SettingsSchema::new(&[]).unwrap();
            let resolved = schema.resolve(&stored(&[(THEME_SETTING, text("neon"))]));
            assert_eq!(resolved.value(THEME_SETTING), Some(&text(DEFAULT_THEME)));
            assert_eq!(
                resolved.problem(THEME_SETTING),
                Some(&SettingProblem::NotAnOption { key: THEME_SETTING.to_owned(), value: "neon".to_owned() })
            );
        }

        #[test]
        fn a_stored_199_or_801_falls_back_to_500_with_a_problem() {
            let schema = SettingsSchema::new(&[]).unwrap();
            for stored_value in [199, 801] {
                let resolved = schema.resolve(&stored(&[(DIVIDER_SETTING, SettingValue::Number(stored_value))]));
                assert_eq!(resolved.value(DIVIDER_SETTING), Some(&SettingValue::Number(500)));
                assert_eq!(
                    resolved.problem(DIVIDER_SETTING),
                    Some(&SettingProblem::OutOfRange { key: DIVIDER_SETTING.to_owned() })
                );
            }
        }

        #[test]
        fn refuses_a_key_declared_twice() {
            let module = [toggle("demo.flag", true), toggle("demo.flag", false)];
            assert_eq!(
                SettingsSchema::new(&[&module]).unwrap_err(),
                SchemaError::Duplicate { key: "demo.flag".to_owned() }
            );
        }

        #[test]
        fn refuses_a_module_key_that_repeats_a_core_key() {
            let module = [toggle(THEME_SETTING, true)];
            assert_eq!(
                SettingsSchema::new(&[&module]).unwrap_err(),
                SchemaError::Duplicate { key: THEME_SETTING.to_owned() }
            );
        }

        #[test]
        fn check_refuses_an_unknown_key() {
            let schema = SettingsSchema::new(&[]).unwrap();
            assert_eq!(
                schema.check("demo.missing", &SettingValue::Toggle(true)),
                Err(SettingProblem::UnknownKey { key: "demo.missing".to_owned() })
            );
        }

        #[test]
        fn an_unknown_stored_key_is_kept_not_applied() {
            let schema = SettingsSchema::new(&[]).unwrap();
            let resolved = schema.resolve(&stored(&[("later.flag", SettingValue::Toggle(true))]));
            assert_eq!(resolved.value("later.flag"), None);
            assert_eq!(resolved.problem("later.flag"), None);
            assert_eq!(resolved.to_stored().values.get("later.flag"), Some(&SettingValue::Toggle(true)));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_panels_section_is_listed_for_its_shown_settings() {
            let schema = SettingsSchema::new(&[]).unwrap();
            let ids: Vec<String> = schema.sections().into_iter().map(|section| section.id).collect();
            assert_eq!(ids, ["general", "panels", "confirmations", "viewer"]);
        }

        #[test]
        fn a_stored_list_for_a_structured_setting_is_taken() {
            let module = [structured("demo.list", false)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let list = SettingValue::Structured(Structured::new(serde_json::json!([
                {"context": "panels", "chord": {"key": "F5", "modifiers": []}, "command": null}
            ])));
            let resolved = schema.resolve(&stored(&[("demo.list", list.clone())]));
            assert_eq!(resolved.value("demo.list"), Some(&list));
            assert_eq!(resolved.problem("demo.list"), None);
        }

        #[test]
        fn a_structured_setting_has_no_options_in_its_view() {
            let module = [structured("demo.list", false)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let views = schema.resolve(&StoredSettings::default()).views(&schema);
            let view = views.iter().find(|view| view.key == "demo.list").unwrap();
            assert_eq!(view.options.len(), 0);
            assert!(!view.shown);
        }

        #[test]
        fn missing_values_take_their_defaults() {
            let module = [toggle("demo.flag", true)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let resolved = schema.resolve(&StoredSettings::default());
            assert_eq!(resolved.value("demo.flag"), Some(&SettingValue::Toggle(true)));
            assert_eq!(resolved.problem("demo.flag"), None);
        }

        #[test]
        fn the_theme_defaults_to_modern() {
            let resolved = SettingsSchema::new(&[]).unwrap().resolve(&StoredSettings::default());
            assert_eq!(resolved.value(THEME_SETTING), Some(&text("modern")));
        }

        #[test]
        fn the_locale_defaults_to_system() {
            let resolved = SettingsSchema::new(&[]).unwrap().resolve(&StoredSettings::default());
            assert_eq!(resolved.value(LOCALE_SETTING), Some(&text(SYSTEM_LOCALE)));
        }

        #[test]
        fn the_locale_choices_are_system_and_the_shipped_locales() {
            let schema = SettingsSchema::new(&[]).unwrap();
            let kind = schema.descriptor(LOCALE_SETTING).map(SettingDescriptor::kind);
            assert_eq!(kind, Some(&SettingKind::Choice { options: vec!["system".to_owned(), "en".to_owned()] }));
        }

        #[test]
        fn a_fitting_stored_value_is_taken() {
            let module = [toggle("demo.flag", true)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let resolved = schema.resolve(&stored(&[("demo.flag", SettingValue::Toggle(false))]));
            assert_eq!(resolved.value("demo.flag"), Some(&SettingValue::Toggle(false)));
            assert_eq!(schema.check("demo.flag", &SettingValue::Toggle(false)), Ok(()));
        }

        #[test]
        fn set_replaces_a_value_and_clears_its_problem() {
            let schema = SettingsSchema::new(&[]).unwrap();
            let mut resolved = schema.resolve(&stored(&[(THEME_SETTING, text("neon"))]));
            resolved.set(THEME_SETTING, text("modern"));
            assert_eq!(resolved.problem(THEME_SETTING), None);
            assert_eq!(resolved.value(THEME_SETTING), Some(&text("modern")));
        }

        #[test]
        fn module_settings_hold_only_their_namespace() {
            let demo = [toggle("demo.flag", true)];
            let other = [toggle("demo-two.flag", false)];
            let schema = SettingsSchema::new(&[&demo, &other]).unwrap();
            let resolved = schema.resolve(&StoredSettings::default());
            let settings = resolved.for_module(&ModuleId::new("demo").unwrap());
            assert_eq!(settings.toggle("demo.flag"), Some(true));
            assert_eq!(settings.toggle("demo-two.flag"), None);
            assert_eq!(settings.text(THEME_SETTING), None);
        }

        #[test]
        fn a_refused_value_set_again_stores_the_new_value() {
            let module = [toggle("demo.flag", true)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let mut resolved = schema.resolve(&stored(&[("demo.flag", text("yes"))]));
            resolved.set("demo.flag", SettingValue::Toggle(false));
            assert_eq!(resolved.to_stored().values.get("demo.flag"), Some(&SettingValue::Toggle(false)));
            assert_eq!(resolved.problem("demo.flag"), None);
        }

        #[test]
        fn to_stored_round_trips_known_and_unknown_values() {
            let module = [toggle("demo.flag", true)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let input = stored(&[("demo.flag", SettingValue::Toggle(false)), ("later.mode", text("x"))]);
            let output = schema.resolve(&input).to_stored();
            assert_eq!(output.values.get("demo.flag"), Some(&SettingValue::Toggle(false)));
            assert_eq!(output.values.get("later.mode"), Some(&text("x")));
            assert_eq!(schema.resolve(&output).to_stored(), output);
        }

        #[test]
        fn views_follow_the_schema_order_and_carry_problems() {
            let module = [toggle("demo.flag", true)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let views = schema.resolve(&stored(&[("demo.flag", text("yes"))])).views(&schema);
            let keys: Vec<&str> = views.iter().map(|view| view.key.as_str()).collect();
            assert_eq!(
                keys,
                [
                    THEME_SETTING,
                    LOCALE_SETTING,
                    DIVIDER_SETTING,
                    "core.panels.space-advances",
                    "core.panels.space-sizes-folder",
                    "core.panels.folders-first",
                    "core.panels.show-hidden",
                    "core.panels.keep-history",
                    "core.panels.left-sort",
                    "core.panels.right-sort",
                    "core.confirm.trash",
                    "core.confirm.copy",
                    "core.confirm.move",
                    "core.confirm.drop",
                    "core.viewer.wrap",
                    "core.viewer.keep-zoom",
                    "core.viewer.around",
                    "core.viewer.slideshow-seconds",
                    "demo.flag"
                ]
            );
            assert_eq!(views[18].value, SettingValue::Toggle(true));
            assert_eq!(views[18].label.key().as_str(), "demo.flag.label");
            assert_eq!(views[18].problem.as_ref().map(|problem| problem.code.as_str()), Some("wrong-type"));
            assert_eq!(views[0].problem, None);
        }

        #[test]
        fn a_choice_view_carries_its_option_labels() {
            let schema = SettingsSchema::new(&[]).unwrap();
            let views = schema.resolve(&StoredSettings::default()).views(&schema);
            let theme = &views[0];
            let labels: Vec<&str> = theme.options.iter().map(|option| option.label.key().as_str()).collect();
            assert_eq!(labels, ["core.ui.theme.option.modern"]);
            assert_eq!(theme.options[0].value, "modern");
            assert!(theme.shown);
        }

        #[test]
        fn a_toggle_and_a_number_have_no_options() {
            let module = [toggle("demo.flag", true)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let views = schema.resolve(&StoredSettings::default()).views(&schema);
            assert!(views[2].options.is_empty() && views[18].options.is_empty());
            assert_eq!(views[2].key, DIVIDER_SETTING);
        }

        #[test]
        fn sections_list_the_core_then_the_modules_in_order() {
            let alpha = [toggle("alpha.flag", true)];
            let beta = [toggle("beta.flag", true)];
            let gamma = [toggle("gamma.flag", true).hidden()];
            let schema = SettingsSchema::new(&[&alpha, &beta, &gamma]).unwrap();
            let sections = schema.sections();
            let ids: Vec<&str> = sections.iter().map(|section| section.id.as_str()).collect();
            assert_eq!(ids, ["general", "panels", "confirmations", "viewer", "module.alpha", "module.beta"]);
            assert_eq!(sections[0].kind, SettingSectionKind::Core);
            assert_eq!(sections[1].kind, SettingSectionKind::Core);
            assert_eq!(sections[2].kind, SettingSectionKind::Core);
            assert_eq!(sections[3].kind, SettingSectionKind::Core);
            assert_eq!(sections[4].kind, SettingSectionKind::Module);
            assert_eq!(sections[4].title.key().as_str(), "alpha.module.name");
            assert_eq!(sections[4].description.key().as_str(), "alpha.module.description");
        }

        #[test]
        fn views_carry_the_section_and_the_description() {
            let module = [toggle("demo.flag", true)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let views = schema.resolve(&StoredSettings::default()).views(&schema);
            let divider = views.iter().find(|view| view.key == DIVIDER_SETTING).unwrap();
            assert_eq!(divider.section, "panels");
            assert_eq!(divider.description.key().as_str(), "core.ui.divider.description");
            let flag = views.iter().find(|view| view.key == "demo.flag").unwrap();
            assert_eq!(flag.section, "module.demo");
            assert_eq!(flag.description.key().as_str(), "demo.flag.description");
        }

        #[test]
        fn a_problem_view_carries_its_code_and_text() {
            let module = [toggle("demo.flag", true)];
            let schema = SettingsSchema::new(&[&module]).unwrap();
            let views = schema.resolve(&stored(&[("demo.flag", text("yes"))])).views(&schema);
            let problem = views[18].problem.as_ref().unwrap();
            assert_eq!(problem.code, "wrong-type");
            assert_eq!(problem.text.key().as_str(), "core.setting.problem.wrong-type");
        }
    }
}
