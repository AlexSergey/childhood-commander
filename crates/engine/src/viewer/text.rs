//! The window of rows a text is shown by: read about one place, whatever the size of the file.

use std::collections::VecDeque;
use std::sync::Arc;

use commander_content::{
    Blocks, Bytes, ENCODINGS, FileKind, Finder, RawRow, TextEncoding, guess_encoding, row_start, rows_before, rows_from,
};
use commander_core::{
    CancelToken, ContentError, HexRow, LineEndings, TextBody, TextRow, VIEWER_ROWS, ViewerPlace, WINDOW_BYTES,
};

/// How many rows are read at once: the longest ones fill half a window.
const STEP: u32 = 32;

/// From this part of the file on, `Fraction` is the end.
const WHOLE: u16 = 10_000;

/// The bytes of the longest byte order mark.
const MARK_BYTES: usize = 3;

/// A window and what is known of its rows beside.
pub(super) struct Rows {
    pub(super) body: TextBody,
    pub(super) numbers: Numbers,
}

/// What the numbers of the rows of a window follow from.
#[derive(Clone, Default)]
pub(super) struct Numbers {
    /// Whether each row starts a line; the others go on one.
    starts: Vec<bool>,
    /// The number of the line that holds the first row, once it is known.
    first: Option<u64>,
}

impl Numbers {
    pub(super) fn is_known(&self) -> bool {
        self.first.is_some()
    }

    /// Forgets the number, not the rows.
    pub(super) fn forget(&mut self) {
        self.first = None;
    }

    /// The rows of `body` as they were read.
    pub(super) fn raw_rows(&self, body: &TextBody) -> Vec<RawRow> {
        let raw = |(row, starts): (&TextRow, &bool)| {
            let (offset, end, text) = (row.offset, row.end, row.text.clone());
            RawRow { offset, end, goes_on: !starts, text }
        };
        body.rows.iter().zip(&self.starts).map(raw).collect()
    }

    /// The line that holds the row `index`.
    fn line_of(&self, index: usize) -> Option<u64> {
        Some(self.first? + self.starts_to(index)?)
    }

    /// Takes the number from that of the line that holds the row `index`, `line`.
    fn follow(&mut self, index: usize, line: u64) {
        self.first = self.starts_to(index).and_then(|starts| line.checked_sub(starts));
    }

    /// How many lines start after the first row, up to the row `index`.
    fn starts_to(&self, index: usize) -> Option<u64> {
        let starts = self.starts.get(1..=index)?;
        u64::try_from(starts.iter().filter(|starts| **starts).count()).ok()
    }

    /// Gives each row of `body` that starts a line its number, `first` being that of the line of the first row. Whether
    /// that is something new to see: inside one long line it is not.
    pub(super) fn tell(&mut self, body: &mut TextBody, first: u64) -> bool {
        self.first = Some(first);
        let mut line = first;
        for (index, (row, starts)) in body.rows.iter_mut().zip(&self.starts).enumerate() {
            line += u64::from(*starts && index > 0);
            row.line = starts.then_some(line);
        }
        self.starts.contains(&true)
    }
}

impl Rows {
    /// Takes the numbers from the line at the anchor.
    pub(super) fn follow_anchor(&mut self, line: u64) {
        if let Some(index) = self.body.rows.iter().position(|row| row.offset == self.body.anchor) {
            self.numbers.follow(index, line);
        }
    }

    /// Takes the numbers from those of `body`, another window of the same text, where the two overlap.
    pub(super) fn follow_window(&mut self, body: &TextBody, numbers: &Numbers) {
        let Some(first) = body.rows.first() else { return };
        // Both in the order of the file: the first row they share is the first of one of them.
        let shared = self.body.rows.iter().position(|row| row.offset >= first.offset).and_then(|index| {
            let offset = self.body.rows.get(index)?.offset;
            Some((index, body.rows.iter().position(|row| row.offset == offset)?))
        });
        if let Some((index, line)) = shared.and_then(|(index, other)| Some((index, numbers.line_of(other)?))) {
            self.numbers.follow(index, line);
        }
    }

    /// The body, each row with its number when that is known, and what the numbers follow from.
    pub(super) fn told(self) -> (TextBody, Numbers) {
        let Self { mut body, mut numbers } = self;
        if let Some(first) = numbers.first {
            numbers.tell(&mut body, first);
        }
        (body, numbers)
    }
}

/// How the session's file is read as text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TextShown {
    encoding: TextEncoding,
    /// Whether nothing proves the encoding.
    guessed: bool,
}

impl TextShown {
    /// By the file's first bytes, `head`, `whole` when they are all of it. What is no text is read as UTF-8, unless it
    /// has a byte order mark.
    pub(super) fn of(kind: FileKind, head: &[u8], whole: bool) -> Self {
        if is_text(kind) {
            let guess = guess_encoding(head, whole);
            return Self { encoding: guess.encoding, guessed: !guess.sure };
        }
        let marked = guess_encoding(head.get(..MARK_BYTES).unwrap_or(head), false);
        if marked.bom > 0 {
            return Self { encoding: marked.encoding, guessed: false };
        }
        Self { encoding: TextEncoding::UTF_8, guessed: true }
    }

    /// By the encoding the user chose.
    pub(super) fn chosen(encoding: TextEncoding) -> Self {
        Self { encoding, guessed: false }
    }

    pub(super) fn encoding(&self) -> TextEncoding {
        self.encoding
    }

    pub(super) fn is_guessed(&self) -> bool {
        self.guessed
    }
}

/// Whether a file of `kind` opens on its text.
pub(super) fn is_text(kind: FileKind) -> bool {
    match kind {
        FileKind::Markdown
        | FileKind::Html
        | FileKind::Csv
        | FileKind::Tsv
        | FileKind::Json
        | FileKind::Xml
        | FileKind::Text => true,
        FileKind::Picture(_) | FileKind::Drawn | FileKind::Binary => false,
    }
}

/// What marks the rows of one read.
pub(super) struct Marker {
    pub(super) finder: Arc<Finder>,
    /// Cancelled once the rows are not wanted.
    pub(super) turn: CancelToken,
    /// Cancelled once their marks are not wanted: the rows come without those not found yet.
    pub(super) unwanted: CancelToken,
}

impl Marker {
    /// The marks of `rows` found until somebody wants something else, or until they cost too much.
    pub(super) fn marks(&self, before: Option<&RawRow>, rows: &[RawRow], after: Option<&RawRow>) -> Vec<Vec<[u32; 2]>> {
        let mut go_on = || !self.turn.is_cancelled() && !self.unwanted.is_cancelled();
        self.finder.row_marks(before, rows, after, &mut go_on)
    }

    /// Which rows of a table or a tree have a cell, a name or a value with a match, by all of it, as `marks`.
    pub(super) fn rows_with(&self, rows: impl IntoIterator<Item: IntoIterator<Item: AsRef<str>>>) -> Vec<bool> {
        self.finder.rows_with(rows, &mut || !self.turn.is_cancelled() && !self.unwanted.is_cancelled())
    }

    /// Marks rows of bytes, unless somebody wants something else.
    pub(super) fn mark_bytes(&self, bytes: &dyn Bytes, rows: &mut [HexRow]) -> Result<(), ContentError> {
        if self.turn.is_cancelled() || self.unwanted.is_cancelled() {
            return Ok(());
        }
        self.finder.mark_bytes(bytes, rows)
    }
}

/// The window about `at`, without numbers and with no word of its line ends, read through `Blocks` made for this call.
/// The row at the place comes first, then up to `before` rows above it in at most half of `WINDOW_BYTES`, then rows
/// below; at the end of the file more rows above take the room that is left. The rows are marked by
/// `marker`.
pub(super) fn text_body(
    bytes: &dyn Bytes,
    text: &TextShown,
    at: &ViewerPlace,
    before: u32,
    marker: Option<&Marker>,
) -> Result<Rows, ContentError> {
    let blocks = Blocks::new(bytes);
    let size = blocks.size();
    let source = Source { bytes: &blocks, encoding: text.encoding };
    let rows = |rows: VecDeque<RawRow>, size, anchor| {
        let rows = Vec::from(rows);
        let marks = marker.map(|marker| row_marks(&blocks, text.encoding, marker, &rows)).transpose()?;
        let starts = rows.iter().map(|row| !row.goes_on).collect();
        let marks = marks.unwrap_or_default().into_iter().chain(std::iter::repeat_with(Vec::new));
        let rows = rows.into_iter().zip(marks);
        let rows = rows.map(|(RawRow { offset, end, text, .. }, marks)| TextRow {
            offset,
            end,
            text,
            line: None,
            marks,
            start: None,
        });
        let body = TextBody {
            rows: rows.collect(),
            size,
            anchor,
            encoding: text.encoding.name().to_owned(),
            guessed: text.guessed,
            endings: LineEndings::None,
            encodings: ENCODINGS.iter().map(|name| (*name).to_owned()).collect(),
            answers: 0,
            gone: 0,
            read: 0,
            language: None,
            whole: false,
        };
        Ok(Rows { body, numbers: Numbers { starts, first: None } })
    };
    let Some(row) = source.row_at(place_in(size, at))? else {
        return rows(VecDeque::new(), size, 0);
    };
    let anchor = row.offset;
    let mut window = Window { decoded: row.text.len(), rows: VecDeque::from([row]) };
    window.add_above(&source, usize::try_from(before).unwrap_or(usize::MAX), WINDOW_BYTES / 2)?;
    // A file that ends before its size has no more rows: they are not asked for again.
    let size = window.add_below(&source)?.unwrap_or(size);
    if window.end() >= size {
        window.add_above(&source, usize::MAX, WINDOW_BYTES)?;
    }
    rows(window.rows, size, anchor)
}

/// The marks of `rows`, which touch: a match over an edge of them is told by the row beside it, which is read.
pub(super) fn row_marks(
    bytes: &dyn Bytes,
    encoding: TextEncoding,
    marker: &Marker,
    rows: &[RawRow],
) -> Result<Vec<Vec<[u32; 2]>>, ContentError> {
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else { return Ok(Vec::new()) };
    let before = if first.goes_on { rows_before(bytes, encoding, first.offset, 1)?.pop() } else { None };
    let after = rows_from(bytes, encoding, last.end, 1)?.pop();
    Ok(marker.marks(before.as_ref(), rows, after.as_ref()))
}

/// The byte of a file of `size` bytes that `at` names; the size for its end, and for a row of a table, which no text
/// has.
pub(super) fn place_in(size: u64, at: &ViewerPlace) -> u64 {
    match *at {
        ViewerPlace::Start => 0,
        ViewerPlace::Offset { offset } => offset,
        ViewerPlace::Fraction { of } if of < WHOLE => {
            u64::try_from(u128::from(size) * u128::from(of) / u128::from(WHOLE)).unwrap_or(size)
        }
        // Where a line starts is found by the count of the lines, before the rows are read.
        ViewerPlace::End | ViewerPlace::Line { .. } | ViewerPlace::Fraction { .. } | ViewerPlace::Row { .. } => size,
    }
}

struct Source<'a> {
    bytes: &'a dyn Bytes,
    encoding: TextEncoding,
}

impl Source<'_> {
    /// The row that holds the byte `place`, or the last one; `None` for a file without bytes.
    fn row_at(&self, place: u64) -> Result<Option<RawRow>, ContentError> {
        let start = row_start(self.bytes, self.encoding, place)?;
        let Some(row) = rows_from(self.bytes, self.encoding, start, 1)?.pop() else {
            // The file ends before its size.
            return self.row_before(start);
        };
        if !is_rest(&row) {
            return Ok(Some(row));
        }
        let line = self.row_before(row.offset)?;
        Ok(line.map(|line| RawRow { end: row.end, ..line }))
    }

    fn row_before(&self, offset: u64) -> Result<Option<RawRow>, ContentError> {
        Ok(rows_before(self.bytes, self.encoding, offset, 1)?.pop())
    }
}

/// Whether a line that was cut has nothing here but its line end: drawn, it would be an empty line that the file does not
/// have. It is counted in the row before it.
fn is_rest(row: &RawRow) -> bool {
    row.goes_on && row.text.is_empty()
}

/// Rows that touch, never none; what the file shows of them, in bytes of UTF-8.
struct Window {
    rows: VecDeque<RawRow>,
    decoded: usize,
}

impl Window {
    fn start(&self) -> u64 {
        self.rows.front().map_or(0, |row| row.offset)
    }

    fn end(&self) -> u64 {
        self.rows.back().map_or(0, |row| row.end)
    }

    /// Whether there is room for `row` while the window holds at most `limit` bytes.
    fn has_room(&self, row: &RawRow, limit: usize) -> bool {
        self.rows.len() < usize::try_from(VIEWER_ROWS).unwrap_or(usize::MAX) && self.decoded + row.text.len() <= limit
    }

    /// Adds at most `count` rows above, while all rows hold at most `limit` bytes.
    fn add_above(&mut self, source: &Source<'_>, count: usize, limit: usize) -> Result<(), ContentError> {
        let mut added = 0;
        let mut from = self.start();
        // The end of a line whose text is in the row above.
        let mut rest = None;
        while added < count {
            let page = rows_before(source.bytes, source.encoding, from, STEP)?;
            let Some(first) = page.first().map(|row| row.offset).filter(|first| *first < from) else { break };
            from = first;
            for mut row in page.into_iter().rev() {
                if is_rest(&row) {
                    rest = Some(row.end);
                    continue;
                }
                if added == count || !self.has_room(&row, limit) {
                    return Ok(());
                }
                row.end = rest.take().unwrap_or(row.end);
                self.decoded += row.text.len();
                self.rows.push_front(row);
                added += 1;
            }
        }
        Ok(())
    }

    /// Adds rows below while there is room; where the file ends, once that is reached.
    fn add_below(&mut self, source: &Source<'_>) -> Result<Option<u64>, ContentError> {
        loop {
            let from = self.end();
            let page = rows_from(source.bytes, source.encoding, from, STEP)?;
            // A page that does not get past the place asked for is the end too.
            if page.last().is_none_or(|last| last.end <= from) {
                return Ok(Some(from));
            }
            for row in page {
                if is_rest(&row) {
                    if let Some(line) = self.rows.back_mut() {
                        line.end = row.end;
                    }
                    continue;
                }
                if !self.has_room(&row, WINDOW_BYTES) {
                    return Ok(None);
                }
                self.decoded += row.text.len();
                self.rows.push_back(row);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use commander_content::PictureKind;
    use commander_core::{FindHow, FindQuery};

    use super::*;

    const UTF_8: TextShown = TextShown { encoding: TextEncoding::UTF_8, guessed: false };

    /// It says it has `size` bytes and ends where `file` does, as a file that was cut under its reader.
    struct Short {
        file: Vec<u8>,
        size: u64,
    }

    impl Bytes for Short {
        fn size(&self) -> u64 {
            self.size
        }

        fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
            self.file.read_at(offset, len)
        }
    }

    /// The offsets where the rows start, and where the last one ends.
    fn borders(body: &TextBody) -> Vec<u64> {
        body.rows.iter().map(|row| row.offset).chain(body.rows.last().map(|row| row.end)).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_file_shorter_than_its_size_ends_where_it_ends() {
            let utf_16 = TextShown { encoding: TextEncoding::named("UTF-16LE").unwrap(), guessed: false };
            // The end is no whole unit of UTF-16.
            let file = Short { file: b"a\0\n\0b\0\n\0c".to_vec(), size: 40_000 };

            let body = text_body(&file, &utf_16, &ViewerPlace::Start, 0, None).unwrap().body;

            assert_eq!((borders(&body), body.size), (vec![0, 4, 8, 9], 9), "nothing says that more follows");
        }

        #[test]
        fn a_read_that_fails_is_the_callers_error() {
            struct Failing;

            impl Bytes for Failing {
                fn size(&self) -> u64 {
                    9
                }

                fn read_at(&self, _: u64, _: u32) -> Result<Vec<u8>, ContentError> {
                    Err(ContentError::Changed)
                }
            }

            assert_eq!(text_body(&Failing, &UTF_8, &ViewerPlace::End, 9, None).err(), Some(ContentError::Changed));
        }

        #[test]
        fn rows_whose_marks_or_which_themselves_are_not_wanted_are_not_marked() {
            let how = FindHow::Text;
            let query = FindQuery { text: "a".to_owned(), how, match_case: false, whole_words: false };
            let finder = Arc::new(Finder::text(&query, TextEncoding::UTF_8).unwrap());
            let file = b"a\na\n".to_vec();
            let marks = |cancel: fn(&Marker)| {
                let marker =
                    Marker { finder: Arc::clone(&finder), turn: CancelToken::new(), unwanted: CancelToken::new() };
                cancel(&marker);
                let body = text_body(&file, &UTF_8, &ViewerPlace::Start, 0, Some(&marker)).unwrap().body;
                body.rows.iter().map(|row| row.marks.len()).collect::<Vec<_>>()
            };

            assert_eq!(marks(|marker| marker.unwanted.cancel()), [0, 0]);
            assert_eq!(marks(|marker| marker.turn.cancel()), [0, 0]);
            assert_eq!(marks(|_| {}), [1, 1]);
        }

        #[test]
        fn what_is_no_text_is_utf_8_that_nothing_proves() {
            for kind in [FileKind::Binary, FileKind::Drawn, FileKind::Picture(PictureKind::Png)] {
                let shown = TextShown::of(kind, b"\xd1\xfa\xe5\xf8\xfc", true);
                assert_eq!(shown, TextShown { encoding: TextEncoding::UTF_8, guessed: true });

                let marked = TextShown::of(kind, b"\xff\xfe\0\0", true);
                assert_eq!((marked.encoding.name(), marked.guessed), ("UTF-16LE", false));
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_fraction_of_the_largest_size_is_no_overflow() {
            assert_eq!(place_in(u64::MAX, &ViewerPlace::Fraction { of: 5_000 }), u64::MAX / 2);
        }
    }
}
