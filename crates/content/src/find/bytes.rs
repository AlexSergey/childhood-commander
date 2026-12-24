//! Bytes, or a text as an encoding writes it, found wherever they are in a file.

use std::fmt::Write as _;
use std::ops::Range;

use commander_core::{ContentError, FindHow, FindQuery, HexRow, TextPoint};
use regex::bytes::{Regex, RegexBuilder};

use super::pattern::problem_of;
use super::{FIND_BLOCK, FindProblem, FindStep, REGEX_SIZE, WINDOW_MARKS};
use crate::bytes::Bytes;
use crate::encodings::TextEncoding;

/// The most bytes that are searched for: as many as the longest text a field takes has in any encoding. It bounds what
/// is read beside a block, and what the marks of a window cost.
const PATTERN_BYTES: usize = 4 * 1024;

/// How many bytes are looked through at most between two questions whether to go on, and at once on the way back.
const PART: usize = 64 * 1024;

/// Bytes to be found, each character of a text in all the ways it is written.
pub(super) struct BytePattern {
    regex: Regex,
    /// The length of the longest match.
    longest: usize,
}

impl BytePattern {
    pub(super) fn new(query: &FindQuery, encoding: TextEncoding) -> Result<Self, FindProblem> {
        if query.text.is_empty() {
            return Err(FindProblem::Empty);
        }
        let mut pattern = String::new();
        let mut longest = 0;
        for ways in ways_of(query, encoding) {
            let ways = ways?;
            longest += ways.iter().map(Vec::len).max().unwrap_or_default();
            if longest > PATTERN_BYTES {
                return Err(FindProblem::TooLarge);
            }
            let written: Vec<String> = ways.iter().map(|way| escaped(way)).collect();
            // Writing to a string never fails.
            let _ = write!(pattern, "(?:{})", written.join("|"));
        }
        if longest == 0 {
            return Err(FindProblem::BadBytes);
        }
        let mut builder = RegexBuilder::new(&pattern);
        builder.unicode(false).size_limit(REGEX_SIZE).dfa_size_limit(REGEX_SIZE);
        Ok(Self { regex: builder.build().map_err(|error| problem_of(&error))?, longest })
    }

    pub(super) fn step(
        &self,
        bytes: &dyn Bytes,
        from: u64,
        back: bool,
        go_on: &mut dyn FnMut() -> bool,
    ) -> Result<FindStep, ContentError> {
        let size = bytes.size();
        let from = from.min(size);
        let (start, end) = if back {
            (from.saturating_sub(FIND_BLOCK), from)
        } else {
            (from, from.saturating_add(FIND_BLOCK).min(size))
        };
        if start == end {
            return Ok(FindStep::End);
        }
        // A match that starts before the end may end after it.
        let read = bytes.read_at(start, length(end - start).saturating_add(self.beside()))?;
        let starts = usize::try_from(end - start).unwrap_or(usize::MAX).min(read.len());
        let mut parts: Vec<Range<usize>> =
            (0..starts).step_by(PART).map(|part| part..starts.min(part + PART)).collect();
        if back {
            parts.reverse();
        }
        for part in parts {
            if !go_on() {
                return Ok(FindStep::Stopped);
            }
            let mut starts = self.starts_in(&read, part);
            let mut met = starts.next();
            if back {
                // Each byte may begin a match, and the last one is wanted.
                for later in starts {
                    if !go_on() {
                        return Ok(FindStep::Stopped);
                    }
                    met = Some(later);
                }
            }
            if let Some(found) = met {
                let place = |at: usize| TextPoint { offset: start.saturating_add(widened(at)), column: 0 };
                return Ok(FindStep::Found { from: place(found.start), to: place(found.end) });
            }
        }
        let is_over = if back { start == 0 } else { end == size || widened(read.len()) < end - start };
        let next = if back { start } else { end };
        Ok(if is_over { FindStep::End } else { FindStep::GoOn { from: TextPoint { offset: next, column: 0 } } })
    }

    pub(super) fn mark(&self, bytes: &dyn Bytes, rows: &mut [HexRow]) -> Result<(), ContentError> {
        let Some(start) = rows.first().map(|row| row.offset) else { return Ok(()) };
        let shown: usize = rows.iter().map(|row| row.bytes.len()).sum();
        let before = start.min(u64::from(self.beside()));
        let read = |offset, len| if len == 0 { Ok(Vec::new()) } else { bytes.read_at(offset, len) };
        let mut seen = read(start - before, length(before))?;
        let skipped = seen.len();
        seen.extend(rows.iter().flat_map(|row| &row.bytes));
        let end = start.saturating_add(widened(shown));
        if end < bytes.size() {
            seen.extend(read(end, self.beside())?);
        }
        let mut joined: Vec<Range<usize>> = Vec::new();
        for found in self.starts_in(&seen, 0..skipped + shown) {
            match joined.last_mut() {
                Some(last) if found.start < last.end => last.end = last.end.max(found.end),
                _ => joined.push(found),
            }
        }
        let mut left = WINDOW_MARKS;
        let mut row_start = skipped;
        for row in rows {
            let row_end = row_start + row.bytes.len();
            let first = joined.partition_point(|found| found.end <= row_start);
            let over = joined.iter().skip(first).take_while(|found| found.start < row_end).take(left);
            let column = |at: usize| u8::try_from(at.clamp(row_start, row_end) - row_start).unwrap_or(u8::MAX);
            row.marks = over.map(|found| [column(found.start), column(found.end)]).collect();
            left -= row.marks.len();
            row_start = row_end;
        }
        Ok(())
    }

    /// The matches that start in a part of `bytes`, each from the first place after the start of the one before.
    fn starts_in<'a>(&'a self, bytes: &'a [u8], part: Range<usize>) -> impl Iterator<Item = Range<usize>> + 'a {
        let seen = bytes.get(..part.end.saturating_add(self.longest - 1)).unwrap_or(bytes);
        let mut from = part.start;
        std::iter::from_fn(move || {
            let found = (from < part.end).then(|| self.regex.find_at(seen, from)).flatten()?;
            from = found.start() + 1;
            (found.start() < part.end).then(|| found.range())
        })
    }

    /// How many bytes beside others a match that reaches into them may have.
    fn beside(&self) -> u32 {
        u32::try_from(self.longest - 1).unwrap_or(u32::MAX)
    }
}

/// The bytes of each part of a query, in every way they are written.
fn ways_of<'a>(
    query: &'a FindQuery,
    encoding: TextEncoding,
) -> Box<dyn Iterator<Item = Result<Vec<Vec<u8>>, FindProblem>> + 'a> {
    match query.how {
        FindHow::Bytes => Box::new(query.text.split_whitespace().map(|digits| Ok(vec![pairs(digits)?]))),
        FindHow::Text | FindHow::Regex => Box::new(query.text.chars().map(move |character| {
            let ways = cases_of(character, query.match_case, encoding);
            if ways.is_empty() { Err(FindProblem::NotInEncoding) } else { Ok(ways) }
        })),
    }
}

/// The bytes of pairs of digits.
fn pairs(digits: &str) -> Result<Vec<u8>, FindProblem> {
    let digit = |of: &u8| char::from(*of).to_digit(16).and_then(|digit| u8::try_from(digit).ok());
    let pair = |pair: &[u8]| match pair {
        [high, low] => Some(digit(high)? * 16 + digit(low)?),
        _ => None,
    };
    digits.as_bytes().chunks(2).map(pair).collect::<Option<_>>().ok_or(FindProblem::BadBytes)
}

/// The bytes of a character and, unless the case counts, of the same one in the other case, as far as the encoding has
/// them.
fn cases_of(character: char, match_case: bool, encoding: TextEncoding) -> Vec<Vec<u8>> {
    let mut cases = vec![character];
    if !match_case {
        // A character whose other case is more than one has none here.
        cases.extend(Some(character.to_lowercase()).filter(|case| case.len() == 1).into_iter().flatten());
        cases.extend(Some(character.to_uppercase()).filter(|case| case.len() == 1).into_iter().flatten());
    }
    let mut ways: Vec<Vec<u8>> = Vec::new();
    for way in cases.into_iter().filter_map(|case| encoding.write(case)) {
        if !ways.contains(&way) {
            ways.push(way);
        }
    }
    ways
}

fn escaped(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut pattern, byte| {
        let _ = write!(pattern, r"\x{byte:02x}");
        pattern
    })
}

/// A length to read, of one that is small.
fn length(of: u64) -> u32 {
    u32::try_from(of).unwrap_or(u32::MAX)
}

fn widened(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use commander_core::{ContentError, FindHow, FindQuery, HexRow, TextPoint};
    use proptest::prelude::*;

    use crate::bytes::Bytes;
    use crate::bytes::recorded::{Broken, Computed};
    use crate::encodings::TextEncoding;
    use crate::find::{FIND_BLOCK, FindProblem, FindStep, Finder, WINDOW_MARKS};
    use crate::hex::hex_rows;

    use super::{PART, widened};

    fn named(name: &str) -> TextEncoding {
        TextEncoding::named(name).unwrap()
    }

    fn query(text: &str, how: FindHow) -> FindQuery {
        FindQuery { text: text.to_owned(), how, match_case: false, whole_words: false }
    }

    fn of_bytes(text: &str) -> Result<Finder, FindProblem> {
        Finder::bytes(&query(text, FindHow::Bytes), TextEncoding::UTF_8)
    }

    fn of_text(text: &str, encoding: TextEncoding) -> Result<Finder, FindProblem> {
        Finder::bytes(&query(text, FindHow::Text), encoding)
    }

    fn at(offset: u64) -> TextPoint {
        TextPoint { offset, column: 0 }
    }

    /// `step` from `from`, told to stop when it asks for the `most`th time; how often it asked.
    fn stopped_at(file: &dyn Bytes, from: u64, back: bool, most: usize) -> (FindStep, usize) {
        let mut asked = 0;
        let mut go_on = || {
            asked += 1;
            asked < most
        };
        let step = of_bytes("61").unwrap().step(file, at(from), back, &mut go_on).unwrap();
        (step, asked)
    }

    /// The first match met from `from`, block after block: its first byte and the one after its last.
    fn next(finder: &Finder, file: &dyn Bytes, mut from: u64, back: bool) -> Option<(u64, u64)> {
        loop {
            match finder.step(file, at(from), back, &mut || true).unwrap() {
                FindStep::Found { from, to } => {
                    assert_eq!((from.column, to.column), (0, 0));
                    return Some((from.offset, to.offset));
                }
                FindStep::GoOn { from: next } => {
                    assert!(if back { next.offset < from } else { next.offset > from }, "{next:?} after {from}");
                    from = next.offset;
                }
                FindStep::End => return None,
                FindStep::Stopped => unreachable!("nothing stops it"),
            }
        }
    }

    /// Where each match of `file` starts, in the order they are met.
    fn all(finder: &Finder, file: &dyn Bytes, back: bool) -> Vec<u64> {
        let mut from = if back { u64::MAX } else { 0 };
        std::iter::from_fn(|| {
            let (met, _) = next(finder, file, from, back)?;
            from = if back { met } else { met + 1 };
            Some(met)
        })
        .collect()
    }

    fn marked(finder: &Finder, file: &dyn Bytes, offset: u64, count: u32) -> Vec<Vec<[u8; 2]>> {
        let mut rows = hex_rows(file, offset, count).unwrap();
        finder.mark_bytes(file, &mut rows).unwrap();
        rows.into_iter().map(|row| row.marks).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn refuses_half_a_byte() {
            for text in ["4D5", "4", "4 D", "4D 5", "4D5 A9"] {
                assert_eq!(of_bytes(text).err(), Some(FindProblem::BadBytes), "{text}");
            }
        }

        #[test]
        fn refuses_what_is_no_digit() {
            for text in ["4G", "0x", "0x4D", "+4", "é", "4D,5A", "４D"] {
                assert_eq!(of_bytes(text).err(), Some(FindProblem::BadBytes), "{text}");
            }
        }

        #[test]
        fn refuses_no_bytes_at_all() {
            assert_eq!(of_bytes(" ").err(), Some(FindProblem::BadBytes));
            assert_eq!(of_bytes("").err(), Some(FindProblem::Empty));
            assert_eq!(of_text("", TextEncoding::UTF_8).err(), Some(FindProblem::Empty));
        }

        #[test]
        fn a_text_the_encoding_cannot_write_is_refused() {
            for (text, encoding) in [("猫", "windows-1251"), ("aї", "KOI8-R"), ("é", "windows-1251")] {
                assert_eq!(of_text(text, named(encoding)).err(), Some(FindProblem::NotInEncoding), "{text}");
            }
        }

        #[test]
        fn a_pattern_longer_than_any_field_takes_is_refused() {
            assert_eq!(of_bytes(&"00".repeat(4_097)).err(), Some(FindProblem::TooLarge));
            assert_eq!(of_text(&"é".repeat(2_049), TextEncoding::UTF_8).err(), Some(FindProblem::TooLarge));
            assert!(of_bytes(&"00".repeat(4_096)).is_ok());
        }

        #[test]
        fn a_step_reads_little_more_than_a_block() {
            let file = Computed::new(1 << 40, |_| 7);
            let finder = of_bytes("4D 5A 90").unwrap();
            for (from, back, goes_on) in
                [(1 << 33, false, (1 << 33) + FIND_BLOCK), (1 << 33, true, (1 << 33) - FIND_BLOCK)]
            {
                file.bytes_read.set(0);

                let step = finder.step(&file, at(from), back, &mut || true);
                assert_eq!(step, Ok(FindStep::GoOn { from: at(goes_on) }));
                assert_eq!(file.bytes_read.get(), FIND_BLOCK + 2);
            }
        }

        #[test]
        fn a_step_told_to_stop_knows_nothing() {
            let file = b"abc".to_vec();
            for back in [false, true] {
                let from = if back { 3 } else { 0 };
                let step = of_bytes("62").unwrap().step(&file, at(from), back, &mut || false);

                assert_eq!(step, Ok(FindStep::Stopped));
            }
        }

        #[test]
        fn a_part_full_of_matches_is_left_on_the_way_back_when_told_to_stop() {
            let file = vec![b'a'; PART];

            assert_eq!(stopped_at(&file, widened(PART), true, 1_000), (FindStep::Stopped, 1_000));
            // The other way the first match ends the step.
            let first = FindStep::Found { from: at(0), to: at(1) };
            assert_eq!(stopped_at(&file, 0, false, 1_000), (first, 1));
        }

        #[test]
        fn a_failed_read_is_the_callers_error() {
            let file = Broken { file: vec![7; 64], size: 64, until: Cell::new(40), fails: true };
            let finder = of_bytes("07 08").unwrap();

            assert_eq!(finder.step(&file, at(0), false, &mut || true), Err(ContentError::Changed));
            let mut rows = hex_rows(&file, 16, 1).unwrap();
            file.until.set(0);
            assert_eq!(finder.mark_bytes(&file, &mut rows), Err(ContentError::Changed));
        }

        #[test]
        fn a_file_that_ended_sooner_ends_the_search() {
            let file = Broken { file: vec![7; 64], size: 3 * FIND_BLOCK, until: Cell::new(40), fails: false };

            assert_eq!(of_bytes("08").unwrap().step(&file, at(0), false, &mut || true), Ok(FindStep::End));
        }

        #[test]
        fn nothing_is_found_where_nothing_is() {
            let finder = of_bytes("4D").unwrap();
            for back in [false, true] {
                assert_eq!(all(&finder, &Vec::new(), back), Vec::<u64>::new());
                assert_eq!(all(&finder, &b"abc".to_vec(), back), Vec::<u64>::new());
            }
            assert_eq!(next(&finder, &b"M".to_vec(), 1, false), None);
            assert_eq!(next(&finder, &b"M".to_vec(), 0, true), None);
        }

        #[test]
        fn marks_no_more_than_a_window_may_have() {
            let file = vec![0; 4_096];
            let marks = marked(&of_bytes("00").unwrap(), &file, 0, 256);

            assert_eq!(marks.iter().map(Vec::len).sum::<usize>(), WINDOW_MARKS);
            assert_eq!(marks[0].len(), 16);
        }

        #[test]
        fn marks_read_only_the_bytes_beside() {
            let file = Computed::new(1 << 40, |_| 7);
            for (text, beside) in [("4D 5A 90", 4), ("4D", 0)] {
                let mut rows = hex_rows(&file, 1 << 33, 256).unwrap();
                file.bytes_read.set(0);
                of_bytes(text).unwrap().mark_bytes(&file, &mut rows).unwrap();

                assert_eq!(file.bytes_read.get(), beside, "{text}");
            }
        }

        #[test]
        fn no_rows_have_no_marks() {
            assert_eq!(of_bytes("4D").unwrap().mark_bytes(&Vec::new(), &mut []), Ok(()));
        }

        #[test]
        fn never_prints_what_is_searched_for() {
            let printed = format!("{:?}", of_text("secret", TextEncoding::UTF_8).unwrap());

            assert!(!printed.contains("secret") && !printed.contains("73"), "{printed}");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn reads_pairs_with_or_without_spaces() {
            let file = b"..MZ\x90".to_vec();
            for text in ["4D 5A 90", "4d5a90", " 4D5a  90 ", "4D\t5A90"] {
                assert_eq!(all(&of_bytes(text).unwrap(), &file, false), [2], "{text}");
            }
        }

        /// The needle at each place about the border of the first block, for the ways that begin at an end of the file.
        #[test]
        fn a_match_over_a_blocks_border_is_found_once() {
            let finder = of_bytes("4D 5A 90").unwrap();
            let size = 2 * FIND_BLOCK;
            for border in [FIND_BLOCK, size - FIND_BLOCK] {
                for start in border - 4..=border + 1 {
                    let byte = |at: u64| match at.checked_sub(start) {
                        Some(0) => 0x4d,
                        Some(1) => 0x5a,
                        Some(2) => 0x90,
                        _ => 7,
                    };
                    let file = Computed::new(size, byte);

                    assert_eq!(all(&finder, &file, false), [start]);
                    assert_eq!(all(&finder, &file, true), [start]);
                }
            }
        }

        #[test]
        fn a_match_at_the_very_end_is_found() {
            let file = b"abcMZ".to_vec();
            let finder = of_bytes("4D5A").unwrap();

            assert_eq!(next(&finder, &file, 0, false), Some((3, 5)));
            assert_eq!(next(&finder, &file, u64::MAX, true), Some((3, 5)));
            assert_eq!(next(&finder, &file, 5, true), Some((3, 5)));
        }

        #[test]
        fn overlapping_matches_are_each_met() {
            let file = b"xaaaa".to_vec();
            let finder = of_bytes("61 61").unwrap();

            assert_eq!(all(&finder, &file, false), [1, 2, 3]);
            assert_eq!(all(&finder, &file, true), [3, 2, 1]);
            assert_eq!(marked(&finder, &file, 0, 1), [vec![[1, 5]]]);
        }

        #[test]
        fn a_place_above_two_to_the_53_is_exact() {
            let start = (1 << 53) + 1;
            let file = Computed::new(u64::MAX, |at| u8::from(at == start));
            let finder = of_bytes("01").unwrap();

            assert_eq!(next(&finder, &file, start - 5, false), Some((start, start + 1)));
            assert_eq!(next(&finder, &file, start + 5, true), Some((start, start + 1)));
        }

        #[test]
        fn finds_a_text_in_either_case() {
            for encoding in [named("windows-1251"), TextEncoding::UTF_16_LE, TextEncoding::UTF_8] {
                let file = encoding.encode("да ЩАСТЯ щастя Щастя");
                let start = |text: &str| u64::try_from(encoding.encode(text).len()).unwrap();
                let places = [start("да "), start("да ЩАСТЯ "), start("да ЩАСТЯ щастя ")];

                assert_eq!(all(&of_text("щаСТя", encoding).unwrap(), &file, false), places);
                let exact = FindQuery { match_case: true, ..query("щастя", FindHow::Text) };
                assert_eq!(all(&Finder::bytes(&exact, encoding).unwrap(), &file, false), places[1..2]);
            }
        }

        #[test]
        fn a_capital_the_encoding_has_not_is_left_out() {
            // Windows-1252 has no capital of the micro sign.
            let finder = of_text("µ", named("windows-1252")).unwrap();

            assert_eq!(all(&finder, &b"a\xb5".to_vec(), false), [1]);
        }

        /// A word and a regular expression are nothing to bytes.
        #[test]
        fn whole_words_and_an_expression_are_a_text() {
            let words = FindQuery { whole_words: true, ..query("cat", FindHow::Text) };
            assert_eq!(all(&Finder::bytes(&words, TextEncoding::UTF_8).unwrap(), &b"concat".to_vec(), false), [3]);
            let regex = query("a.", FindHow::Regex);
            assert_eq!(all(&Finder::bytes(&regex, TextEncoding::UTF_8).unwrap(), &b"ab a.".to_vec(), false), [3]);
        }

        #[test]
        fn a_text_takes_bytes_as_a_text() {
            let finder = Finder::text(&query("4D 5A", FindHow::Bytes), TextEncoding::UTF_8).unwrap();

            assert_eq!(finder.marks("MZ is 4d 5a"), [[6, 11]]);
        }

        #[test]
        fn marks_a_match_over_two_rows() {
            let mut file = vec![7; 48];
            file[14..18].copy_from_slice(b"MZMZ");

            assert_eq!(marked(&of_bytes("4D5A4D5A").unwrap(), &file, 0, 3), [vec![[14, 16]], vec![[0, 2]], vec![]]);
        }

        #[test]
        fn marks_a_match_that_began_before_the_window() {
            let mut file = vec![7; 48];
            file[14..18].copy_from_slice(b"MZMZ");
            file[30..34].copy_from_slice(b"MZMZ");

            assert_eq!(marked(&of_bytes("4D5A4D5A").unwrap(), &file, 16, 1), [vec![[0, 2], [14, 16]]]);
        }

        #[test]
        fn marks_beside_each_other_are_two() {
            assert_eq!(marked(&of_bytes("6162").unwrap(), &b"ababx".to_vec(), 0, 1), [vec![[0, 2], [2, 4]]]);
        }
    }

    /// Where `needle` starts in `file`, looked for at each place.
    fn plain(file: &[u8], needle: &[u8]) -> Vec<u64> {
        file.windows(needle.len())
            .enumerate()
            .filter(|(_, part)| *part == needle)
            .map(|(at, _)| u64::try_from(at).unwrap())
            .collect()
    }

    proptest! {
        // Each case looks through a block and more.
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn finds_what_a_plain_look_through_all_finds(
            file in proptest::collection::vec(0..3_u8, 0..200),
            needle in proptest::collection::vec(0..3_u8, 1..5),
            shift in 0..4_u64,
        ) {
            let finder = of_bytes(&crate::hex::hex_text(&needle)).unwrap();
            let expected = plain(&file, &needle);
            // The bytes about the border of a block, the rest of it empty.
            let start = FIND_BLOCK - 100 - shift;
            let length = u64::try_from(file.len()).unwrap();
            let whole = Computed::new(start + length, |at| {
                at.checked_sub(start).map_or(9, |at| file[usize::try_from(at).unwrap()])
            });
            let far: Vec<u64> = expected.iter().map(|at| at + start).collect();
            let turned = |places: &[u64]| places.iter().rev().copied().collect::<Vec<_>>();

            prop_assert_eq!(&all(&finder, &file, false), &expected);
            prop_assert_eq!(all(&finder, &file, true), turned(&expected));
            if let Some(first) = far.first() {
                prop_assert_eq!(next(&finder, &whole, 0, false).map(|(from, _)| from), Some(*first));
                prop_assert_eq!(next(&finder, &whole, u64::MAX, true).map(|(from, _)| from), far.last().copied());
            }
            let mut rows: Vec<HexRow> = hex_rows(&file, 0, 256).unwrap();
            finder.mark_bytes(&file, &mut rows).unwrap();
            for row in rows {
                for at in 0..u8::try_from(row.bytes.len()).unwrap() {
                    let place = row.offset + u64::from(at);
                    let size = u64::try_from(needle.len()).unwrap();
                    let is_found = expected.iter().any(|from| (*from..from + size).contains(&place));
                    let is_marked = row.marks.iter().any(|[from, to]| (*from..*to).contains(&at));

                    prop_assert_eq!(is_marked, is_found, "{}", place);
                }
            }
        }
    }
}
