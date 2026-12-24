//! Identities: the two panels, the engine's session numbers, module and action ids.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One of the two panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PanelId {
    /// The left panel.
    Left,
    /// The right panel.
    Right,
}

impl PanelId {
    /// The panel on the other side.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

macro_rules! session_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
        #[serde(transparent)]
        #[ts(type = "number")]
        pub struct $name(u32);

        impl $name {
            /// The id with this number.
            pub fn new(value: u32) -> Self {
                Self(value)
            }

            /// The number.
            pub fn get(self) -> u32 {
                self.0
            }
        }
    };
}

session_id!(
    /// An entry of a listing; never reused within a session.
    EntryId
);
session_id!(
    /// A zone: a place shown in a panel.
    ZoneId
);
session_id!(
    /// A module view shown to the user.
    ViewId
);
session_id!(
    /// A running operation.
    OperationId
);
session_id!(
    /// A question the engine shows; never reused within a session.
    QuestionId
);
session_id!(
    /// An item of the open picker; valid while that picker is open.
    PickerItemId
);
session_id!(
    /// A file shown in the viewer: a new number for each; never reused within a session.
    ViewerId
);

/// Why an id was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum IdError {
    /// The id is empty.
    #[error("an id must not be empty")]
    Empty,
    /// The id is not kebab-case ASCII.
    #[error("`{id}` is not kebab-case ASCII")]
    NotKebabCase {
        /// The refused id.
        id: String,
    },
    /// The id is reserved for the core.
    #[error("`{id}` is reserved for the core")]
    Reserved {
        /// The refused id.
        id: String,
    },
    /// The action id has no `<module>.` prefix.
    #[error("`{id}` has no module namespace, expected `<module>.<name>`")]
    NoNamespace {
        /// The refused id.
        id: String,
    },
}

/// Whether `text` is non-empty lowercase ASCII words joined by single hyphens.
pub(crate) fn is_kebab_case(text: &str) -> bool {
    !text.is_empty()
        && text
            .split('-')
            .all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

pub(crate) fn check_kebab(text: &str) -> Result<(), IdError> {
    if text.is_empty() {
        Err(IdError::Empty)
    } else if is_kebab_case(text) {
        Ok(())
    } else {
        Err(IdError::NotKebabCase { id: text.to_owned() })
    }
}

/// A module's id: kebab-case ASCII (`demo`, `file-operations`); `core` is reserved for the core's own namespace.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, TS)]
#[serde(transparent)]
#[ts(type = "string")]
pub struct ModuleId(String);

impl ModuleId {
    /// Checks the id is kebab-case ASCII and not `core`.
    pub fn new(id: &str) -> Result<Self, IdError> {
        check_kebab(id)?;
        if id == "core" {
            return Err(IdError::Reserved { id: id.to_owned() });
        }
        Ok(Self(id.to_owned()))
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An action: `<module>.<name>`, the name kebab-case (`demo.peek`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(type = "string")]
pub struct ActionId {
    module: ModuleId,
    name: String,
}

impl ActionId {
    /// The action `name` of `module`; the name must be kebab-case.
    pub fn new(module: &ModuleId, name: &str) -> Result<Self, IdError> {
        check_kebab(name)?;
        Ok(Self { module: module.clone(), name: name.to_owned() })
    }

    /// Parses `<module>.<name>`.
    pub fn parse(text: &str) -> Result<Self, IdError> {
        let Some((module, name)) = text.split_once('.') else {
            return Err(IdError::NoNamespace { id: text.to_owned() });
        };
        Self::new(&ModuleId::new(module)?, name)
    }

    /// The module the action belongs to.
    pub fn module(&self) -> &ModuleId {
        &self.module
    }

    /// The name within the module.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl TryFrom<String> for ActionId {
    type Error = IdError;

    fn try_from(text: String) -> Result<Self, IdError> {
        Self::parse(&text)
    }
}

impl From<ActionId> for String {
    fn from(id: ActionId) -> String {
        format!("{}.{}", id.module.0, id.name)
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn rejects_a_module_id_that_is_not_kebab_case() {
            assert_eq!(ModuleId::new(""), Err(IdError::Empty));
            for bad in ["Demo", "file_operations", "-a", "a-", "a--b", "démo", "a b"] {
                assert_eq!(ModuleId::new(bad), Err(IdError::NotKebabCase { id: bad.to_owned() }));
            }
        }

        #[test]
        fn rejects_the_reserved_module_id_core() {
            assert_eq!(ModuleId::new("core"), Err(IdError::Reserved { id: "core".to_owned() }));
        }

        #[test]
        fn rejects_an_action_without_a_namespace() {
            assert_eq!(ActionId::parse("peek"), Err(IdError::NoNamespace { id: "peek".to_owned() }));
            assert_eq!(ActionId::parse("demo."), Err(IdError::Empty));
        }

        #[test]
        fn deserializing_a_bad_action_id_fails() {
            assert!(serde_json::from_str::<ActionId>("\"peek\"").is_err());
            assert!(serde_json::from_str::<ActionId>("\"demo.Peek\"").is_err());
        }
    }

    mod positive {
        use super::super::*;

        #[test]
        fn exports_ids_as_the_json_they_serialize_to() {
            use ts_rs::TS;
            assert_eq!(<ModuleId as TS>::inline(&ts_rs::Config::default()), "string");
            assert_eq!(<ActionId as TS>::inline(&ts_rs::Config::default()), "string");
            for number in [
                <EntryId as TS>::inline(&ts_rs::Config::default()),
                <ZoneId as TS>::inline(&ts_rs::Config::default()),
                <ViewId as TS>::inline(&ts_rs::Config::default()),
                <OperationId as TS>::inline(&ts_rs::Config::default()),
            ] {
                assert_eq!(number, "number");
            }
            let action = ActionId::new(&ModuleId::new("demo").unwrap(), "peek").unwrap();
            assert_eq!(serde_json::to_string(&action).unwrap(), "\"demo.peek\"");
            assert_eq!(serde_json::to_string(&ZoneId::new(7)).unwrap(), "7");
        }

        #[test]
        fn parses_an_action_id_into_module_and_name() {
            let id = ActionId::parse("file-operations.copy-all").unwrap();
            assert_eq!(id.module().as_str(), "file-operations");
            assert_eq!(id.name(), "copy-all");
            assert_eq!(ActionId::new(id.module(), "copy-all"), Ok(id));
        }

        #[test]
        fn the_other_panel_of_left_is_right() {
            assert_eq!(PanelId::Left.other(), PanelId::Right);
            assert_eq!(PanelId::Right.other(), PanelId::Left);
        }

        #[test]
        fn serializes_ids_and_sizes_as_numbers() {
            assert_eq!(serde_json::to_string(&EntryId::new(7)).unwrap(), "7");
            assert_eq!(serde_json::to_string(&OperationId::new(0)).unwrap(), "0");
            assert_eq!(serde_json::to_string(&PanelId::Left).unwrap(), "\"left\"");
            assert_eq!(EntryId::new(7).get(), 7);
        }

        #[test]
        fn action_id_round_trips_as_a_string() {
            let id = ActionId::parse("demo.peek").unwrap();
            let json = serde_json::to_string(&id).unwrap();
            assert_eq!(json, "\"demo.peek\"");
            assert_eq!(serde_json::from_str::<ActionId>(&json).unwrap(), id);
        }
    }
}
