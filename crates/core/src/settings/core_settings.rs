//! The core's own settings: the theme, the language, the divider's position, the confirmations a user may skip and how
//! the viewer shows a folder of pictures.

use super::{
    CoreSection, DEFAULT_THEME, DIVIDER_SETTING, FOLDERS_FIRST_SETTING, KEEP_HISTORY_SETTING, LEFT_SORT_SETTING,
    LOCALE_SETTING, RIGHT_SORT_SETTING, SHOW_HIDDEN_SETTING, SPACE_ADVANCES_SETTING, SPACE_SIZES_FOLDER_SETTING,
    SYSTEM_LOCALE, SettingDescriptor, SettingKey, SettingKind, SettingValue, THEME_SETTING, VIEWER_AROUND_SETTING,
    VIEWER_KEEP_ZOOM_SETTING, VIEWER_SLIDESHOW_SECONDS_SETTING, VIEWER_WRAP_SETTING,
};
use crate::confirmations::Confirmation;
use crate::locale::shipped_locales;
use crate::panel::{Sort, SortDirection, SortKey};

/// The shipped themes, in the order the settings screen lists them.
pub const THEMES: &[&str] = &["modern"];

/// The divider's default position, per mille of the window's width.
const DEFAULT_DIVIDER: u32 = 500;

/// How long a slideshow shows a picture by default, in seconds.
const SLIDESHOW_SECONDS: u32 = 5;

/// `core.ui.theme` (a choice of `THEMES`, default `modern`), `core.ui.locale` (`system` and every shipped locale,
/// default `system`), `core.ui.divider` (a number from 200 to 800, default 500, not shown on the settings screen), the
/// five toggles `core.panels.space-advances`, `core.panels.space-sizes-folder`, `core.panels.folders-first`,
/// `core.panels.show-hidden` and `core.panels.keep-history` (on by default, in `Panels`), each panel's sort
/// `core.panels.left-sort|right-sort` (a choice of the stored sorts, by name ascending by default, not shown), the four
/// toggles `core.confirm.trash|copy|move|drop` (on by default, in `Confirmations`) and, in `Viewer`, the toggles
/// `core.viewer.wrap` (on by default), `core.viewer.keep-zoom|around` (off by default) and
/// `core.viewer.slideshow-seconds` (1 to 60, default 5).
pub fn core_settings() -> Vec<SettingDescriptor> {
    let choice = |key: &str, options: Vec<String>, default: &str| {
        let key = SettingKey::new(key).ok()?;
        SettingDescriptor::new(key, SettingKind::Choice { options }, SettingValue::Text(default.to_owned()))
            .ok()
            .map(|descriptor| descriptor.in_section(CoreSection::General))
    };
    let themes = THEMES.iter().map(|theme| (*theme).to_owned()).collect();
    let locales = std::iter::once(SYSTEM_LOCALE.to_owned()).chain(shipped_locales().into_iter().map(String::from));
    // The constants are well-formed; the tests below would catch a dropped setting.
    let divider = SettingKey::new(DIVIDER_SETTING).ok().and_then(|key| {
        let kind = SettingKind::Number { min: 200, max: 800 };
        SettingDescriptor::new(key, kind, SettingValue::Number(DEFAULT_DIVIDER))
            .ok()
            .map(|descriptor| descriptor.in_section(CoreSection::Panels).hidden())
    });
    let panels_toggle = |key: &str| {
        let key = SettingKey::new(key).ok()?;
        SettingDescriptor::new(key, SettingKind::Toggle, SettingValue::Toggle(true))
            .ok()
            .map(|descriptor| descriptor.in_section(CoreSection::Panels))
    };
    let sort = |key: &str| {
        choice(key, stored_sorts(), &Sort::default().stored())
            .map(|descriptor| descriptor.in_section(CoreSection::Panels).hidden())
    };
    let confirmation = |confirmation: Confirmation| {
        let key = SettingKey::new(confirmation.setting()?).ok()?;
        SettingDescriptor::new(key, SettingKind::Toggle, SettingValue::Toggle(true))
            .ok()
            .map(|descriptor| descriptor.in_section(CoreSection::Confirmations))
    };
    let of_the_viewer = |key: &str, kind: SettingKind, default: SettingValue| {
        let key = SettingKey::new(key).ok()?;
        SettingDescriptor::new(key, kind, default).ok().map(|descriptor| descriptor.in_section(CoreSection::Viewer))
    };
    let slideshow = SettingKind::Number { min: 1, max: 60 };
    let viewer = [
        of_the_viewer(VIEWER_WRAP_SETTING, SettingKind::Toggle, SettingValue::Toggle(true)),
        of_the_viewer(VIEWER_KEEP_ZOOM_SETTING, SettingKind::Toggle, SettingValue::Toggle(false)),
        of_the_viewer(VIEWER_AROUND_SETTING, SettingKind::Toggle, SettingValue::Toggle(false)),
        of_the_viewer(VIEWER_SLIDESHOW_SECONDS_SETTING, slideshow, SettingValue::Number(SLIDESHOW_SECONDS)),
    ];
    let confirmations = [Confirmation::Trash, Confirmation::Copy, Confirmation::Move, Confirmation::Drop];
    [
        choice(THEME_SETTING, themes, DEFAULT_THEME),
        choice(LOCALE_SETTING, locales.collect(), SYSTEM_LOCALE),
        divider,
        panels_toggle(SPACE_ADVANCES_SETTING),
        panels_toggle(SPACE_SIZES_FOLDER_SETTING),
        panels_toggle(FOLDERS_FIRST_SETTING),
        panels_toggle(SHOW_HIDDEN_SETTING),
        panels_toggle(KEEP_HISTORY_SETTING),
        sort(LEFT_SORT_SETTING),
        sort(RIGHT_SORT_SETTING),
    ]
    .into_iter()
    .chain(confirmations.map(confirmation))
    .chain(viewer)
    .flatten()
    .collect()
}

/// The stored form of every sort, each column ascending, then descending.
fn stored_sorts() -> Vec<String> {
    SortKey::ALL
        .into_iter()
        .flat_map(|key| [SortDirection::Ascending, SortDirection::Descending].map(|direction| Sort { key, direction }))
        .map(Sort::stored)
        .collect()
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;
        use crate::settings::SettingsSchema;

        #[test]
        fn the_seconds_of_a_slideshow_are_from_1_to_60() {
            let schema = SettingsSchema::new(&[]).unwrap();
            let is_taken =
                |seconds| schema.check(VIEWER_SLIDESHOW_SECONDS_SETTING, &SettingValue::Number(seconds)).is_ok();
            assert_eq!([0, 1, 60, 61].map(is_taken), [false, true, true, false]);
        }

        #[test]
        fn the_divider_is_not_shown() {
            let divider = core_settings().into_iter().find(|d| d.key().as_str() == DIVIDER_SETTING);
            assert_eq!(divider.map(|d| d.shown()), Some(false));
        }

        #[test]
        fn the_remembered_sorts_are_not_shown() {
            for key in [LEFT_SORT_SETTING, RIGHT_SORT_SETTING] {
                let sort = core_settings().into_iter().find(|d| d.key().as_str() == key).unwrap();
                assert!(!sort.shown(), "{key}");
            }
        }
    }

    mod positive {
        use super::super::*;
        use crate::settings::SettingsSchema;

        fn options(key: &str) -> Vec<String> {
            match core_settings().iter().find(|d| d.key().as_str() == key).map(SettingDescriptor::kind) {
                Some(SettingKind::Choice { options }) => options.clone(),
                _ => Vec::new(),
            }
        }

        #[test]
        fn the_core_declares_its_settings_in_order() {
            let keys: Vec<String> = core_settings().iter().map(|d| d.key().as_str().to_owned()).collect();
            assert_eq!(
                keys,
                [
                    THEME_SETTING,
                    LOCALE_SETTING,
                    DIVIDER_SETTING,
                    SPACE_ADVANCES_SETTING,
                    SPACE_SIZES_FOLDER_SETTING,
                    FOLDERS_FIRST_SETTING,
                    SHOW_HIDDEN_SETTING,
                    KEEP_HISTORY_SETTING,
                    LEFT_SORT_SETTING,
                    RIGHT_SORT_SETTING,
                    "core.confirm.trash",
                    "core.confirm.copy",
                    "core.confirm.move",
                    "core.confirm.drop",
                    "core.viewer.wrap",
                    "core.viewer.keep-zoom",
                    "core.viewer.around",
                    "core.viewer.slideshow-seconds",
                ]
            );
        }

        fn section_of(key: &str) -> Option<CoreSection> {
            core_settings().iter().find(|d| d.key().as_str() == key).and_then(SettingDescriptor::section)
        }

        #[test]
        fn the_theme_and_the_locale_are_in_general() {
            assert_eq!(section_of(THEME_SETTING), Some(CoreSection::General));
            assert_eq!(section_of(LOCALE_SETTING), Some(CoreSection::General));
        }

        #[test]
        fn the_divider_is_in_panels() {
            assert_eq!(section_of(DIVIDER_SETTING), Some(CoreSection::Panels));
        }

        #[test]
        fn the_space_settings_are_shown_toggles_in_panels_on_by_default() {
            for key in [SPACE_ADVANCES_SETTING, SPACE_SIZES_FOLDER_SETTING] {
                let setting = core_settings().into_iter().find(|d| d.key().as_str() == key).unwrap();
                assert_eq!(setting.kind(), &SettingKind::Toggle, "{key}");
                assert_eq!(setting.default(), &SettingValue::Toggle(true), "{key}");
                assert_eq!(setting.section(), Some(CoreSection::Panels), "{key}");
                assert!(setting.shown(), "{key}");
            }
        }

        #[test]
        fn folders_first_show_hidden_and_keep_history_are_shown_toggles_in_panels_on_by_default() {
            for key in [FOLDERS_FIRST_SETTING, SHOW_HIDDEN_SETTING, KEEP_HISTORY_SETTING] {
                let setting = core_settings().into_iter().find(|d| d.key().as_str() == key).unwrap();
                assert_eq!(setting.kind(), &SettingKind::Toggle, "{key}");
                assert_eq!(setting.default(), &SettingValue::Toggle(true), "{key}");
                assert_eq!(setting.section(), Some(CoreSection::Panels), "{key}");
                assert!(setting.shown(), "{key}");
            }
        }

        #[test]
        fn the_four_settings_of_the_viewer() {
            let find = |key: &str| core_settings().into_iter().find(|d| d.key().as_str() == key).unwrap();
            for (key, on) in
                [(VIEWER_WRAP_SETTING, true), (VIEWER_KEEP_ZOOM_SETTING, false), (VIEWER_AROUND_SETTING, false)]
            {
                let setting = find(key);
                assert_eq!((setting.kind(), setting.default()), (&SettingKind::Toggle, &SettingValue::Toggle(on)));
            }
            let seconds = find(VIEWER_SLIDESHOW_SECONDS_SETTING);
            assert_eq!(seconds.kind(), &SettingKind::Number { min: 1, max: 60 });
            assert_eq!(seconds.default(), &SettingValue::Number(5));
            for key in
                [VIEWER_WRAP_SETTING, VIEWER_KEEP_ZOOM_SETTING, VIEWER_AROUND_SETTING, VIEWER_SLIDESHOW_SECONDS_SETTING]
            {
                assert_eq!((find(key).section(), find(key).shown()), (Some(CoreSection::Viewer), true), "{key}");
            }
        }

        #[test]
        fn the_viewers_section_is_after_the_confirmations() {
            let schema = SettingsSchema::new(&[]).unwrap();
            let sections: Vec<String> = schema.sections().into_iter().map(|section| section.id).collect();
            assert_eq!(sections, ["general", "panels", "confirmations", "viewer"]);
        }

        #[test]
        fn every_stored_sort_is_an_option() {
            for key in [LEFT_SORT_SETTING, RIGHT_SORT_SETTING] {
                assert_eq!(
                    options(key),
                    [
                        "name-ascending",
                        "name-descending",
                        "extension-ascending",
                        "extension-descending",
                        "size-ascending",
                        "size-descending",
                        "modified-ascending",
                        "modified-descending",
                    ],
                    "{key}"
                );
                let setting = core_settings().into_iter().find(|d| d.key().as_str() == key).unwrap();
                assert_eq!(setting.default(), &SettingValue::Text("name-ascending".to_owned()), "{key}");
                assert_eq!(setting.section(), Some(CoreSection::Panels), "{key}");
            }
        }

        #[test]
        fn the_divider_defaults_to_500() {
            let divider = core_settings().into_iter().find(|d| d.key().as_str() == DIVIDER_SETTING);
            assert_eq!(divider.map(|d| d.default().clone()), Some(SettingValue::Number(500)));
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
