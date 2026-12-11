//! The names a new item may take: the check for a typed name and the number "keep both" adds.

use std::collections::BTreeSet;

use crate::entry::{EntryKind, split_extension};
use crate::text::{Text, TextArg};
use crate::texts::{
    FIELD_PROBLEM_DOT_NAME, FIELD_PROBLEM_EMPTY, FIELD_PROBLEM_SLASH, FIELD_PROBLEM_TAKEN, FIELD_PROBLEM_TOO_LONG,
    core_text,
};

/// The longest name a folder entry may have, in bytes of UTF-8.
const NAME_LIMIT: usize = 255;
/// The last number `free_name` tries.
const LAST_NUMBER: u32 = 9999;

/// A name or a mask with its case ignored, as the startup disk does (`str::to_lowercase`, no Unicode normalization);
/// the one rule every comparison of names uses.
pub fn fold_name(name: &str) -> String {
    name.to_lowercase()
}

/// The names already in a folder, compared with case ignored (`fold_name`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NameSet(BTreeSet<String>);

impl NameSet {
    /// A set of the given names.
    pub fn new(names: impl IntoIterator<Item = String>) -> Self {
        Self(names.into_iter().map(|name| fold_name(&name)).collect())
    }

    /// Whether the name is in the set, case ignored.
    pub fn contains(&self, name: &str) -> bool {
        self.0.contains(&fold_name(name))
    }
}

/// Why a name is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    /// Empty or blank.
    Empty,
    /// Holds `/` or NUL.
    Slash,
    /// Is `.` or `..`.
    DotName,
    /// Over 255 bytes of UTF-8.
    TooLong,
    /// Already in the folder.
    Taken,
}

impl NameProblem {
    /// The refusal in the core's words; `Taken` quotes the name.
    pub fn text(self, name: &str) -> Text {
        match self {
            Self::Empty => core_text(FIELD_PROBLEM_EMPTY),
            Self::Slash => core_text(FIELD_PROBLEM_SLASH),
            Self::DotName => core_text(FIELD_PROBLEM_DOT_NAME),
            Self::TooLong => core_text(FIELD_PROBLEM_TOO_LONG),
            Self::Taken => core_text(FIELD_PROBLEM_TAKEN).with("name", TextArg::Text(name.to_owned())),
        }
    }
}

/// In this order: empty or blank, `/` or NUL, `.` or `..`, over 255 bytes of UTF-8, taken.
pub fn check_new_name(name: &str, taken: &NameSet) -> Result<(), NameProblem> {
    if name.trim().is_empty() {
        Err(NameProblem::Empty)
    } else if name.contains(['/', '\0']) {
        Err(NameProblem::Slash)
    } else if name == "." || name == ".." {
        Err(NameProblem::DotName)
    } else if name.len() > NAME_LIMIT {
        Err(NameProblem::TooLong)
    } else if taken.contains(name) {
        Err(NameProblem::Taken)
    } else {
        Ok(())
    }
}

/// `photo.jpg` → `photo (2).jpg`, `photo (2).jpg` → `photo (3).jpg`, `docs` (a folder) → `docs (2)`, `.profile` →
/// `.profile (2)`; the extension by `extension_of(name, kind)`; the first number from 2 (or the name's own + 1) whose
/// name is not taken; `None` past 9999 or when the name would be over 255 bytes.
pub fn free_name(name: &str, kind: EntryKind, taken: &NameSet) -> Option<String> {
    let (stem, extension) = split_extension(name, kind);
    let (base, first) = numbered(stem);
    let candidate = (first..=LAST_NUMBER)
        .map(|number| match extension {
            Some(extension) => format!("{base} ({number}).{extension}"),
            None => format!("{base} ({number})"),
        })
        .find(|candidate| !taken.contains(candidate))?;
    (candidate.len() <= NAME_LIMIT).then_some(candidate)
}

/// A stem's base and the first number to try: after its own trailing ` (N)`, or 2.
fn numbered(stem: &str) -> (&str, u32) {
    if let Some((base, digits)) = stem.strip_suffix(')').and_then(|rest| rest.rsplit_once(" ("))
        && !base.is_empty()
        && !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && let Ok(own) = digits.parse::<u32>()
    {
        return (base, own.saturating_add(1).max(2));
    }
    (stem, 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(names: &[&str]) -> NameSet {
        NameSet::new(names.iter().map(|name| (*name).to_owned()))
    }

    mod negative {
        use super::*;

        #[test]
        fn an_empty_name_is_refused() {
            assert_eq!(check_new_name("", &NameSet::default()), Err(NameProblem::Empty));
        }

        #[test]
        fn a_blank_name_is_refused() {
            assert_eq!(check_new_name("   ", &NameSet::default()), Err(NameProblem::Empty));
        }

        #[test]
        fn a_slash_is_refused() {
            assert_eq!(check_new_name("a/b", &NameSet::default()), Err(NameProblem::Slash));
        }

        #[test]
        fn a_nul_is_refused() {
            assert_eq!(check_new_name("a\0b", &NameSet::default()), Err(NameProblem::Slash));
        }

        #[test]
        fn dot_and_dot_dot_are_refused() {
            assert_eq!(check_new_name(".", &NameSet::default()), Err(NameProblem::DotName));
            assert_eq!(check_new_name("..", &NameSet::default()), Err(NameProblem::DotName));
        }

        #[test]
        fn a_name_over_255_bytes_is_refused() {
            assert_eq!(check_new_name(&"é".repeat(128), &NameSet::default()), Err(NameProblem::TooLong));
            let longest = format!("{}a", "é".repeat(127));
            assert_eq!(longest.len(), 255);
            assert_eq!(check_new_name(&longest, &NameSet::default()), Ok(()));
        }

        #[test]
        fn a_taken_name_is_refused_case_ignored() {
            assert_eq!(check_new_name("photos", &taken(&["Photos"])), Err(NameProblem::Taken));
            assert_eq!(NameProblem::Taken.text("photos").args().get("name"), Some(&TextArg::Text("photos".to_owned())));
        }

        #[test]
        fn free_name_gives_up_past_9999() {
            assert_eq!(free_name("photo (9999).jpg", EntryKind::File, &NameSet::default()), None);
            let all: Vec<String> = (2..=9999).map(|number| format!("photo ({number}).jpg")).collect();
            assert_eq!(free_name("photo.jpg", EntryKind::File, &NameSet::new(all)), None);
        }

        #[test]
        fn free_name_gives_up_when_the_name_would_be_too_long() {
            let name = "a".repeat(255);
            assert_eq!(free_name(&name, EntryKind::Folder, &NameSet::default()), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_free_name_is_accepted() {
            assert_eq!(check_new_name("notes.txt", &taken(&["other"])), Ok(()));
        }

        #[test]
        fn the_folders_own_name_is_not_taken() {
            assert_eq!(check_new_name("docs", &taken(&["a", "b"])), Ok(()));
            assert_eq!(check_new_name("docs", &taken(&["docs"])), Err(NameProblem::Taken));
        }

        #[test]
        fn free_name_numbers_a_file_before_its_extension() {
            let name = free_name("photo.jpg", EntryKind::File, &taken(&["photo.jpg"]));
            assert_eq!(name.as_deref(), Some("photo (2).jpg"));
        }

        #[test]
        fn free_name_keeps_a_plain_trailing_number_as_part_of_the_name() {
            let none = NameSet::default();
            assert_eq!(free_name("photo 2.jpg", EntryKind::File, &none).as_deref(), Some("photo 2 (2).jpg"));
            assert_eq!(free_name("photo ().jpg", EntryKind::File, &none).as_deref(), Some("photo () (2).jpg"));
            assert_eq!(free_name("(3)", EntryKind::Folder, &none).as_deref(), Some("(3) (2)"));
        }

        #[test]
        fn free_name_continues_a_number() {
            let none = NameSet::default();
            assert_eq!(free_name("photo (2).jpg", EntryKind::File, &none).as_deref(), Some("photo (3).jpg"));
            let some = taken(&["photo (3).jpg"]);
            assert_eq!(free_name("photo (2).jpg", EntryKind::File, &some).as_deref(), Some("photo (4).jpg"));
        }

        #[test]
        fn free_name_numbers_a_folder_and_a_dot_file() {
            let none = NameSet::default();
            assert_eq!(free_name("docs", EntryKind::Folder, &none).as_deref(), Some("docs (2)"));
            assert_eq!(free_name("my.photos", EntryKind::Folder, &none).as_deref(), Some("my.photos (2)"));
            assert_eq!(free_name(".profile", EntryKind::File, &none).as_deref(), Some(".profile (2)"));
        }
    }
}
