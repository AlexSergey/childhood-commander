use commander_core::StoreError;
use serde_json::{Map, Value};

/// One step of a migration chain: the body of one version becomes the body of the next.
pub(crate) type Step = fn(Map<String, Value>) -> Result<Map<String, Value>, StoreError>;

/// `steps[i]` takes version `i + 1` to `i + 2`; a chain that does not reach `to` is `Broken`.
pub(crate) fn migrate(
    mut body: Map<String, Value>,
    from: u32,
    to: u32,
    steps: &[Step],
) -> Result<Map<String, Value>, StoreError> {
    for version in from..to {
        let index = usize::try_from(version).ok().and_then(|version| version.checked_sub(1));
        let step = index.and_then(|index| steps.get(index)).ok_or(StoreError::Broken)?;
        body = step(body)?;
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rename_a_to_b(mut body: Map<String, Value>) -> Result<Map<String, Value>, StoreError> {
        let value = body.remove("a").ok_or(StoreError::Broken)?;
        body.insert("b".to_owned(), value);
        Ok(body)
    }

    fn double_b(mut body: Map<String, Value>) -> Result<Map<String, Value>, StoreError> {
        let doubled = body.get("b").and_then(Value::as_i64).ok_or(StoreError::Broken)? * 2;
        body.insert("b".to_owned(), json!(doubled));
        Ok(body)
    }

    fn body(value: &Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_chain_that_does_not_reach_the_version_is_broken() {
            let result = migrate(body(&json!({ "a": 1 })), 1, 3, &[rename_a_to_b]);
            assert_eq!(result, Err(StoreError::Broken));
        }

        #[test]
        fn a_failing_step_fails_the_migration() {
            let result = migrate(body(&json!({ "other": 1 })), 1, 3, &[rename_a_to_b, double_b]);
            assert_eq!(result, Err(StoreError::Broken));
        }

        #[test]
        fn version_zero_has_no_step() {
            assert_eq!(migrate(Map::new(), 0, 1, &[rename_a_to_b]), Err(StoreError::Broken));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn migrates_an_old_version_step_by_step() {
            let result = migrate(body(&json!({ "a": 21 })), 1, 3, &[rename_a_to_b, double_b]);
            assert_eq!(result, Ok(body(&json!({ "b": 42 }))));
        }

        #[test]
        fn starts_at_the_version_the_file_has() {
            let result = migrate(body(&json!({ "b": 4 })), 2, 3, &[rename_a_to_b, double_b]);
            assert_eq!(result, Ok(body(&json!({ "b": 8 }))));
        }

        #[test]
        fn the_current_version_needs_no_step() {
            let original = body(&json!({ "a": 1 }));
            assert_eq!(migrate(original.clone(), 2, 2, &[]), Ok(original));
        }
    }
}
