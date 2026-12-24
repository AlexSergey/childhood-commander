use std::cell::Cell;

use commander_core::FindHow;
use proptest::prelude::*;

use super::*;
use crate::bytes::Blocks;
use crate::bytes::recorded::{Broken, Computed};
use crate::rows::{ROW_BYTES, rows_from};

const UTF_8: TextEncoding = TextEncoding::UTF_8;
/// A long line is cut near the multiples of this.
const CUT: usize = 8 * 1024;
const START: TextPoint = TextPoint { offset: 0, column: 0 };
const END: TextPoint = TextPoint { offset: u64::MAX, column: 0 };

fn named(name: &str) -> TextEncoding {
    TextEncoding::named(name).unwrap()
}

fn query(text: &str) -> FindQuery {
    FindQuery { text: text.to_owned(), how: FindHow::Text, match_case: false, whole_words: false }
}

fn pattern(text: &str) -> FindQuery {
    FindQuery { how: FindHow::Regex, ..query(text) }
}

fn finder(query: &FindQuery) -> Finder {
    Finder::text(query, UTF_8).unwrap()
}

fn marks(query: &FindQuery, text: &str) -> Vec<[u32; 2]> {
    finder(query).marks(text)
}

fn size_of(file: &[u8]) -> u64 {
    u64::try_from(file.len()).unwrap()
}

fn rows_of(file: &Vec<u8>, encoding: TextEncoding) -> Vec<RawRow> {
    rows_from(&Blocks::new(file), encoding, 0, u32::MAX).unwrap()
}

fn point(offset: u64, column: u32) -> TextPoint {
    TextPoint { offset, column }
}

/// The first match met from `from`, block after block.
fn next(finder: &Finder, file: &dyn Bytes, mut from: TextPoint, back: bool) -> Option<(TextPoint, TextPoint)> {
    loop {
        match finder.step(file, from, back, &mut || true).unwrap() {
            FindStep::Found { from, to } => return Some((from, to)),
            FindStep::GoOn { from: next } => {
                let is_further = if back { next.offset < from.offset } else { next.offset > from.offset };
                assert!(is_further, "{next:?} after {from:?}");
                from = next;
            }
            FindStep::End => return None,
            FindStep::Stopped => unreachable!("nothing stops it"),
        }
    }
}

/// Every match of `file`, in the order they are met.
fn all(finder: &Finder, file: &dyn Bytes, back: bool) -> Vec<(TextPoint, TextPoint)> {
    let mut from = if back { END } else { START };
    std::iter::from_fn(|| {
        let met = next(finder, file, from, back)?;
        from = if back { met.0 } else { met.1 };
        Some(met)
    })
    .collect()
}

/// A text and what surrounds it in an encoding; `Shift_JIS` has the second bytes that look like `\`.
fn needles() -> [(TextEncoding, &'static str, &'static str); 3] {
    [(UTF_8, "иgла😀", "x"), (TextEncoding::UTF_16_LE, "иgла😀", "x"), (named("Shift_JIS"), "表gソ\\能", "x")]
}

mod negative {
    use super::*;

    #[test]
    fn an_empty_query_is_refused() {
        for query in [query(""), pattern("")] {
            assert_eq!(Finder::text(&query, UTF_8).err(), Some(FindProblem::Empty));
        }
    }

    #[test]
    fn a_pattern_that_does_not_compile_is_refused() {
        for text in ["(", "a)(b", "[a", "*", r"\", r"(a)\1", "(?=a)", r"\p{Nothing}"] {
            for whole_words in [false, true] {
                let query = FindQuery { whole_words, ..pattern(text) };
                assert_eq!(Finder::text(&query, UTF_8).err(), Some(FindProblem::BadPattern), "{text}");
            }
        }
    }

    #[test]
    fn a_pattern_too_large_is_told_from_a_wrong_one() {
        for text in ["a{5}{5}{5}{5}{5}{5}{5}{5}{5}", r"\w{400}"] {
            for whole_words in [false, true] {
                let query = FindQuery { whole_words, ..pattern(text) };
                assert_eq!(Finder::text(&query, UTF_8).err(), Some(FindProblem::TooLarge), "{text}");
            }
        }
        assert_eq!(Finder::text(&pattern(&"(".repeat(2_000)), UTF_8).err(), Some(FindProblem::BadPattern));
        let nested = format!("{}a{}", "(".repeat(2_000), ")".repeat(2_000));
        assert_eq!(Finder::text(&pattern(&nested), UTF_8).err(), Some(FindProblem::TooLarge));
    }

    #[test]
    fn a_step_asks_whether_to_go_on_at_each_row_and_each_restart() {
        // An expression that may match nothing is started again at each character.
        for (query, file, least) in [
            (query("x"), "a\n".repeat(500), 500),
            (pattern("(.*x)?"), "a".repeat(1_000), 1_000),
            (pattern("a"), "a".repeat(20), 1),
        ] {
            for back in [false, true] {
                let asked = Cell::new(0);
                let mut go_on = || {
                    asked.set(asked.get() + 1);
                    true
                };
                let from = if back { END } else { START };
                finder(&query).step(&file.clone().into_bytes(), from, back, &mut go_on).unwrap();
                assert!(asked.get() >= least, "{} for {query:?}", asked.get());
            }
        }
    }

    #[test]
    fn a_step_told_to_stop_searches_no_further() {
        for query in [query("x"), pattern("(.*x)?")] {
            for back in [false, true] {
                let left = Cell::new(10);
                let mut go_on = || {
                    assert!(left.get() > 0, "asked again after the no");
                    left.set(left.get() - 1);
                    left.get() > 0
                };
                // Enough rows and characters for both; the only match is at the far end.
                let file = format!("x{}x", "aaaa\n".repeat(200)).into_bytes();
                let from = if back { point(size_of(&file) - 1, 0) } else { point(6, 0) };
                let step = finder(&query).step(&file, from, back, &mut go_on).unwrap();
                assert_eq!((step, left.get()), (FindStep::Stopped, 0));
            }
        }
    }

    #[test]
    fn a_window_has_no_more_marks_once_its_work_is_done() {
        let long = "a".repeat(CUT - 2);
        let file = format!("ax\n{}ax\n", format!("{long}\n").repeat(16)).into_bytes();
        let rows = rows_of(&file, UTF_8);
        let asked = Cell::new(0_usize);
        let mut go_on = || {
            asked.set(asked.get() + 1);
            true
        };

        let marks = finder(&pattern("(.*x)?")).row_marks(None, &rows, None, &mut go_on);

        assert_eq!((marks.len(), &marks[0], &marks[rows.len() - 1]), (rows.len(), &vec![[0, 2]], &vec![]));
        assert!(asked.get() < 3 * CUT, "{} of {}", asked.get(), 16 * CUT);
    }

    #[test]
    fn a_long_line_has_every_mark_of_an_expression_with_many_pieces() {
        let id = "550e8400-e29b-41d4-a716-446655440000";
        let rows = rows_of(&format!("\"{id}\",").repeat(3_000).into_bytes(), UTF_8);

        let marks =
            finder(&pattern("[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}")).row_marks(None, &rows, None, &mut || true);

        assert_eq!(marks.iter().map(Vec::len).sum::<usize>(), WINDOW_MARKS);
    }

    /// How often the expression is run for the marks of `rows`.
    fn runs(query: &FindQuery, rows: &[RawRow]) -> usize {
        let runs = Cell::new(0);
        finder(query).row_marks(None, rows, None, &mut || {
            runs.set(runs.get() + 1);
            true
        });
        runs.get()
    }

    #[test]
    fn a_larger_expression_is_run_less_often_for_the_marks_of_a_window() {
        let rows = rows_of(&format!("{}\n", "ж".repeat(CUT / 2 - 1)).repeat(64).into_bytes(), UTF_8);

        let small = runs(&pattern(r"(?:.*[xyz]\b)?"), &rows);

        for (large, times) in
            [(r"(?:.*\w{20}[xyz]\b)?", 4), (r"(?:.*ж.{250}[xyz]\b)?", 40), (r"(?:.*[а-я].{500}[xyz]\b)?", 80)]
        {
            let large = runs(&pattern(large), &rows);
            assert!((1..=small / times).contains(&large), "{large} of {small}");
        }
    }

    /// What it takes to look at once is told by none of these at a glance.
    #[test]
    fn an_expression_that_hides_its_size_is_run_no_more_often() {
        let rows = rows_of(&format!("{}\n", "ж".repeat(CUT / 2 - 1)).repeat(64).into_bytes(), UTF_8);
        let small = runs(&pattern(r"(?:.*[xyz]\b)?"), &rows);
        let large = r"(?:.*ж.{250}[xyz]\b)?";

        for hidden in [
            format!("(?:(?x: )#{{0}}{large})?"),
            format!("(?x: )(?:#|{large})"),
            format!("(?x)(?-x)(?:#|{large})"),
            format!("(?:[^^]{{0}}{large})?"),
            format!("(?x)(?:[a #[[[\n]|{large})"),
            format!(r"(?:.*(?:ж{}){{30}}[xyz]\b)?", "+*".repeat(30)),
            format!(r"(?:.*(?:.{}){{30}}[xyz]\b)?", "??".repeat(60)),
        ] {
            let runs = runs(&pattern(&hidden), &rows);
            assert!((1..=small / 40).contains(&runs), "{runs} of {small}: {hidden}");
        }
    }

    /// Each place where its first character is may be the start of a match.
    #[test]
    fn a_text_that_repeats_its_start_is_run_over_fewer_rows() {
        let rows = rows_of(&format!("{}\n", "ж ".repeat(CUT / 3 - 1)).repeat(128).into_bytes(), UTF_8);
        let words = |text: String| FindQuery { whole_words: true, ..query(&text) };

        let small = runs(&words(format!("ж{}x", "ш ".repeat(400))), &rows);
        let large = runs(&words(format!("{}x", "ж ".repeat(400))), &rows);

        assert_eq!(small, rows.len());
        assert!((1..=small / 2).contains(&large), "{large} of {small}");
    }

    #[test]
    fn a_long_line_has_every_mark_of_an_ordinary_expression() {
        for (text, part) in [
            (r"\bжук\b.{0,40}дом", "жук и дом, "),
            ("[0-9a-f]{64}", "0123456789abcdef"),
            (".{80}", "Слово за словом, "),
            (r"-?\d+(\.\d+)?([eE][+-]?\d+)?", "-12.5e+7,"),
            (r"\d*", "abcdef|12|"),
            (r"(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)", "192.168.10.254;"),
        ] {
            let rows = rows_of(&part.repeat(24_000).into_bytes(), UTF_8);

            let marks = finder(&pattern(text)).row_marks(None, &rows, None, &mut || true);

            assert_eq!(marks.iter().map(Vec::len).sum::<usize>(), WINDOW_MARKS, "{text}");
        }
    }

    #[test]
    fn an_expression_too_large_for_one_run_over_a_long_row_is_run_over_the_short_ones() {
        let row = |text: String| RawRow { offset: 0, end: 0, goes_on: false, text };
        let rows = [row("az".to_owned()), row("a".repeat(8 * CUT))];

        assert_eq!(runs(&pattern(r"(?:a{0,2000}z\b)"), &rows[1..]), 0);
        assert!(runs(&pattern(r"(?:a{0,2000}z\b)"), &rows[..1]) > 0);
    }

    #[test]
    fn marks_told_to_stop_are_those_found_so_far() {
        let rows = rows_of(&b"a\na\na\na\n".to_vec(), UTF_8);
        let left = Cell::new(4);
        let mut go_on = || {
            left.set(left.get() - 1);
            left.get() > 0
        };

        let marks = finder(&query("a")).row_marks(None, &rows, None, &mut go_on);

        assert_eq!(marks, [vec![[0, 1]], vec![[0, 1]], vec![], vec![]]);
        assert_eq!(left.get(), 0);
    }

    #[test]
    fn the_cells_after_the_work_is_done_are_said_to_have_no_match() {
        let finder = finder(&query("a"));
        let rows = [vec!["b", "a"], vec!["a"]];
        let mut asked = 0;

        let marked = finder.rows_with(&rows, &mut || {
            asked += 1;
            asked < 3
        });

        assert_eq!((marked, asked), (vec![true, false], 3));
        assert!(!finder.is_in("a", &mut || false));
    }

    #[test]
    fn a_long_cell_is_asked_about_at_each_row_of_it() {
        let long = "b".repeat(100_000);
        let mut asked = 0;

        let is_in = finder(&query("a")).is_in(&long, &mut || {
            asked += 1;
            true
        });

        assert!(!is_in);
        assert!(asked >= 100_000 / CUT, "{asked}");
    }

    #[test]
    fn the_bytes_of_a_file_are_in_no_cell() {
        assert!(!Finder::bytes(&query("a"), UTF_8).unwrap().is_in("a", &mut || true));
    }

    #[test]
    fn a_text_the_encoding_cannot_write_is_refused() {
        for (encoding, text) in [("windows-1251", "猫"), ("KOI8-U", "é"), ("Shift_JIS", "😀"), ("EUC-JP", "a고")] {
            let encoding = named(encoding);
            assert_eq!(Finder::text(&query(text), encoding).err(), Some(FindProblem::NotInEncoding), "{text}");
            assert!(Finder::text(&pattern(text), encoding).is_ok(), "a pattern may mean more than it says");
        }
    }

    /// Each of these is met in a text of the encoding, though it cannot write it as it stands.
    #[test]
    fn a_text_that_may_be_in_the_file_is_not_refused() {
        // A small letter of the case, a wrong byte, and characters that the encoding reads and never writes.
        for (encoding, text) in [
            ("windows-1251", "\u{17f}"),
            ("KOI8-U", "\u{fffd}"),
            ("EUC-JP", "\u{4e02}"),
            ("Big5", "\u{43f0}"),
            ("GBK", "😀"),
        ] {
            assert!(Finder::text(&query(text), named(encoding)).is_ok(), "{encoding} {text}");
        }
        let exact = FindQuery { match_case: true, ..query("\u{17f}") };
        assert_eq!(Finder::text(&exact, named("windows-1251")).err(), Some(FindProblem::NotInEncoding));
    }

    #[test]
    fn an_empty_match_is_none() {
        for text in ["^", "$", "a*", r"\b", "()", "(?:)|a"] {
            assert_eq!(marks(&pattern(text), "bcd"), [] as [[u32; 2]; 0], "{text}");
            assert_eq!(all(&finder(&pattern(text)), &b"bcd\n\nd\n".to_vec(), false), [], "{text}");
            assert_eq!(all(&finder(&pattern(text)), &b"bcd\n\nd\n".to_vec(), true), [], "{text}");
        }
        assert_eq!(marks(&pattern("a*"), "baaba"), [[1, 3], [4, 5]]);
    }

    #[test]
    fn a_match_never_crosses_a_line_end() {
        for text in ["one\ntwo", "one\r\ntwo", "one\rtwo"] {
            let file = text.as_bytes().to_vec();
            for query in [pattern(r"one\s*two"), pattern(r"(?s)one.*two"), query("one\ntwo"), pattern(r"\r|\n")] {
                assert_eq!(all(&finder(&query), &file, false), [], "{text:?}");
            }
            let to_the_end = all(&finder(&pattern(r"(?s)e.*")), &file, false);
            assert_eq!(to_the_end, [(point(0, 2), point(0, 3))]);
        }
    }

    #[test]
    fn the_start_of_a_line_is_not_seen_at_a_cut() {
        for length in [CUT - 1, CUT, CUT + 1] {
            let file = format!("{}ab", "a".repeat(length)).into_bytes();
            for text in ["^a+b", "^ab", r"\Aab", "^b"] {
                let met = all(&finder(&pattern(text)), &file, false);
                assert!(met.iter().all(|(from, _)| *from == START), "{text}: {met:?}");
            }
            for text in ["a$", r"a\z", "[^b]+$"] {
                assert_eq!(all(&finder(&pattern(text)), &file, false), [], "{text}");
            }
        }
    }

    #[test]
    fn the_edge_of_a_word_is_not_seen_at_a_cut() {
        for before in 0..=4 {
            let file = format!("{}wood {}", " ".repeat(CUT - before), "wooden").into_bytes();
            for text in ["od", "oo", "wo", "ood", "woo"] {
                let query = FindQuery { whole_words: true, ..query(text) };
                assert_eq!(all(&finder(&query), &file, false), [], "{text} {before}");
            }
            let query = FindQuery { whole_words: true, ..query("wood") };
            assert_eq!(all(&finder(&query), &file, false).len(), 1, "{before}");
        }
    }

    #[test]
    fn a_step_reads_little_more_than_a_block() {
        let size = 2 * 1024 * 1024 * 1024;
        for back in [false, true] {
            for line_end in [u64::MAX, 100] {
                let file = Computed::new(size, |at| if at % line_end == line_end - 1 { b'\n' } else { b'x' });
                let from = row_start(&Blocks::new(&file), UTF_8, size / 2).unwrap();
                file.bytes_read.set(0);

                let step = finder(&query("y")).step(&file, point(from, 0), back, &mut || true).unwrap();

                let FindStep::GoOn { from: next } = step else { unreachable!("{step:?}") };
                let gone = next.offset.abs_diff(from);
                assert!((FIND_BLOCK..FIND_BLOCK + 2 * ROW_BYTES).contains(&gone), "{gone}");
                assert!(file.bytes_read.get() < FIND_BLOCK + 512 * 1024, "{}", file.bytes_read.get());
            }
        }
    }

    #[test]
    fn a_failed_read_is_the_callers_error() {
        let text = "one two\n".repeat(20_000).into_bytes();
        let file = Broken { size: size_of(&text), file: text, until: Cell::new(100_000), fails: true };
        for (from, back) in [(START, false), (END, true)] {
            let failed = finder(&query("three")).step(&file, from, back, &mut || true);
            assert_eq!(failed.err(), Some(ContentError::Changed));
        }
    }

    #[test]
    fn a_file_shorter_than_it_says_comes_to_its_end() {
        for encoding in [UTF_8, TextEncoding::UTF_16_LE] {
            let text = encoding.encode(&"猫 x\n".repeat(20_000));
            let file = Broken { file: text, size: 4_000_000, until: Cell::new(50_001), fails: false };
            for back in [false, true] {
                assert_eq!(all(&Finder::text(&query("y"), encoding).unwrap(), &file, back), []);
            }
        }
    }

    #[test]
    fn half_of_a_character_is_never_found() {
        let encoding = named("Shift_JIS");
        // The second byte of each is `\`, of the last one `A`.
        let file = b"\x95\x5c\x83\x5c\x94\x5c\x83\x41\n".to_vec();
        for text in ["\\", "A", "a"] {
            let finder = Finder::text(&query(text), encoding).unwrap();
            assert_eq!(all(&finder, &file, false), [], "{text}");
        }
        assert_eq!(all(&Finder::text(&query("ソ"), encoding).unwrap(), &file, false), [(point(0, 1), point(0, 2))]);
    }

    #[test]
    fn nothing_is_found_in_an_empty_file() {
        for back in [false, true] {
            assert_eq!(all(&finder(&query("a")), &Vec::new(), back), []);
        }
    }

    #[test]
    fn no_window_has_more_marks_than_the_limit() {
        let file = "a a\n".repeat(3_000).into_bytes();
        let rows = rows_of(&file, UTF_8);
        let marks = finder(&query("a")).row_marks(None, &rows, None, &mut || true);

        assert_eq!(marks.len(), rows.len());
        assert_eq!(marks.iter().map(Vec::len).sum::<usize>(), WINDOW_MARKS);
        assert_eq!(marks[..WINDOW_MARKS / 2], vec![vec![[0, 1], [2, 3]]; WINDOW_MARKS / 2]);
    }

    #[test]
    fn no_debug_text_holds_the_query() {
        let printed = format!("{:?}", finder(&query("secret")));
        assert!(!printed.contains("secret"), "{printed}");
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_match_over_a_blocks_border_is_found() {
        for (encoding, needle, filler) in needles() {
            let finder = Finder::text(&query(needle), encoding).unwrap();
            let found = encoding.encode(needle);
            let line = encoding.encode(&format!("{}\n", filler.repeat(999)));
            let unit = encoding.encode(filler).len();
            let block = usize::try_from(FIND_BLOCK).unwrap();
            for shift in (0..=found.len()).step_by(unit) {
                // The match begins `shift` bytes before the place where the first block ends, and the last one too.
                let border = block - shift;
                let mut file = line.repeat(border / line.len() - 1);
                file.extend(encoding.encode(&filler.repeat((border - file.len()) / unit - 2)));
                file.extend(encoding.encode(&format!("\n{filler}")));
                assert_eq!(file.len(), border);
                let row = size_of(&file) - u64::try_from(unit).unwrap();
                file.extend(&found);
                file.extend(line.iter().cycle().take(2 * block - file.len()));

                let units = u32::try_from(needle.encode_utf16().count()).unwrap();
                let met = (point(row, 1), point(row, 1 + units));
                assert_eq!(all(&finder, &file, false), [met], "{} {shift}", encoding.name());
                assert_eq!(all(&finder, &file, true), [met], "{} {shift}", encoding.name());
            }
        }
    }

    #[test]
    fn a_match_over_a_cut_is_found_and_marked_in_both_rows() {
        for (encoding, needle, filler) in needles() {
            for query in [query(needle), pattern(&regex::escape(needle))] {
                let finder = Finder::text(&query, encoding).unwrap();
                let found = encoding.encode(needle);
                let unit = encoding.encode(filler).len();
                for shift in (0..=found.len()).step_by(unit) {
                    let before = encoding.encode(&filler.repeat((3 * CUT - shift) / unit));
                    let file = [before.as_slice(), &found, &before].concat();
                    let rows = rows_of(&file, encoding);

                    let met = all(&finder, &file, false);
                    assert_eq!(met.len(), 1, "{} {shift}", encoding.name());
                    assert_eq!(all(&finder, &file, true), met);
                    let marks = finder.row_marks(None, &rows, None, &mut || true);
                    let marked: String = rows.iter().zip(&marks).map(|(row, marks)| marked_text(row, marks)).collect();
                    assert_eq!(marked, needle);
                    let (from, to) = met[0];
                    let first = rows.iter().position(|row| row.offset == from.offset).unwrap();
                    assert_eq!(marks[first][0][0], from.column);
                    let last = rows.iter().position(|row| row.offset == to.offset).unwrap();
                    assert_eq!(marks[last][0][1], to.column);
                    assert!(last == first || last == first + 1);
                }
            }
        }
    }

    /// The window begins or ends at the cut that the match goes over.
    #[test]
    fn the_rows_beside_a_window_tell_the_match_over_its_edge() {
        let file = format!("{}needle{}", "x".repeat(CUT - 3), "x".repeat(CUT)).into_bytes();
        let rows = rows_of(&file, UTF_8);
        let finder = finder(&query("needle"));
        let end = u32::try_from(CUT).unwrap();

        assert_eq!(finder.row_marks(None, &rows[..1], Some(&rows[1]), &mut || true), [[[end - 3, end]]]);
        assert_eq!(finder.row_marks(Some(&rows[0]), &rows[1..], None, &mut || true)[0], [[0, 3]]);
        // A row beside it that is of another line says nothing.
        let other = RawRow { goes_on: false, ..rows[1].clone() };
        assert_eq!(finder.row_marks(None, &rows[..1], Some(&other), &mut || true), [[] as [[u32; 2]; 0]]);
    }

    #[test]
    fn finds_a_match_in_a_line_of_a_cell() {
        let is_in = |query: &FindQuery, cell: &str| finder(query).is_in(cell, &mut || true);
        let long = format!("{}needle", "x ".repeat(50_000));

        assert!(is_in(&query("NEEDLE"), "a needle"));
        assert!(is_in(&query("needle"), &long));
        assert!(is_in(&pattern("^two$"), "one\r\ntwo\nthree"));
        assert!(!is_in(&pattern("one.two"), "one\ntwo"));
        assert_eq!(finder(&query("a")).rows_with(&[vec!["b", "a"], vec!["b"]], &mut || true), [true, false]);
    }

    #[test]
    fn ignores_case_unless_asked() {
        for (text, line) in [("needle", "NeEdLe"), ("ЩАСТЯ", "щастя"), ("ї", "Ї"), ("k", "\u{212a}"), ("é", "É")]
        {
            assert_eq!(marks(&query(text), line).len(), 1, "{text}");
            assert_eq!(marks(&FindQuery { match_case: true, ..query(text) }, line), [] as [[u32; 2]; 0], "{text}");
            assert_eq!(marks(&FindQuery { match_case: true, ..query(line) }, line).len(), 1);
        }
    }

    #[test]
    fn finds_whole_words() {
        let words = |text: &str, line: &str| marks(&FindQuery { whole_words: true, ..query(text) }, line);
        assert_eq!(words("cat", "cat concat cats cat_ (cat) cat"), [[0, 3], [22, 25], [27, 30]]);
        assert_eq!(words("кіт", "кіт котик кіт, кітик"), [[0, 3], [10, 13]]);
        // What begins or ends with no letter has only no letter beside it.
        assert_eq!(words("-v", "a -v b-v --v -vv"), [[2, 4], [10, 12]]);
        let regex = FindQuery { whole_words: true, ..pattern("a|ab") };
        assert_eq!(marks(&regex, "ab a abc"), [[0, 2], [3, 4]]);
        let commented = FindQuery { whole_words: true, ..pattern("(?x) a b # both )") };
        assert_eq!(marks(&commented, "ab abc"), [[0, 2]]);
    }

    #[test]
    fn finds_a_regular_expression() {
        assert_eq!(marks(&pattern(r"\d+"), "a1 22 b333"), [[1, 2], [3, 5], [7, 10]]);
        assert_eq!(marks(&pattern("^a|b$"), "aab b"), [[0, 1], [4, 5]]);
        assert_eq!(marks(&pattern("[їґ]"), "Їжак і ґанок"), [[0, 1], [7, 8]]);
        // A text is no pattern.
        assert_eq!(marks(&query(r"a.\d"), r"abc a.\d"), [[4, 8]]);
    }

    /// A letter of any script is large once compiled, and these repeat it.
    #[test]
    fn finds_what_people_bound_by_counts() {
        let address = r"[\w.+-]{1,64}@[\w-]{1,255}\.[a-z]{2,}";
        for (text, line, found) in [
            (r"\w{1,30}", "жук, a_1", vec![[0, 3], [5, 8]]),
            (r"\p{L}{2,40}", "я жук 12 Ab", vec![[2, 5], [9, 11]]),
            (address, "на a.b-c+1@mail.example.com, @b.c", vec![[3, 23]]),
            (address, "пошта@приклад.com", vec![[0, 17]]),
        ] {
            for match_case in [false, true] {
                for whole_words in [false, true] {
                    let query = FindQuery { match_case, whole_words, ..pattern(text) };
                    assert_eq!(marks(&query, line), found, "{text} {match_case} {whole_words}");
                    let ends: Vec<_> =
                        found.iter().map(|[from, to]| (TextPoint { offset: 0, column: *from }, *to)).collect();
                    let file = line.as_bytes().to_vec();
                    for back in [false, true] {
                        let mut met: Vec<_> =
                            all(&finder(&query), &file, back).iter().map(|(from, to)| (*from, to.column)).collect();
                        if back {
                            met.reverse();
                        }
                        assert_eq!(met, ends, "{text} {back}");
                    }
                }
            }
        }
    }

    #[test]
    fn columns_are_utf_16_units() {
        // An emoji is two units, a letter with its mark two, a wrong byte one.
        assert_eq!(marks(&query("x"), "😀x e\u{301}x \u{fffd}x \0x"), [[2, 3], [6, 7], [9, 10], [12, 13]]);
        assert_eq!(marks(&query("😀"), "a😀😀"), [[1, 3], [3, 5]]);
        let file = b"\xffx\n\xf0\x9f\x98\x80x\n".to_vec();
        assert_eq!(all(&finder(&query("x")), &file, false), [(point(0, 1), point(0, 2)), (point(3, 2), point(3, 3))]);
    }

    #[test]
    fn a_step_starts_inside_a_row() {
        let file = b"aa aa\naa\n".to_vec();
        let finder = finder(&query("a"));
        assert_eq!(next(&finder, &file, point(0, 2), false).unwrap().0, point(0, 3));
        assert_eq!(next(&finder, &file, point(0, 5), false).unwrap().0, point(6, 0));
        assert_eq!(next(&finder, &file, point(6, 0), true).unwrap().0, point(0, 4));
        assert_eq!(next(&finder, &file, point(0, 3), true).unwrap().0, point(0, 1));
        assert_eq!(next(&finder, &file, START, true), None);
    }

    #[test]
    fn the_byte_order_mark_is_no_part_of_the_first_row() {
        let file = b"\xef\xbb\xbfab\n".to_vec();
        assert_eq!(all(&finder(&pattern("^a")), &file, false), [(START, point(0, 1))]);
    }

    /// The text that `marks` cover of `row`.
    fn marked_text(row: &RawRow, marks: &[[u32; 2]]) -> String {
        let units: Vec<u16> = row.text.encode_utf16().collect();
        let part = |[from, to]: &[u32; 2]| {
            String::from_utf16(&units[usize::try_from(*from).unwrap()..usize::try_from(*to).unwrap()]).unwrap()
        };
        marks.iter().map(part).collect()
    }

    /// Short runs of a few characters and line ends, and up to two long ones of `long` among them: lines are cut inside
    /// runs and beside them. No more of the long ones, as each match costs a search of its row from the start.
    fn texts(long: &'static [&'static str]) -> impl Strategy<Value = String> {
        let few = || {
            let few = (prop::sample::select(vec!["a", "b", "ab", "я", "😀", " ", ".", "\n", "\r\n"]), 1..6_usize);
            prop::collection::vec(few, 0..6)
        };
        let many = (prop::sample::select(long), prop::sample::select(vec![1_023, 1_700, 4_096, 8_190, 9_000]));
        let text = |runs: Vec<(&str, usize)>| runs.into_iter().map(|(text, times)| text.repeat(times)).collect();
        let runs = (few(), prop::collection::vec((many, few()), 0..3));
        runs.prop_map(move |(first, more)| {
            text(first.into_iter().chain(more.into_iter().flat_map(|(many, few)| [vec![many], few].concat())).collect())
        })
    }

    /// A query, and a text where it has no more than some hundreds of matches: each costs a step.
    fn searches() -> impl Strategy<Value = (FindQuery, String)> {
        let greedy =
            [r"\w+", "a+", "a.*", "^a", "b$", "(?:.*z)?|b ", "[^b]+", "[^b]+$", ".*[^a]"].map(pattern).to_vec();
        prop_oneof![
            (prop::sample::select(queries()), texts(&["."])),
            (prop::sample::select(greedy), texts(&["a", ".", "я"])),
            (Just(pattern("(ab)+")), texts(&["ab"])),
        ]
    }

    fn queries() -> Vec<FindQuery> {
        let patterns = [
            "a+",
            "a*b",
            "(ab)+",
            r"\w+",
            r"\b\w",
            "^a",
            "b$",
            "aa?",
            "a.*",
            "a.*?b",
            "(?:.*z)?|b",
            "[^a]+$",
            ".*[^a]|a ",
        ];
        let texts = ["a", "aa", "aaa", "ab", "aba", "я😀", "a a"];
        let words = texts.map(|text| FindQuery { whole_words: true, ..query(text) });
        patterns.map(pattern).into_iter().chain(texts.map(query)).chain(words).collect()
    }

    /// None of their matches goes over a run of letters or of blanks in the words above.
    fn queries_of_short_matches() -> Vec<FindQuery> {
        let patterns = ["a+", "(ab)+", "aa?", "ab?a", "a[^b]", r"\ba", "я.", r"\s+", "[^a ]+ "].map(pattern);
        let texts = ["a", "ab", "aba", "я😀", "猫", "a a", ". "];
        let words = texts.map(|text| FindQuery { whole_words: true, ..query(text) });
        patterns.into_iter().chain(texts.map(query)).chain(words).collect()
    }

    /// The expression as it is given to its engine for a whole line.
    fn plain(query: &FindQuery) -> regex::Regex {
        let how = if query.how == FindHow::Text { regex::escape(&query.text) } else { query.text.clone() };
        let how = if query.whole_words { format!(r"\b{{start-half}}(?:{how})\b{{end-half}}") } else { how };
        regex::RegexBuilder::new(&how).case_insensitive(true).build().unwrap()
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn forward_and_back_meet_the_same_matches((query, text) in searches()) {
            for encoding in [UTF_8, TextEncoding::UTF_16_BE] {
                let finder = Finder::text(&query, encoding).unwrap();
                let file = encoding.encode(&text);
                let forward = all(&finder, &file, false);
                let mut back = all(&finder, &file, true);
                back.reverse();

                prop_assert_eq!(&forward, &back);
                for pair in forward.windows(2) {
                    let (end, start) = (pair[0].1, pair[1].0);
                    prop_assert!((end.offset, end.column) <= (start.offset, start.column), "{:?}", pair);
                }
            }
        }

        #[test]
        fn what_is_found_is_marked((query, text) in searches()) {
            let finder = finder(&query);
            let file = text.into_bytes();
            let rows = rows_of(&file, UTF_8);
            let marks: Vec<_> = (0..rows.len())
                .flat_map(|at| {
                    let before = at.checked_sub(1).and_then(|before| rows.get(before));
                    finder.row_marks(before, &rows[at..=at], rows.get(at + 1), &mut || true)
                })
                .collect();
            let mut expected = vec![Vec::new(); rows.len()];
            for (from, to) in all(&finder, &file, false) {
                let first = rows.iter().position(|row| row.offset == from.offset).unwrap();
                if to.offset == from.offset {
                    expected[first].push([from.column, to.column]);
                } else {
                    let units = u32::try_from(rows[first].text.encode_utf16().count()).unwrap();
                    prop_assert_eq!(rows[first].end, to.offset);
                    expected[first].push([from.column, units]);
                    expected[first + 1].push([0, to.column]);
                }
            }
            for (marks, expected) in marks.iter().zip(&expected) {
                let kept = marks.len();
                prop_assert_eq!(marks, &expected[..kept.min(expected.len())]);
                prop_assert!(kept == expected.len() || kept == WINDOW_MARKS);
            }
        }

    }

    proptest! {
        // Fewer: each line has thousands of matches.
        #![proptest_config(ProptestConfig::with_cases(16))]

        /// A line that is cut has the matches that a search over the whole of it finds, as long as none is longer than
        /// what is searched about a cut.
        #[test]
        fn a_cut_line_has_the_matches_of_the_whole_one(
            words in prop::collection::vec(
                prop::sample::select(vec!["a", "ab", "я😀", "猫", " ", ". ", "b\t"]),
                9_000..16_000,
            ),
            query in prop::sample::select(queries_of_short_matches()),
        ) {
            let line = words.concat();
            let rows = rows_of(&line.clone().into_bytes(), UTF_8);
            prop_assert!(rows.len() > 1);
            let marks: Vec<_> = (0..rows.len())
                .map(|at| {
                    let before = at.checked_sub(1).and_then(|before| rows.get(before));
                    finder(&query).row_marks(before, &rows[at..=at], rows.get(at + 1), &mut || true).remove(0)
                })
                .collect();
            let whole: Vec<_> = plain(&query).find_iter(&line).map(|found| found.range()).collect();
            for (row, marks) in rows.iter().zip(marks) {
                let start = usize::try_from(row.offset).unwrap();
                let units = |to: usize| {
                    let to = to.saturating_sub(start).min(row.text.len());
                    u32::try_from(row.text.get(..to).unwrap().encode_utf16().count()).unwrap()
                };
                let inside = whole.iter().filter(|found| found.start < start + row.text.len() && found.end > start);
                let expected: Vec<_> = inside.map(|found| [units(found.start), units(found.end)]).collect();
                prop_assert_eq!(&marks, &expected[..marks.len().min(expected.len())]);
                prop_assert!(marks.len() == expected.len() || marks.len() == WINDOW_MARKS);
            }
        }

        /// Lines that are not cut have the matches the engine of the expressions finds, one after the other.
        #[test]
        fn a_short_line_has_every_match(text in "[ab я😀]{0,40}", query in prop::sample::select(queries())) {
            let units = |to: usize| u32::try_from(text.get(..to).unwrap().encode_utf16().count()).unwrap();
            let expected: Vec<_> = plain(&query)
                .find_iter(&text)
                .filter(|found| !found.is_empty())
                .map(|found| [units(found.start()), units(found.end())])
                .collect();
            prop_assert_eq!(finder(&query).marks(&text), expected);
        }
    }
}
