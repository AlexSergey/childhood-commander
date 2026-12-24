//! The names a new item may take: the check for a typed name and the number "keep both" adds.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use icu_normalizer::ComposingNormalizerBorrowed;
use icu_normalizer::properties::CanonicalCombiningClassMapBorrowed;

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

/// A name with its case ignored, as the startup disk does (`str::to_lowercase`, no Unicode normalization); the one rule
/// by which two names are one.
pub fn fold_name(name: &str) -> String {
    name.to_lowercase()
}

/// `name` with each letter and its marks as one character where there is one (NFC); a name is stored in either form. A
/// link's fragment and a heading's anchor are compared in this form too.
pub fn composed(name: &str) -> Cow<'_, str> {
    ComposingNormalizerBorrowed::new_nfc().normalize(name)
}

/// The marks of living scripts and of emoji that are neither letters to `char::is_alphabetic` nor of a combining class.
const MARKS: [RangeInclusive<char>; 22] = [
    '\u{34f}'..='\u{34f}',
    '\u{488}'..='\u{489}',
    '\u{afd}'..='\u{aff}',
    '\u{b55}'..='\u{b55}',
    '\u{e47}'..='\u{e47}',
    '\u{e4c}'..='\u{e4c}',
    '\u{e4e}'..='\u{e4e}',
    '\u{ecc}'..='\u{ecc}',
    '\u{ece}'..='\u{ece}',
    '\u{f3e}'..='\u{f3f}',
    '\u{17b4}'..='\u{17b5}',
    '\u{17c9}'..='\u{17d1}',
    '\u{17d3}'..='\u{17d3}',
    '\u{180b}'..='\u{180d}',
    '\u{180f}'..='\u{180f}',
    '\u{1abe}'..='\u{1abe}',
    '\u{1ce1}'..='\u{1cf7}',
    '\u{20dd}'..='\u{20e0}',
    '\u{20e2}'..='\u{20e4}',
    '\u{a670}'..='\u{a672}',
    '\u{abec}'..='\u{abec}',
    '\u{fe00}'..='\u{fe0f}',
];

/// Whether `each` is a mark written on or about the letter before it, which `char::is_alphanumeric` leaves out.
pub fn is_mark(each: char) -> bool {
    CanonicalCombiningClassMapBorrowed::new().get_u8(each) != 0 || MARKS.iter().any(|marks| marks.contains(&each))
}

/// What a text typed to find a name, and that name, are compared by: `composed`, then `fold_name`, so `й` is found
/// whether it is stored as one character or as `и` and its mark. For finding alone: whether a name is taken is
/// `fold_name`'s to say.
pub fn search_key(name: &str) -> String {
    fold_name(&composed(name))
}

/// The names already in a folder, compared with case ignored (`fold_name`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NameSet(BTreeSet<String>);

impl NameSet {
    /// A set of the given names.
    pub fn new(names: impl IntoIterator<Item = String>) -> Self {
        Self(names.into_iter().map(|name| fold_name(&name)).collect())
    }

    /// Puts one more name into the set; `false` when it was there.
    pub fn insert(&mut self, name: &str) -> bool {
        self.0.insert(fold_name(name))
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
    let numbering = Numbering::of(name, kind);
    let candidate =
        (numbering.first..=LAST_NUMBER).map(|number| numbering.name(number)).find(|name| !taken.contains(name))?;
    (candidate.len() <= NAME_LIMIT).then_some(candidate)
}

/// The names of one folder while many of its items are numbered: each gets `free_name`'s answer and takes it. A number
/// found taken is never tried again, so a folder of thousands of equal names costs no more than its size.
#[derive(Clone, Debug, Default)]
pub struct FreeNames {
    taken: NameSet,
    /// For each name numbered, the runs of numbers known to be taken: the first of a run and its last.
    runs: BTreeMap<String, BTreeMap<u32, u32>>,
}

impl FreeNames {
    /// Around the names already there.
    pub fn new(taken: NameSet) -> Self {
        Self { taken, runs: BTreeMap::new() }
    }

    /// Takes `name` as it is; `false` when it was taken, case ignored.
    pub fn insert(&mut self, name: &str) -> bool {
        self.taken.insert(name)
    }

    /// `free_name`'s answer for `name`, taken from now on.
    pub fn take(&mut self, name: &str, kind: EntryKind) -> Option<String> {
        let numbering = Numbering::of(name, kind);
        let first = numbering.first;
        // The names that differ only in their number share their runs.
        let runs = self.runs.entry(fold_name(&numbering.name(0))).or_default();
        let before = runs.range(..=first).next_back().filter(|(_, last)| **last >= first).map(|(start, _)| *start);
        let mut number = first;
        let mut found = None;
        while number <= LAST_NUMBER {
            if let Some((_, last)) = runs.range(..=number).next_back().filter(|(_, last)| **last >= number) {
                number = last + 1;
                continue;
            }
            let candidate = numbering.name(number);
            if !self.taken.contains(&candidate) {
                found = Some(candidate).filter(|candidate| candidate.len() <= NAME_LIMIT);
                break;
            }
            number += 1;
        }
        if let Some(name) = &found {
            self.taken.insert(name);
            number += 1;
        }
        if number > first {
            while let Some(start) = runs.range(first..number).next().map(|(start, _)| *start) {
                runs.remove(&start);
            }
            runs.insert(before.unwrap_or(first), number - 1);
        }
        found
    }
}

/// How the numbered names of one name are made.
struct Numbering<'a> {
    base: &'a str,
    extension: Option<&'a str>,
    /// The first number to try.
    first: u32,
}

impl<'a> Numbering<'a> {
    fn of(name: &'a str, kind: EntryKind) -> Self {
        let (stem, extension) = split_extension(name, kind);
        let (base, first) = numbered(stem);
        Self { base, extension, first }
    }

    fn name(&self, number: u32) -> String {
        let base = self.base;
        match self.extension {
            Some(extension) => format!("{base} ({number}).{extension}"),
            None => format!("{base} ({number})"),
        }
    }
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
        use proptest::prelude::*;

        use super::*;

        #[test]
        fn a_mark_is_told_from_a_letter_and_a_sign() {
            for mark in ['\u{301}', '\u{94d}', '\u{e47}', '\u{e4c}', '\u{fe0f}'] {
                assert!(is_mark(mark) && !mark.is_alphanumeric(), "{mark:?}");
            }
            for other in ['a', '\u{e9}', '1', '-', ' ', '!', '\u{200d}', '\u{202e}'] {
                assert!(!is_mark(other), "{other:?}");
            }
        }

        #[test]
        fn a_free_name_is_accepted() {
            assert_eq!(check_new_name("notes.txt", &taken(&["other"])), Ok(()));
        }

        #[test]
        fn a_name_taken_as_it_is_is_taken_case_ignored() {
            let mut names = FreeNames::new(taken(&["a"]));

            assert!(names.insert("Photos"));
            assert!(!names.insert("photos") && !names.insert("A"));
            assert_eq!(names.take("PHOTOS", EntryKind::Folder).as_deref(), Some("PHOTOS (2)"));
        }

        proptest! {
            #[test]
            fn many_names_get_the_numbers_free_name_gives_one_by_one(
                there in prop::collection::btree_set((0..2_usize, 0..12_u32), 0..20),
                asked in prop::collection::vec((0..2_usize, prop_oneof![0..12_u32, 9_990..10_002_u32]), 0..40),
            ) {
                let name = |(base, number): (usize, u32)| format!("{} ({number}).txt", ["a", "A"][base]);
                let mut plain = NameSet::new(there.into_iter().map(name));
                let mut names = FreeNames::new(plain.clone());

                for asked in asked.into_iter().map(name) {
                    let free = free_name(&asked, EntryKind::File, &plain);
                    if let Some(free) = &free {
                        plain.insert(free);
                    }
                    prop_assert_eq!(names.take(&asked, EntryKind::File), free);
                }
            }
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
