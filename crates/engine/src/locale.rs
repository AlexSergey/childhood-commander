//! Which language the app speaks: the setting, or the system's.

use commander_core::{Locale, SYSTEM_LOCALE};

/// `system`: the first system language whose language subtag (`ru` of `ru-RU`) is shipped, else English; any other
/// value: that locale when shipped, else English.
pub(crate) fn resolve_locale(setting: &str, system_languages: &[String], shipped: &[Locale]) -> Locale {
    let chosen = if setting == SYSTEM_LOCALE {
        system_languages.iter().find_map(|language| shipped_for(language, shipped))
    } else {
        Locale::parse(setting).ok().filter(|locale| shipped.contains(locale))
    };
    chosen.unwrap_or_else(Locale::english)
}

/// The shipped locale of a system language: the same tag, else one of the same language subtag.
fn shipped_for(language: &str, shipped: &[Locale]) -> Option<Locale> {
    let subtag = language.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    let exact = shipped.iter().find(|locale| String::from((*locale).clone()) == language);
    exact.or_else(|| shipped.iter().find(|locale| locale.language() == subtag)).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locale(tag: &str) -> Locale {
        Locale::parse(tag).unwrap()
    }

    fn languages(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|tag| (*tag).to_owned()).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn an_unshipped_locale_setting_falls_back_to_english() {
            let shipped = [locale("en"), locale("ru")];
            assert_eq!(resolve_locale("de", &languages(&["de-DE"]), &shipped), Locale::english());
            assert_eq!(resolve_locale("not a tag", &[], &shipped), Locale::english());
        }

        #[test]
        fn system_languages_without_a_shipped_one_give_english() {
            let shipped = [locale("en"), locale("ru")];
            assert_eq!(resolve_locale("system", &languages(&["de-DE", "fr"]), &shipped), Locale::english());
            assert_eq!(resolve_locale("system", &[], &shipped), Locale::english());
            assert_eq!(resolve_locale("system", &languages(&["", "-"]), &shipped), Locale::english());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn system_follows_the_first_shipped_language() {
            let shipped = [locale("en"), locale("ru")];
            assert_eq!(resolve_locale("system", &languages(&["de-DE", "ru-RU", "en-US"]), &shipped), locale("ru"));
            assert_eq!(resolve_locale("system", &languages(&["EN-us"]), &shipped), locale("en"));
        }

        #[test]
        fn a_shipped_regional_tag_wins_over_its_language() {
            let shipped = [locale("pt"), locale("pt-BR")];
            assert_eq!(resolve_locale("system", &languages(&["pt-BR"]), &shipped), locale("pt-BR"));
            assert_eq!(resolve_locale("system", &languages(&["pt-PT"]), &shipped), locale("pt"));
        }

        #[test]
        fn a_shipped_locale_setting_is_taken_whatever_the_system_says() {
            let shipped = [locale("en"), locale("ru")];
            assert_eq!(resolve_locale("ru", &languages(&["en-US"]), &shipped), locale("ru"));
        }
    }
}
