use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use super::{Order, RowKeys, arranged, name_key, text_order_key, tokens};
use crate::entry::{Entry, EntryKind, sort_for_panel};
use crate::panel::{Sort, SortDirection, SortKey};
use crate::size::{ByteSize, Timestamp};

fn file(name: &str, size: u64) -> Entry {
    Entry::new(name, EntryKind::File, size)
}

fn folder(name: &str) -> Entry {
    Entry::new(name, EntryKind::Folder, 0)
}

fn dated(entry: Entry, secs: u64) -> Entry {
    entry.with_modified(Timestamp::from_secs(secs))
}

fn order_of(key: SortKey, direction: SortDirection, folders_first: bool) -> Order {
    Order { sort: Sort { key, direction }, folders_first }
}

/// The names of `entries` in `order`, the sizes of the folders given by place.
fn listed(entries: &[Entry], order: Order, counted: &[(u32, u64)]) -> Vec<String> {
    let counted: Vec<(u32, ByteSize)> = counted.iter().map(|&(place, bytes)| (place, ByteSize::new(bytes))).collect();
    let places = RowKeys::of(entries).order(order, &counted);
    places.iter().map(|&place| entries[place as usize].name.clone()).collect()
}

fn both_ways(entries: &[Entry], key: SortKey, counted: &[(u32, u64)]) -> [Vec<String>; 2] {
    [SortDirection::Ascending, SortDirection::Descending]
        .map(|direction| listed(entries, order_of(key, direction, true), counted))
}

fn key(name: &str) -> Box<[u8]> {
    name_key(name, OsStr::new(name))
}

fn ordered(names: &[&str]) -> Vec<String> {
    let mut sorted: Vec<&str> = names.to_vec();
    sorted.sort_by_key(|name| key(name));
    sorted.into_iter().map(str::to_owned).collect()
}

fn assert_in_order(names: &[&str]) {
    let reversed: Vec<&str> = names.iter().rev().copied().collect();
    assert_eq!(ordered(&reversed), names);
    assert_eq!(ordered(names), names);
}

/// Each letter of the table and its decomposed form, written from the Unicode data.
const LETTERS: [(&str, &str); 151] = [
    ("\u{e0}", "\u{61}\u{300}"),
    ("\u{e1}", "\u{61}\u{301}"),
    ("\u{e2}", "\u{61}\u{302}"),
    ("\u{e3}", "\u{61}\u{303}"),
    ("\u{e4}", "\u{61}\u{308}"),
    ("\u{e5}", "\u{61}\u{30a}"),
    ("\u{101}", "\u{61}\u{304}"),
    ("\u{103}", "\u{61}\u{306}"),
    ("\u{105}", "\u{61}\u{328}"),
    ("\u{1ce}", "\u{61}\u{30c}"),
    ("\u{1ea1}", "\u{61}\u{323}"),
    ("\u{1ea3}", "\u{61}\u{309}"),
    ("\u{1ea5}", "\u{61}\u{302}\u{301}"),
    ("\u{1ea7}", "\u{61}\u{302}\u{300}"),
    ("\u{1ea9}", "\u{61}\u{302}\u{309}"),
    ("\u{1eab}", "\u{61}\u{302}\u{303}"),
    ("\u{1ead}", "\u{61}\u{323}\u{302}"),
    ("\u{1eaf}", "\u{61}\u{306}\u{301}"),
    ("\u{1eb1}", "\u{61}\u{306}\u{300}"),
    ("\u{1eb3}", "\u{61}\u{306}\u{309}"),
    ("\u{1eb5}", "\u{61}\u{306}\u{303}"),
    ("\u{1eb7}", "\u{61}\u{323}\u{306}"),
    ("\u{e7}", "\u{63}\u{327}"),
    ("\u{107}", "\u{63}\u{301}"),
    ("\u{109}", "\u{63}\u{302}"),
    ("\u{10b}", "\u{63}\u{307}"),
    ("\u{10d}", "\u{63}\u{30c}"),
    ("\u{10f}", "\u{64}\u{30c}"),
    ("\u{11d}", "\u{67}\u{302}"),
    ("\u{11f}", "\u{67}\u{306}"),
    ("\u{121}", "\u{67}\u{307}"),
    ("\u{123}", "\u{67}\u{327}"),
    ("\u{125}", "\u{68}\u{302}"),
    ("\u{135}", "\u{6a}\u{302}"),
    ("\u{137}", "\u{6b}\u{327}"),
    ("\u{13a}", "\u{6c}\u{301}"),
    ("\u{13c}", "\u{6c}\u{327}"),
    ("\u{13e}", "\u{6c}\u{30c}"),
    ("\u{e8}", "\u{65}\u{300}"),
    ("\u{e9}", "\u{65}\u{301}"),
    ("\u{ea}", "\u{65}\u{302}"),
    ("\u{eb}", "\u{65}\u{308}"),
    ("\u{113}", "\u{65}\u{304}"),
    ("\u{115}", "\u{65}\u{306}"),
    ("\u{117}", "\u{65}\u{307}"),
    ("\u{119}", "\u{65}\u{328}"),
    ("\u{11b}", "\u{65}\u{30c}"),
    ("\u{1eb9}", "\u{65}\u{323}"),
    ("\u{1ebb}", "\u{65}\u{309}"),
    ("\u{1ebd}", "\u{65}\u{303}"),
    ("\u{1ebf}", "\u{65}\u{302}\u{301}"),
    ("\u{1ec1}", "\u{65}\u{302}\u{300}"),
    ("\u{1ec3}", "\u{65}\u{302}\u{309}"),
    ("\u{1ec5}", "\u{65}\u{302}\u{303}"),
    ("\u{1ec7}", "\u{65}\u{323}\u{302}"),
    ("\u{ec}", "\u{69}\u{300}"),
    ("\u{ed}", "\u{69}\u{301}"),
    ("\u{ee}", "\u{69}\u{302}"),
    ("\u{ef}", "\u{69}\u{308}"),
    ("\u{129}", "\u{69}\u{303}"),
    ("\u{12b}", "\u{69}\u{304}"),
    ("\u{12d}", "\u{69}\u{306}"),
    ("\u{12f}", "\u{69}\u{328}"),
    ("\u{1d0}", "\u{69}\u{30c}"),
    ("\u{1ec9}", "\u{69}\u{309}"),
    ("\u{1ecb}", "\u{69}\u{323}"),
    ("\u{f1}", "\u{6e}\u{303}"),
    ("\u{144}", "\u{6e}\u{301}"),
    ("\u{146}", "\u{6e}\u{327}"),
    ("\u{148}", "\u{6e}\u{30c}"),
    ("\u{155}", "\u{72}\u{301}"),
    ("\u{157}", "\u{72}\u{327}"),
    ("\u{159}", "\u{72}\u{30c}"),
    ("\u{15b}", "\u{73}\u{301}"),
    ("\u{15d}", "\u{73}\u{302}"),
    ("\u{15f}", "\u{73}\u{327}"),
    ("\u{161}", "\u{73}\u{30c}"),
    ("\u{219}", "\u{73}\u{326}"),
    ("\u{163}", "\u{74}\u{327}"),
    ("\u{165}", "\u{74}\u{30c}"),
    ("\u{21b}", "\u{74}\u{326}"),
    ("\u{175}", "\u{77}\u{302}"),
    ("\u{17a}", "\u{7a}\u{301}"),
    ("\u{17c}", "\u{7a}\u{307}"),
    ("\u{17e}", "\u{7a}\u{30c}"),
    ("\u{f2}", "\u{6f}\u{300}"),
    ("\u{f3}", "\u{6f}\u{301}"),
    ("\u{f4}", "\u{6f}\u{302}"),
    ("\u{f5}", "\u{6f}\u{303}"),
    ("\u{f6}", "\u{6f}\u{308}"),
    ("\u{14d}", "\u{6f}\u{304}"),
    ("\u{14f}", "\u{6f}\u{306}"),
    ("\u{151}", "\u{6f}\u{30b}"),
    ("\u{1d2}", "\u{6f}\u{30c}"),
    ("\u{1a1}", "\u{6f}\u{31b}"),
    ("\u{1ecd}", "\u{6f}\u{323}"),
    ("\u{1ecf}", "\u{6f}\u{309}"),
    ("\u{1ed1}", "\u{6f}\u{302}\u{301}"),
    ("\u{1ed3}", "\u{6f}\u{302}\u{300}"),
    ("\u{1ed5}", "\u{6f}\u{302}\u{309}"),
    ("\u{1ed7}", "\u{6f}\u{302}\u{303}"),
    ("\u{1ed9}", "\u{6f}\u{323}\u{302}"),
    ("\u{1edb}", "\u{6f}\u{31b}\u{301}"),
    ("\u{1edd}", "\u{6f}\u{31b}\u{300}"),
    ("\u{1edf}", "\u{6f}\u{31b}\u{309}"),
    ("\u{1ee1}", "\u{6f}\u{31b}\u{303}"),
    ("\u{1ee3}", "\u{6f}\u{31b}\u{323}"),
    ("\u{f9}", "\u{75}\u{300}"),
    ("\u{fa}", "\u{75}\u{301}"),
    ("\u{fb}", "\u{75}\u{302}"),
    ("\u{fc}", "\u{75}\u{308}"),
    ("\u{169}", "\u{75}\u{303}"),
    ("\u{16b}", "\u{75}\u{304}"),
    ("\u{16d}", "\u{75}\u{306}"),
    ("\u{16f}", "\u{75}\u{30a}"),
    ("\u{171}", "\u{75}\u{30b}"),
    ("\u{173}", "\u{75}\u{328}"),
    ("\u{1d4}", "\u{75}\u{30c}"),
    ("\u{1b0}", "\u{75}\u{31b}"),
    ("\u{1ee5}", "\u{75}\u{323}"),
    ("\u{1ee7}", "\u{75}\u{309}"),
    ("\u{1ee9}", "\u{75}\u{31b}\u{301}"),
    ("\u{1eeb}", "\u{75}\u{31b}\u{300}"),
    ("\u{1eed}", "\u{75}\u{31b}\u{309}"),
    ("\u{1eef}", "\u{75}\u{31b}\u{303}"),
    ("\u{1ef1}", "\u{75}\u{31b}\u{323}"),
    ("\u{fd}", "\u{79}\u{301}"),
    ("\u{ff}", "\u{79}\u{308}"),
    ("\u{177}", "\u{79}\u{302}"),
    ("\u{1ef3}", "\u{79}\u{300}"),
    ("\u{1ef5}", "\u{79}\u{323}"),
    ("\u{1ef7}", "\u{79}\u{309}"),
    ("\u{1ef9}", "\u{79}\u{303}"),
    ("\u{3ac}", "\u{3b1}\u{301}"),
    ("\u{3ad}", "\u{3b5}\u{301}"),
    ("\u{3ae}", "\u{3b7}\u{301}"),
    ("\u{3af}", "\u{3b9}\u{301}"),
    ("\u{3ca}", "\u{3b9}\u{308}"),
    ("\u{390}", "\u{3b9}\u{308}\u{301}"),
    ("\u{3cc}", "\u{3bf}\u{301}"),
    ("\u{3cd}", "\u{3c5}\u{301}"),
    ("\u{3cb}", "\u{3c5}\u{308}"),
    ("\u{3b0}", "\u{3c5}\u{308}\u{301}"),
    ("\u{3ce}", "\u{3c9}\u{301}"),
    ("\u{450}", "\u{435}\u{300}"),
    ("\u{451}", "\u{435}\u{308}"),
    ("\u{45d}", "\u{438}\u{300}"),
    ("\u{457}", "\u{456}\u{308}"),
    ("\u{45e}", "\u{443}\u{306}"),
    ("\u{453}", "\u{433}\u{301}"),
    ("\u{45c}", "\u{43a}\u{301}"),
];

mod negative {
    use super::*;

    #[test]
    fn folders_never_follow_files_in_a_reversed_sort() {
        let entries = [file("a", 9), folder("b"), file("c", 1), folder("d")];

        for key in SortKey::ALL {
            let names = listed(&entries, order_of(key, SortDirection::Descending, true), &[(1, 3), (3, 7)]);
            assert!(names[..2].contains(&"b".to_owned()) && names[..2].contains(&"d".to_owned()), "{key:?}");
        }
    }

    #[test]
    fn an_unsized_folder_is_last_among_folders_both_ways() {
        let entries = [folder("a"), folder("b"), folder("x"), file("f", 1)];

        for names in both_ways(&entries, SortKey::Size, &[(2, 5)]) {
            assert_eq!(names, ["x", "a", "b", "f"]);
        }
    }

    #[test]
    fn a_file_without_an_extension_is_last_both_ways() {
        let entries = [file("none", 0), file("a.zip", 0), file("b.txt", 0)];

        let [ascending, descending] = both_ways(&entries, SortKey::Extension, &[]);

        assert_eq!(ascending, ["b.txt", "a.zip", "none"]);
        assert_eq!(descending, ["a.zip", "b.txt", "none"]);
    }

    #[test]
    fn an_unknown_date_is_last_both_ways() {
        let entries = [file("u", 0), dated(file("old", 0), 1), dated(file("new", 0), 9)];

        let [ascending, descending] = both_ways(&entries, SortKey::Modified, &[]);

        assert_eq!(ascending, ["old", "new", "u"]);
        assert_eq!(descending, ["new", "old", "u"]);
    }

    #[test]
    fn equal_sizes_stay_in_name_order_when_reversed() {
        let entries = [file("b", 5), file("a", 5), file("c", 9)];

        let [ascending, descending] = both_ways(&entries, SortKey::Size, &[]);

        assert_eq!(ascending, ["a", "b", "c"]);
        assert_eq!(descending, ["c", "a", "b"]);
    }

    #[test]
    fn a_counted_place_out_of_range_is_ignored() {
        let entries = [folder("a"), folder("b")];

        let names =
            listed(&entries, order_of(SortKey::Size, SortDirection::Descending, true), &[(2, 9), (u32::MAX, 1)]);

        assert_eq!(names, ["a", "b"]);
    }

    #[test]
    fn an_empty_listing_has_no_places() {
        let keys = RowKeys::of(&[]);

        assert_eq!(keys.order(Order::default(), &[]), Vec::<u32>::new());
        assert_eq!(arranged(Vec::<(u32, u8)>::new(), &[]), Vec::<u8>::new());
    }

    #[test]
    fn a_link_never_sorts_among_the_folders() {
        let entries = [Entry::new("a", EntryKind::Link, 0), folder("z")];

        assert_eq!(listed(&entries, Order::default(), &[]), ["z", "a"]);
        assert_eq!(both_ways(&entries, SortKey::Name, &[])[1], ["z", "a"]);
    }

    #[test]
    fn arranged_drops_a_place_given_twice_or_out_of_range() {
        let items = vec![(0, "a"), (1, "b")];

        assert_eq!(arranged(items, &[1, 1, 7, 0]), ["b", "a"]);
    }

    #[test]
    fn a_very_long_run_of_digits_does_not_overflow() {
        let small = format!("a{}", "9".repeat(400));
        let large = format!("a1{}", "0".repeat(400));

        assert_in_order(&[&small, &large]);
    }

    #[test]
    fn leading_zeros_do_not_change_a_numbers_value() {
        assert_in_order(&["a01b", "a1c"]);
        assert_in_order(&["a02", "a2"]);
    }

    #[test]
    fn a_run_of_zeros_is_the_smallest_number() {
        assert_in_order(&["a000", "a1"]);
    }

    #[test]
    fn two_lossy_names_are_never_equal() {
        let first = Entry::from_os(OsStr::from_bytes(b"a\xff"), EntryKind::File, 0);
        let second = Entry::from_os(OsStr::from_bytes(b"a\xfe"), EntryKind::File, 0);

        assert_ne!(name_key(&first.name, first.os_name()), name_key(&second.name, second.os_name()));
        let mut both = [first, second];
        sort_for_panel(&mut both);
        assert_eq!(both[0].os_name().as_bytes(), b"a\xfe");
    }

    #[test]
    fn the_two_forms_of_one_name_are_never_equal() {
        assert_ne!(key("\u{e9}"), key("e\u{301}"));
    }

    #[test]
    fn a_mark_without_a_letter_is_skipped() {
        assert_in_order(&["\u{301}a", "\u{301}b"]);
        assert_eq!(tokens("\u{301}a"), tokens("a"));
    }

    #[test]
    fn a_letter_without_a_base_stays_after_z() {
        assert_in_order(&["z", "\u{df}", "\u{f8}", "\u{142}"]);
    }

    #[test]
    fn short_i_is_a_letter_of_its_own() {
        assert_eq!(tokens("\u{438}\u{306}"), tokens("\u{439}"));
        assert_ne!(tokens("\u{438}"), tokens("\u{439}"));
        assert_in_order(&["\u{438}", "\u{439}", "\u{43a}"]);
        assert_in_order(&["\u{438}", "\u{438}\u{306}", "\u{43a}"]);
    }
}

mod positive {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn a_text_sorts_as_a_name() {
        let mut texts = ["b10", "\u{e4}pfel", "Zebra", "b9", "apfel", ""];
        texts.sort_by_key(|text| text_order_key(text));

        assert_eq!(texts, ["", "apfel", "\u{e4}pfel", "b9", "b10", "Zebra"]);
        assert_eq!(text_order_key("Report 7.txt"), key("Report 7.txt"));
    }

    #[test]
    fn a_name_comes_before_the_longer_names_that_start_with_it() {
        assert_in_order(&["a", "a\u{1}"]);
    }

    #[test]
    fn by_extension_then_by_name() {
        let entries = [file("c.jpg", 0), file("b.JPG", 0), file("a.jpg", 0), file("z.gif", 0)];
        let ascending = order_of(SortKey::Extension, SortDirection::Ascending, true);

        assert_eq!(listed(&entries, ascending, &[]), ["z.gif", "a.jpg", "b.JPG", "c.jpg"]);
        let two = [file("z.JPG", 0), file("a.jpg", 0)];
        assert_eq!(listed(&two, ascending, &[]), ["a.jpg", "z.JPG"]);
    }

    #[test]
    fn by_size_the_largest_first() {
        let entries = [file("a", 1), file("b", 30), file("c", 5)];
        let order = order_of(SortKey::Size, SortDirection::Descending, true);

        assert_eq!(listed(&entries, order, &[]), ["b", "c", "a"]);
    }

    #[test]
    fn a_counted_folder_sorts_by_its_size() {
        let entries = [folder("f1"), folder("f2"), folder("f3"), file("g", 1)];
        let order = order_of(SortKey::Size, SortDirection::Descending, true);

        assert_eq!(listed(&entries, order, &[(0, 5), (1, 100)]), ["f2", "f1", "f3", "g"]);
    }

    #[test]
    fn by_date_folders_have_dates_too() {
        let entries = [dated(folder("old"), 1), dated(folder("new"), 8), dated(file("f", 0), 9)];
        let newest = |folders_first| order_of(SortKey::Modified, SortDirection::Descending, folders_first);

        assert_eq!(listed(&entries, newest(true), &[]), ["new", "old", "f"]);
        assert_eq!(listed(&entries, newest(false), &[]), ["f", "new", "old"]);
    }

    #[test]
    fn without_folders_first_they_mix_by_name() {
        let entries = [file("b", 0), folder("c"), file("a", 0), folder("d")];

        let names = listed(&entries, order_of(SortKey::Name, SortDirection::Ascending, false), &[]);

        assert_eq!(names, ["a", "b", "c", "d"]);
    }

    #[test]
    fn by_name_descending_mirrors_each_group() {
        let entries = [folder("a"), folder("b"), file("c", 0), file("d", 0)];

        let names = listed(&entries, order_of(SortKey::Name, SortDirection::Descending, true), &[]);

        assert_eq!(names, ["b", "a", "d", "c"]);
    }

    #[test]
    fn arranged_puts_each_item_in_its_place() {
        assert_eq!(arranged([(1, "b"), (0, "a"), (2, "c")], &[2, 0, 1]), ["c", "a", "b"]);
    }

    #[test]
    fn arranged_keys_order_as_the_entries_arranged() {
        let entries = [file("c", 3), file("a", 1), file("b", 2)];
        let keys = RowKeys::of(&entries);
        let places = keys.order(Order::default(), &[]);
        let arranged_entries = arranged(entries.iter().cloned().zip(0..).map(|(entry, place)| (place, entry)), &places);

        let again = keys.arranged(&places).order(Order::default(), &[]);

        assert_eq!(again, [0, 1, 2]);
        assert_eq!(arranged_entries.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
    }

    fn any_entries() -> impl Strategy<Value = Vec<Entry>> {
        proptest::collection::btree_map("[a-cA-C0-9.]{1,5}", (0..3u8, 0..4u64, proptest::option::of(0..4u64)), 0..12)
            .prop_map(|names| {
                names
                    .into_iter()
                    .map(|(name, (kind, size, modified))| {
                        let kind = [EntryKind::Folder, EntryKind::File, EntryKind::Link][usize::from(kind)];
                        let entry = Entry::new(name, kind, size);
                        modified.map_or(entry.clone(), |secs| dated(entry, secs))
                    })
                    .collect()
            })
    }

    proptest! {
        #[test]
        fn the_default_order_is_sort_for_panels(entries in any_entries()) {
            let mut sorted = entries.clone();
            sort_for_panel(&mut sorted);

            let names = listed(&entries, Order::default(), &[]);

            prop_assert_eq!(names, sorted.into_iter().map(|entry| entry.name).collect::<Vec<_>>());
        }

        #[test]
        fn the_places_hold_each_row_once(
            entries in any_entries(),
            key in 0..4usize,
            descending in any::<bool>(),
            folders_first in any::<bool>(),
        ) {
            let direction = if descending { SortDirection::Descending } else { SortDirection::Ascending };
            let order = order_of(SortKey::ALL[key], direction, folders_first);

            let mut places = RowKeys::of(&entries).order(order, &[]);

            places.sort_unstable();
            prop_assert_eq!(places, (0..u32::try_from(entries.len()).unwrap()).collect::<Vec<_>>());
        }
    }

    #[test]
    fn numbers_sort_by_value() {
        assert_in_order(&["file 2", "file 10"]);
    }

    #[test]
    fn case_is_ignored_then_breaks_the_tie() {
        assert_in_order(&["README", "readme", "Readme 2"]);
    }

    #[test]
    fn an_accent_sorts_with_its_letter_in_either_form() {
        assert_in_order(&["eb", "\u{e9}c", "e\u{301}d", "ee"]);
    }

    #[test]
    fn punctuation_comes_before_digits_and_digits_before_letters() {
        assert_in_order(&["a b", "a_b", "a1", "ab"]);
    }

    #[test]
    fn a_shorter_name_comes_first() {
        assert_in_order(&["a", "a.txt"]);
    }

    #[test]
    fn every_letter_of_the_table_is_read_alike_in_both_forms() {
        for (composed, decomposed) in LETTERS {
            let base = decomposed.chars().next().map(String::from).unwrap_or_default();
            assert_eq!(tokens(composed), tokens(decomposed), "{composed}");
            assert_eq!(tokens(composed), tokens(&base), "{composed}");
        }
    }

    proptest! {
        #[test]
        fn different_names_have_different_keys(first in "\\PC{0,12}", second in "\\PC{0,12}") {
            prop_assume!(first != second);

            prop_assert_ne!(key(&first), key(&second));
        }

        #[test]
        fn numbers_sort_as_numbers(
            left in any::<u64>(),
            right in any::<u64>(),
            left_zeros in 0usize..4,
            right_zeros in 0usize..4,
        ) {
            prop_assume!(left != right);
            let name = |value: u64, zeros: usize| format!("a{}{value}b", "0".repeat(zeros));

            let by_key = key(&name(left, left_zeros)).cmp(&key(&name(right, right_zeros)));

            prop_assert_eq!(by_key, left.cmp(&right));
        }
    }

    #[test]
    #[ignore = "a measurement, run by hand in release"]
    fn measures_the_order_of_100_000_names() {
        const COUNT: u64 = 100_000;
        let fresh = || -> Vec<Entry> {
            (0..COUNT)
                .map(|index| {
                    let shuffled = index * 7919 % COUNT;
                    let name = match shuffled % 3 {
                        0 => format!("Report {shuffled:05} (7).txt"),
                        1 => format!("\u{41e}\u{442}\u{447}\u{451}\u{442} {shuffled}.pdf"),
                        _ => format!("photo-{shuffled}.jpg"),
                    };
                    Entry::new(name, EntryKind::File, 0)
                })
                .collect()
        };
        let best = (0..5)
            .map(|_| {
                let mut entries = fresh();
                let started = std::time::Instant::now();
                sort_for_panel(&mut entries);
                started.elapsed()
            })
            .min();

        println!("sort_for_panel of {COUNT} names, best of five: {best:?}");
    }
}
