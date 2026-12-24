//! A text, a regular expression or bytes found in a file, a block at a time.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

use commander_core::{ContentError, FindQuery, HexRow, TextPoint};

use crate::bytes::{Blocks, Bytes};
use crate::encodings::TextEncoding;
use crate::rows::{ROW_BYTES, RawRow, row_start, rows_before, rows_from, rows_to};
use bytes::BytePattern;
use pattern::Pattern;

mod bytes;
mod pattern;
mod size;

#[cfg(test)]
mod tests;

/// How many bytes one step looks through.
pub const FIND_BLOCK: u64 = 1024 * 1024;
/// The most bytes a compiled expression has, and those of the cache its engine is fast by. A letter of any script takes
/// 50 KB each time it is repeated, so an address of e-mail with bounded counts takes nearly all of it.
pub const REGEX_SIZE: usize = 16 * 1024 * 1024;
/// Marks sent for one window.
pub const WINDOW_MARKS: usize = 2_000;

/// How much the marks of one window may cost: the bytes that are handed to the expression, over again at each restart,
/// times its pieces ([`Pattern::cost`]). At worst one of these takes about ten nanoseconds.
const MARKS_WORK: usize = 96 * 1024 * 1024;

/// How many characters on each side of a cut are searched for a match that goes over it, unless the query is longer.
const CARRY: usize = 1024;

/// How much of the file is held as rows at once.
const PAGE: u64 = 64 * 1024;

/// What is searched for, compiled once: in the rows of a text, or in the bytes of a file.
pub struct Finder(Search);

enum Search {
    Text(TextSearch),
    Bytes(BytePattern),
}

/// What is searched for in texts of one encoding. A match is within a line and never empty. A line that
/// is cut into rows is searched row by row, and the characters about each cut once more, so that every row has the same
/// matches wherever a search begins and whichever way it goes. So a match of an expression that goes over a cut and is
/// longer than what is searched about it is cut short, comes in parts or is missed.
///
/// An expression that may match nothing is started again at each character of a row, which costs the square of its
/// length. So each start asks first whether to go on.
struct TextSearch {
    pattern: Pattern,
    encoding: TextEncoding,
}

/// Prints nothing of the query.
impl fmt::Debug for Finder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Search::Text(text) => f.debug_struct("Finder").field("encoding", &text.encoding).finish_non_exhaustive(),
            Search::Bytes(_) => f.write_str("Finder(Bytes)"),
        }
    }
}

/// Why nothing can be searched for by a query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindProblem {
    /// It has no text.
    Empty,
    /// It is no regular expression.
    BadPattern,
    /// It is a regular expression larger than [`REGEX_SIZE`] once compiled, too long or nested too deep, or more bytes
    /// than are searched for.
    TooLarge,
    /// It is not written as pairs of hex digits.
    BadBytes,
    /// The encoding of the file has not its text.
    NotInEncoding,
}

/// What a step came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindStep {
    /// A match.
    Found {
        /// Where it starts.
        from: TextPoint,
        /// Where it ends.
        to: TextPoint,
    },
    /// None in this block.
    GoOn {
        /// Where the next step starts.
        from: TextPoint,
    },
    /// None up to the end of the file, or back to its start.
    End,
    /// It was told to stop: nothing is known of the block.
    Stopped,
}

impl Finder {
    /// The query, made ready for a text in `encoding`; `Bytes` are a text here.
    pub fn text(query: &FindQuery, encoding: TextEncoding) -> Result<Self, FindProblem> {
        Ok(Self(Search::Text(TextSearch { pattern: Pattern::new(query, encoding)?, encoding })))
    }

    /// The query, made ready for the bytes of a file. `Bytes`: pairs of hex digits, spaces anywhere between pairs. Any
    /// other `how`: the text as `encoding` writes it, each character in either case unless the case counts.
    ///
    /// A match may begin inside another one. A place is the offset of a byte, its column 0.
    pub fn bytes(query: &FindQuery, encoding: TextEncoding) -> Result<Self, FindProblem> {
        Ok(Self(Search::Bytes(BytePattern::new(query, encoding)?)))
    }

    /// Looks through one block: forward for the first match that starts at `from` or after it, back for the last one
    /// that starts before it; from the end of the file for an offset at its size or above. In a text the offset of
    /// `from` is a row's start. `go_on` is asked before each run of the expression over a row or the rest of one, or
    /// over a part of the bytes, and on the way back after each match in it: `false` ends the step.
    pub fn step(
        &self,
        bytes: &dyn Bytes,
        from: TextPoint,
        back: bool,
        go_on: &mut dyn FnMut() -> bool,
    ) -> Result<FindStep, ContentError> {
        let text = match &self.0 {
            Search::Text(text) => text,
            Search::Bytes(pattern) => return pattern.step(bytes, from.offset, back, go_on),
        };
        let blocks = Blocks::new(bytes);
        let mut work = Work::new(go_on, None);
        if back { text.step_back(&blocks, from, &mut work) } else { text.step_forward(&blocks, from, &mut work) }
    }

    /// The marks of `rows`, of [`WINDOW_MARKS`] at most in all, in UTF-16 units. `before` and `after` are the rows beside
    /// them, for the matches that go over the edges. When `go_on`, asked as in `step`, says `false`, or the rows cost
    /// too much, the marks found by then are all there are. A search by bytes marks no text.
    pub fn row_marks(
        &self,
        before: Option<&RawRow>,
        rows: &[RawRow],
        after: Option<&RawRow>,
        go_on: &mut dyn FnMut() -> bool,
    ) -> Vec<Vec<[u32; 2]>> {
        match &self.0 {
            Search::Text(text) => text.row_marks(before, rows, after, go_on),
            Search::Bytes(_) => vec![Vec::new(); rows.len()],
        }
    }

    /// The marks of a text that is a whole line.
    pub fn marks(&self, text: &str) -> Vec<[u32; 2]> {
        let row = RawRow { offset: 0, end: u64::MAX, goes_on: false, text: text.to_owned() };
        self.row_marks(None, &[row], None, &mut || true).pop().unwrap_or_default()
    }

    /// Whether a cell of a table, or a name or a value of a tree, has a match: within a line of it, as in a text. For a
    /// finder made for UTF-8, which the cell is in. `go_on` is asked as in `step`; once it says `false` the answer is no.
    pub fn is_in(&self, cell: &str, go_on: &mut dyn FnMut() -> bool) -> bool {
        self.is_within(cell, &mut Work::new(go_on, None))
    }

    /// Which of `rows` have a cell with a match. When `go_on` says `false`, or the rows cost too much, the others are
    /// said to have none, and their cells are not taken.
    pub fn rows_with(
        &self,
        rows: impl IntoIterator<Item: IntoIterator<Item: AsRef<str>>>,
        go_on: &mut dyn FnMut() -> bool,
    ) -> Vec<bool> {
        let mut work = Work::new(go_on, Some(MARKS_WORK));
        rows.into_iter()
            .map(|cells| !work.is_over && cells.into_iter().any(|cell| self.is_within(cell.as_ref(), &mut work)))
            .collect()
    }

    fn is_within(&self, cell: &str, work: &mut Work<'_>) -> bool {
        let Search::Text(text) = &self.0 else { return false };
        // Short and one line, as nearly all are: a row as it is.
        if cell.as_bytes().size() <= ROW_BYTES && !cell.contains(['\n', '\r']) {
            return text.pattern.first(cell, 0, false, work).is_some();
        }
        let bytes = cell.as_bytes();
        let mut from = TextPoint { offset: 0, column: 0 };
        loop {
            match text.step_forward(&bytes, from, work) {
                Ok(FindStep::Found { .. }) => return true,
                Ok(FindStep::GoOn { from: next }) => from = next,
                Ok(FindStep::End | FindStep::Stopped) | Err(_) => return false,
            }
        }
    }

    /// Fills in the marks of `rows`, which touch, of [`WINDOW_MARKS`] at most in all; reads the few bytes beside them
    /// that a match may reach into. Matches that overlap are one mark. A search in a text marks no bytes.
    pub fn mark_bytes(&self, bytes: &dyn Bytes, rows: &mut [HexRow]) -> Result<(), ContentError> {
        match &self.0 {
            Search::Text(_) => Ok(()),
            Search::Bytes(pattern) => pattern.mark(bytes, rows),
        }
    }
}

impl TextSearch {
    /// The marks of `rows`, of [`WINDOW_MARKS`] at most in all, in UTF-16 units. `before` and `after` are the rows
    /// beside them, for the matches that go over the edges. When `go_on`, asked as in `step`, says `false`, or the rows
    /// cost too much, the marks found by then are all there are.
    fn row_marks(
        &self,
        before: Option<&RawRow>,
        rows: &[RawRow],
        after: Option<&RawRow>,
        go_on: &mut dyn FnMut() -> bool,
    ) -> Vec<Vec<[u32; 2]>> {
        let mut work = Work::new(go_on, Some(MARKS_WORK));
        let mut left = WINDOW_MARKS;
        let mut spill =
            rows.first().and_then(|first| self.over_cut(before, first, &mut work)).map_or(0, |over| over.end);
        let mut all = Vec::with_capacity(rows.len());
        for (at, row) in rows.iter().enumerate() {
            let place = Place { row, before: neighbour(before, rows, at), after: rows.get(at + 1).or(after) };
            let mut columns = Columns::new(&row.text);
            let mut marks = Vec::new();
            if spill > 0 && left > 0 {
                marks.push([0, columns.at(spill)]);
                left -= 1;
            }
            let from = spill;
            spill = 0;
            if left > 0 && !work.is_over {
                self.each_match(&place, from, &mut work, |found| {
                    marks.push([columns.at(found.start), columns.at(found.end)]);
                    left -= 1;
                    left > 0
                });
                // A match over the cut is marked in the next row too.
                spill =
                    place.after.and_then(|after| self.over_cut(Some(row), after, &mut work)).map_or(0, |over| over.end);
            }
            all.push(marks);
        }
        all
    }

    fn step_forward(&self, bytes: &dyn Bytes, from: TextPoint, work: &mut Work<'_>) -> Result<FindStep, ContentError> {
        let block_end = from.offset.saturating_add(FIND_BLOCK);
        let mut before = rows_before(bytes, self.encoding, from.offset, 1)?.pop();
        let mut start = from.offset;
        loop {
            let limit = start.saturating_add(PAGE).min(block_end);
            let rows = rows_to(bytes, self.encoding, start, limit)?;
            let Some(last) = rows.last() else { return Ok(FindStep::End) };
            let after = rows_from(bytes, self.encoding, last.end, 1)?.pop();
            for (at, row) in rows.iter().enumerate() {
                let place = Place {
                    row,
                    before: neighbour(before.as_ref(), &rows, at),
                    after: rows.get(at + 1).or(after.as_ref()),
                };
                let column = if row.offset == from.offset { from.column } else { 0 };
                if let Some(step) = self.first_from(&place, column, work) {
                    return Ok(step);
                }
            }
            let Some(after) = after else { return Ok(FindStep::End) };
            start = after.offset;
            if start >= block_end {
                return Ok(FindStep::GoOn { from: TextPoint { offset: start, column: 0 } });
            }
            before = rows.into_iter().next_back();
        }
    }

    fn step_back(&self, bytes: &dyn Bytes, from: TextPoint, work: &mut Work<'_>) -> Result<FindStep, ContentError> {
        let mut after = rows_from(bytes, self.encoding, from.offset, 1)?.pop();
        let mut end = from.offset.min(bytes.size());
        if from.column > 0
            && let Some(row) = after.take()
        {
            end = row.end;
            after = rows_from(bytes, self.encoding, end, 1)?.pop();
        }
        let block_start = end.saturating_sub(FIND_BLOCK);
        while end > 0 {
            // Below `end`, so each page is further back, whatever the file has become.
            let inside = end.saturating_sub(PAGE).max(block_start).min(end - 1);
            let start = row_start(bytes, self.encoding, inside)?;
            let rows = rows_to(bytes, self.encoding, start, end)?;
            let before = rows_before(bytes, self.encoding, start, 1)?.pop();
            for (at, row) in rows.iter().enumerate().rev() {
                let place = Place {
                    row,
                    before: neighbour(before.as_ref(), &rows, at),
                    after: rows.get(at + 1).or(after.as_ref()),
                };
                let column = if row.offset == from.offset { from.column } else { u32::MAX };
                if let Some(step) = self.last_before(&place, column, work) {
                    return Ok(step);
                }
            }
            if start > 0 && start <= block_start {
                return Ok(FindStep::GoOn { from: TextPoint { offset: start, column: 0 } });
            }
            after = rows.into_iter().next();
            end = start;
        }
        Ok(FindStep::End)
    }

    /// The first match of a row that starts at `column` or after it; `Stopped` when the work ended before it was known.
    fn first_from(&self, place: &Place<'_>, column: u32, work: &mut Work<'_>) -> Option<FindStep> {
        let mut columns = Columns::new(&place.row.text);
        let mut first = None;
        let spill = self.spill(place, work);
        self.each_match(place, spill, work, |found| {
            if columns.at(found.start) >= column {
                first = Some(found);
            }
            first.is_none()
        });
        first.map(|found| place.found(&found)).or(work.is_over.then_some(FindStep::Stopped))
    }

    /// The last match of a row that starts before `column`; `Stopped` as above.
    fn last_before(&self, place: &Place<'_>, column: u32, work: &mut Work<'_>) -> Option<FindStep> {
        let mut columns = Columns::new(&place.row.text);
        let mut last = None;
        let spill = self.spill(place, work);
        self.each_match(place, spill, work, |found| {
            let is_before = columns.at(found.start) < column;
            if is_before {
                last = Some(found);
            }
            is_before
        });
        if work.is_over { Some(FindStep::Stopped) } else { last.map(|found| place.found(&found)) }
    }

    /// Where the match that comes over the cut before the row ends in it.
    fn spill(&self, place: &Place<'_>, work: &mut Work<'_>) -> usize {
        self.over_cut(place.before, place.row, work).map_or(0, |over| over.end)
    }

    /// Gives `take` each match that starts in the row at `from` or after it, by its bytes there, until it says `false`.
    /// The last one may end after the row, in the next. Those after the end of the work are not given.
    fn each_match(
        &self,
        place: &Place<'_>,
        from: usize,
        work: &mut Work<'_>,
        mut take: impl FnMut(Range<usize>) -> bool,
    ) {
        let text = place.row.text.as_str();
        let next = place.after.filter(|after| after.goes_on);
        let over = next.and_then(|next| self.over_cut(Some(place.row), next, work));
        let limit = over.as_ref().map_or(text.len(), |over| over.start);
        // The character beside a cut is seen: there is neither an end of the line nor the edge of a word.
        let mut seen = String::new();
        if place.row.goes_on {
            seen.extend(place.before.map_or(Some('\n'), |before| before.text.chars().next_back()));
        }
        let shift = seen.len();
        let next = text.get(limit..).and_then(|rest| rest.chars().next()).or_else(|| next?.text.chars().next());
        let seen = if shift == 0 && next.is_none() {
            Cow::Borrowed(text)
        } else {
            seen.push_str(text.get(..limit).unwrap_or(text));
            seen.extend(next);
            Cow::Owned(seen)
        };
        let mut at = shift + from;
        while let Some(found) = self.pattern.first(&seen, at, next.is_some(), work) {
            at = found.end;
            if !take(found.start - shift..found.end - shift) {
                return;
            }
        }
        if let Some(over) = over.filter(|_| !work.is_over) {
            take(over.start..text.len() + over.end);
        }
    }

    /// The match that goes over the cut between two rows of one line: its start in `before` and its end in `row`. It is
    /// told by the characters about the cut alone, so both rows tell the same one.
    fn over_cut(&self, before: Option<&RawRow>, row: &RawRow, work: &mut Work<'_>) -> Option<Range<usize>> {
        let before = before.filter(|_| row.goes_on)?.text.as_str();
        let wanted = self.pattern.characters.max(CARRY);
        // No more than a half: the two ends of a row never meet.
        let tail = wanted.min(before.chars().count() / 2);
        let head = if wanted > CARRY { wanted.min(row.text.chars().count() / 2).max(CARRY) } else { CARRY };
        let tail_start = before.char_indices().nth_back(tail.checked_sub(1)?).map_or(0, |(at, _)| at);
        let seen_from = before.get(..tail_start)?.char_indices().next_back().map_or(0, |(at, _)| at);
        let next = row.text.char_indices().nth(head).map(|(at, next)| at + next.len_utf8());
        let seen = format!("{}{}", before.get(seen_from..)?, row.text.get(..next.unwrap_or(row.text.len()))?);
        let cut = before.len() - seen_from;
        let mut at = tail_start - seen_from;
        loop {
            let found = self.pattern.first(&seen, at, next.is_some(), work).filter(|found| found.start < cut)?;
            if found.end > cut {
                return Some(seen_from + found.start..found.end - cut);
            }
            at = found.end;
        }
    }
}

/// How long the expression may still be run.
struct Work<'a> {
    go_on: &'a mut dyn FnMut() -> bool,
    /// What it may still cost; `None` for whatever it does.
    left: Option<usize>,
    is_over: bool,
}

impl<'a> Work<'a> {
    fn new(go_on: &'a mut dyn FnMut() -> bool, left: Option<usize>) -> Self {
        Self { go_on, left, is_over: false }
    }

    /// Whether the expression may be run once more, for `cost`; once it may not, never again. So no single run costs
    /// more than all of them may.
    fn may_run(&mut self, cost: usize) -> bool {
        if !self.is_over {
            self.is_over = self.left.is_some_and(|left| left < cost) || !(self.go_on)();
            self.left = self.left.map(|left| left.saturating_sub(cost));
        }
        !self.is_over
    }

    fn has_budget(&self) -> bool {
        self.left.is_some()
    }

    /// The last run cost less than it might have, by `cost`.
    fn give_back(&mut self, cost: usize) {
        self.left = self.left.map(|left| left.saturating_add(cost));
    }
}

/// A row and those beside it.
struct Place<'a> {
    row: &'a RawRow,
    before: Option<&'a RawRow>,
    after: Option<&'a RawRow>,
}

impl Place<'_> {
    fn found(&self, found: &Range<usize>) -> FindStep {
        let mut columns = Columns::new(&self.row.text);
        let from = TextPoint { offset: self.row.offset, column: columns.at(found.start) };
        let to = match (found.end.checked_sub(self.row.text.len()), self.after) {
            (Some(end), Some(after)) if end > 0 => {
                TextPoint { offset: after.offset, column: Columns::new(&after.text).at(end) }
            }
            _ => TextPoint { offset: self.row.offset, column: columns.at(found.end) },
        };
        FindStep::Found { from, to }
    }
}

/// The row before the one at `at` of `rows`, which `before` is before.
fn neighbour<'a>(before: Option<&'a RawRow>, rows: &'a [RawRow], at: usize) -> Option<&'a RawRow> {
    at.checked_sub(1).map_or(before, |at| rows.get(at))
}

/// The UTF-16 units before places of a text that come one after another.
struct Columns<'a> {
    text: &'a str,
    at: usize,
    units: usize,
}

impl<'a> Columns<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, at: 0, units: 0 }
    }

    /// The units before the byte `to`, or before the end of the text when it is after it.
    fn at(&mut self, to: usize) -> u32 {
        let to = to.min(self.text.len());
        self.units += self.text.get(self.at..to).unwrap_or_default().chars().map(char::len_utf16).sum::<usize>();
        self.at = to;
        u32::try_from(self.units).unwrap_or(u32::MAX)
    }
}
