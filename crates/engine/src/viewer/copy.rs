//! What is selected in a text, in the bytes of a file, in a table or in a tree, copied: read from the file by the
//! session's worker, and put on the clipboard with neither the lock nor a reader held.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use commander_content::{Blocks, Bytes, TextEncoding, hex_text, row_start, rows_from};
use commander_core::{
    ByteSize, CancelToken, ContentError, CopyWhat, DesktopError, Text, TextArg, TextPoint, VIEWER_COPIED,
    VIEWER_COPY_FAILED, VIEWER_COPY_TOO_LARGE, ViewerMode, core_text,
};

use super::session::Start;
use super::worker::{Taken, answer, change, show_again};
use crate::engine::Inner;

/// The most that is copied: of the file by the places, and of the text once it is decoded or written as hex.
pub(super) const COPY_LIMIT: u64 = 16 * 1024 * 1024;

/// How many characters a byte is written with as hex, the space after it counted.
const HEX_BYTE: u64 = 3;

/// How much of a file is read at once, more than its longest row: the token is looked at between two.
const STEP: u64 = 64 * 1024;

/// What is to be copied, and how it was read when it was asked for.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wanted {
    /// The mode it was selected in: with another one nothing of it is copied or said.
    pub(super) mode: ViewerMode,
    pub(super) what: CopyWhat,
    pub(super) encoding: TextEncoding,
}

/// What there is to put on the clipboard.
pub(super) enum Copied {
    /// Nothing is selected, or it is not there: the clipboard stays as it is, without a word.
    Nothing,
    /// Empty for an empty cell alone, which is copied as any other.
    Text(String),
    TooLarge,
}

impl Copied {
    /// A part of a text: an empty one is no selection, `None` is one above `COPY_LIMIT`.
    fn selected(text: Option<String>) -> Self {
        match text {
            None => Self::TooLarge,
            Some(text) if text.is_empty() => Self::Nothing,
            Some(text) => Self::Text(text),
        }
    }
}

/// Copies what the session was asked to, and says what came of it. An empty selection changes nothing. The session is
/// asked once more right before the clipboard: nothing is copied for a viewer that is closed, reads its file again or
/// shows another mode.
pub(super) fn run(inner: &Arc<Inner>, start: &Start, taken: &Taken) {
    let mut wanted = None;
    drop(change(inner, start, taken, |session| wanted = session.copying.take()));
    let Some((wanted, bytes)) = wanted.zip(taken.bytes(inner, &taken.file, &taken.work)) else { return };
    let taken = &taken.for_mode(Some(wanted.mode));
    // A panic of the disk's adapter is a failed read.
    let read = catch_unwind(AssertUnwindSafe(|| match wanted.what {
        what @ (CopyWhat::Cell { .. } | CopyWhat::Row { .. }) => Ok(taken.file.tabled.text_of(what)),
        what @ CopyWhat::Node { .. } => Ok(taken.file.treed.text_of(what)),
        _ => read(&bytes, wanted, &taken.work).map(Copied::selected),
    }));
    let said = match read.unwrap_or(Err(ContentError::Failed)) {
        Ok(Copied::Nothing) => return,
        Ok(Copied::Text(text)) => {
            if change(inner, start, taken, |_| {}).is_none() {
                return;
            }
            let done = catch_unwind(AssertUnwindSafe(|| inner.ports.desktop.copy_text(&text)));
            match done.unwrap_or(Err(DesktopError::Failed)) {
                Ok(()) => core_text(VIEWER_COPIED),
                Err(DesktopError::Failed | DesktopError::Refused) => core_text(VIEWER_COPY_FAILED),
            }
        }
        Ok(Copied::TooLarge) => too_large(),
        Err(ContentError::Changed) => {
            drop(change(inner, start, taken, |session| session.view.said = Some(core_text(VIEWER_COPY_FAILED))));
            // Says it with what the file holds now.
            return show_again(inner, start, &taken.for_mode(None));
        }
        Err(_) => core_text(VIEWER_COPY_FAILED),
    };
    answer(inner, start, taken, |session| session.view.said = Some(said));
}

fn too_large() -> Text {
    core_text(VIEWER_COPY_TOO_LARGE).with("limit", TextArg::Size(ByteSize::new(COPY_LIMIT)))
}

fn read(bytes: &dyn Bytes, wanted: Wanted, cancel: &CancelToken) -> Result<Option<String>, ContentError> {
    let (from, to) = match wanted.what {
        CopyWhat::Bytes { from, to, as_text } => {
            let encoding = as_text.then_some(wanted.encoding);
            return bytes_between(bytes, encoding, from, to, cancel);
        }
        CopyWhat::All => (TextPoint { offset: 0, column: 0 }, TextPoint { offset: u64::MAX, column: 0 }),
        CopyWhat::Text { from, to } => (from, to),
        // Of a table or a tree that is read already.
        CopyWhat::Cell { .. } | CopyWhat::Row { .. } | CopyWhat::Node { .. } => return Ok(None),
    };
    text_between(bytes, wanted.encoding, from, to, cancel)
}

/// The bytes from one offset to the other, in either order, as the text they are in `encoding`, a byte order mark at
/// the start of the file left out, or as hex without one; `None` above `COPY_LIMIT`, which is looked at before any
/// read. They are decoded as one text: no character is cut but by the offsets.
fn bytes_between(
    bytes: &dyn Bytes,
    encoding: Option<TextEncoding>,
    from: u64,
    to: u64,
    cancel: &CancelToken,
) -> Result<Option<String>, ContentError> {
    let size = bytes.size();
    let (from, to) = (from.min(to).min(size), from.max(to).min(size));
    let limit = if encoding.is_some() { COPY_LIMIT } else { COPY_LIMIT / HEX_BYTE };
    if to - from > limit {
        return Ok(None);
    }
    let mut selected = Vec::new();
    let mut at = from;
    while at < to {
        if cancel.is_cancelled() {
            return Err(ContentError::Failed);
        }
        let next = at.saturating_add(STEP).min(to);
        selected.extend(read_all(bytes, at, next)?);
        at = next;
    }
    let Some(encoding) = encoding else { return Ok(Some(hex_text(&selected))) };
    let mark = if from == 0 { encoding.byte_order_mark() } else { &[] };
    let text = encoding.decode(selected.strip_prefix(mark).unwrap_or(&selected));
    Ok((!is_above_limit(&text)).then_some(text))
}

/// The bytes from one offset to a later one; `Changed` when the file has fewer.
fn read_all(bytes: &dyn Bytes, from: u64, to: u64) -> Result<Vec<u8>, ContentError> {
    let read = bytes.read_at(from, u32::try_from(to - from).unwrap_or(u32::MAX))?;
    // The stamp says that there is more.
    if u64::try_from(read.len()).unwrap_or(u64::MAX) < to - from {
        return Err(ContentError::Changed);
    }
    Ok(read)
}

/// The text from one point to the other, in either order, line ends as in the file and the byte order mark left out;
/// `None` above `COPY_LIMIT`. A point whose offset starts no row is in the row that holds it, one at the size of the
/// file or past it is the end of the file; a column past the text of its row is its end, and one inside a pair of
/// UTF-16 units is before the pair.
pub(super) fn text_between(
    bytes: &dyn Bytes,
    encoding: TextEncoding,
    from: TextPoint,
    to: TextPoint,
    cancel: &CancelToken,
) -> Result<Option<String>, ContentError> {
    let bytes = Blocks::new(bytes);
    let size = bytes.size();
    if from.offset.min(size).abs_diff(to.offset.min(size)) > COPY_LIMIT {
        return Ok(None);
    }
    let place = |point: TextPoint| {
        if point.offset >= size {
            return Ok((size, 0));
        }
        Ok::<_, ContentError>((row_start(&bytes, encoding, point.offset)?, point.column))
    };
    let (one, other) = (place(from)?, place(to)?);
    let ((first, from_column), (last, to_column)) = (one.min(other), one.max(other));
    let Some(row) = rows_from(&bytes, encoding, first, 1)?.pop() else { return Ok(Some(String::new())) };
    let start = index_of(&row.text, from_column);
    if first == last {
        let text = row.text.get(start..index_of(&row.text, to_column)).unwrap_or_default();
        return Ok(Some(text.to_owned()));
    }
    // A row starts and ends where a character does, so the bytes from row to row are decoded as they are: with every
    // line end, and with nothing added at a cut.
    let mark = if first == 0 { encoding.byte_order_mark() } else { &[] };
    let of_first = read_all(&bytes, first, row.end)?;
    let of_first = encoding.decode(of_first.strip_prefix(mark).unwrap_or(&of_first));
    let mut text = of_first.get(start..).unwrap_or_default().to_owned();
    let mut at = row.end;
    while at < last {
        if cancel.is_cancelled() {
            return Err(ContentError::Failed);
        }
        let next = at.saturating_add(STEP);
        let next = if next < last { row_start(&bytes, encoding, next)? } else { last };
        text.push_str(&encoding.decode(&read_all(&bytes, at, next)?));
        if is_above_limit(&text) {
            return Ok(None);
        }
        at = next;
    }
    if to_column > 0
        && let Some(row) = rows_from(&bytes, encoding, last, 1)?.pop()
    {
        text.push_str(row.text.get(..index_of(&row.text, to_column)).unwrap_or_default());
    }
    Ok((!is_above_limit(&text)).then_some(text))
}

fn is_above_limit(text: &str) -> bool {
    u64::try_from(text.len()).unwrap_or(u64::MAX) > COPY_LIMIT
}

/// Where the UTF-16 unit `column` of `text` is in its bytes: before the pair for one inside it, the end past the text.
fn index_of(text: &str, column: u32) -> usize {
    let column = usize::try_from(column).unwrap_or(usize::MAX);
    let mut units = 0;
    let past = text.char_indices().find(|(_, character)| {
        units += character.len_utf16();
        units > column
    });
    past.map_or(text.len(), |(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    const END: TextPoint = TextPoint { offset: u64::MAX, column: 0 };

    fn at(offset: u64, column: u32) -> TextPoint {
        TextPoint { offset, column }
    }

    fn between(bytes: &[u8], encoding: TextEncoding, from: TextPoint, to: TextPoint) -> Option<String> {
        text_between(&bytes.to_vec(), encoding, from, to, &CancelToken::new()).unwrap()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_copy_that_is_not_wanted_any_more_fails() {
            let cancel = CancelToken::new();
            cancel.cancel();
            let bytes = b"a\n".repeat(100_000);

            assert_eq!(text_between(&bytes, TextEncoding::UTF_8, at(0, 0), END, &cancel), Err(ContentError::Failed));
        }

        #[test]
        fn an_empty_file_has_no_text() {
            assert_eq!(between(b"", TextEncoding::UTF_8, at(0, 0), END), Some(String::new()));
            assert_eq!(between(b"", TextEncoding::UTF_8, at(3, 1), at(9, 2)), Some(String::new()));
        }

        #[test]
        fn a_selection_in_one_row_of_a_file_above_the_limit_is_copied() {
            let mut bytes = vec![b'a'; 20 * 1024 * 1024];
            bytes.push(b'\n');

            assert_eq!(between(&bytes, TextEncoding::UTF_8, at(0, 0), END), None);
            assert_eq!(between(&bytes, TextEncoding::UTF_8, at(0, 1), at(0, 4)), Some("aaa".to_owned()));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn wrong_bytes_and_long_lines_are_decoded_as_the_rows_are() {
            // Rows of a few bytes and rows that are cut, characters of one to four bytes, and bytes that are wrong also
            // right before a line end and at the end of the file.
            let mut bytes = Vec::new();
            for turn in 0..40_usize {
                bytes.extend("яж😀e\u{301}漢 ".repeat(turn * 61).bytes());
                bytes.extend(b"\xe2\x82\n\xf0\x9f\r\n\xff\rx\n\n");
            }
            bytes.extend(b"\x81");
            for name in ["UTF-8", "UTF-16LE", "UTF-16BE", "windows-1251", "gb18030", "Shift_JIS", "EUC-JP", "Big5"] {
                let encoding = TextEncoding::named(name).unwrap();
                let rows = rows_from(&bytes, encoding, 0, u32::MAX).unwrap();
                let whole = between(&bytes, encoding, at(0, 0), END).unwrap();

                let mut rest = whole.as_str();
                for row in &rows {
                    rest = rest.strip_prefix(row.text.as_str()).expect(name);
                    rest = rest.strip_prefix('\r').unwrap_or(rest);
                    rest = rest.strip_prefix('\n').unwrap_or(rest);
                }
                assert_eq!(rest, "", "{name}");
                // Every place it may be parted at gives the same whole.
                for row in rows.iter().step_by(7) {
                    let parts = [
                        between(&bytes, encoding, at(0, 0), at(row.offset, 0)),
                        between(&bytes, encoding, at(row.offset, 0), END),
                    ];
                    assert_eq!(parts.map(Option::unwrap).concat(), whole, "{name}");
                }
            }
        }

        #[test]
        fn a_column_is_counted_in_utf_16_units() {
            for (column, index) in [(0, 0), (1, 1), (2, 1), (3, 5), (4, 6), (9, 6)] {
                assert_eq!(index_of("a😀b", column), index, "{column}");
            }
        }
    }
}
