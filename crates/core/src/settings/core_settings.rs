//! The core's own settings: the theme and the language.

use super::{
    DEFAULT_THEME, LOCALE_SETTING, SYSTEM_LOCALE, SettingDescriptor, SettingKey, SettingKind, SettingValue,
    THEME_SETTING,
};
use crate::locale::shipped_locales;

/// The shipped themes, in the order the settings screen lists them.
pub const THEMES: &[&str] = &["modern"];

/// `core.ui.theme` (a choice of `THEMES`, default `modern`) and `core.ui.locale` (`system` and every shipped locale,
/// default `system`).
pub fn core_settings() -> Vec<SettingDescriptor> {
    let choice = |key: &str, options: Vec<String>, default: &str| {
        let key = SettingKey::new(key).ok()?;
        SettingDescriptor::new(key, SettingKind::Choice { options }, SettingValue::Text(default.to_owned())).ok()
    };
    let themes = THEMES.iter().map(|theme| (*theme).to_owned()).collect();
    let locales = std::iter::once(SYSTEM_LOCALE.to_owned()).chain(shipped_locales().into_iter().map(String::from));
    // The constants are well-formed; the tests below would catch a dropped setting.
    [choice(THEME_SETTING, themes, DEFAULT_THEME), choice(LOCALE_SETTING, locales.collect(), SYSTEM_LOCALE)]
        .into_iter()
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    mod positive {
        use super::super::*;

        fn options(key: &str) -> Vec<String> {
            match core_settings().iter().find(|d| d.key().as_str() == key).map(SettingDescriptor::kind) {
                Some(SettingKind::Choice { options }) => options.clone(),
                _ => Vec::new(),
            }
        }

        #[test]
        fn the_core_declares_exactly_the_theme_and_the_locale() {
            let keys: Vec<String> = core_settings().iter().map(|d| d.key().as_str().to_owned()).collect();
            assert_eq!(keys, [THEME_SETTING, LOCALE_SETTING]);
        }

        #[test]
        fn the_theme_choices_are_the_shipped_themes() {
            assert_eq!(options(THEME_SETTING), THEMES);
        }

        #[test]
        fn the_locale_choices_are_system_and_the_shipped_locales() {
            let mut expected = vec![SYSTEM_LOCALE.to_owned()];
            expected.extend(shipped_locales().into_iter().map(String::from));
            assert_eq!(options(LOCALE_SETTING), expected);
        }
    }
}
