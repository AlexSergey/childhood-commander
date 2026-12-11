//! The deletion-safety check: a requested operation reaches the `Operations` port only on what the core listed. One
//! pure function the engine and the module harness both call.

use std::ffi::OsStr;
use std::path::{Component, Path};

use crate::destination::Destination;
use crate::error::CommandError;
use crate::location::Location;
use crate::operation::Operation;
use crate::target::Target;

/// Refuses with `NotListed` an operation that names anything the panel does not list now: every source must be the
/// location of a selected entry of `target`, or, when nothing is selected, the cursor's entry alone; the one item of a
/// destination `As` (a rename, a copy under a new name) must be the cursor's entry, whatever is selected; a destination
/// or a parent must be the target's folder or `other_folder`, the other panel's folder; a new item's name, or the new
/// name of a destination `As`, must be one plain name (and an `As` takes exactly one item); the items of a move to a
/// new folder must all be in its parent; an operation with no source is refused.
pub fn check_listed(operation: &Operation, target: &Target, other_folder: &Location) -> Result<(), CommandError> {
    let at_cursor = |item: &Location| target.cursor.as_ref().is_some_and(|entry| entry.location == *item);
    let acted_on = target.acted_on();
    let listed = |item: &Location| acted_on.iter().any(|entry| entry.location == *item);
    let shown = |folder: &Location| *folder == target.folder || folder == other_folder;
    let allowed = match operation {
        Operation::MakeFolder { parent, name } | Operation::MakeFile { parent, name } => {
            shown(parent) && is_plain_name(OsStr::new(name))
        }
        Operation::Copy { items, to, .. } | Operation::Move { items, to, .. } => {
            let (name_fits, sources) = match to {
                Destination::Into(_) => (true, items.iter().all(listed)),
                Destination::As { name, .. } => (items.len() == 1 && is_plain_name(name), items.iter().all(at_cursor)),
            };
            !items.is_empty() && sources && shown(to.folder()) && name_fits
        }
        Operation::Delete { items, .. } => !items.is_empty() && items.iter().all(listed),
        Operation::WriteText { parent, name, .. } => shown(parent) && is_plain_name(OsStr::new(name)),
        Operation::MoveToNewFolder { items, parent, name } => {
            !items.is_empty()
                && items.iter().all(listed)
                && items
                    .iter()
                    .all(|item| item.zone == parent.zone && item.path.parent() == Some(parent.path.as_path()))
                && shown(parent)
                && is_plain_name(OsStr::new(name))
        }
    };
    if allowed { Ok(()) } else { Err(CommandError::NotListed) }
}

/// Whether `name` is exactly one normal path component: no separator, no `.` or `..`, not empty.
fn is_plain_name(name: &OsStr) -> bool {
    let mut parts = Path::new(name).components();
    matches!((parts.next(), parts.next()), (Some(Component::Normal(part)), None) if part == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::EntryKind;
    use crate::ids::{EntryId, PanelId, ZoneId};
    use crate::operation::{CopyOptions, DeleteMode};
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
            other_folder: at("/other"),
            cursor: Some(entry(1, "/home/a")),
            selected: vec![entry(2, "/home/b")],
        }
    }

    fn check(operation: &Operation) -> Result<(), CommandError> {
        check_listed(operation, &target(), &at("/other"))
    }

    fn into(to: &str) -> Destination {
        Destination::Into(at(to))
    }

    fn as_name(folder: &str, name: &str) -> Destination {
        Destination::As { folder: at(folder), name: name.into() }
    }

    fn copy(items: Vec<Location>, to: Destination) -> Operation {
        Operation::Copy { items, to, options: CopyOptions::default() }
    }

    fn delete(items: Vec<Location>) -> Operation {
        Operation::Delete { items, mode: DeleteMode::Trash }
    }

    fn write_text(parent: &str, name: &str) -> Operation {
        Operation::WriteText { parent: at(parent), name: name.to_owned(), lines: vec!["a".to_owned()] }
    }

    fn move_to_new_folder(items: Vec<Location>, parent: &str, name: &str) -> Operation {
        Operation::MoveToNewFolder { items, parent: at(parent), name: name.to_owned() }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_move_to_a_new_folder_without_items_is_refused() {
            assert_eq!(check(&move_to_new_folder(Vec::new(), "/home", "batch")), Err(CommandError::NotListed));
        }

        #[test]
        fn a_move_to_a_new_folder_of_an_item_outside_its_parent_is_refused() {
            let elsewhere = move_to_new_folder(vec![at("/home/b")], "/other", "batch");
            assert_eq!(check(&elsewhere), Err(CommandError::NotListed));
            let other_zone = Operation::MoveToNewFolder {
                items: vec![at("/home/b")],
                parent: Location { zone: ZoneId::new(2), path: "/home".into() },
                name: "batch".to_owned(),
            };
            let mut shown_there = target();
            shown_there.folder = Location { zone: ZoneId::new(2), path: "/home".into() };
            assert_eq!(check_listed(&other_zone, &shown_there, &at("/other")), Err(CommandError::NotListed));
        }

        #[test]
        fn a_move_to_a_new_folder_of_an_unlisted_item_is_refused() {
            let ghost = move_to_new_folder(vec![at("/home/b"), at("/home/ghost")], "/home", "batch");
            assert_eq!(check(&ghost), Err(CommandError::NotListed));
        }

        #[test]
        fn a_move_to_a_new_folder_named_with_a_separator_is_refused() {
            for name in ["a/b", "..", ""] {
                let named = move_to_new_folder(vec![at("/home/b")], "/home", name);
                assert_eq!(check(&named), Err(CommandError::NotListed), "{name:?}");
            }
        }

        #[test]
        fn write_text_into_a_folder_not_shown_is_refused() {
            assert_eq!(check(&write_text("/elsewhere", "selection.txt")), Err(CommandError::NotListed));
        }

        #[test]
        fn write_text_with_a_name_that_is_not_plain_is_refused() {
            for name in ["a/b", "..", ""] {
                assert_eq!(check(&write_text("/home", name)), Err(CommandError::NotListed), "{name:?}");
            }
        }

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
            let copy = copy(vec![], into("/home"));
            assert_eq!(check(&copy), Err(CommandError::NotListed));
        }

        #[test]
        fn a_destination_that_is_neither_panel_folder_is_refused() {
            let copy = copy(vec![at("/home/a")], into("/elsewhere"));
            assert_eq!(check(&copy), Err(CommandError::NotListed));
            let relocate =
                Operation::Move { items: vec![at("/home/a")], to: into("/home/a"), options: CopyOptions::default() };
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

        #[test]
        fn make_file_with_a_slash_is_refused() {
            let make = Operation::MakeFile { parent: at("/home"), name: "a/b".to_owned() };
            assert_eq!(check(&make), Err(CommandError::NotListed));
        }

        #[test]
        fn make_folder_named_dot_is_refused() {
            for name in [".", "..", "a/b"] {
                let make = Operation::MakeFolder { parent: at("/home"), name: name.to_owned() };
                assert_eq!(check(&make), Err(CommandError::NotListed), "name {name:?}");
            }
        }

        #[test]
        fn an_empty_new_item_name_is_refused() {
            let folder = Operation::MakeFolder { parent: at("/home"), name: String::new() };
            let file = Operation::MakeFile { parent: at("/home"), name: String::new() };
            assert_eq!(check(&folder), Err(CommandError::NotListed));
            assert_eq!(check(&file), Err(CommandError::NotListed));
        }

        #[test]
        fn an_as_on_a_selected_entry_that_is_not_the_cursor_is_refused() {
            assert_eq!(check(&copy(vec![at("/home/b")], as_name("/home", "n"))), Err(CommandError::NotListed));
        }

        #[test]
        fn an_as_with_two_items_is_refused() {
            let two = vec![at("/home/b"), at("/home/b")];
            assert_eq!(check(&copy(two, as_name("/home", "n"))), Err(CommandError::NotListed));
        }

        #[test]
        fn an_as_with_an_empty_name_is_refused() {
            assert_eq!(check(&copy(vec![at("/home/a")], as_name("/home", ""))), Err(CommandError::NotListed));
        }

        #[test]
        fn an_as_into_an_unshown_folder_is_refused() {
            assert_eq!(check(&copy(vec![at("/home/a")], as_name("/elsewhere", "n"))), Err(CommandError::NotListed));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_move_to_a_new_folder_of_the_selection_in_the_shown_folder_is_accepted() {
            let mut two = target();
            two.selected.push(entry(3, "/home/c"));
            let operation = move_to_new_folder(vec![at("/home/b"), at("/home/c")], "/home", "batch");
            assert_eq!(check_listed(&operation, &two, &at("/other")), Ok(()));
        }

        #[test]
        fn write_text_into_the_shown_folder_is_accepted() {
            let mut bare = target();
            bare.selected.clear();
            bare.cursor = None;
            assert_eq!(check_listed(&write_text("/home", "selection.txt"), &bare, &at("/other")), Ok(()));
            assert_eq!(check_listed(&write_text("/other", "selection.txt"), &bare, &at("/other")), Ok(()));
        }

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
                let copy = copy(vec![at("/home/b")], into(to));
                assert_eq!(check(&copy), Ok(()));
            }
        }

        #[test]
        fn a_new_item_with_a_plain_name_is_allowed() {
            let folder = Operation::MakeFolder { parent: at("/home"), name: "New folder".to_owned() };
            let file = Operation::MakeFile { parent: at("/home"), name: "New file".to_owned() };
            assert_eq!(check(&folder), Ok(()));
            assert_eq!(check(&file), Ok(()));
        }

        #[test]
        fn an_as_with_a_non_utf8_name_is_plain() {
            use std::os::unix::ffi::OsStrExt;
            let name = OsStr::from_bytes(b"bad\xff").to_owned();
            let to = Destination::As { folder: at("/home"), name };
            assert_eq!(check(&copy(vec![at("/home/a")], to)), Ok(()));
        }

        #[test]
        fn an_as_takes_the_cursor_entry_while_another_is_selected() {
            assert_eq!(check(&copy(vec![at("/home/a")], as_name("/home", "n"))), Ok(()));
            let rename = Operation::Move {
                items: vec![at("/home/a")],
                to: as_name("/home", "n"),
                options: CopyOptions::default(),
            };
            assert_eq!(check(&rename), Ok(()));
        }

        #[test]
        fn a_copy_into_the_other_folder_is_allowed() {
            assert_eq!(check(&copy(vec![at("/home/b")], into("/other"))), Ok(()));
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
