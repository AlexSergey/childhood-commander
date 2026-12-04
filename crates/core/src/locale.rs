//! Locales: the languages the app can speak.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Why a locale tag was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LocaleError {
    /// The tag is not `ll` or `ll-RR`.
    #[error("`{tag}` is not a language tag of the form `ll` or `ll-RR`")]
    Malformed {
        /// The refused tag.
        tag: String,
    },
}

/// A BCP 47 language tag of the simple form `ll` or `ll-RR` (`en`, `ru`, `pt-BR`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(type = "string")]
pub struct Locale(String);

impl Locale {
    /// Checks the tag is of the form `ll` or `ll-RR`.
    pub fn parse(tag: &str) -> Result<Self, LocaleError> {
        let bytes = tag.as_bytes();
        let well_formed = match bytes {
            [a, b] => a.is_ascii_lowercase() && b.is_ascii_lowercase(),
            [a, b, b'-', c, d] => {
                a.is_ascii_lowercase() && b.is_ascii_lowercase() && c.is_ascii_uppercase() && d.is_ascii_uppercase()
            }
            _ => false,
        };
        if well_formed { Ok(Self(tag.to_owned())) } else { Err(LocaleError::Malformed { tag: tag.to_owned() }) }
    }

    /// English, `en`: the language every dictionary falls back to.
    pub fn english() -> Self {
        Self("en".to_owned())
    }

    /// The language part: `pt` for `pt-BR`.
    pub fn language(&self) -> &str {
        self.0.split('-').next().unwrap_or_default()
    }
}

impl TryFrom<String> for Locale {
    type Error = LocaleError;

    fn try_from(tag: String) -> Result<Self, LocaleError> {
        Self::parse(&tag)
    }
}

impl From<Locale> for String {
    fn from(locale: Locale) -> String {
        locale.0
    }
}

/// The languages the app ships a dictionary for: English only (plan 04 keeps this list and the files in step).
pub fn shipped_locales() -> Vec<Locale> {
    vec![Locale::english()]
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn rejects_a_malformed_locale() {
            for bad in ["EN", "en_US", "e", "", "en-us", "eng", "en-"] {
                assert_eq!(Locale::parse(bad), Err(LocaleError::Malformed { tag: bad.to_owned() }));
            }
        }
    }

    mod positive {
        use super::super::*;

        #[test]
        fn exports_a_locale_as_a_string() {
            use ts_rs::TS;
            assert_eq!(<Locale as TS>::inline(&ts_rs::Config::default()), "string");
            assert_eq!(serde_json::to_string(&Locale::parse("pt-BR").unwrap()).unwrap(), "\"pt-BR\"");
        }

        #[test]
        fn parses_a_locale_with_a_region() {
            let locale = Locale::parse("pt-BR").unwrap();
            assert_eq!(locale.language(), "pt");
            assert_eq!(String::from(locale), "pt-BR");
        }

        #[test]
        fn english_is_shipped() {
            assert!(shipped_locales().contains(&Locale::english()));
            assert_eq!(Locale::english().language(), "en");
        }
    }
}
