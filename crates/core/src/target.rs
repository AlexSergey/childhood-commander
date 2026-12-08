//! What a module acts on.

use crate::entry::EntryKind;
use crate::ids::{EntryId, PanelId};
use crate::location::Location;
use crate::module::Applies;
use crate::size::ByteSize;

/// An entry a module may act on, as the engine saw it in the panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryRef {
    /// The entry's id in its panel.
    pub id: EntryId,
    /// Where the entry is.
    pub location: Location,
    /// The entry's name.
    pub name: String,
    /// What kind of entry it is.
    pub kind: EntryKind,
    /// The size, when the entry has one.
    pub size: Option<ByteSize>,
}

/// What the module acts on, resolved by the engine from the panel's state (never from the UI).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The panel the action was started in.
    pub panel: PanelId,
    /// The folder the panel shows.
    pub folder: Location,
    /// The other panel's folder: where a copy or a move is proposed to go.
    pub other_folder: Location,
    /// The entry under the cursor, if any.
    pub cursor: Option<EntryRef>,
    /// The selected entries.
    pub selected: Vec<EntryRef>,
}

impl Target {
    /// Whether an action with `applies` can run on this target.
    pub fn applies(&self, applies: Applies) -> bool {
        match applies {
            Applies::Anywhere => true,
            Applies::Entry => self.cursor.is_some(),
            Applies::Selection => self.cursor.is_some() || !self.selected.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ZoneId;

    fn entry(id: u32) -> EntryRef {
        EntryRef {
            id: EntryId::new(id),
            location: location(),
            name: format!("file-{id}"),
            kind: EntryKind::File,
            size: None,
        }
    }

    fn location() -> Location {
        Location { zone: ZoneId::new(1), path: "/tmp/x".into() }
    }

    fn target(cursor: Option<EntryRef>, selected: Vec<EntryRef>) -> Target {
        Target { panel: PanelId::Left, folder: location(), other_folder: location(), cursor, selected }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_entry_action_does_not_apply_without_a_cursor() {
            assert!(!target(None, vec![entry(1)]).applies(Applies::Entry));
        }

        #[test]
        fn a_selection_action_does_not_apply_to_an_empty_folder() {
            assert!(!target(None, vec![]).applies(Applies::Selection));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_selection_action_applies_to_the_cursor_entry_when_nothing_is_selected() {
            assert!(target(Some(entry(1)), vec![]).applies(Applies::Selection));
        }

        #[test]
        fn an_anywhere_action_applies_to_an_empty_folder() {
            assert!(target(None, vec![]).applies(Applies::Anywhere));
        }
    }
}
