use std::fmt;

use commander_core::{ContentError, LineEndings};

use crate::bytes::Bytes;
use crate::encodings::TextEncoding;
use crate::line_ends::{LineBreak, break_at, line_breaks};

/// How many bytes the index counts at once.
pub const INDEX_BLOCK: u32 = 1024 * 1024;

/// The line ends before each block of a file: 8 bytes a MiB. It reads nothing by itself to grow, so its owner reads with
/// no lock held.
///
/// A line end is before a block when the next line starts at the block or before it; so a `\r\n` across two blocks is
/// before neither, and a lone `\r` that ends a block is before the next one.
pub struct LineIndex {
    encoding: TextEncoding,
    /// The line ends before each block taken.
    before: Vec<u64>,
    /// The line ends in what was taken.
    ends: u64,
    read_to: u64,
    /// Whether what was taken ends by a `\r`, which a `\n` may follow.
    waits: bool,
    /// Whether what was taken ends by a line end, that `\r` aside.
    ended: bool,
    finished: bool,
    seen: Seen,
}

/// Which line ends were seen.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    lf: bool,
    crlf: bool,
    cr: bool,
}

impl LineIndex {
    /// Nothing is counted yet.
    pub fn new(encoding: TextEncoding) -> Self {
        Self {
            encoding,
            before: Vec::new(),
            ends: 0,
            read_to: 0,
            waits: false,
            ended: false,
            finished: false,
            seen: Seen::default(),
        }
    }

    /// The next bytes, from [`Self::read_to`]: a whole [`INDEX_BLOCK`], or the file's last ones. So nothing is taken after
    /// a block of another length, nor after [`Self::finish`]: `read_to` stays, and the owner stops at a short block.
    pub fn take(&mut self, block: &[u8]) {
        let is_next = self.read_to == block_start(self.before.len());
        if self.finished || !is_next || block.is_empty() {
            return;
        }
        let follows = break_at(self.encoding, block, 0) == Some(LineBreak::Feed);
        if self.waits && !follows {
            self.ends += 1;
            self.seen.cr = true;
        }
        self.before.push(self.ends);

        // Whether the unit at `returned` is a `\r`: the start of the block, when the last one ended by one.
        let mut returned = self.waits.then_some(0);
        let unit = self.encoding.unit();
        self.waits = false;
        self.ended = false;
        for (at, line_break) in line_breaks(self.encoding, block) {
            let is_last = at + unit >= block.len();
            match line_break {
                LineBreak::Feed if returned == Some(at) => self.seen.crlf = true,
                LineBreak::Feed => self.seen.lf = true,
                LineBreak::Return => {
                    returned = Some(at + unit);
                    if is_last {
                        self.waits = true;
                        break;
                    }
                    if break_at(self.encoding, block, at + unit) == Some(LineBreak::Feed) {
                        continue;
                    }
                    self.seen.cr = true;
                }
            }
            self.ends += 1;
            self.ended = is_last;
        }
        self.read_to = self.read_to.saturating_add(u64::try_from(block.len()).unwrap_or(u64::MAX));
    }

    /// No more bytes: a last line without a line end counts, a last lone `\r` is a line end.
    pub fn finish(&mut self) {
        if self.waits {
            self.waits = false;
            self.ended = true;
            self.ends += 1;
            self.seen.cr = true;
        }
        self.finished = true;
    }

    /// The lines found so far: the line ends, and the last line without one once all is read.
    pub fn lines(&self) -> u64 {
        self.ends + u64::from(self.finished && self.read_to > 0 && !self.ended)
    }

    /// How far it has read: where the next block starts.
    pub fn read_to(&self) -> u64 {
        self.read_to
    }

    /// How the lines seen so far end.
    pub fn endings(&self) -> LineEndings {
        match (self.seen.lf, self.seen.crlf, self.seen.cr) {
            (false, false, false) => LineEndings::None,
            (true, false, false) => LineEndings::Lf,
            (false, true, false) => LineEndings::Crlf,
            (false, false, true) => LineEndings::Cr,
            _ => LineEndings::Mixed,
        }
    }

    /// The number, from 1, of the line that holds `offset`; `None` past what was taken. Reads at most one block.
    pub fn line_at(&self, bytes: &dyn Bytes, offset: u64) -> Result<Option<u64>, ContentError> {
        if offset >= self.read_to {
            return Ok(None);
        }
        let number = offset / u64::from(INDEX_BLOCK);
        let Some(before) = usize::try_from(number).ok().and_then(|number| self.before.get(number)) else {
            return Ok(None);
        };
        // With the unit of `offset`: a line feed there ends the line of the carriage return before it.
        let unit = u64::try_from(self.encoding.unit()).unwrap_or(1);
        let within = offset % u64::from(INDEX_BLOCK);
        let from = offset - within;
        let within = within - within % unit;
        let wanted = (within + unit).min(self.read_to - from);
        let read = bytes.read_at(from, u32::try_from(wanted).unwrap_or(INDEX_BLOCK))?;
        if u64::try_from(read.len()) != Ok(wanted) {
            return Ok(None);
        }
        let within = usize::try_from(within).unwrap_or(usize::MAX);
        let ends = line_starts(self.encoding, &read).take_while(|start| *start <= within).count();
        Ok(Some(before + u64::try_from(ends).unwrap_or(u64::MAX) + 1))
    }

    /// Where line `line` starts; `None` for 0 and for a line not found yet. Reads at most one block.
    ///
    /// After a block that was not whole the lines are those up to its end, and any later one is `None`.
    pub fn offset_of(&self, bytes: &dyn Bytes, line: u64) -> Result<Option<u64>, ContentError> {
        // The line ends before it.
        let Some(ends) = line.checked_sub(1).filter(|ends| *ends <= self.ends && self.read_to > 0) else {
            return Ok(None);
        };
        if ends == 0 {
            return Ok(Some(0));
        }
        // The last block with fewer line ends before it; the first has none.
        let number = self.before.partition_point(|before| *before < ends).saturating_sub(1);
        let before = self.before.get(number).copied().unwrap_or_default();
        let from = block_start(number);
        let wanted = self.read_to.saturating_sub(from).min(u64::from(INDEX_BLOCK));
        let read = bytes.read_at(from, u32::try_from(wanted).unwrap_or(INDEX_BLOCK))?;

        let nth = usize::try_from(ends - before - 1).unwrap_or(usize::MAX);
        let start = line_starts(self.encoding, &read).nth(nth).map(|at| from + u64::try_from(at).unwrap_or(u64::MAX));
        // Nothing follows the last line end.
        Ok(start.filter(|start| *start < self.read_to))
    }
}

/// Where the block `number` starts.
fn block_start(number: usize) -> u64 {
    u64::try_from(number).unwrap_or(u64::MAX).saturating_mul(u64::from(INDEX_BLOCK))
}

/// Where a line starts after each line end of `bytes`; a `\r` at their end is taken as a line end.
fn line_starts(encoding: TextEncoding, bytes: &[u8]) -> impl Iterator<Item = usize> + '_ {
    let unit = encoding.unit();
    line_breaks(encoding, bytes).filter_map(move |(at, line_break)| {
        let is_half = line_break == LineBreak::Return && break_at(encoding, bytes, at + unit) == Some(LineBreak::Feed);
        (!is_half).then_some(at + unit)
    })
}

/// Prints numbers alone.
impl fmt::Debug for LineIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LineIndex")
            .field("encoding", &self.encoding)
            .field("lines", &self.lines())
            .field("read_to", &self.read_to)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use proptest::prelude::*;

    use super::*;
    use crate::bytes::recorded::{Broken, Computed};
    use crate::encodings::samples::all_encodings;
    use crate::rows::rows_from;

    const BLOCK: usize = INDEX_BLOCK as usize;

    /// The index of a whole file.
    fn indexed(encoding: TextEncoding, file: &[u8]) -> LineIndex {
        let mut index = LineIndex::new(encoding);
        for block in file.chunks(BLOCK) {
            index.take(block);
        }
        index.finish();
        index
    }

    fn utf_8(file: &[u8]) -> LineIndex {
        indexed(TextEncoding::UTF_8, file)
    }

    /// `fill` up to `length` bytes, then `end`.
    fn filled(length: usize, end: &[u8]) -> Vec<u8> {
        let mut file = vec![b'x'; length];
        file.extend_from_slice(end);
        file
    }

    /// The start of each line, by a plain walk over the units of the file.
    fn plain_starts(encoding: TextEncoding, file: &[u8]) -> Vec<u64> {
        let size = encoding.unit();
        let units: Vec<&[u8]> = file.chunks(size).collect();
        let [feed, carriage] = ["\n", "\r"].map(|end| encoding.encode(end));
        let is = |at: usize, end: &[u8]| units.get(at).is_some_and(|unit| *unit == end);
        let mut starts = Vec::new();
        if !file.is_empty() {
            starts.push(0);
        }
        for at in 0..units.len() {
            let ends = is(at, &feed) || (is(at, &carriage) && !is(at + 1, &feed));
            if ends && at + 1 < units.len() {
                starts.push(u64::try_from((at + 1) * size).unwrap());
            }
        }
        starts
    }

    mod negative {
        use super::*;

        #[test]
        fn line_zero_is_nowhere() {
            let file = b"a\nb\n".to_vec();

            assert_eq!(utf_8(&file).offset_of(&file, 0), Ok(None));
        }

        #[test]
        fn a_line_past_the_last_is_not_found() {
            for file in [b"a\nb\n".to_vec(), b"a\nb".to_vec(), b"a\rb\r".to_vec(), b"a\r\nb\r\n".to_vec()] {
                let index = utf_8(&file);

                assert_eq!(index.lines(), 2);
                assert_eq!(index.offset_of(&file, 2).unwrap().map(|at| file[usize::try_from(at).unwrap()]), Some(b'b'));
                assert_eq!(index.offset_of(&file, 3), Ok(None));
                assert_eq!(index.offset_of(&file, u64::MAX), Ok(None));
            }
        }

        #[test]
        fn an_offset_not_taken_yet_has_no_number() {
            let file = filled(BLOCK - 1, b"\nsecond\nthird");
            let mut index = LineIndex::new(TextEncoding::UTF_8);
            assert_eq!(index.line_at(&file, 0), Ok(None));
            assert_eq!(index.offset_of(&file, 1), Ok(None));

            index.take(&file[..BLOCK]);
            assert_eq!(index.read_to(), u64::from(INDEX_BLOCK));
            assert_eq!(index.line_at(&file, u64::from(INDEX_BLOCK) - 1), Ok(Some(1)));
            for offset in [u64::from(INDEX_BLOCK), u64::MAX] {
                assert_eq!(index.line_at(&file, offset), Ok(None));
            }
            assert_eq!(index.offset_of(&file, 2), Ok(None));

            index.take(&file[BLOCK..]);
            index.finish();
            assert_eq!(index.line_at(&file, u64::from(INDEX_BLOCK)), Ok(Some(2)));
            assert_eq!(index.offset_of(&file, 2), Ok(Some(u64::from(INDEX_BLOCK))));
            assert_eq!(index.lines(), 3);
        }

        #[test]
        fn an_empty_file_has_no_line() {
            let file = Vec::new();
            let mut index = utf_8(&file);
            index.take(&[]);

            assert_eq!((index.lines(), index.read_to(), index.endings()), (0, 0, LineEndings::None));
            assert_eq!(index.line_at(&file, 0), Ok(None));
            assert_eq!(index.offset_of(&file, 1), Ok(None));
        }

        #[test]
        fn a_line_end_across_two_blocks_counts_once() {
            let file = filled(BLOCK - 1, b"\r\nb");
            let border = u64::from(INDEX_BLOCK);
            let mut index = LineIndex::new(TextEncoding::UTF_8);
            index.take(&file[..BLOCK]);
            // Not known yet: a line feed may follow.
            assert_eq!((index.lines(), index.endings()), (0, LineEndings::None));
            index.take(&file[BLOCK..]);
            index.finish();

            assert_eq!((index.lines(), index.endings()), (2, LineEndings::Crlf));
            assert_eq!(index.line_at(&file, border - 1), Ok(Some(1)));
            assert_eq!(index.line_at(&file, border), Ok(Some(1)));
            assert_eq!(index.line_at(&file, border + 1), Ok(Some(2)));
            assert_eq!(index.offset_of(&file, 2), Ok(Some(border + 1)));

            // A lone one there is a line end of its own.
            let file = filled(BLOCK - 1, b"\rb");
            let index = utf_8(&file);
            assert_eq!((index.lines(), index.endings()), (2, LineEndings::Cr));
            assert_eq!(index.line_at(&file, border), Ok(Some(2)));
            assert_eq!(index.offset_of(&file, 2), Ok(Some(border)));
        }

        #[test]
        fn a_line_longer_than_a_block_is_one_line() {
            let file = Computed::new(2_500_000, |at| if at == 2_400_000 { b'\n' } else { b'x' });
            let mut index = LineIndex::new(TextEncoding::UTF_8);
            for block in 0..3 {
                index.take(&file.read_at(block * u64::from(INDEX_BLOCK), INDEX_BLOCK).unwrap());
            }
            index.finish();
            file.bytes_read.set(0);

            assert_eq!(index.lines(), 2);
            assert_eq!(index.line_at(&file, 2_400_000), Ok(Some(1)));
            assert_eq!(index.line_at(&file, 2_400_001), Ok(Some(2)));
            assert_eq!(index.offset_of(&file, 2), Ok(Some(2_400_001)));
            assert!(file.bytes_read.get() <= 3 * u64::from(INDEX_BLOCK));
            assert_eq!(file.reads.get(), 3 + 3);
        }

        #[test]
        fn a_failed_read_is_the_callers_error_and_a_short_one_finds_nothing() {
            let text = b"a\nb\nc\n".to_vec();
            let index = utf_8(&text);
            let mut file = Broken { file: text, size: 6, until: Cell::new(1), fails: true };

            assert_eq!(index.line_at(&file, 4), Err(ContentError::Changed));
            assert_eq!(index.offset_of(&file, 3), Err(ContentError::Changed));
            file.fails = false;
            assert_eq!(index.line_at(&file, 4), Ok(None));
            assert_eq!(index.offset_of(&file, 3), Ok(None));
        }

        #[test]
        fn nothing_is_taken_after_a_block_that_is_not_whole() {
            let file = b"a\nb\nc\nd\n".to_vec();
            let mut index = LineIndex::new(TextEncoding::UTF_8);
            for block in file.chunks(3) {
                index.take(block);
            }
            index.finish();

            assert_eq!((index.read_to(), index.lines()), (3, 2));
            let starts: Vec<_> = (0..6).map(|line| index.offset_of(&file, line).unwrap()).collect();
            assert_eq!(starts, [None, Some(0), Some(2), None, None, None]);
            assert_eq!(index.line_at(&file, 2), Ok(Some(2)));
            assert_eq!(index.line_at(&file, 3), Ok(None));

            // Two blocks at once are no block either: only what one question may read is found.
            let mut index = LineIndex::new(TextEncoding::UTF_8);
            let file = filled(2 * BLOCK - 1, b"\nb\nc");
            index.take(&file[..2 * BLOCK]);
            index.take(&file[2 * BLOCK..]);
            index.finish();
            assert_eq!((index.read_to(), index.lines()), (2 * u64::from(INDEX_BLOCK), 1));
            for line in 2..5 {
                assert_eq!(index.offset_of(&file, line), Ok(None));
            }
        }

        #[test]
        fn a_line_feed_inside_a_utf_16_unit_is_no_line_end() {
            for encoding in [TextEncoding::UTF_16_LE, TextEncoding::UTF_16_BE] {
                let file = encoding.encode("\u{0a0a}\u{010a}\u{0a01}\u{0d0d}\n\u{0a00}");
                let index = indexed(encoding, &file);

                assert_eq!((index.lines(), index.endings()), (2, LineEndings::Lf));
                assert_eq!(index.offset_of(&file, 2), Ok(Some(10)));
                assert_eq!(index.line_at(&file, 9), Ok(Some(1)));
                assert_eq!(index.line_at(&file, 11), Ok(Some(2)));
            }
        }

        #[test]
        fn both_halves_of_a_line_end_are_in_the_line_they_end() {
            for encoding in [TextEncoding::UTF_8, TextEncoding::UTF_16_LE, TextEncoding::UTF_16_BE] {
                let file = encoding.encode("a\r\nb");
                let index = indexed(encoding, &file);
                let next = u64::try_from(encoding.unit() * 3).unwrap();

                for offset in 0..next {
                    assert_eq!(index.line_at(&file, offset), Ok(Some(1)), "{offset}");
                }
                assert_eq!(index.line_at(&file, next), Ok(Some(2)));
            }
        }

        #[test]
        fn never_prints_a_byte() {
            let printed = format!("{:?}", utf_8(b"secret\nsecret"));

            assert!(printed.starts_with("LineIndex") && printed.contains("lines: 2"), "{printed}");
            assert!(!printed.contains("secret"));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_last_line_without_a_line_end_counts() {
            for (file, lines) in [("a", 1), ("a\n", 1), ("a\nb", 2), ("\n", 1), ("\r", 1), ("\r\n", 1), ("\r\r\n\n", 3)]
            {
                assert_eq!(utf_8(file.as_bytes()).lines(), lines, "{file:?}");
            }
        }

        #[test]
        fn tells_mixed_line_ends() {
            for (file, endings) in [
                ("a", LineEndings::None),
                ("a\nb\n", LineEndings::Lf),
                ("a\r\nb\r\n", LineEndings::Crlf),
                ("a\rb\r", LineEndings::Cr),
                ("a\nb\r\n", LineEndings::Mixed),
                ("a\r\r\n", LineEndings::Mixed),
                ("a\n\r", LineEndings::Mixed),
            ] {
                assert_eq!(utf_8(file.as_bytes()).endings(), endings, "{file:?}");
            }
        }

        #[test]
        fn keeps_eight_bytes_a_block() {
            let mut index = LineIndex::new(TextEncoding::UTF_8);
            let block = vec![b'\n'; BLOCK];
            for _ in 0..5 {
                index.take(&block);
            }
            index.finish();

            assert_eq!(index.lines(), 5 * u64::from(INDEX_BLOCK));
            assert_eq!(size_of_val(index.before.as_slice()), 5 * 8);
        }
    }

    /// Bytes full of line ends around a block's border.
    fn about_a_border() -> impl Strategy<Value = Vec<u8>> {
        let bytes = || prop::collection::vec(prop::sample::select(b"\r\n\0a".to_vec()), 0..24);
        (bytes(), prop::option::of((0..12_usize, bytes()))).prop_map(|(start, end)| match end {
            None => start,
            Some((before, end)) => {
                let mut file = filled(BLOCK - before, &end);
                file.splice(..start.len(), start);
                file
            }
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn a_line_and_its_offset_agree(file in about_a_border(), encoding in prop::sample::select(all_encodings())) {
            let index = indexed(encoding, &file);
            let starts = plain_starts(encoding, &file);

            prop_assert_eq!(index.lines(), u64::try_from(starts.len()).unwrap());
            for (line, start) in (1..).zip(&starts) {
                prop_assert_eq!(index.offset_of(&file, line).unwrap(), Some(*start));
                prop_assert_eq!(index.line_at(&file, *start).unwrap(), Some(line));
                if *start > 0 {
                    prop_assert_eq!(index.line_at(&file, start - 1).unwrap(), Some(line - 1));
                }
            }
        }

        /// The rows that do not go on are the lines of the index.
        #[test]
        fn the_rows_and_the_index_agree(
            parts in prop::collection::vec((prop::sample::select(vec!["\n", "\r", "\r\n", "x"]), 0..9_000_usize), 0..12),
            encoding in prop::sample::select(all_encodings()),
        ) {
            let text: String = parts.iter().map(|(end, length)| "x".repeat(*length) + end).collect();
            let file = encoding.encode(&text);
            let index = indexed(encoding, &file);
            let rows = rows_from(&file, encoding, 0, u32::MAX).unwrap();
            let starts: Vec<u64> = rows.iter().filter(|row| !row.goes_on).map(|row| row.offset).collect();

            prop_assert_eq!(starts, plain_starts(encoding, &file));
            for row in rows.iter().filter(|row| row.goes_on) {
                prop_assert_eq!(index.line_at(&file, row.offset).unwrap(), index.line_at(&file, row.offset - 1).unwrap());
            }
        }
    }
}
