//! How large an expression is, by what its engine has to follow at once, and how far it looks. All of it is read from
//! the parsed form of the expression, never from its text.

use regex_syntax::hir::{Class, ClassUnicode, ClassUnicodeRange, Hir, HirKind};
use regex_syntax::{ParserBuilder, ast};

use super::FindProblem;

/// The most bytes of the text of an expression, which is as much as the field of the query takes: each class of it is
/// built from its tables, whatever it is good for.
const TEXT_SIZE: usize = 4 * 1024;

/// How deep an expression may be nested. A little less than what its engine takes, so that what is put around it still
/// fits.
const NESTING: u32 = 200;

/// The most pieces of an expression. One run over a row takes as long as it has pieces, and nothing ends it before.
const PIECES: usize = 2 * 1024;

/// The most bytes of a character.
const CHARACTER: usize = 4;

/// What an expression costs its engine.
pub(super) struct Size {
    /// Its characters, classes, assertions, captures and branches, with its repetitions written out. The engine looks
    /// at about as many of them for each character at worst, which the size of the compiled expression does not tell:
    /// `\w` alone takes 50 KB, and is one piece.
    pub(super) pieces: usize,
    /// The bytes of its longest match; `None` when there is no longest.
    longest: Option<usize>,
    /// The characters that any part of it matches.
    matched: ClassUnicode,
}

impl Size {
    /// That of `expression`, which is refused when it is wrong or too large.
    pub(super) fn of(expression: &str, match_case: bool) -> Result<Self, FindProblem> {
        if expression.len() > TEXT_SIZE {
            return Err(FindProblem::TooLarge);
        }
        let parsed = parse(expression, match_case)?;
        let pieces = pieces(&parsed);
        if pieces > PIECES { Err(FindProblem::TooLarge) } else { Ok(Self::of_parsed(&parsed, pieces)) }
    }

    /// That of a plain `text`: as many places in it are followed at once as there are matches of its start in it, which
    /// begin with its first character.
    pub(super) fn of_text(text: &str, match_case: bool) -> Result<Self, FindProblem> {
        let parsed = parse(&regex::escape(text), match_case)?;
        let folded = |character: char| character.to_uppercase().flat_map(char::to_lowercase);
        let starts = text
            .chars()
            .next()
            .map_or(0, |first| text.chars().filter(|character| folded(*character).eq(folded(first))).count());
        Ok(Self::of_parsed(&parsed, starts))
    }

    fn of_parsed(parsed: &Hir, pieces: usize) -> Self {
        let mut matched = Vec::new();
        add_matched(parsed, &mut matched);
        Self { pieces, longest: parsed.properties().maximum_len(), matched: ClassUnicode::new(matched) }
    }

    /// Where a run over `text` that found a match from `start` to `end` looked no further: at the first character after
    /// it that no part matches, or as far as the longest match goes. The character after that is seen too, for the edge
    /// of a word or a cut.
    pub(super) fn seen_to(&self, text: &str, start: usize, end: usize) -> usize {
        let longest = self.longest.map_or(text.len(), |longest| start.saturating_add(longest));
        let rest = text.get(end..).unwrap_or_default().char_indices();
        let within = rest.take_while(|(at, _)| end + at < longest);
        let stop = within.into_iter().find(|(_, character)| !self.may_match(*character));
        stop.map_or(longest.max(end), |(at, _)| end + at).saturating_add(2 * CHARACTER).min(text.len())
    }

    fn may_match(&self, character: char) -> bool {
        let ranges = self.matched.ranges();
        let after = ranges.partition_point(|range| range.start() <= character);
        after.checked_sub(1).and_then(|at| ranges.get(at)).is_some_and(|range| character <= range.end())
    }
}

/// Whether `expression` is written right, whatever its classes are; cheap, as no class is built.
pub(super) fn is_written_right(expression: &str) -> bool {
    ast::parse::Parser::new().parse(expression).is_ok()
}

/// Read with what its engine reads it with.
fn parse(expression: &str, match_case: bool) -> Result<Hir, FindProblem> {
    let mut parser = ParserBuilder::new().case_insensitive(!match_case).nest_limit(NESTING).build();
    parser.parse(expression).map_err(|error| match error {
        regex_syntax::Error::Parse(error) if matches!(error.kind(), ast::ErrorKind::NestLimitExceeded(_)) => {
            FindProblem::TooLarge
        }
        _ => FindProblem::BadPattern,
    })
}

/// The nesting is limited, so this is too. A repetition counts only when it repeats another one: else it has a piece of
/// its own to repeat, and doubles the work at most.
fn pieces(parsed: &Hir) -> usize {
    match parsed.kind() {
        HirKind::Empty | HirKind::Class(_) | HirKind::Look(_) => 1,
        HirKind::Literal(literal) => String::from_utf8_lossy(&literal.0).chars().count(),
        HirKind::Capture(capture) => pieces(&capture.sub).saturating_add(1),
        HirKind::Concat(parts) => parts.iter().map(pieces).fold(0, usize::saturating_add),
        HirKind::Alternation(branches) => {
            branches.iter().map(|branch| pieces(branch).saturating_add(1)).fold(0, usize::saturating_add)
        }
        HirKind::Repetition(repetition) => {
            let times = usize::try_from(repetition.max.unwrap_or(repetition.min).max(1)).unwrap_or(usize::MAX);
            let is_stacked = matches!(repetition.sub.kind(), HirKind::Repetition(_));
            pieces(&repetition.sub).saturating_add(usize::from(is_stacked)).saturating_mul(times)
        }
    }
}

fn add_matched(parsed: &Hir, matched: &mut Vec<ClassUnicodeRange>) {
    match parsed.kind() {
        HirKind::Literal(literal) => {
            let characters = String::from_utf8_lossy(&literal.0);
            matched.extend(characters.chars().map(|character| ClassUnicodeRange::new(character, character)));
        }
        HirKind::Class(Class::Unicode(class)) => matched.extend(class.ranges()),
        // Only of ASCII: an expression that may match a part of a character is refused.
        HirKind::Class(Class::Bytes(class)) => {
            let ranges = class.ranges().iter();
            matched.extend(ranges.map(|range| ClassUnicodeRange::new(range.start().into(), range.end().into())));
        }
        HirKind::Empty | HirKind::Look(_) => {}
        HirKind::Capture(_) | HirKind::Repetition(_) | HirKind::Concat(_) | HirKind::Alternation(_) => {
            parsed.kind().subs().iter().for_each(|part| add_matched(part, matched));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(expression: &str) -> Size {
        Size::of(expression, false).unwrap()
    }

    mod negative {
        use super::*;

        #[test]
        fn what_only_looks_like_syntax_hides_nothing() {
            for (expression, pieces) in [
                ("(?:(?x: )#{0}ж{250})?", 250),
                ("(?x: )(?:#|ж{250})", 1 + 2 + 251),
                ("(?x)(?-x)(?:#|ж{250})", 2 + 251),
                ("(?:[^^]{0}ж{250})?", 1 + 250),
                ("(?x)(?:[a #[[[\n]|ж{250})", 2 + 251),
                (r"\#{2}\{3}[{4}]", 2 + 3 + 1),
            ] {
                assert!(size(expression).pieces.abs_diff(pieces) <= 2, "{} for {expression}", size(expression).pieces);
            }
        }

        #[test]
        fn a_repetition_of_a_repetition_counts() {
            assert_eq!(size(&format!("(?:ж{}){{20}}", "+*".repeat(30))).pieces, 20 * 61);
            assert_eq!(size(&format!("(?:.{}){{20}}", "??".repeat(60))).pieces, 20 * 61);
        }

        #[test]
        fn an_expression_of_too_many_pieces_is_too_large() {
            for expression in [&format!("a{}", "{4000}".repeat(20)), "a{2049}", "(?:ab?){0,1025}"] {
                assert_eq!(Size::of(expression, false).err(), Some(FindProblem::TooLarge), "{expression}");
            }
            assert_eq!(size("a{2048}").pieces, PIECES);
        }

        #[test]
        fn an_expression_nested_too_deep_or_too_long_is_too_large() {
            let nested = |depth: usize| format!("{}a{}", "(?:".repeat(depth), ")".repeat(depth));
            for expression in [nested(500), format!("a{}", "+".repeat(500)), "a".repeat(TEXT_SIZE + 1)] {
                assert_eq!(Size::of(&expression, false).err(), Some(FindProblem::TooLarge));
            }
            assert!(Size::of(&nested(100), false).is_ok());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn counts_what_is_followed_at_once() {
            for (expression, pieces) in [
                ("ж", 1),
                (r"\w", 1),
                (r"\bслово", 6),
                ("слово|дом", 6 + 4),
                (".{80}", 80),
                ("[0-9a-f]{8}(-[0-9a-f]{4}){3}", 8 + 3 * 6),
                (r"-?\d+(?:\.\d+)?", 4),
                ("a{3,}", 3),
                (r"\d*", 1),
            ] {
                assert_eq!(size(expression).pieces, pieces, "{expression}");
            }
        }

        #[test]
        fn a_text_is_followed_from_each_place_of_its_first_character() {
            for (text, pieces) in [("слово", 1), ("Ананас", 3), ("a.a.a.b", 3), ("sSſx", 3), ("*", 1)] {
                assert_eq!(Size::of_text(text, false).unwrap().pieces, pieces, "{text}");
            }
        }

        #[test]
        fn a_match_is_looked_for_up_to_what_no_part_matches_or_as_far_as_the_longest_goes() {
            let text = "ab12 ".repeat(10);
            let past = 2 * CHARACTER;
            for (expression, start, end, seen) in [
                (r"\w+", 0, 1, 4),
                (r"\d*", 5, 5, 5),
                ("[a-z]{3}", 0, 1, 2),
                ("(?-i:[ -z]{12})", 10, 11, 22),
                (r"(?-u:\d)+|b", 6, 7, 9),
                (".+", 0, 1, text.len()),
                ("(?:)", 7, 7, 7),
            ] {
                assert_eq!(size(expression).seen_to(&text, start, end), (seen + past).min(text.len()), "{expression}");
            }
        }
    }
}
