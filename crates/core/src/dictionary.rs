//! `Dictionary`: the texts of one language, a flat map of text keys to strings with `{name}` placeholders.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::text::{Text, TextArg, TextKey};

/// The CLDR plural categories a key may end with: `key.one`, `key.few`, ... ; `key.other` is required with any of them.
pub const PLURAL_FORMS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

const OTHER: &str = "other";

/// Why a dictionary was refused.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum DictionaryError {
    /// The text is not a JSON object.
    #[error("not valid JSON: {message}")]
    Json {
        /// What the parser said.
        message: String,
    },
    /// A value is not a string.
    #[error("`{key}` is not a string: a dictionary is flat")]
    NotFlat {
        /// The key of the value.
        key: String,
    },
    /// A key is not a text key (nor one plus a plural form).
    #[error("`{key}` is not a valid text key")]
    InvalidKey {
        /// The refused key.
        key: String,
    },
    /// A key belongs to another namespace.
    #[error("`{key}` is outside the namespace of the dictionary")]
    OutsideNamespace {
        /// The refused key.
        key: String,
    },
    /// A key is defined twice, in one dictionary or in two merged ones.
    #[error("`{key}` is already defined")]
    Duplicate {
        /// The key.
        key: String,
    },
    /// A key has plural forms but no `.other`.
    #[error("`{key}` has plural forms but no `.other`")]
    MissingOther {
        /// The base key.
        key: String,
    },
    /// A key is held both plain and with plural forms.
    #[error("`{key}` is held both plain and with plural forms")]
    PluralConflict {
        /// The base key.
        key: String,
    },
}

/// Text keys to strings, sorted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(transparent)]
#[ts(type = "Record<string, string>")]
pub struct Dictionary {
    entries: BTreeMap<String, String>,
}

/// Splits `key` into its base key and plural form, when it ends with one (a base key has at least three segments).
fn split_plural(key: &str) -> Option<(&str, &str)> {
    let (base, form) = key.rsplit_once('.')?;
    (PLURAL_FORMS.contains(&form) && base.split('.').count() >= 3).then_some((base, form))
}

impl Dictionary {
    /// Parses a flat JSON object of strings; every key must be a valid `TextKey` (or one plus a plural form) inside
    /// `namespace`; a key with plural forms must have `.other`.
    pub fn parse(namespace: &str, json: &str) -> Result<Self, DictionaryError> {
        let value: Value =
            serde_json::from_str(json).map_err(|error| DictionaryError::Json { message: error.to_string() })?;
        let Value::Object(object) = value else {
            return Err(DictionaryError::Json { message: "the top level is not an object".to_owned() });
        };
        let mut entries = BTreeMap::new();
        for (key, value) in object {
            let Value::String(text) = value else {
                return Err(DictionaryError::NotFlat { key });
            };
            let base = split_plural(&key).map_or(key.as_str(), |(base, _)| base);
            let text_key = TextKey::new(base).map_err(|_| DictionaryError::InvalidKey { key: key.clone() })?;
            if text_key.namespace() != namespace {
                return Err(DictionaryError::OutsideNamespace { key });
            }
            entries.insert(key, text);
        }
        let dictionary = Self { entries };
        for key in dictionary.entries.keys() {
            let Some((base, _)) = split_plural(key) else {
                continue;
            };
            if dictionary.entries.contains_key(base) {
                return Err(DictionaryError::PluralConflict { key: base.to_owned() });
            }
            if !dictionary.entries.contains_key(&format!("{base}.{OTHER}")) {
                return Err(DictionaryError::MissingOther { key: base.to_owned() });
            }
        }
        Ok(dictionary)
    }

    /// The string stored under exactly `key` (a plural form is its own key, `key.one`).
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// The text keys it holds, plural forms folded into their base key.
    pub fn text_keys(&self) -> BTreeSet<String> {
        self.entries.keys().map(|key| split_plural(key).map_or(key.as_str(), |(base, _)| base).to_owned()).collect()
    }

    /// Whether `key` is there, as itself or as plural forms.
    pub fn has(&self, key: &TextKey) -> bool {
        self.has_base(key.as_str())
    }

    /// Adds another dictionary; refuses a key already present.
    pub fn merge(&mut self, other: Dictionary) -> Result<(), DictionaryError> {
        if let Some(key) = other.entries.keys().find(|key| self.entries.contains_key(*key)) {
            return Err(DictionaryError::Duplicate { key: key.clone() });
        }
        self.entries.extend(other.entries);
        Ok(())
    }

    /// Fills every key missing here from `english` (a translation falls back key by key).
    pub fn fill_from(&mut self, english: &Dictionary) {
        let missing: Vec<String> = english.text_keys().into_iter().filter(|key| !self.has_base(key)).collect();
        for base in missing {
            for (key, value) in &english.entries {
                if key == &base || split_plural(key).is_some_and(|(b, _)| b == base) {
                    self.entries.insert(key.clone(), value.clone());
                }
            }
        }
    }

    fn has_base(&self, base: &str) -> bool {
        self.entries.contains_key(base) || self.entries.contains_key(&format!("{base}.{OTHER}"))
    }

    /// The text in words: its key's value with each `{name}` filled from its arguments (`Text` and `Path` as they are,
    /// `Count`, `Size` and `Date` as their digits, a `List`'s items in words joined by ", "); the key itself when the
    /// dictionary lacks it. Plural forms and units are the UI's; the palette's titles have none.
    pub fn words(&self, text: &Text) -> String {
        let Some(template) = self.get(text.key().as_str()) else {
            return text.key().as_str().to_owned();
        };
        let mut words = String::new();
        for segment in segments(template) {
            match segment {
                Segment::Literal(literal) => words.push_str(literal),
                Segment::Placeholder(name) => {
                    if let Some(arg) = text.args().get(name) {
                        words.push_str(&self.arg_words(arg));
                    } else {
                        words.push('{');
                        words.push_str(name);
                        words.push('}');
                    }
                }
            }
        }
        words
    }

    fn arg_words(&self, arg: &TextArg) -> String {
        match arg {
            TextArg::Count(number) => number.to_string(),
            TextArg::Size(size) => size.get().to_string(),
            TextArg::Date(date) => date.secs().to_string(),
            TextArg::Path(value) | TextArg::Text(value) => value.clone(),
            TextArg::List(items) => items.iter().map(|item| self.words(item)).collect::<Vec<_>>().join(", "),
        }
    }

    /// The `{name}` placeholders of a string; a `{` without a closing `}` is plain text.
    pub fn placeholders(value: &str) -> BTreeSet<String> {
        segments(value)
            .into_iter()
            .filter_map(|segment| match segment {
                Segment::Placeholder(name) => Some(name.to_owned()),
                Segment::Literal(_) => None,
            })
            .collect()
    }
}

/// A piece of a dictionary string: plain text, or the name of a `{name}` placeholder.
#[derive(Debug, PartialEq, Eq)]
enum Segment<'a> {
    Literal(&'a str),
    Placeholder(&'a str),
}

/// Splits a dictionary string into its pieces: a placeholder is a `{`, a non-empty name with no brace, and a `}`;
/// everything else (an unclosed `{`, `{}`, a lone `}`) is plain text.
fn segments(template: &str) -> Vec<Segment<'_>> {
    let mut segments = Vec::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('}') {
        match before.rsplit_once('{') {
            Some((literal, name)) if !name.is_empty() => {
                segments.push(Segment::Literal(literal));
                segments.push(Segment::Placeholder(name));
            }
            _ => segments.extend([Segment::Literal(before), Segment::Literal("}")]),
        }
        rest = after;
    }
    segments.push(Segment::Literal(rest));
    segments
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn refuses_json_that_is_not_an_object() {
            assert!(matches!(Dictionary::parse("core", "[]"), Err(DictionaryError::Json { .. })));
            assert!(matches!(Dictionary::parse("core", "{"), Err(DictionaryError::Json { .. })));
        }

        #[test]
        fn refuses_a_nested_object() {
            assert_eq!(
                Dictionary::parse("core", r#"{"core.a.b": {"c": "d"}}"#),
                Err(DictionaryError::NotFlat { key: "core.a.b".to_owned() })
            );
        }

        #[test]
        fn refuses_a_key_outside_the_namespace() {
            assert_eq!(
                Dictionary::parse("core", r#"{"other.a.b": "x"}"#),
                Err(DictionaryError::OutsideNamespace { key: "other.a.b".to_owned() })
            );
        }

        #[test]
        fn refuses_an_invalid_key() {
            assert_eq!(
                Dictionary::parse("core", r#"{"core.title": "x"}"#),
                Err(DictionaryError::InvalidKey { key: "core.title".to_owned() })
            );
        }

        #[test]
        fn refuses_plural_forms_without_other() {
            assert_eq!(
                Dictionary::parse("core", r#"{"core.files.count.one": "x"}"#),
                Err(DictionaryError::MissingOther { key: "core.files.count".to_owned() })
            );
        }

        #[test]
        fn refuses_a_key_held_both_plain_and_with_plural_forms() {
            let json = r#"{"core.files.count": "x", "core.files.count.one": "1", "core.files.count.other": "n"}"#;
            assert_eq!(
                Dictionary::parse("core", json),
                Err(DictionaryError::PluralConflict { key: "core.files.count".to_owned() })
            );
        }

        #[test]
        fn merge_refuses_a_duplicate_key() {
            let mut first = Dictionary::parse("core", r#"{"core.a.b": "x"}"#).unwrap();
            let second = Dictionary::parse("core", r#"{"core.a.b": "y"}"#).unwrap();
            assert_eq!(first.merge(second), Err(DictionaryError::Duplicate { key: "core.a.b".to_owned() }));
            assert_eq!(first.get("core.a.b"), Some("x"));
        }

        #[test]
        fn a_missing_key_gives_the_key() {
            let dictionary = Dictionary::parse("core", r#"{"core.a.b": "x"}"#).unwrap();
            assert_eq!(dictionary.words(&Text::new(TextKey::new("core.a.missing").unwrap())), "core.a.missing");
        }

        #[test]
        fn an_unclosed_brace_is_not_a_placeholder() {
            assert!(Dictionary::placeholders("open {name").is_empty());
            assert!(Dictionary::placeholders("{{a").is_empty());
            assert!(Dictionary::placeholders("empty {} braces").is_empty());
        }
    }

    mod positive {
        use super::super::*;

        const PLURAL: &str = r#"{"core.files.count.one": "{count} file", "core.files.count.other": "{count} files"}"#;

        #[test]
        fn parses_a_flat_dictionary() {
            let dictionary = Dictionary::parse("core", r#"{"core.a.b": "x", "core.a.c": "y"}"#).unwrap();
            assert_eq!(dictionary.get("core.a.b"), Some("x"));
            assert_eq!(dictionary.get("core.a.missing"), None);
        }

        #[test]
        fn folds_plural_forms_into_their_key() {
            let dictionary = Dictionary::parse("core", PLURAL).unwrap();
            assert_eq!(dictionary.text_keys(), BTreeSet::from(["core.files.count".to_owned()]));
        }

        #[test]
        fn has_finds_a_plural_key() {
            let dictionary = Dictionary::parse("core", PLURAL).unwrap();
            assert!(dictionary.has(&TextKey::new("core.files.count").unwrap()));
            assert!(!dictionary.has(&TextKey::new("core.files.size").unwrap()));
        }

        #[test]
        fn fill_from_keeps_translated_keys_and_adds_missing_ones() {
            let english = Dictionary::parse(
                "core",
                r#"{"core.a.b": "en", "core.a.c": "en", "core.files.count.one": "1", "core.files.count.other": "n"}"#,
            )
            .unwrap();
            let mut translation = Dictionary::parse("core", r#"{"core.a.b": "ru"}"#).unwrap();
            translation.fill_from(&english);
            assert_eq!(translation.get("core.a.b"), Some("ru"));
            assert_eq!(translation.get("core.a.c"), Some("en"));
            assert_eq!(translation.get("core.files.count.other"), Some("n"));
            assert_eq!(translation.get("core.files.count.one"), Some("1"));
        }

        #[test]
        fn is_a_string_record_in_typescript() {
            assert_eq!(<Dictionary as TS>::inline(&ts_rs::Config::default()), "Record<string, string>");
        }

        fn text(key: &str) -> Text {
            Text::new(TextKey::new(key).unwrap())
        }

        #[test]
        fn words_fill_text_path_and_count_arguments() {
            let dictionary =
                Dictionary::parse("core", r#"{"core.a.b": "{n} at {where} by {who} {gone} {open"}"#).unwrap();
            let filled = text("core.a.b")
                .with("n", TextArg::Count(3))
                .with("where", TextArg::Path("/tmp".to_owned()))
                .with("who", TextArg::Text("me".to_owned()));
            assert_eq!(dictionary.words(&filled), "3 at /tmp by me {gone} {open");
        }

        #[test]
        fn words_join_a_list() {
            let dictionary = Dictionary::parse("core", r#"{"core.a.b": "<{items}>", "core.a.c": "{name}"}"#).unwrap();
            let items = vec![
                text("core.a.c").with("name", TextArg::Text("one".to_owned())),
                text("core.a.c").with("name", TextArg::Text("two".to_owned())),
            ];
            assert_eq!(dictionary.words(&text("core.a.b").with("items", TextArg::List(items))), "<one, two>");
        }

        #[test]
        fn words_fill_exactly_the_placeholders_found() {
            let template = "{{a} {a{b} {} }";
            let dictionary = Dictionary::parse("core", &format!(r#"{{"core.a.b": "{template}"}}"#)).unwrap();
            let filled = text("core.a.b").with("a", TextArg::Count(1)).with("b", TextArg::Count(2));
            assert_eq!(Dictionary::placeholders(template), BTreeSet::from(["a".to_owned(), "b".to_owned()]));
            assert_eq!(dictionary.words(&filled), "{1 {a2 {} }");
        }

        #[test]
        fn finds_every_placeholder() {
            let names = Dictionary::placeholders("{count} of {total}, {count} again {name}");
            assert_eq!(names, BTreeSet::from(["count".to_owned(), "total".to_owned(), "name".to_owned()]));
        }
    }
}
