//! The questions the app asks before it acts, and which of them a setting may skip.

use serde::Serialize;
use ts_rs::TS;

use crate::text::Text;
use crate::texts::{
    CONFIRM_ALWAYS_CONFLICT_LABEL, CONFIRM_ALWAYS_CONFLICT_REASON, CONFIRM_ALWAYS_PERMANENT_DELETE_LABEL,
    CONFIRM_ALWAYS_PERMANENT_DELETE_REASON, CONFIRM_ALWAYS_PROTECTED_LABEL, CONFIRM_ALWAYS_PROTECTED_REASON, core_text,
};

/// Every question the "Confirmations" section lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confirmation {
    /// Before items are moved to the Trash.
    Trash,
    /// Before items are copied.
    Copy,
    /// Before items are moved.
    Move,
    /// Before dropped items are copied or moved.
    Drop,
    /// Before a permanent delete.
    PermanentDelete,
    /// Before a name already taken is settled.
    Conflict,
    /// Before a locked, read-only or foreign item is touched.
    Protected,
}

impl Confirmation {
    /// `core.confirm.trash|copy|move|drop`; `None` for the three that are always asked.
    pub fn setting(self) -> Option<&'static str> {
        match self {
            Confirmation::Trash => Some("core.confirm.trash"),
            Confirmation::Copy => Some("core.confirm.copy"),
            Confirmation::Move => Some("core.confirm.move"),
            Confirmation::Drop => Some("core.confirm.drop"),
            Confirmation::PermanentDelete | Confirmation::Conflict | Confirmation::Protected => None,
        }
    }
}

/// The questions no setting may skip: the permanent delete, the conflict and the protected item.
pub const ALWAYS_ASKED: [Confirmation; 3] =
    [Confirmation::PermanentDelete, Confirmation::Conflict, Confirmation::Protected];

/// An always-asked question as the settings screen lists it; built from `ALWAYS_ASKED`, never from the store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AlwaysAskedView {
    /// `permanent-delete`, `conflict` or `protected`.
    pub id: String,
    /// The section it is listed in: `confirmations`.
    pub section: String,
    /// `core.confirm.always.<id>.label`.
    pub label: Text,
    /// `core.confirm.always.<id>.reason`: why it is always asked.
    pub reason: Text,
}

/// `permanent-delete`, `conflict`, `protected`, in `ALWAYS_ASKED`'s order; section `confirmations`; label and reason
/// `core.confirm.always.<id>.label|reason`.
pub fn always_asked_views() -> Vec<AlwaysAskedView> {
    ALWAYS_ASKED
        .into_iter()
        .filter_map(|confirmation| {
            let (id, label, reason) = match confirmation {
                Confirmation::PermanentDelete => {
                    ("permanent-delete", CONFIRM_ALWAYS_PERMANENT_DELETE_LABEL, CONFIRM_ALWAYS_PERMANENT_DELETE_REASON)
                }
                Confirmation::Conflict => ("conflict", CONFIRM_ALWAYS_CONFLICT_LABEL, CONFIRM_ALWAYS_CONFLICT_REASON),
                Confirmation::Protected => {
                    ("protected", CONFIRM_ALWAYS_PROTECTED_LABEL, CONFIRM_ALWAYS_PROTECTED_REASON)
                }
                Confirmation::Trash | Confirmation::Copy | Confirmation::Move | Confirmation::Drop => return None,
            };
            Some(AlwaysAskedView {
                id: id.to_owned(),
                section: "confirmations".to_owned(),
                label: core_text(label),
                reason: core_text(reason),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{CoreSection, SettingKind, SettingValue, SettingsSchema, core_settings};

    const ALL: [Confirmation; 7] = [
        Confirmation::Trash,
        Confirmation::Copy,
        Confirmation::Move,
        Confirmation::Drop,
        Confirmation::PermanentDelete,
        Confirmation::Conflict,
        Confirmation::Protected,
    ];

    mod negative {
        use super::*;

        #[test]
        fn the_always_asked_have_no_setting() {
            for confirmation in ALWAYS_ASKED {
                assert_eq!(confirmation.setting(), None, "{confirmation:?}");
            }
        }

        #[test]
        fn no_setting_names_an_always_asked_question() {
            let keys: Vec<String> = core_settings().iter().map(|d| d.key().as_str().to_owned()).collect();
            for forbidden in ["core.confirm.permanent-delete", "core.confirm.conflict", "core.confirm.protected"] {
                assert!(!keys.iter().any(|key| key == forbidden), "{forbidden}");
            }
            let schema = SettingsSchema::new(&[]).unwrap();
            let checked = schema.check("core.confirm.permanent-delete", &SettingValue::Toggle(false));
            assert!(matches!(checked, Err(crate::settings::SettingProblem::UnknownKey { .. })));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_always_asked_views_follow_the_constant() {
            let views = always_asked_views();
            let ids: Vec<&str> = views.iter().map(|view| view.id.as_str()).collect();
            assert_eq!(ids, ["permanent-delete", "conflict", "protected"]);
            for view in &views {
                assert_eq!(view.section, "confirmations");
                assert_eq!(view.label.key().as_str(), format!("core.confirm.always.{}.label", view.id));
                assert_eq!(view.reason.key().as_str(), format!("core.confirm.always.{}.reason", view.id));
            }
        }

        #[test]
        fn every_confirmation_but_the_always_asked_has_its_setting() {
            let keys: Vec<String> = core_settings().iter().map(|d| d.key().as_str().to_owned()).collect();
            for confirmation in ALL.into_iter().filter(|c| !ALWAYS_ASKED.contains(c)) {
                let setting = confirmation.setting().unwrap_or_default();
                assert!(keys.iter().any(|key| key == setting), "{confirmation:?}");
            }
        }

        #[test]
        fn the_four_settings_are_on_by_default_in_confirmations() {
            let settings = core_settings();
            let named: Vec<&str> = ALL.into_iter().filter_map(Confirmation::setting).collect();
            assert_eq!(named.len(), 4);
            for key in named {
                let descriptor = settings.iter().find(|d| d.key().as_str() == key).unwrap();
                assert_eq!(descriptor.kind(), &SettingKind::Toggle, "{key}");
                assert_eq!(descriptor.default(), &SettingValue::Toggle(true), "{key}");
                assert_eq!(descriptor.section(), Some(CoreSection::Confirmations), "{key}");
                assert!(descriptor.shown(), "{key}");
            }
        }
    }
}
