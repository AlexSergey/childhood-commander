use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};

use proptest::prelude::*;

use super::*;
use crate::bytes::recorded::{Broken, Computed};
use crate::bytes::{Blocks, READ_BLOCK};
use crate::encodings::samples::{all_encodings, sample};

const UTF_8: TextEncoding = TextEncoding::UTF_8;
const TWO_GIB: u64 = 2 * 1024 * 1024 * 1024;
const TWO_MIB: u64 = 2 * 1024 * 1024;

fn named(name: &str) -> TextEncoding {
    TextEncoding::named(name).unwrap()
}

fn size_of_file(file: &[u8]) -> u64 {
    u64::try_from(file.len()).unwrap()
}

fn all_rows(file: &Vec<u8>, encoding: TextEncoding) -> Vec<RawRow> {
    rows_from(&Blocks::new(file), encoding, 0, u32::MAX).unwrap()
}

fn part<'a>(file: &'a [u8], row: &RawRow) -> &'a [u8] {
    &file[usize::try_from(row.offset).unwrap()..usize::try_from(row.end).unwrap()]
}

/// The offset, whether it goes on and the text of each row.
fn told(rows: &[RawRow]) -> Vec<(u64, bool, &str)> {
    rows.iter().map(|row| (row.offset, row.goes_on, row.text.as_str())).collect()
}

/// The text of the whole file, put together from its rows and the line ends between them.
fn joined(file: &[u8], encoding: TextEncoding, rows: &[RawRow]) -> String {
    let mut text = String::new();
    for row in rows {
        let whole = encoding.decode(part(file, row));
        let rest = whole.strip_prefix(row.text.as_str()).unwrap();
        assert!(["", "\n", "\r", "\r\n"].contains(&rest), "{rest:?} is left out of the row at {}", row.offset);
        text += &whole;
    }
    text
}

/// Each row starts where the last one ended, the last ends at the size, and none is empty or too long.
fn check_touching(file: &[u8], rows: &[RawRow]) {
    let mut end = 0;
    for row in rows {
        assert_eq!(row.offset, end);
        assert!(row.end > row.offset && row.end - row.offset <= ROW_BYTES, "{row:?}");
        end = row.end;
    }
    assert_eq!(end, size_of_file(file));
}

/// The characters each multi-byte encoding is tried with, of every length it has; some hold a byte that looks like ASCII.
fn long_characters() -> Vec<(TextEncoding, Vec<&'static [u8]>)> {
    vec![
        (UTF_8, vec!["é".as_bytes(), "あ".as_bytes(), "😀".as_bytes()]),
        (TextEncoding::UTF_16_LE, vec![b"\x42\x30", b"\x3d\xd8\x00\xde"]),
        (TextEncoding::UTF_16_BE, vec![b"\x30\x42", b"\xd8\x3d\xde\x00"]),
        (named("Shift_JIS"), vec![b"\x83\x5c", b"\x82\xa0", b"\x95\x5c\xb1"]),
        (named("EUC-JP"), vec![b"\xa4\xa2", b"\x8e\xb1", b"\x8f\xb0\xa1"]),
        (named("GBK"), vec![b"\xd6\xd0", b"\xe9\x46"]),
        (named("gb18030"), vec![b"\xd6\xd0", b"\x94\x39\xfc\x36"]),
        (named("Big5"), vec![b"\xa5\x5c", b"\xa4\xa4"]),
        (named("EUC-KR"), vec![b"\xb0\xa2", b"\x81\x41"]),
    ]
}

mod negative {
    use super::*;

    #[test]
    fn an_empty_file_has_no_row() {
        let file = Vec::new();
        for encoding in all_encodings() {
            assert_eq!(rows_from(&file, encoding, 0, 9), Ok(Vec::new()));
            assert_eq!(rows_before(&file, encoding, 0, 9), Ok(Vec::new()));
            for offset in [0, 1, u64::MAX] {
                assert_eq!(row_start(&file, encoding, offset), Ok(0));
            }
        }
    }

    #[test]
    fn nothing_follows_the_last_line_end() {
        for text in ["a\n", "a\r\n", "a\r"] {
            let file = text.as_bytes().to_vec();

            assert_eq!(told(&all_rows(&file, UTF_8)), [(0, false, "a")], "{text:?}");
            assert_eq!(rows_from(&file, UTF_8, size_of_file(&file), 9), Ok(Vec::new()));
        }
    }

    #[test]
    fn an_offset_past_the_end_is_the_last_row() {
        let file = b"one\ntwo\n".to_vec();
        for offset in [7, 8, 9, u64::MAX] {
            assert_eq!(row_start(&file, UTF_8, offset), Ok(4));
        }
        for offset in [8, 9, u64::MAX] {
            assert_eq!(rows_from(&file, UTF_8, offset, 9), Ok(Vec::new()));
            assert_eq!(told(&rows_before(&file, UTF_8, offset, 1).unwrap()), [(4, false, "two")]);
        }
    }

    #[test]
    fn no_row_is_asked_for() {
        let file = b"one\ntwo\n".to_vec();

        assert_eq!(rows_from(&file, UTF_8, 0, 0), Ok(Vec::new()));
        assert_eq!(rows_before(&file, UTF_8, 8, 0), Ok(Vec::new()));
        assert_eq!(rows_before(&file, UTF_8, 0, 9), Ok(Vec::new()));
    }

    #[test]
    fn a_failed_read_is_the_callers_error() {
        let file = Broken { file: b"one\ntwo\n".to_vec(), size: 8, until: Cell::new(0), fails: true };

        assert_eq!(rows_from(&file, UTF_8, 0, 9), Err(ContentError::Changed));
        assert_eq!(rows_before(&file, UTF_8, 8, 9), Err(ContentError::Changed));
        assert_eq!(row_start(&file, UTF_8, 8), Err(ContentError::Changed));
    }

    #[test]
    fn a_short_read_ends_the_rows_and_never_loops() {
        for encoding in [UTF_8, TextEncoding::UTF_16_LE, named("GBK")] {
            for (text, until) in
                [("one\ntwo\nthree\n".to_owned(), 5), ("猫".repeat(20_000), 20_001), ("x".repeat(9), 0)]
            {
                let text = encoding.encode(&text);
                let size = size_of_file(&text);
                let file = Broken { file: text, size, until: Cell::new(until), fails: false };

                let rows = rows_from(&file, encoding, 0, u32::MAX).unwrap();
                assert_eq!(rows.last().map_or(0, |row| row.end), until);
                for row in rows_before(&file, encoding, size, u32::MAX).unwrap() {
                    assert!(row.offset < row.end && row.end <= until, "{row:?}");
                }
                assert!(row_start(&file, encoding, size).unwrap() <= size);
            }
        }
    }

    /// The size says more than there is, and the end is no whole unit of UTF-16.
    #[test]
    fn a_text_that_became_shorter_comes_to_its_end() {
        for encoding in [TextEncoding::UTF_16_LE, TextEncoding::UTF_16_BE, UTF_8] {
            for text in ["猫".repeat(20_000), "x\n".repeat(20_000), "猫".repeat(20_000).replace("猫猫猫", "猫\n\n")]
            {
                let file =
                    Broken { file: encoding.encode(&text), size: 40_000, until: Cell::new(20_001), fails: false };
                assert_eq!(rows_from(&file, encoding, 20_001, 9), Ok(Vec::new()), "{}", encoding.name());

                // No page ends where it began, and the pages come to the end by themselves.
                let mut at = 0;
                while let Some(last) = rows_from(&file, encoding, at, 7).unwrap().last() {
                    assert!(last.end > at, "{} {at}", encoding.name());
                    at = last.end;
                }
                assert_eq!(at, 20_001);

                for start in [20_001, 40_000] {
                    let mut at = start;
                    while let Some(first) = rows_before(&file, encoding, at, 7).unwrap().first() {
                        assert!(first.offset < at, "{} {at}", encoding.name());
                        at = first.offset;
                    }
                }
            }
        }
    }

    #[test]
    fn a_line_end_of_two_bytes_is_never_split() {
        for encoding in [UTF_8, TextEncoding::UTF_16_LE, TextEncoding::UTF_16_BE, named("Shift_JIS")] {
            let unit = u64::try_from(encoding.unit()).unwrap();
            for border in [CUT_EVERY, 2 * CUT_EVERY, u64::from(READ_BLOCK)] {
                for length in [border - unit, border - 2 * unit, border] {
                    let line = "x".repeat(usize::try_from(length / unit).unwrap());
                    let file = encoding.encode(&format!("{line}\r\nnext"));
                    let rows = all_rows(&file, encoding);

                    check_touching(&file, &rows);
                    assert_eq!(rows.iter().filter(|row| !row.goes_on).count(), 2, "{length}");
                    let next = rows.last().unwrap();
                    assert_eq!((next.offset, next.text.as_str()), (length + 2 * unit, "next"));
                    // Both halves belong to the row that the line end ends.
                    let ended = rows[rows.len() - 2].offset;
                    for offset in length..length + 2 * unit {
                        assert_eq!(row_start(&file, encoding, offset), Ok(ended), "{offset}");
                    }
                    assert_eq!(rows_before(&file, encoding, size_of_file(&file), u32::MAX), Ok(rows));
                }
            }
        }
    }

    #[test]
    fn a_character_is_never_cut_in_two() {
        for (encoding, characters) in long_characters() {
            for shift in 0..4 {
                // Lines before it, so that the long one goes over a border of `READ_BLOCK` too.
                let mut file = encoding.encode(&format!(
                    "{}{}",
                    "0123456\n".repeat(5 * 1024 / encoding.unit()),
                    "x".repeat(shift)
                ));
                while file.len() < 80 * 1024 {
                    file.extend(characters.concat());
                }
                let rows = all_rows(&file, encoding);

                check_touching(&file, &rows);
                assert!(rows.iter().filter(|row| row.goes_on).count() >= 2);
                for row in &rows {
                    assert!(!row.text.contains('\u{fffd}'), "{} {shift} {row:?}", encoding.name());
                }
                assert!(joined(&file, encoding, &rows) == encoding.decode(&file), "{} {shift}", encoding.name());
                assert_eq!(rows_before(&Blocks::new(&file), encoding, size_of_file(&file), u32::MAX), Ok(rows));
            }
        }
    }

    #[test]
    fn a_line_without_ascii_for_longer_than_the_look_back_does_not_panic() {
        let gbk = named("GBK");
        for start in [b"".as_slice(), b"\xff", b"a\n", b"a\nb"] {
            let mut file = start.to_vec();
            file.extend(b"\xd6\xd0\xce\xc4".repeat(50 * 1024));
            let rows = all_rows(&file, gbk);

            check_touching(&file, &rows);
            assert_eq!(rows_before(&Blocks::new(&file), gbk, size_of_file(&file), u32::MAX), Ok(rows));
        }
    }

    /// Where nothing tells where a character starts, the pairs with fewer wrong characters are taken.
    #[test]
    fn a_line_without_ascii_is_paired_the_way_with_fewer_wrong_characters() {
        let euc_kr = named("EUC-KR");
        // The character starts at each odd place; read from an even one, `FE A4` is none.
        let mut file = b"a\nb".to_vec();
        file.extend(b"\xa4\xfe".repeat(100 * 1024));
        let rows = all_rows(&file, euc_kr);

        check_touching(&file, &rows);
        assert!(rows.iter().all(|row| !row.text.contains('\u{fffd}')));
        assert_eq!(rows.last().unwrap().offset % CUT_EVERY, CUT_EVERY - 1);
    }

    /// `5C` ends the character that `83` starts; after `85` the letter `A` is one of its own.
    #[test]
    fn an_ascii_byte_that_cannot_end_a_character_starts_one() {
        let shift_jis = named("Shift_JIS");
        let before = usize::try_from(CUT_EVERY).unwrap() - 1;
        for (pair, end) in [(b"\x83\x5c", CUT_EVERY - 1), (b"\x85A", CUT_EVERY)] {
            let file = [&vec![b' '; before], pair.as_slice(), b"b"].concat();
            let rows = all_rows(&file, shift_jis);

            assert_eq!(rows[0].end, end);
            assert_eq!(joined(&file, shift_jis, &rows), shift_jis.decode(&file));
        }
    }

    #[test]
    fn a_run_of_continuation_bytes_is_cut_where_it_is() {
        let file = vec![0x80; 20_000];
        let rows = all_rows(&file, UTF_8);

        assert_eq!(rows.iter().map(|row| row.end).collect::<Vec<_>>(), [CUT_EVERY, 2 * CUT_EVERY, 20_000]);
        // A first byte that does not reach the cut changes nothing.
        let mut file = file;
        file[usize::try_from(CUT_EVERY).unwrap() - 2] = 0xc3;
        assert_eq!(all_rows(&file, UTF_8)[0].end, CUT_EVERY);
    }

    #[test]
    fn a_lone_half_of_a_pair_is_one_wrong_character() {
        let at_cut = usize::try_from(CUT_EVERY).unwrap();
        for (encoding, high, low) in [
            (TextEncoding::UTF_16_LE, [0x3d, 0xd8], [0x00, 0xde]),
            (TextEncoding::UTF_16_BE, [0xd8, 0x3d], [0xde, 0x00]),
        ] {
            for half in [high, low] {
                for at in [at_cut - 2, at_cut] {
                    let mut file = encoding.encode(&"x".repeat(6_000));
                    file[at..at + 2].copy_from_slice(&half);
                    let rows = all_rows(&file, encoding);

                    assert_eq!(rows[0].end, CUT_EVERY);
                    let wrong: usize = rows.iter().map(|row| row.text.matches('\u{fffd}').count()).sum();
                    assert_eq!(wrong, 1);
                }
            }
        }
    }

    #[test]
    fn a_last_odd_byte_of_utf_16_is_one_wrong_character() {
        for encoding in [TextEncoding::UTF_16_LE, TextEncoding::UTF_16_BE] {
            let mut file = encoding.encode("ab\ncd");
            file.push(b'\n');

            assert_eq!(told(&all_rows(&file, encoding)), [(0, false, "ab"), (6, false, "cd\u{fffd}")]);
            for offset in 6..13 {
                assert_eq!(row_start(&file, encoding, offset), Ok(6));
            }
            assert_eq!(rows_before(&file, encoding, 11, 9), Ok(all_rows(&file, encoding)));

            // Alone after a cut it is a row.
            let mut file = encoding.encode(&"x".repeat(4_096));
            file.push(b'y');
            assert_eq!(told(&all_rows(&file, encoding))[1..], [(CUT_EVERY, true, "\u{fffd}")]);
        }
    }

    #[test]
    fn nothing_follows_the_last_odd_byte_of_utf_16() {
        for encoding in [TextEncoding::UTF_16_LE, TextEncoding::UTF_16_BE] {
            for text in ["", "ab\ncd", "ab\n"] {
                let mut file = encoding.encode(text);
                file.push(b'x');
                for offset in [size_of_file(&file), size_of_file(&file) + 1, u64::MAX] {
                    assert_eq!(rows_from(&file, encoding, offset, 9), Ok(Vec::new()), "{text:?} {offset}");
                }
            }
        }
    }

    #[test]
    fn a_line_feed_inside_a_utf_16_unit_is_no_line_end() {
        for encoding in [TextEncoding::UTF_16_LE, TextEncoding::UTF_16_BE] {
            let line = "\u{0a0a}\u{010a}\u{0a01}\u{0d0d}\u{0a00}\u{000b}";
            let file = encoding.encode(&format!("{line}\n{line}"));

            assert_eq!(told(&all_rows(&file, encoding)), [(0, false, line), (14, false, line)]);
            assert_eq!(row_start(&file, encoding, 13), Ok(0));
            assert_eq!(row_start(&file, encoding, 15), Ok(14));
        }
    }

    #[test]
    fn a_short_line_is_never_cut() {
        let cut_every = usize::try_from(CUT_EVERY).unwrap();
        for shift in 1..=cut_every {
            if shift % 97 != 0 && shift > 4 && shift < cut_every - 4 {
                continue;
            }
            // The line has 8 192 bytes, its line end among them.
            let file = [&vec![b'a'; shift - 1], b"\n".as_slice(), &vec![b'b'; cut_every - 1], b"\nc"].concat();
            let rows = all_rows(&file, UTF_8);

            assert_eq!(rows.len(), 3, "{shift}");
            assert!(rows.iter().all(|row| !row.goes_on));
        }
    }

    #[test]
    fn no_row_is_longer_than_sixteen_kib() {
        let long = usize::try_from(3 * ROW_BYTES).unwrap();
        let mut longest = 0;
        for shift in [0, 1, 2, 3, 4, 8_190, 8_191, 8_192, 8_193] {
            for end in ["", "\n", "\r\n", "\r"] {
                for length in [16_380, 16_381, 16_382, 16_383, 16_384, 16_385, long] {
                    let file =
                        format!("{}\n{}{end}", "a".repeat(shift), "é".repeat(length / 2) + &"b".repeat(length % 2));
                    let rows = all_rows(&file.into_bytes(), UTF_8);

                    longest = longest.max(rows.iter().map(|row| row.end - row.offset).max().unwrap());
                }
            }
        }
        assert_eq!(longest, ROW_BYTES);
    }

    #[test]
    fn never_prints_its_text() {
        let printed = format!("{:?}", all_rows(&b"secret\n".to_vec(), UTF_8));

        assert_eq!(printed, "[RawRow { offset: 0, end: 7, goes_on: false, text: 6 }]");
    }
}

mod positive {
    use super::*;

    #[test]
    fn reads_the_three_line_ends() {
        for encoding in all_encodings() {
            let file = encoding.encode("a\n\r\nb\r\rc\n\rd");
            let rows = all_rows(&file, encoding);

            let texts: Vec<&str> = rows.iter().map(|row| row.text.as_str()).collect();
            assert_eq!(texts, ["a", "", "b", "", "c", "", "d"], "{}", encoding.name());
            assert_eq!(rows_from(&file, encoding, rows[2].offset, 2), Ok(rows[2..4].to_vec()));
            assert_eq!(rows_before(&file, encoding, rows[5].offset, 2), Ok(rows[3..5].to_vec()));
        }
    }

    #[test]
    fn the_byte_order_mark_is_in_the_row_but_not_in_its_text() {
        for encoding in [UTF_8, TextEncoding::UTF_16_LE, TextEncoding::UTF_16_BE] {
            let file = encoding.encode("\u{feff}a\n\u{feff}b");
            let rows = all_rows(&file, encoding);

            assert_eq!(rows[0].offset, 0);
            assert_eq!(rows.iter().map(|row| row.text.as_str()).collect::<Vec<_>>(), ["a", "\u{feff}b"]);

            // A file of the mark alone is one empty row.
            let file = encoding.encode("\u{feff}");
            assert_eq!(told(&all_rows(&file, encoding)), [(0, false, "")]);
        }
        // The mark of another encoding is text.
        assert_eq!(all_rows(&b"\xef\xbb\xbfa".to_vec(), named("windows-1252"))[0].text, "ï»¿a");
    }

    #[test]
    fn a_file_with_no_line_end_is_cut_the_same_from_any_offset() {
        let file = "aé猫😀".repeat(5_000).into_bytes();
        let rows = all_rows(&file, UTF_8);
        let blocks = Blocks::new(&file);

        assert!(rows.len() > 5);
        assert!(rows.iter().skip(1).all(|row| row.goes_on) && !rows[0].goes_on);
        for row in &rows {
            for offset in (row.offset..row.offset + 6).chain(row.end - 6..row.end).chain([row.offset.midpoint(row.end)])
            {
                assert_eq!(row_start(&blocks, UTF_8, offset), Ok(row.offset), "{offset}");
            }
            assert_eq!(rows_from(&blocks, UTF_8, row.offset, 1), Ok(vec![row.clone()]));
            assert_eq!(rows_before(&blocks, UTF_8, row.end, 1), Ok(vec![row.clone()]));
        }
    }

    #[test]
    fn the_end_of_two_gigabytes_is_read_with_less_than_two_mib() {
        let file = Computed::new(TWO_GIB, |at| if at % 64 == 63 { b'\n' } else { b'x' });
        let rows = rows_before(&Blocks::new(&file), UTF_8, TWO_GIB, 256).unwrap();

        assert_eq!(rows.len(), 256);
        assert_eq!((rows[0].offset, rows[255].end), (TWO_GIB - 256 * 64, TWO_GIB));
        assert!(rows.iter().all(|row| row.text.len() == 63 && !row.goes_on));
        assert!(file.bytes_read.get() < TWO_MIB, "{}", file.bytes_read.get());
    }

    #[test]
    fn the_middle_of_a_line_of_two_gigabytes_too() {
        for encoding in [UTF_8, TextEncoding::UTF_16_LE, named("GBK"), named("windows-1251")] {
            // No byte below 0x30 anywhere: the look for a character's start goes as far back as it may.
            let file = Computed::new(TWO_GIB, |_| 0xd6);
            let blocks = Blocks::new(&file);
            let start = row_start(&blocks, encoding, TWO_GIB / 2 + 5).unwrap();
            assert_eq!(start, TWO_GIB / 2);
            let after = rows_from(&blocks, encoding, start, 32).unwrap();
            let before = rows_before(&blocks, encoding, start, 32).unwrap();

            assert_eq!((after.len(), before.len()), (32, 32));
            assert!(after.iter().chain(&before).all(|row| row.goes_on && row.end - row.offset == CUT_EVERY));
            assert!(file.bytes_read.get() < TWO_MIB, "{} {}", encoding.name(), file.bytes_read.get());
        }
    }
}

/// How many characters a text of [`valid_text`] has at most with no space among them: past `SYNC_BYTES` without a byte
/// below 0x30 the pairs of bytes are only guessed.
const CHARACTERS_ALONE: usize = 15_000;

/// A valid text of an encoding: parts of its own letters and line ends, each again and again.
fn valid_text() -> impl Strategy<Value = (TextEncoding, String)> {
    let parts = prop::collection::vec((any::<prop::sample::Index>(), 1..6_usize, 1..2_500_usize), 0..8);
    (prop::sample::select(all_encodings()), parts, any::<bool>()).prop_map(|(encoding, parts, marked)| {
        let letters: Vec<char> = sample(encoding).chars().collect();
        let mark = if marked && !encoding.byte_order_mark().is_empty() { "\u{feff}" } else { "" };
        let mut text = mark.to_owned();
        let mut alone = 0;
        for (from, length, times) in parts {
            let from = from.index(letters.len());
            let part: String = letters.iter().skip(from).take(length).collect();
            alone += length * times;
            if alone > CHARACTERS_ALONE {
                text.push(' ');
                alone = length * times;
            }
            text += &part.repeat(times);
        }
        (encoding, text)
    })
}

/// Any bytes: short pieces of them, each again and again, so that some lines are long enough to be cut.
fn any_bytes() -> impl Strategy<Value = Vec<u8>> {
    let piece = prop_oneof![
        prop::collection::vec(any::<u8>(), 1..40),
        prop::collection::vec(prop_oneof![0x30..0x40_u8, 0x80..=0xff_u8], 1..40),
    ];
    prop::collection::vec((piece, 1..700_usize), 0..6)
        .prop_map(|pieces| pieces.into_iter().flat_map(|(piece, times)| piece.repeat(times)).collect())
}

/// In gb18030 a first byte and a digit that nothing follows are one wrong character, but a wrong character and the digit
/// when a wrong byte follows; so what is cut from its wrong end may lose the digit.
fn without_wrong_digits(encoding: TextEncoding, text: &str) -> String {
    let four_bytes = ["GBK", "gb18030"].contains(&encoding.name());
    text.chars().filter(|&letter| !four_bytes || (letter != '\u{fffd}' && !letter.is_ascii_digit())).collect()
}

/// The starts of the rows of a valid text by the rule alone, from the whole text decoded; nothing of the code under test
/// is asked.
fn plain_row_starts(encoding: TextEncoding, file: &[u8]) -> Vec<u64> {
    let mut lengths = HashMap::new();
    let mut size = 0;
    // Each character with its place.
    let mut characters = Vec::new();
    for character in encoding.decode(file).chars() {
        characters.push((size, character));
        size += *lengths.entry(character).or_insert_with(|| size_of_file(&encoding.encode(&character.to_string())));
    }
    assert_eq!(size, size_of_file(file));

    let mut starts: BTreeSet<u64> = characters.first().map(|(start, _)| *start).into_iter().collect();
    for pair in characters.windows(2) {
        let [(_, character), (next, following)] = pair else { unreachable!() };
        if *character == '\n' || (*character == '\r' && *following != '\n') {
            starts.insert(*next);
        }
    }
    let ends: Vec<u64> = characters.iter().filter(|(_, it)| ['\n', '\r'].contains(it)).map(|(at, _)| *at).collect();
    for near in (1..).map(|times| times * 8_192).take_while(|near| *near < size) {
        if !ends.iter().any(|end| (near - 8_192..near).contains(end)) {
            let inside = characters.partition_point(|(start, _)| *start <= near) - 1;
            starts.insert(characters[inside].0);
        }
    }
    starts.into_iter().collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(192))]

    #[test]
    fn the_rows_start_where_the_rule_says((encoding, text) in valid_text()) {
        let file = encoding.encode(&text);
        let starts: Vec<u64> = all_rows(&file, encoding).iter().map(|row| row.offset).collect();

        prop_assert_eq!(starts, plain_row_starts(encoding, &file), "{}", encoding.name());
    }

    #[test]
    fn the_rows_joined_are_the_text((encoding, text) in valid_text()) {
        let file = encoding.encode(&text);
        let rows = all_rows(&file, encoding);

        check_touching(&file, &rows);
        let shown: String = rows.iter().map(|row| row.text.as_str()).collect();
        prop_assert!(shown == text.trim_start_matches('\u{feff}').replace(['\n', '\r'], ""), "{}", encoding.name());
    }

    #[test]
    fn rows_before_are_the_rows_from((encoding, text) in valid_text(), count in 1..9_u32) {
        let file = encoding.encode(&text);
        let blocks = Blocks::new(&file);
        let rows = all_rows(&file, encoding);

        prop_assert_eq!(&rows_before(&blocks, encoding, size_of_file(&file), u32::MAX).unwrap(), &rows);
        for (at, row) in rows.iter().enumerate().step_by(rows.len() / 40 + 1) {
            let from = at.saturating_sub(usize::try_from(count).unwrap() - 1);
            prop_assert_eq!(rows_before(&blocks, encoding, row.end, count).unwrap(), &rows[from..=at]);
            let to = rows.len().min(at + usize::try_from(count).unwrap());
            prop_assert_eq!(rows_from(&blocks, encoding, row.offset, count).unwrap(), &rows[at..to]);
        }
    }

    #[test]
    fn the_start_of_a_row_is_the_start_of_each_of_its_bytes((encoding, text) in valid_text()) {
        let file = encoding.encode(&text);
        let blocks = Blocks::new(&file);
        let rows = all_rows(&file, encoding);
        for row in rows.iter().step_by(rows.len() / 20 + 1) {
            let near = (row.offset..row.end).take(8).chain((row.offset..row.end).rev().take(8));
            for offset in near.chain((row.offset..row.end).step_by(997)) {
                prop_assert_eq!(row_start(&blocks, encoding, offset).unwrap(), row.offset);
            }
        }
    }

    #[test]
    fn rows_touch_and_end(file in any_bytes(), encoding in prop::sample::select(all_encodings()), offset in any::<u64>()) {
        let rows = all_rows(&file, encoding);

        check_touching(&file, &rows);
        prop_assert_eq!(&rows_before(&Blocks::new(&file), encoding, size_of_file(&file), u32::MAX).unwrap(), &rows);
        // A place that starts no row is no panic either.
        let offset = offset % (size_of_file(&file) + 3);
        for row in rows_from(&file, encoding, offset, 3).unwrap().iter().chain(&rows_before(&file, encoding, offset, 3).unwrap()) {
            prop_assert!(row.offset < row.end && row.end <= size_of_file(&file));
        }
    }

    /// The plain reference: the whole decoded at once.
    #[test]
    fn any_bytes_are_cut_where_the_decoder_starts_a_character(
        file in any_bytes(),
        encoding in prop::sample::select(all_encodings()),
    ) {
        let rows = all_rows(&file, encoding);
        let whole = encoding.decode(&file);

        let (joined, whole) =
            (without_wrong_digits(encoding, &joined(&file, encoding, &rows)), without_wrong_digits(encoding, &whole));
        prop_assert!(joined == whole, "{}", encoding.name());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// Every encoding of the list, forward and back; nothing comes after the last page.
    #[test]
    fn small_pages_give_the_rows_of_one_call(file in any_bytes(), count in 1..40_u32) {
        for encoding in all_encodings() {
            let blocks = Blocks::new(&file);
            let rows = all_rows(&file, encoding);

            let mut forward = Vec::new();
            let mut at = 0;
            // One page more than there may be: a page that never comes to an end fails instead of going on.
            for _ in 0..=rows.len() {
                let page = rows_from(&blocks, encoding, at, count).unwrap();
                let Some(last) = page.last() else { break };
                at = last.end;
                forward.extend(page);
            }
            prop_assert!(forward == rows, "{} forward", encoding.name());
            prop_assert_eq!(rows_from(&blocks, encoding, at, count).unwrap(), Vec::new());

            let mut back = Vec::new();
            let mut at = size_of_file(&file);
            for _ in 0..=rows.len() {
                let page = rows_before(&blocks, encoding, at, count).unwrap();
                let Some(first) = page.first() else { break };
                at = first.offset;
                back.extend(page.into_iter().rev());
            }
            back.reverse();
            prop_assert!(back == rows, "{} back", encoding.name());
            prop_assert_eq!(rows_before(&blocks, encoding, at, count).unwrap(), Vec::new());
        }
    }
}
