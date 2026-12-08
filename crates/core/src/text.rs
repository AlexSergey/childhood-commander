//! `Text`: what the core says instead of prose, a dictionary key and its typed arguments.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::is_kebab_case;
use crate::size::{ByteSize, Timestamp};

/// Why a text key was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TextKeyError {
    /// The key has fewer than three segments.
    #[error("`{key}` needs at least three dot-separated segments")]
    TooShort {
        /// The refused key.
        key: String,
    },
    /// A segment is empty or not kebab-case.
    #[error("`{key}` has an empty or non-kebab-case segment")]
    BadSegment {
        /// The refused key.
        key: String,
    },
}

/// A text key `<namespace>.<group>.<name>[.<more>]`: at least three dot-separated kebab-case segments.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(type = "string")]
pub struct TextKey(String);

impl TextKey {
    /// Checks the key has three or more kebab-case segments.
    pub fn new(key: &str) -> Result<Self, TextKeyError> {
        let segments: Vec<&str> = key.split('.').collect();
        if segments.len() < 3 {
            return Err(TextKeyError::TooShort { key: key.to_owned() });
        }
        if !segments.iter().all(|segment| is_kebab_case(segment)) {
            return Err(TextKeyError::BadSegment { key: key.to_owned() });
        }
        Ok(Self(key.to_owned()))
    }

    /// A key the core itself defines; its tests check it is well formed.
    pub(crate) fn core(key: &'static str) -> Self {
        Self::derived(key.to_owned())
    }

    /// A key built from parts that are already validated (kebab-case ids and names), so it is well formed.
    pub(crate) fn derived(key: String) -> Self {
        debug_assert!(Self::new(&key).is_ok(), "`{key}` is not a well-formed text key");
        Self(key)
    }

    /// The first segment: the module (or `core`) the key belongs to.
    pub fn namespace(&self) -> &str {
        self.0.split('.').next().unwrap_or_default()
    }

    /// The key as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for TextKey {
    type Error = TextKeyError;

    fn try_from(key: String) -> Result<Self, TextKeyError> {
        Self::new(&key)
    }
}

impl From<TextKey> for String {
    fn from(key: TextKey) -> String {
        key.0
    }
}

/// A typed argument of a `Text`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "value", rename_all = "kebab-case")]
pub enum TextArg {
    /// A number, to pick a plural form and fill `{name}`.
    Count(#[ts(type = "number")] u64),
    /// A size in bytes, shown in the unit the UI picks.
    Size(ByteSize),
    /// A point in time, shown in the user's locale.
    Date(Timestamp),
    /// A path, shown as is.
    Path(String),
    /// Free text, such as a name, shown as is.
    Text(String),
    /// Texts resolved one by one and joined in the user's locale ("a, b and c").
    List(Vec<Text>),
}

/// What the core says instead of prose: a key and its typed arguments, in key order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    key: TextKey,
    args: BTreeMap<String, TextArg>,
}

impl Text {
    /// A text with no arguments.
    pub fn new(key: TextKey) -> Self {
        Self { key, args: BTreeMap::new() }
    }

    /// Adds an argument; a second one of the same name replaces the first.
    #[must_use]
    pub fn with(mut self, name: &str, arg: TextArg) -> Self {
        self.args.insert(name.to_owned(), arg);
        self
    }

    /// The dictionary key.
    pub fn key(&self) -> &TextKey {
        &self.key
    }

    /// The arguments by name.
    pub fn args(&self) -> &BTreeMap<String, TextArg> {
        &self.args
    }

    /// This text, then every text of its list arguments, depth first.
    pub(crate) fn with_nested(&self) -> Vec<&Text> {
        let mut texts = vec![self];
        for arg in self.args.values() {
            if let TextArg::List(items) = arg {
                texts.extend(items.iter().flat_map(Text::with_nested));
            }
        }
        texts
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn rejects_a_text_key_with_two_segments() {
            assert_eq!(TextKey::new("core.title"), Err(TextKeyError::TooShort { key: "core.title".to_owned() }));
            assert!(matches!(TextKey::new(""), Err(TextKeyError::TooShort { .. })));
        }

        #[test]
        fn rejects_a_text_key_with_an_empty_or_upper_case_segment() {
            for bad in ["core..name", "core.Group.name", "core.group.", ".group.name", "core.gr_oup.name"] {
                assert_eq!(TextKey::new(bad), Err(TextKeyError::BadSegment { key: bad.to_owned() }));
            }
        }
    }

    mod positive {
        use super::super::*;

        #[test]
        fn exports_a_text_key_as_a_string() {
            use ts_rs::TS;
            assert_eq!(<TextKey as TS>::inline(&ts_rs::Config::default()), "string");
            assert_eq!(serde_json::to_string(&key("core.menu.open")).unwrap(), "\"core.menu.open\"");
        }

        fn key(text: &str) -> TextKey {
            TextKey::new(text).unwrap()
        }

        #[test]
        fn a_text_key_knows_its_namespace() {
            assert_eq!(key("demo.panel.title.long").namespace(), "demo");
        }

        #[test]
        fn serializes_text_args_adjacently_tagged_in_key_order() {
            let text = Text::new(key("core.copy.done"))
                .with("zeta", TextArg::Text("z".to_owned()))
                .with("count", TextArg::Count(3))
                .with("size", TextArg::Size(ByteSize::new(10)));
            assert_eq!(
                serde_json::to_string(&text).unwrap(),
                r#"{"key":"core.copy.done","args":{"count":{"kind":"count","value":3},"size":{"kind":"size","value":10},"zeta":{"kind":"text","value":"z"}}}"#
            );
        }

        #[test]
        fn a_list_argument_serializes_kind_list() {
            let text = Text::new(key("core.report.kept-partly"))
                .with("lost", TextArg::List(vec![Text::new(key("core.metadata.tags"))]));

            let json = serde_json::to_string(&text).unwrap();

            assert_eq!(
                json,
                r#"{"key":"core.report.kept-partly","args":{"lost":{"kind":"list","value":[{"key":"core.metadata.tags","args":{}}]}}}"#
            );
            assert_eq!(serde_json::from_str::<Text>(&json).unwrap(), text);
        }

        #[test]
        fn a_second_arg_of_one_name_replaces_the_first() {
            let text = Text::new(key("core.copy.done")).with("n", TextArg::Count(1)).with("n", TextArg::Count(2));
            assert_eq!(text.args().len(), 1);
            assert_eq!(text.args()["n"], TextArg::Count(2));
            assert_eq!(text.key().as_str(), "core.copy.done");
        }
    }
}
