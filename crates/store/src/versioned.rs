use std::io::ErrorKind;

use commander_core::StoreError;
use serde::Serialize;
use serde::ser::SerializeMap;
use serde_json::{Map, Value};

/// A file read back: its body, from the current version or from an older one that still has to be migrated.
#[derive(Debug, PartialEq)]
pub(crate) enum Versioned {
    Current(Map<String, Value>),
    Older { version: u32, body: Map<String, Value> },
}

struct Document<'a> {
    format: &'a str,
    version: u32,
    body: &'a Map<String, Value>,
}

impl Serialize for Document<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.body.len() + 2))?;
        map.serialize_entry("format", self.format)?;
        map.serialize_entry("version", &self.version)?;
        for (key, value) in self.body {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

/// `{ "format": <format>, "version": <n>, …body }`, pretty JSON, `format` and `version` first, a final newline.
pub(crate) fn write_versioned(format: &str, version: u32, body: &Map<String, Value>) -> Result<Vec<u8>, StoreError> {
    let mut bytes = serde_json::to_vec_pretty(&Document { format, version, body })
        .map_err(|_| StoreError::Io { kind: ErrorKind::InvalidData })?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Another format, version 0, a missing or non-numeric version → `Broken`; a version above `current` →
/// `NewerVersion { found }`.
pub(crate) fn read_versioned(bytes: &[u8], format: &str, current: u32) -> Result<Versioned, StoreError> {
    let Ok(Value::Object(mut body)) = serde_json::from_slice::<Value>(bytes) else {
        return Err(StoreError::Broken);
    };
    if body.remove("format").as_ref().and_then(Value::as_str) != Some(format) {
        return Err(StoreError::Broken);
    }
    let found = body.remove("version").as_ref().and_then(Value::as_u64).filter(|version| *version > 0);
    let Some(found) = found else {
        return Err(StoreError::Broken);
    };
    match u32::try_from(found) {
        Ok(version) if version == current => Ok(Versioned::Current(body)),
        Ok(version) if version < current => Ok(Versioned::Older { version, body }),
        Ok(version) => Err(StoreError::NewerVersion { found: version }),
        Err(_) => Err(StoreError::NewerVersion { found: u32::MAX }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn body(value: &Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    mod negative {
        use super::*;

        #[test]
        fn another_format_is_broken() {
            let bytes = write_versioned("other", 1, &Map::new()).unwrap();
            assert_eq!(read_versioned(&bytes, "settings", 1), Err(StoreError::Broken));
        }

        #[test]
        fn version_zero_is_broken() {
            let bytes = write_versioned("settings", 0, &Map::new()).unwrap();
            assert_eq!(read_versioned(&bytes, "settings", 1), Err(StoreError::Broken));
        }

        #[test]
        fn a_missing_or_non_numeric_version_is_broken() {
            for text in [r#"{"format":"settings"}"#, r#"{"format":"settings","version":"1"}"#, "[]", "not json"] {
                assert_eq!(read_versioned(text.as_bytes(), "settings", 1), Err(StoreError::Broken), "{text}");
            }
        }

        #[test]
        fn a_newer_version_is_reported_with_its_number() {
            let bytes = write_versioned("settings", 4, &Map::new()).unwrap();
            assert_eq!(read_versioned(&bytes, "settings", 2), Err(StoreError::NewerVersion { found: 4 }));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn writes_format_and_version_first_with_a_final_newline() {
            let bytes = write_versioned("settings", 1, &body(&json!({ "values": {} }))).unwrap();
            let text = String::from_utf8(bytes).unwrap();
            assert_eq!(text, "{\n  \"format\": \"settings\",\n  \"version\": 1,\n  \"values\": {}\n}\n");
        }

        #[test]
        fn reads_back_the_current_version() {
            let original = body(&json!({ "values": { "a.b": true } }));
            let bytes = write_versioned("settings", 2, &original).unwrap();
            assert_eq!(read_versioned(&bytes, "settings", 2), Ok(Versioned::Current(original)));
        }

        #[test]
        fn reads_an_older_version_with_its_number() {
            let original = body(&json!({ "x": 1 }));
            let bytes = write_versioned("settings", 1, &original).unwrap();
            assert_eq!(read_versioned(&bytes, "settings", 3), Ok(Versioned::Older { version: 1, body: original }));
        }
    }
}
