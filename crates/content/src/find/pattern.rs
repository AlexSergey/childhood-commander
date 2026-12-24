use std::ops::Range;

use commander_core::{FindHow, FindQuery};
use regex::{Regex, RegexBuilder};

use super::size::{Size, is_written_right};
use super::{FindProblem, REGEX_SIZE, Work};
use crate::encodings::TextEncoding;

/// A compiled query.
pub(super) struct Pattern {
    regex: Regex,
    /// The same with one character more after it.
    followed: Regex,
    /// How many characters the query has.
    pub(super) characters: usize,
    size: Size,
}

impl Pattern {
    pub(super) fn new(query: &FindQuery, encoding: TextEncoding) -> Result<Self, FindProblem> {
        if query.text.is_empty() {
            return Err(FindProblem::Empty);
        }
        let pattern = match query.how {
            // Bytes are written in the hex mode alone.
            FindHow::Text | FindHow::Bytes if !encoding.may_hold(&query.text, query.match_case) => {
                return Err(FindProblem::NotInEncoding);
            }
            FindHow::Text | FindHow::Bytes => regex::escape(&query.text),
            FindHow::Regex => query.text.clone(),
        };
        // By itself first: what surrounds it must not make a right expression of a wrong one.
        let size = match query.how {
            FindHow::Text | FindHow::Bytes => Size::of_text(&query.text, query.match_case),
            FindHow::Regex => Size::of(&query.text, query.match_case),
        }?;
        let edges = if query.whole_words { [r"\b{start-half}", r"\b{end-half}"] } else { [""; 2] };
        // The line feed ends a comment at the end of the expression.
        let end = if is_written_right(&format!("(?:{pattern})")) { "" } else { "\n" };
        let whole = format!("{}(?:{pattern}{end}){}", edges[0], edges[1]);
        let compile = |pattern: &str| {
            let mut builder = RegexBuilder::new(pattern);
            builder.case_insensitive(!query.match_case).size_limit(REGEX_SIZE).dfa_size_limit(REGEX_SIZE);
            builder.build().map_err(|error| problem_of(&error))
        };
        let (regex, followed) = (compile(&whole)?, compile(&format!("{whole}(?s:.)"))?);
        Ok(Self { regex, followed, characters: query.text.chars().count(), size })
    }

    /// What a run over `bytes` costs at worst. Two more pieces: the search for a start, and the character after a cut.
    fn cost(&self, bytes: usize) -> usize {
        bytes.saturating_mul(self.size.pieces.saturating_add(2))
    }

    /// The first match in `text` that starts at `from` or after it and is not empty. When `text` `goes_on` its last
    /// character is no part of a match: it is only seen, so there is no end of the line. `None` too once the `work` is
    /// over.
    pub(super) fn first(&self, text: &str, from: usize, goes_on: bool, work: &mut Work<'_>) -> Option<Range<usize>> {
        let regex = if goes_on { &self.followed } else { &self.regex };
        let mut from = from;
        while work.may_run(self.cost(text.len().saturating_sub(from))) {
            let found = regex.find_at(text, from)?;
            // It cost less than it might have: what it did not look at is not charged.
            if work.has_budget() {
                work.give_back(self.cost(text.len() - self.size.seen_to(text, found.start(), found.end())));
            }
            let last = if goes_on { found.as_str().chars().next_back().map_or(0, char::len_utf8) } else { 0 };
            let end = found.end() - last;
            if end > found.start() {
                return Some(found.start()..end);
            }
            // A longer one may start after an empty one. Nothing the engine offers finds it but another run.
            from = found.start() + text.get(found.start()..)?.chars().next()?.len_utf8();
        }
        None
    }
}

pub(super) fn problem_of(error: &regex::Error) -> FindProblem {
    match error {
        regex::Error::CompiledTooBig(_) => FindProblem::TooLarge,
        _ => FindProblem::BadPattern,
    }
}
