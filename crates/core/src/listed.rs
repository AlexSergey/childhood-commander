//! The deletion-safety check: a requested operation reaches the `Operations` port only on what the core listed. One
//! pure function the engine and the module harness both call.

use std::path::{Component, Path};

use crate::error::CommandError;
use crate::location::Location;
use crate::operation::Operation;
use crate::target::Target;

/// Refuses with `NotListed` an operation that names anything the panel does not list now: every source must be the
/// location of a selected entry of `target`, or, when nothing is selected, the cursor's entry alone; a destination or
/// a parent must be the target's folder or `other_folder`, the other panel's folder; a new folder's name must be one
/// plain name; an operation with no source is refused.
pub fn check_listed(operation: &Operation, target: &Target, other_folder: &Location) -> Result<(), CommandError> {
    let listed = |item: &Location| {
        if target.selected.is_empty() {
            target.cursor.as_ref().is_some_and(|entry| entry.location == *item)
        } else {
            target.selected.iter().any(|entry| entry.location == *item)
        }
    };
    let shown = |folder: &Location| *folder == target.folder || folder == other_folder;
    let allowed = match operation {
        Operation::MakeFolder { parent, name } => shown(parent) && is_plain_name(name),
        Operation::Copy { items, to } | Operation::Move { items, to } => {
            !items.is_empty() && items.iter().all(listed) && shown(to)
        }
        Operation::Delete { items, .. } => !items.is_empty() && items.iter().all(listed),
    };
    if allowed { Ok(()) } else { Err(CommandError::NotListed) }
}

/// Whether `name` is exactly one normal path component: no separator, no `.` or `..`, not empty.
fn is_plain_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!((parts.next(), parts.next()), (Some(Component::Normal(part)), None) if part == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::EntryKind;
    use crate::ids::{EntryId, PanelId, ZoneId};
    use crate::operation::DeleteMode;
    use crate::target::EntryRef;

    fn at(path: &str) -> Location {
        Location { zone: ZoneId::new(1), path: path.into() }
    }

    fn entry(id: u32, path: &str) -> EntryRef {
        EntryRef { id: EntryId::new(id), location: at(path), name: path.to_owned(), kind: EntryKind::File, size: None }
    }

    /// Panel at `/home` with the cursor on `/home/a` and `/home/b` selected; the other panel at `/other`.
    fn target() -> Target {
        Target {
            panel: PanelId::Left,
            folder: at("/home"),
            cursor: Some(entry(1, "/home/a")),
            selected: vec![entry(2, "/home/b")],
        }
    }

    fn check(operation: &Operation) -> Result<(), CommandError> {
        check_listed(operation, &target(), &at("/other"))
    }

    fn delete(items: Vec<Location>) -> Operation {
        Operation::Delete { items, mode: DeleteMode::Trash }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_source_that_is_not_listed_is_refused() {
            assert_eq!(check(&delete(vec![at("/home/a"), at("/home/ghost")])), Err(CommandError::NotListed));
        }

        #[test]
        fn the_cursor_entry_is_refused_when_it_is_not_selected_and_something_is() {
            assert_eq!(check(&delete(vec![at("/home/a")])), Err(CommandError::NotListed));
            assert_eq!(check(&delete(vec![at("/home/a"), at("/home/b")])), Err(CommandError::NotListed));
        }

        #[test]
        fn another_entry_is_refused_when_nothing_is_selected() {
            let mut bare = target();
            bare.selected.clear();
            let other = entry(3, "/home/c");
            bare.folder = at("/home");
            assert_eq!(check_listed(&delete(vec![other.location]), &bare, &at("/other")), Err(CommandError::NotListed));
        }

        #[test]
        fn a_source_of_another_zone_is_refused() {
            let other_zone = Location { zone: ZoneId::new(2), path: "/home/a".into() };
            assert_eq!(check(&delete(vec![other_zone])), Err(CommandError::NotListed));
        }

        #[test]
        fn an_operation_without_sources_is_refused() {
            assert_eq!(check(&delete(vec![])), Err(CommandError::NotListed));
            let copy = Operation::Copy { items: vec![], to: at("/home") };
            assert_eq!(check(&copy), Err(CommandError::NotListed));
        }

        #[test]
        fn a_destination_that_is_neither_panel_folder_is_refused() {
            let copy = Operation::Copy { items: vec![at("/home/a")], to: at("/elsewhere") };
            assert_eq!(check(&copy), Err(CommandError::NotListed));
            let relocate = Operation::Move { items: vec![at("/home/a")], to: at("/home/a") };
            assert_eq!(check(&relocate), Err(CommandError::NotListed));
        }

        #[test]
        fn a_parent_that_is_neither_panel_folder_is_refused() {
            let make = Operation::MakeFolder { parent: at("/elsewhere"), name: "x".to_owned() };
            assert_eq!(check(&make), Err(CommandError::NotListed));
        }

        #[test]
        fn a_name_that_is_not_one_plain_name_is_refused() {
            for name in ["", ".", "..", "../x", "a/b", "/x", "x/"] {
                let make = Operation::MakeFolder { parent: at("/home"), name: name.to_owned() };
                assert_eq!(check(&make), Err(CommandError::NotListed), "name {name:?}");
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_selected_entries_are_listed() {
            assert_eq!(check(&delete(vec![at("/home/b")])), Ok(()));
        }

        #[test]
        fn the_cursor_entry_alone_is_listed_when_nothing_is_selected() {
            let mut bare = target();
            bare.selected.clear();
            assert_eq!(check_listed(&delete(vec![at("/home/a")]), &bare, &at("/other")), Ok(()));
        }

        #[test]
        fn a_copy_to_either_panel_folder_is_allowed() {
            for to in ["/home", "/other"] {
                let copy = Operation::Copy { items: vec![at("/home/b")], to: at(to) };
                assert_eq!(check(&copy), Ok(()));
            }
        }

        #[test]
        fn a_folder_is_made_in_either_panel_folder() {
            for parent in ["/home", "/other"] {
                let make = Operation::MakeFolder { parent: at(parent), name: "new folder".to_owned() };
                assert_eq!(check(&make), Ok(()));
            }
        }
    }
}
