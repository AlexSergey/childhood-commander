//! The names of a phone: what a panel lists for them, when two are one, and which ones a phone takes.

use std::collections::{BTreeMap, HashSet};
use std::ops::RangeInclusive;

use commander_core::{CaseRule, CharacterRule, DestinationLimits, EntryKind, FreeNames, NameSet, NameUnits};

use crate::datasets::Handle;
use crate::host::HostRules;

/// The longest name of a phone, in bytes of UTF-8. A UTF-16 unit takes a byte or more, so it also fits the protocol's
/// string.
const NAME_MAX: u32 = 254;

/// The characters of Unicode's property `Default_Ignorable_Code_Point`, version 17.0: the soft hyphen, the joiners, the
/// variation selectors and others that are not seen, the reserved ones included. The case folding of Linux's disks
/// ignores them.
const IGNORABLE: [RangeInclusive<char>; 17] = [
    '\u{AD}'..='\u{AD}',
    '\u{34F}'..='\u{34F}',
    '\u{61C}'..='\u{61C}',
    '\u{115F}'..='\u{1160}',
    '\u{17B4}'..='\u{17B5}',
    '\u{180B}'..='\u{180F}',
    '\u{200B}'..='\u{200F}',
    '\u{202A}'..='\u{202E}',
    '\u{2060}'..='\u{206F}',
    '\u{3164}'..='\u{3164}',
    '\u{FE00}'..='\u{FE0F}',
    '\u{FEFF}'..='\u{FEFF}',
    '\u{FFA0}'..='\u{FFA0}',
    '\u{FFF0}'..='\u{FFF8}',
    '\u{1BCA0}'..='\u{1BCA3}',
    '\u{1D173}'..='\u{1D17A}',
    '\u{E0000}'..='\u{E0FFF}',
];

/// What a panel lists for a name: itself, or `Object <handle>` (decimal) for one that is empty, `.`, `..` or holds `/`
/// or NUL: a phone never names a path on the Mac.
pub(crate) fn shown_name(raw: &str, handle: Handle) -> String {
    if is_plain(raw) { raw.to_owned() } else { object_name(handle) }
}

/// Whether the phone's own name can be listed as it is.
pub(crate) fn is_plain(raw: &str) -> bool {
    !matches!(raw, "" | "." | "..") && !raw.contains(['/', '\0'])
}

fn object_name(handle: Handle) -> String {
    format!("Object {}", handle.get())
}

/// The shown names of one folder, in the order given: of objects with exactly one shown name the lowest handle keeps it,
/// the others, by handle, get `free_name`'s number against every name of the folder; past 9999 `Object <handle>`. An
/// object in `given` keeps the name it was listed under before, whatever came or went; a newcomer is numbered around it.
///
/// No two of the names are the same, whatever the phone says.
pub(crate) fn distinct_names(objects: &[(Handle, &str, EntryKind)], given: &BTreeMap<Handle, String>) -> Vec<String> {
    let mut names: Vec<String> = objects.iter().map(|(handle, raw, _)| shown_name(raw, *handle)).collect();
    let mut taken = FreeNames::new(NameSet::new(names.iter().chain(given.values()).cloned()));
    let mut used = HashSet::new();
    let mut by_handle: Vec<usize> = (0..objects.len()).collect();
    by_handle.sort_by_key(|place| objects[*place].0);

    let mut newcomers = Vec::new();
    for place in by_handle {
        match given.get(&objects[place].0) {
            Some(name) if used.insert(name.clone()) => names[place].clone_from(name),
            _ => newcomers.push(place),
        }
    }

    for place in newcomers {
        if used.insert(names[place].clone()) {
            continue;
        }
        let (handle, _, kind) = objects[place];
        let name = taken.take(&names[place], kind).unwrap_or_else(|| free_object_name(handle, &mut taken));
        used.insert(name.clone());
        names[place] = name;
    }
    names
}

/// `Object <handle>`, numbered without an end when a file of the folder is called so.
fn free_object_name(handle: Handle, taken: &mut FreeNames) -> String {
    let plain = object_name(handle);
    let mut name = plain.clone();
    let mut number = 2_u64;
    while !taken.insert(&name) {
        name = format!("{plain} ({number})");
        number += 1;
    }
    name
}

/// Whether two names are one on a phone (`folded`). A pair wrongly held for one costs a question or a refusal; a pair
/// missed costs a file, which the phone replaces in silence.
pub(crate) fn same_name(one: &str, other: &str, host: &HostRules) -> bool {
    folded(one, host) == folded(other, host)
}

/// `name` as a phone compares it: without the characters that are not seen, then composed, lower, composed, upper,
/// lower, composed. The first lower case makes the capital `ẞ` an `ß`, which the upper case makes `SS`; a capital with
/// two accents has no character of its own, so its letters are composed again after each change of case.
pub(crate) fn folded(name: &str, host: &HostRules) -> String {
    // Dropped first: between a letter and its accent such a character keeps them from being composed.
    let seen: String = name.chars().filter(|character| !is_ignorable(*character)).collect();
    let lower = (host.composed)(&(host.composed)(&seen).to_lowercase());
    (host.composed)(&lower.to_uppercase().to_lowercase())
}

/// Whether nobody sees it; the marks that turn a text around are among them.
pub(crate) fn is_ignorable(character: char) -> bool {
    IGNORABLE.iter().any(|range| range.contains(&character))
}

/// 254 bytes of UTF-8, case ignored, the Windows characters refused, no size limit.
pub(crate) fn phone_limits() -> DestinationLimits {
    DestinationLimits {
        name_max: NAME_MAX,
        name_units: NameUnits::Utf8Bytes,
        case: CaseRule::Insensitive,
        characters: CharacterRule::Windows,
        max_file_size: None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use commander_core::EntryKind;

    use super::distinct_names;
    use crate::datasets::Handle;

    fn handle(raw: u32) -> Handle {
        Handle::new(raw).unwrap()
    }

    /// The names of files in a folder where `given` were listed before.
    fn listed(files: &[(u32, &str)], given: &[(u32, &str)]) -> Vec<String> {
        let objects: Vec<_> = files.iter().map(|(raw, name)| (handle(*raw), *name, EntryKind::File)).collect();
        let given: BTreeMap<_, _> = given.iter().map(|(raw, name)| (handle(*raw), (*name).to_owned())).collect();
        distinct_names(&objects, &given)
    }

    mod negative {
        use commander_core::{ByteSize, CaseRule, LimitProblem};

        use super::{handle, listed};
        use crate::host::testing::rules;
        use crate::names::{phone_limits, same_name, shown_name};

        #[test]
        fn a_name_that_is_no_name_is_shown_as_its_object() {
            for raw in ["", ".", "..", "a/b", "/", "../a", "a\0b", "\0"] {
                assert_eq!(shown_name(raw, handle(0x1F)), "Object 31", "{raw:?}");
            }
        }

        #[test]
        fn another_case_is_the_same_name() {
            assert!(same_name("Photo.JPG", "photo.jpg", &rules()));
            assert!(same_name("ПРИВЕТ", "привет", &rules()));
            assert!(same_name("ΟΔΟΣ", "οδοσ", &rules()));
        }

        #[test]
        fn another_accent_form_is_the_same_name() {
            assert!(same_name("ole\u{301}", "ol\u{E9}", &rules()));
            assert!(same_name("ole\u{301}", "OL\u{C9}", &rules()));
        }

        #[test]
        fn a_sharp_s_is_the_same_name_as_ss() {
            assert!(same_name("Straße", "STRASSE", &rules()));
            assert!(same_name("Straße", "strasse", &rules()));
            for other in ["Straße", "STRASSE", "strasse"] {
                assert!(same_name("STRA\u{1E9E}E", other, &rules()), "{other}");
            }
        }

        #[test]
        fn a_letter_with_two_accents_is_the_same_name_as_its_capital() {
            let upper = "Μα\u{390}ου".to_uppercase();

            assert!(same_name("Μα\u{390}ου", &upper, &rules()));
            assert!(same_name("Μα\u{390}ου", &(rules().composed)(&upper), &rules()));
        }

        #[test]
        fn a_character_that_is_not_seen_makes_no_other_name() {
            for (one, other) in [
                ("\u{2764}\u{FE0F}.jpg", "\u{2764}.jpg"),
                ("a\u{200D}b", "ab"),
                ("a\u{200C}b", "A\u{AD}B"),
                ("\u{FEFF}notes.txt", "notes.txt"),
                ("a\u{E0FFF}", "a"),
                // Between a letter and its accent it would keep the two apart.
                ("ol\u{65}\u{200D}\u{301}", "ol\u{E9}"),
            ] {
                assert!(same_name(one, other, &rules()), "{one:?}, {other:?}");
            }
        }

        #[test]
        fn every_character_is_the_same_name_as_its_other_cases() {
            let host = rules();
            for character in ('\0'..=char::MAX).map(String::from) {
                for other in [character.to_uppercase(), character.to_lowercase(), character.clone()] {
                    for form in [(host.composed)(&other), other] {
                        // Most characters have no other case: nothing to compare.
                        let same = form == character || same_name(&character, &form, &host);
                        assert!(same, "{character:?}, {form:?}");
                    }
                }
            }
        }

        #[test]
        fn a_windows_character_is_refused() {
            for character in ['\\', ':', '*', '?', '"', '<', '>', '|', '/', '\0'] {
                assert_eq!(
                    phone_limits().check_name(&format!("a{character}b")),
                    Err(LimitProblem::InvalidCharacter { character })
                );
            }
        }

        #[test]
        fn a_name_of_255_bytes_is_refused() {
            let limits = phone_limits();

            assert_eq!(limits.check_name(&"a".repeat(255)), Err(LimitProblem::NameTooLong { max: 254 }));
            assert_eq!(limits.check_name(&"\u{E9}".repeat(128)), Err(LimitProblem::NameTooLong { max: 254 }));
            assert_eq!(limits.check_name(&"\u{E9}".repeat(127)), Ok(()));
            assert_eq!(limits.check_size(ByteSize::new(u64::MAX)), Ok(()));
            assert_eq!(limits.case, CaseRule::Insensitive);
        }

        #[test]
        fn a_newcomer_never_takes_a_name_given_before() {
            // A file really called so came with a lower handle.
            assert_eq!(listed(&[(1, "a (2).jpg"), (5, "a.jpg")], &[(5, "a (2).jpg")]), ["a (3).jpg", "a (2).jpg"]);
            assert_eq!(
                listed(&[(1, "a.jpg"), (4, "a.jpg"), (5, "a.jpg")], &[(4, "a.jpg"), (5, "a (2).jpg")]),
                ["a (3).jpg", "a.jpg", "a (2).jpg"]
            );
        }

        #[test]
        fn one_name_given_to_two_stays_with_the_lowest() {
            assert_eq!(listed(&[(5, "a"), (4, "a")], &[(4, "a"), (5, "a")]), ["a (2)", "a"]);
        }

        #[test]
        fn a_name_without_a_free_number_is_shown_as_its_object() {
            // A number would make it longer than 255 bytes.
            let long = "a".repeat(254);
            let files = [(1, long.as_str()), (2, &long), (3, &long), (9, "object 3"), (10, "Object 3 (2)")];

            assert_eq!(listed(&files, &[]), [&long, "Object 2", "Object 3 (3)", "object 3", "Object 3 (2)"]);
            let last = [(1, "a (9998)"), (2, "a (9998)"), (3, "a (9998)"), (4, "a (9998)")];
            assert_eq!(listed(&last, &[]), ["a (9998)", "a (9999)", "Object 3", "Object 4"]);
        }
    }

    mod positive {
        use std::collections::{BTreeMap, BTreeSet};

        use commander_core::EntryKind;
        use proptest::prelude::*;

        use super::{handle, listed};
        use crate::host::testing::rules;
        use crate::names::{distinct_names, same_name, shown_name};

        #[test]
        fn two_names_are_two_names() {
            for (one, other) in [("a.jpg", "b.jpg"), ("a", "a "), ("e", "\u{E9}"), ("", "a")] {
                assert!(!same_name(one, other, &rules()), "{one:?}, {other:?}");
            }
            for (one, other) in [("Straße", "Strase"), ("Μαΐου", "Μαιου"), ("\u{2764}", "\u{2665}"), ("a b", "ab")]
            {
                assert!(!same_name(one, other, &rules()), "{one:?}, {other:?}");
            }
            assert_eq!(shown_name("a.jpg", handle(1)), "a.jpg");
            assert_eq!(listed(&[(2, "a.jpg"), (1, "A.jpg")], &[]), ["a.jpg", "A.jpg"]);
        }

        #[test]
        fn a_name_of_nothing_seen_is_the_same_only_as_another_such_name() {
            for unseen in ["\u{200B}", "\u{FE0F}\u{AD}"] {
                assert!(same_name(unseen, "\u{FEFF}", &rules()), "{unseen:?}");
                for other in ["a", "a.jpg", " ", ".", "\u{301}", "\u{FFFD}"] {
                    assert!(!same_name(unseen, other, &rules()), "{unseen:?}, {other:?}");
                }
            }
        }

        #[test]
        fn a_name_given_before_stays_with_its_handle() {
            assert_eq!(listed(&[(2, "a.jpg")], &[(1, "a.jpg"), (2, "a (2).jpg")]), ["a (2).jpg"]);
            // The name that is free again goes to a newcomer.
            assert_eq!(listed(&[(2, "a.jpg"), (3, "a.jpg")], &[(2, "a (2).jpg")]), ["a (2).jpg", "a.jpg"]);
        }

        #[test]
        fn the_lowest_handle_keeps_the_name_of_twins() {
            assert_eq!(listed(&[(7, "a.jpg"), (3, "a.jpg"), (5, "a.jpg")], &[]), ["a (3).jpg", "a.jpg", "a (2).jpg"]);
            let folders = [(handle(1), "a.b", EntryKind::Folder), (handle(2), "a.b", EntryKind::Folder)];
            assert_eq!(distinct_names(&folders, &BTreeMap::new()), ["a.b", "a.b (2)"]);
        }

        #[test]
        fn a_numbered_twin_never_takes_a_name_of_the_folder() {
            assert_eq!(
                listed(&[(1, "a.jpg"), (2, "a.jpg"), (3, "A (2).jpg"), (4, "a.jpg"), (5, "A (2).jpg")], &[]),
                ["a.jpg", "a (3).jpg", "A (2).jpg", "a (4).jpg", "A (5).jpg"]
            );
        }

        #[test]
        fn a_folder_of_numbered_twins_is_numbered_past_them_all() {
            // The names `a (4999)` down to `a (1)`, two of each.
            let raw: Vec<String> = (0..9_998).map(|place| format!("a ({})", 4_999 - place / 2)).collect();
            let files: Vec<_> = (1..).zip(raw.iter().map(String::as_str)).collect();
            let names = listed(&files, &[]);

            assert_eq!(names[..4], ["a (4999)", "a (5000)", "a (4998)", "a (5001)"]);
            assert_eq!(names[9_996..], ["a (1)", "a (9998)"]);
        }

        #[test]
        fn a_folder_full_of_twins_is_numbered_to_the_last() {
            let names = listed(&(1..=10_001).map(|raw| (raw, "a")).collect::<Vec<_>>(), &[]);

            assert_eq!(names[9_998], "a (9999)");
            assert_eq!(names[9_999..], ["Object 10000", "Object 10001"]);
        }

        proptest! {
            #[test]
            fn twins_are_numbered_the_same_whatever_their_order(
                (first, second) in proptest::collection::btree_map(
                    1..40_u32,
                    (prop::sample::select(vec!["a", "A", "a (2)", "a (3)", "", "Object 5", "b.c"]), any::<bool>()),
                    0..16,
                )
                .prop_map(|objects| objects.into_iter().collect::<Vec<_>>())
                .prop_flat_map(|objects| (Just(objects.clone()), Just(objects).prop_shuffle())),
            ) {
                let by_handle = |objects: &[(u32, (&str, bool))]| -> BTreeMap<u32, String> {
                    let asked: Vec<_> = objects
                        .iter()
                        .map(|(raw, (name, file))| {
                            (handle(*raw), *name, if *file { EntryKind::File } else { EntryKind::Folder })
                        })
                        .collect();
                    let names = distinct_names(&asked, &BTreeMap::new());
                    objects.iter().map(|(raw, _)| *raw).zip(names).collect()
                };
                let names = by_handle(&first);

                prop_assert_eq!(names.values().collect::<BTreeSet<_>>().len(), first.len());
                prop_assert_eq!(by_handle(&second), names);
            }
        }
    }
}
