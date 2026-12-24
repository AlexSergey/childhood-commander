use std::cell::Cell;
use std::fmt;

use commander_core::ContentError;

use crate::bytes::Bytes;
use crate::encodings::TextEncoding;
use crate::line_ends::{LineBreak, break_at, line_breaks};
use cut::cut_at;

mod cut;

#[cfg(test)]
mod tests;

/// No row is longer than this.
pub const ROW_BYTES: u64 = 16 * 1024;

/// A long line is cut near the multiples of this.
const CUT_EVERY: u64 = ROW_BYTES / 2;

/// How far back the start of a character is looked for, where two bytes may be paired in two ways.
const SYNC_BYTES: u64 = 64 * 1024;

/// One row of a text: a line, or a part of a long one.
#[derive(Clone, PartialEq, Eq)]
pub struct RawRow {
    /// Where it starts in the file.
    pub offset: u64,
    /// Where it ends, its line end included.
    pub end: u64,
    /// Whether it starts at a cut, inside a line.
    pub goes_on: bool,
    /// Its text without its line end, and without the byte order mark of the file.
    pub text: String,
}

/// Prints the length of the text, never the text.
impl fmt::Debug for RawRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RawRow")
            .field("offset", &self.offset)
            .field("end", &self.end)
            .field("goes_on", &self.goes_on)
            .field("text", &self.text.len())
            .finish()
    }
}

/// At most `count` rows from `offset`, a row's start; each ends after it. Empty at the end of the file. It reads many
/// small parts, so a file on a disk is given as [`Blocks`](crate::Blocks); the next two do as well.
pub fn rows_from(
    bytes: &dyn Bytes,
    encoding: TextEncoding,
    offset: u64,
    count: u32,
) -> Result<Vec<RawRow>, ContentError> {
    let source = Source::new(bytes, encoding);
    let mut rows = Vec::new();
    let mut start = source.place(offset);
    for _ in 0..count {
        let end = source.row_end(start)?;
        // A file shorter than it says may end inside the unit that `offset` is in: that row was given before.
        let Some(row) = source.row(start, end)?.filter(|row| row.end > offset) else {
            break;
        };
        start = row.end;
        rows.push(row);
    }
    Ok(rows)
}

/// The rows from `offset`, a row's start, up to the first that ends at `limit` or after it.
pub(crate) fn rows_to(
    bytes: &dyn Bytes,
    encoding: TextEncoding,
    offset: u64,
    limit: u64,
) -> Result<Vec<RawRow>, ContentError> {
    let mut rows = Vec::new();
    let mut start = offset;
    while start < limit {
        let Some(row) = rows_from(bytes, encoding, start, 1)?.pop() else {
            break;
        };
        start = row.end;
        rows.push(row);
    }
    Ok(rows)
}

/// At most `count` rows that end at `offset` (a row's start, or the size), in the file's order.
pub fn rows_before(
    bytes: &dyn Bytes,
    encoding: TextEncoding,
    offset: u64,
    count: u32,
) -> Result<Vec<RawRow>, ContentError> {
    let source = Source::new(bytes, encoding);
    let mut rows = Vec::new();
    let mut end = source.place(offset);
    for _ in 0..count {
        if end == 0 {
            break;
        }
        let start = source.row_start(end - 1)?;
        rows.extend(source.row(start, end)?);
        end = start;
    }
    rows.reverse();
    Ok(rows)
}

/// The start of the row that holds `offset`; of the last row for the size and above; 0 for an empty file.
pub fn row_start(bytes: &dyn Bytes, encoding: TextEncoding, offset: u64) -> Result<u64, ContentError> {
    Source::new(bytes, encoding).row_start(offset)
}

/// A file and its encoding, for one call.
struct Source<'a> {
    bytes: &'a dyn Bytes,
    encoding: TextEncoding,
    /// Where the file ends: what it said, or less once a read was short.
    size: Cell<u64>,
}

impl<'a> Source<'a> {
    fn new(bytes: &'a dyn Bytes, encoding: TextEncoding) -> Self {
        Self { bytes, encoding, size: Cell::new(bytes.size()) }
    }

    /// The bytes from `from` up to `to` or the end of the file.
    fn read(&self, from: u64, to: u64) -> Result<Vec<u8>, ContentError> {
        let wanted = to.min(self.size.get()).saturating_sub(from);
        if wanted == 0 {
            return Ok(Vec::new());
        }
        let read = self.bytes.read_at(from, u32::try_from(wanted).unwrap_or(u32::MAX))?;
        let length = length_of(&read);
        if length < wanted {
            self.size.set(from + length);
        }
        Ok(read)
    }

    fn unit(&self) -> u64 {
        if self.encoding.unit() == 2 { 2 } else { 1 }
    }

    /// The start of the unit that `offset` is in.
    fn whole_unit(&self, offset: u64) -> u64 {
        offset - offset % self.unit()
    }

    /// `offset` as a place where a row may start or end: a whole unit, or the end of the file, which a last odd byte of
    /// UTF-16 makes no whole unit.
    fn place(&self, offset: u64) -> u64 {
        let size = self.size.get();
        if offset < size { self.whole_unit(offset) } else { size }
    }

    /// Whether a line that reaches `near`, a multiple of `CUT_EVERY`, is cut there: no line end is just before it.
    fn is_cut(&self, near: u64) -> Result<bool, ContentError> {
        Ok(line_breaks(self.encoding, &self.read(near - CUT_EVERY, near)?).next().is_none())
    }

    /// Where the row that starts at `start` ends: after its line end, at a cut or at the end of the file.
    fn row_end(&self, start: u64) -> Result<u64, ContentError> {
        let mut from = start;
        loop {
            // The next multiple; past the largest there is only the end of the file.
            let near = (from - from % CUT_EVERY).saturating_add(CUT_EVERY);
            // One unit more: a line feed may follow the last carriage return.
            let bytes = self.read(from, near.saturating_add(self.unit()))?;
            if let Some(end) = line_breaks(self.encoding, &bytes)
                .map(|(at, line_break)| (from + offset_in(at), self.break_end(&bytes, at, line_break)))
                .find_map(|(place, length)| (place < near).then_some(place + length))
            {
                return Ok(end);
            }
            if near >= self.size.get() {
                return Ok(self.size.get());
            }
            // The cut that this row starts at may be a little before the same multiple.
            if self.is_cut(near)? {
                let cut = cut_at(self, near)?;
                if cut > start {
                    return Ok(cut);
                }
            }
            from = near;
        }
    }

    /// How many bytes the line end at `at` has, from there.
    fn break_end(&self, bytes: &[u8], at: usize, line_break: LineBreak) -> u64 {
        let is_pair = line_break == LineBreak::Return
            && break_at(self.encoding, bytes, at + self.encoding.unit()) == Some(LineBreak::Feed);
        if is_pair { 2 * self.unit() } else { self.unit() }
    }

    fn row_start(&self, offset: u64) -> Result<u64, ContentError> {
        let size = self.size.get();
        if size == 0 {
            return Ok(0);
        }
        let offset = self.whole_unit(offset.min(size - 1));
        let mut near = offset - offset % CUT_EVERY;
        // The cut near the next multiple may be up to 3 bytes before it.
        let next = near.saturating_add(CUT_EVERY);
        if next < size && next - offset <= 3 && self.is_cut(next)? {
            let cut = cut_at(self, next)?;
            if cut <= offset {
                return Ok(cut);
            }
        }
        let mut to = offset;
        loop {
            // One unit more: a line feed at `offset` belongs to the carriage return before it.
            let bytes = self.read(near, to.saturating_add(self.unit()))?;
            let last_end = line_breaks(self.encoding, &bytes)
                .rev()
                .map(|(at, line_break)| (near + offset_in(at), self.break_end(&bytes, at, line_break)))
                .find_map(|(place, length)| (place < to && place + length <= offset).then_some(place + length));
            if let Some(start) = last_end {
                return Ok(start);
            }
            if near == 0 {
                return Ok(0);
            }
            if self.is_cut(near)? {
                return cut_at(self, near);
            }
            to = near;
            near -= CUT_EVERY;
        }
    }

    /// The row from `start` to `end`; `None` when the file has no byte there.
    fn row(&self, start: u64, end: u64) -> Result<Option<RawRow>, ContentError> {
        let before = start.saturating_sub(self.unit());
        let read = self.read(before, end)?;
        let unit = usize::try_from(start - before).unwrap_or_default();
        let bytes = read.get(unit..).unwrap_or_default();
        if bytes.is_empty() {
            return Ok(None);
        }
        let goes_on = start > 0 && break_at(self.encoding, &read, 0).is_none();
        let mark = if start == 0 { self.encoding.byte_order_mark() } else { &[] };
        let mut text = self.encoding.decode(bytes.strip_prefix(mark).unwrap_or(bytes));
        // The line end is decoded with its line: it may show that the character before it is cut.
        if text.ends_with('\n') {
            text.pop();
        }
        if text.ends_with('\r') {
            text.pop();
        }
        Ok(Some(RawRow { offset: start, end: start + length_of(bytes), goes_on, text }))
    }
}

fn length_of(bytes: &[u8]) -> u64 {
    offset_in(bytes.len())
}

fn offset_in(at: usize) -> u64 {
    u64::try_from(at).unwrap_or(u64::MAX)
}
