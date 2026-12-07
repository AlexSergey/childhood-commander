//! The marker at a sandbox's top: a contract between the generator that writes it and the reach that reads it.

use std::collections::BTreeSet;

use crate::Timestamp;

/// The marker file's name at a sandbox's top.
pub const SANDBOX_MARKER: &str = ".commander-sandbox";
/// The marker's first line.
pub const SANDBOX_SIGNATURE: &str = "childhood-commander sandbox 1";
/// The most bytes a marker may hold; a bigger file is not a marker.
pub const SANDBOX_MARKER_LIMIT: u64 = 4096;

const NOW_PREFIX: &str = "now ";
const CASE_FILE_PREFIX: &str = "case-file ";
const CASE_FILE_SUFFIX: &str = ".toml";

/// What a sandbox's marker says: the moment its ages count back from and the case files it was made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxMarker {
    now: Timestamp,
    features: BTreeSet<String>,
}

/// Why a text is not a sandbox marker.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MarkerError {
    /// The text is empty or its first line is not the signature.
    #[error("the marker does not start with the signature")]
    Signature,
    /// There is no second line, or it is not a `now` line.
    #[error("the marker has no `now` line")]
    NoNow,
    /// No `case-file` line.
    #[error("the marker names no case file")]
    NoCaseFile,
    /// A line that is not allowed where it stands.
    #[error("line {number} of the marker is not understood: {line}")]
    Line {
        /// The line's number, from 1.
        number: usize,
        /// The line.
        line: String,
    },
    /// A feature whose name is not kebab-case ASCII.
    #[error("`{feature}` is not a feature's name")]
    BadFeature {
        /// The name.
        feature: String,
    },
    /// A feature named twice.
    #[error("`{feature}` is named twice")]
    Duplicate {
        /// The name.
        feature: String,
    },
}

impl SandboxMarker {
    /// A marker for `now` and the given features: each a feature's name, none twice, at least one.
    pub fn new(now: Timestamp, features: impl IntoIterator<Item = String>) -> Result<Self, MarkerError> {
        let mut set = BTreeSet::new();
        for feature in features {
            if !is_feature_name(&feature) {
                return Err(MarkerError::BadFeature { feature });
            }
            if set.contains(&feature) {
                return Err(MarkerError::Duplicate { feature });
            }
            set.insert(feature);
        }
        if set.is_empty() {
            return Err(MarkerError::NoCaseFile);
        }
        Ok(Self { now, features: set })
    }

    /// Reads the marker's text; `parse(&m.render()) == Ok(m)`.
    pub fn parse(text: &str) -> Result<Self, MarkerError> {
        let mut lines = text.split('\n');
        if lines.next() != Some(SANDBOX_SIGNATURE) {
            return Err(MarkerError::Signature);
        }
        let rest: Vec<&str> = lines.collect();
        // `split` leaves an empty last piece when the text ends with a line feed.
        let Some((&"", body)) = rest.split_last() else {
            return Err(line_error(1 + rest.len(), rest.last().copied().unwrap_or_default()));
        };
        for (index, line) in body.iter().enumerate() {
            if line.is_empty() || line.contains('\r') || line.ends_with(' ') {
                return Err(line_error(index + 2, line));
            }
        }
        let now = parse_now(body.first().copied())?;
        let mut features = Vec::new();
        for (index, line) in body.iter().enumerate().skip(1) {
            let name = line
                .strip_prefix(CASE_FILE_PREFIX)
                .and_then(|rest| rest.strip_suffix(CASE_FILE_SUFFIX))
                .ok_or_else(|| line_error(index + 2, line))?;
            features.push(name.to_owned());
        }
        Self::new(now, features)
    }

    /// The marker's text: the signature, `now`, then one `case-file` line per feature, sorted.
    pub fn render(&self) -> String {
        let mut lines = vec![SANDBOX_SIGNATURE.to_owned(), format!("{NOW_PREFIX}{}", self.now.secs())];
        lines.extend(self.features.iter().map(|feature| format!("{CASE_FILE_PREFIX}{feature}{CASE_FILE_SUFFIX}")));
        lines.join("\n") + "\n"
    }

    /// The moment the sandbox's ages count back from.
    pub fn now(&self) -> Timestamp {
        self.now
    }

    /// The features the sandbox was made from, sorted.
    pub fn features(&self) -> impl Iterator<Item = &str> {
        self.features.iter().map(String::as_str)
    }
}

fn line_error(number: usize, line: &str) -> MarkerError {
    MarkerError::Line { number, line: line.to_owned() }
}

fn parse_now(line: Option<&str>) -> Result<Timestamp, MarkerError> {
    let Some((line, digits)) = line.and_then(|line| Some((line, line.strip_prefix(NOW_PREFIX)?))) else {
        return Err(MarkerError::NoNow);
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(line_error(2, line));
    }
    digits.parse().map(Timestamp::from_secs).map_err(|_| line_error(2, line))
}

/// A feature's name: kebab-case ASCII, `[a-z0-9]+(-[a-z0-9]+)*`.
pub fn is_feature_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        fn marker(lines: &str) -> String {
            format!("{SANDBOX_SIGNATURE}\n{lines}")
        }

        #[test]
        fn rejects_a_text_without_the_signature() {
            assert_eq!(SandboxMarker::parse(""), Err(MarkerError::Signature));
            assert_eq!(
                SandboxMarker::parse("childhood-commander sandbox 2\nnow 1\ncase-file demo.toml\n"),
                Err(MarkerError::Signature)
            );
        }

        #[test]
        fn rejects_a_marker_without_now() {
            assert_eq!(SandboxMarker::parse(&marker("case-file demo.toml\n")), Err(MarkerError::NoNow));
            assert_eq!(SandboxMarker::parse(&format!("{SANDBOX_SIGNATURE}\n")), Err(MarkerError::NoNow));
        }

        #[test]
        fn rejects_a_marker_naming_no_case_file() {
            assert_eq!(SandboxMarker::parse(&marker("now 1\n")), Err(MarkerError::NoCaseFile));
        }

        #[test]
        fn rejects_an_unknown_line() {
            let text = marker("now 1\ncase-file demo.toml\nowner me\n");
            assert_eq!(SandboxMarker::parse(&text), Err(MarkerError::Line { number: 4, line: "owner me".to_owned() }));
            let text = marker("now 1\nowner me\n");
            assert_eq!(SandboxMarker::parse(&text), Err(MarkerError::Line { number: 3, line: "owner me".to_owned() }));
        }

        #[test]
        fn rejects_a_now_that_is_not_a_number_or_comes_twice() {
            assert!(matches!(
                SandboxMarker::parse(&marker("now -1\ncase-file demo.toml\n")),
                Err(MarkerError::Line { number: 2, .. })
            ));
            assert!(matches!(
                SandboxMarker::parse(&marker("now 99999999999999999999\ncase-file demo.toml\n")),
                Err(MarkerError::Line { number: 2, .. })
            ));
            assert!(matches!(
                SandboxMarker::parse(&marker("now 1\nnow 2\ncase-file demo.toml\n")),
                Err(MarkerError::Line { number: 3, .. })
            ));
        }

        #[test]
        fn rejects_a_blank_line() {
            assert!(matches!(
                SandboxMarker::parse(&marker("now 1\n\ncase-file demo.toml\n")),
                Err(MarkerError::Line { number: 3, .. })
            ));
        }

        #[test]
        fn rejects_a_text_without_a_final_line_feed_a_carriage_return_or_a_trailing_space() {
            assert!(matches!(
                SandboxMarker::parse(&marker("now 1\ncase-file demo.toml")),
                Err(MarkerError::Line { number: 3, .. })
            ));
            assert!(matches!(
                SandboxMarker::parse(&marker("now 1\r\ncase-file demo.toml\n")),
                Err(MarkerError::Line { number: 2, .. })
            ));
            assert!(matches!(
                SandboxMarker::parse(&marker("now 1\ncase-file demo.toml \n")),
                Err(MarkerError::Line { number: 3, .. })
            ));
        }

        #[test]
        fn rejects_a_feature_that_is_not_kebab_case() {
            for name in ["Demo", "demo_x", "-demo", "demo-", "de--mo"] {
                let text = marker(&format!("now 1\ncase-file {name}.toml\n"));
                assert_eq!(SandboxMarker::parse(&text), Err(MarkerError::BadFeature { feature: name.to_owned() }));
                assert!(!is_feature_name(name));
            }
            assert!(!is_feature_name(""));
        }

        #[test]
        fn rejects_a_feature_named_twice() {
            let text = marker("now 1\ncase-file demo.toml\ncase-file demo.toml\n");
            assert_eq!(SandboxMarker::parse(&text), Err(MarkerError::Duplicate { feature: "demo".to_owned() }));
            assert_eq!(
                SandboxMarker::new(Timestamp::from_secs(1), ["demo".to_owned(), "demo".to_owned()]),
                Err(MarkerError::Duplicate { feature: "demo".to_owned() })
            );
        }

        #[test]
        fn rejects_no_feature_and_a_bad_one_on_new() {
            assert_eq!(SandboxMarker::new(Timestamp::from_secs(1), []), Err(MarkerError::NoCaseFile));
            assert_eq!(
                SandboxMarker::new(Timestamp::from_secs(1), ["Demo".to_owned()]),
                Err(MarkerError::BadFeature { feature: "Demo".to_owned() })
            );
        }
    }

    mod positive {
        use super::super::*;

        const TEXT: &str =
            "childhood-commander sandbox 1\nnow 1700000000\ncase-file demo.toml\ncase-file panels.toml\n";

        #[test]
        fn parses_what_it_renders() {
            let marker =
                SandboxMarker::new(Timestamp::from_secs(1_700_000_000), ["demo".to_owned(), "panels".to_owned()])
                    .unwrap();

            assert_eq!(marker.render(), TEXT);
            assert_eq!(SandboxMarker::parse(&marker.render()), Ok(marker.clone()));
            assert_eq!(marker.now(), Timestamp::from_secs(1_700_000_000));
        }

        #[test]
        fn renders_the_features_sorted() {
            let marker =
                SandboxMarker::new(Timestamp::from_secs(1_700_000_000), ["panels".to_owned(), "demo".to_owned()])
                    .unwrap();

            assert_eq!(marker.render(), TEXT);
            assert_eq!(marker.features().collect::<Vec<_>>(), ["demo", "panels"]);
        }

        #[test]
        fn accepts_features_in_any_order_when_parsing() {
            let text = "childhood-commander sandbox 1\nnow 5\ncase-file panels.toml\ncase-file demo.toml\n";
            let marker = SandboxMarker::parse(text).unwrap();

            assert_eq!(marker.features().collect::<Vec<_>>(), ["demo", "panels"]);
        }

        #[test]
        fn names_kebab_case_ascii_features() {
            for name in ["demo", "a1", "operations-copy", "x-1-y"] {
                assert!(is_feature_name(name), "{name}");
            }
        }
    }
}
