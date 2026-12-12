//! What a module acts on.

use crate::entry::EntryKind;
use crate::ids::{EntryId, PanelId};
use crate::location::Location;
use crate::menu::Availability;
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
    /// The selected entries, in the order the panel shows them.
    pub selected: Vec<EntryRef>,
}

impl Target {
    /// Whether an action with `applies` can run on this target: `Availability::allows`'s rule.
    pub fn applies(&self, applies: Applies) -> bool {
        Availability { cursor: self.cursor.is_some(), selection: !self.selected.is_empty() }.allows(applies)
    }

    /// What an action on the selection acts on: the selected entries, or the cursor's entry alone when nothing is
    /// selected.
    pub fn acted_on(&self) -> Vec<&EntryRef> {
        if self.selected.is_empty() { self.cursor.iter().collect() } else { self.selected.iter().collect() }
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

        #[test]
        fn nothing_is_acted_on_without_a_cursor_or_a_selection() {
            assert_eq!(target(None, vec![]).acted_on(), Vec::<&EntryRef>::new());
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

        #[test]
        fn the_cursor_alone_is_acted_on_when_nothing_is_selected() {
            let target = target(Some(entry(1)), vec![]);
            assert_eq!(target.acted_on(), [&entry(1)]);
        }

        #[test]
        fn the_selection_is_acted_on_whatever_the_cursor() {
            let target = target(Some(entry(1)), vec![entry(2), entry(3)]);
            assert_eq!(target.acted_on(), [&entry(2), &entry(3)]);
        }
    }
}
