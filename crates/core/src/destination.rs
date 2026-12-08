//! Where a copy or a move puts its items: into a folder, or as one item under a new name.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::location::Location;
use crate::text::Text;
use crate::texts::{
    FIELD_PROBLEM_DESTINATION_EMPTY, FIELD_PROBLEM_DESTINATION_MISSING, FIELD_PROBLEM_DESTINATION_NOT_A_FOLDER,
    core_text,
};

/// The destination of a copy or a move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// Each item keeps its name inside the folder.
    Into(Location),
    /// One item under a new name inside the folder.
    As {
        /// The folder the item lands in.
        folder: Location,
        /// The new name.
        name: OsString,
    },
}

impl Destination {
    /// The folder the items land in.
    pub fn folder(&self) -> &Location {
        match self {
            Self::Into(folder) | Self::As { folder, .. } => folder,
        }
    }

    /// `Into`: `folder.join(item.file_name()?)`; `As`: `folder.join(name)` (whatever the item).
    pub fn target_of(&self, item: &Path) -> Option<PathBuf> {
        match self {
            Self::Into(folder) => item.file_name().map(|name| folder.path.join(name)),
            Self::As { folder, name } => Some(folder.path.join(name)),
        }
    }

    /// `As` whose folder is the parent of `item` (same zone).
    pub fn is_rename_of(&self, item: &Location) -> bool {
        match self {
            Self::Into(_) => false,
            Self::As { folder, .. } => folder.zone == item.zone && item.path.parent() == Some(folder.path.as_path()),
        }
    }
}

/// What the user answered in the destination field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DestinationAnswer {
    /// The value shown, unchanged: the proposed destination is kept exactly.
    Proposed,
    /// Another path: absolute as typed, or joined to the source folder; checked on disk by the executor.
    Path(PathBuf),
}

/// Why a destination is refused, said under its field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DestinationProblem {
    /// Empty or blank.
    Empty,
    /// The path is not a folder (found on disk).
    NotAFolder,
    /// There is nothing at the path (found on disk).
    Missing,
}

impl DestinationProblem {
    /// The text to show: `core.field.problem.destination.<kebab>`.
    pub fn text(self) -> Text {
        core_text(match self {
            Self::Empty => FIELD_PROBLEM_DESTINATION_EMPTY,
            Self::NotAFolder => FIELD_PROBLEM_DESTINATION_NOT_A_FOLDER,
            Self::Missing => FIELD_PROBLEM_DESTINATION_MISSING,
        })
    }
}

/// The answered destination, parsed without IO: `value` trimmed; empty → `Empty`; equal to `shown` → `Proposed`;
/// absolute → that path; relative → joined to `source_folder`, `..` kept as typed for the reach to judge.
pub fn destination_answer(
    value: &str,
    shown: &str,
    source_folder: &Path,
) -> Result<DestinationAnswer, DestinationProblem> {
    let value = value.trim();
    if value.is_empty() {
        return Err(DestinationProblem::Empty);
    }
    if value == shown {
        return Ok(DestinationAnswer::Proposed);
    }
    let typed = Path::new(value);
    if typed.is_absolute() {
        Ok(DestinationAnswer::Path(typed.to_path_buf()))
    } else {
        Ok(DestinationAnswer::Path(source_folder.join(typed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ZoneId;
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    fn at(path: &str) -> Location {
        Location { zone: ZoneId::new(1), path: PathBuf::from(path) }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_empty_destination_is_refused() {
            for typed in ["", "   "] {
                assert_eq!(destination_answer(typed, "/to", Path::new("/source")), Err(DestinationProblem::Empty));
            }
            assert_eq!(DestinationProblem::Empty.text().key().as_str(), "core.field.problem.destination.empty");
        }

        #[test]
        fn a_relative_path_climbing_out_is_kept_as_typed_for_the_reach() {
            let answer = destination_answer("../x", "/to", Path::new("/source"));
            let Ok(DestinationAnswer::Path(path)) = answer else { unreachable!("{answer:?}") };
            assert_eq!(path.as_os_str(), "/source/../x");
        }

        #[test]
        fn an_item_without_a_name_has_no_target_into_a_folder() {
            assert_eq!(Destination::Into(at("/to")).target_of(Path::new("/")), None);
        }

        #[test]
        fn as_in_another_folder_is_not_a_rename() {
            let to = Destination::As { folder: at("/other"), name: "x".into() };
            assert!(!to.is_rename_of(&at("/home/a")));
        }

        #[test]
        fn as_in_another_zone_is_not_a_rename() {
            let to =
                Destination::As { folder: Location { zone: ZoneId::new(2), path: "/home".into() }, name: "x".into() };
            assert!(!to.is_rename_of(&at("/home/a")));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_unchanged_value_is_the_proposed_destination() {
            for typed in ["/to", "  /to\t"] {
                assert_eq!(destination_answer(typed, "/to", Path::new("/source")), Ok(DestinationAnswer::Proposed));
            }
        }

        #[test]
        fn a_relative_path_joins_the_source_folder() {
            let answer = destination_answer(" sub/inner ", "/to", Path::new("/source"));
            assert_eq!(answer, Ok(DestinationAnswer::Path(PathBuf::from("/source/sub/inner"))));
        }

        #[test]
        fn an_absolute_path_is_taken_as_typed() {
            let answer = destination_answer("/elsewhere/../b", "/to", Path::new("/source"));
            let Ok(DestinationAnswer::Path(path)) = answer else { unreachable!("{answer:?}") };
            assert_eq!(path.as_os_str(), "/elsewhere/../b");
            let keys = [DestinationProblem::NotAFolder, DestinationProblem::Missing].map(DestinationProblem::text);
            let keys = keys.iter().map(|text| text.key().as_str()).collect::<Vec<_>>();
            assert_eq!(keys, ["core.field.problem.destination.not-a-folder", "core.field.problem.destination.missing"]);
        }

        #[test]
        fn into_keeps_the_exact_file_name() {
            let name = OsStr::from_bytes(b"bad\xff.txt");
            let item = Path::new("/home").join(name);
            let target = Destination::Into(at("/to")).target_of(&item).unwrap();
            assert_eq!(target.file_name().unwrap().as_bytes(), b"bad\xff.txt");
            assert_eq!(target.parent(), Some(Path::new("/to")));
        }

        #[test]
        fn as_targets_its_own_name() {
            let to = Destination::As { folder: at("/to"), name: "new".into() };
            assert_eq!(to.target_of(Path::new("/home/a")), Some(PathBuf::from("/to/new")));
            assert_eq!(to.folder(), &at("/to"));
        }

        #[test]
        fn as_in_the_items_folder_is_a_rename() {
            let to = Destination::As { folder: at("/home"), name: "new".into() };
            assert!(to.is_rename_of(&at("/home/a")));
        }
    }
}
