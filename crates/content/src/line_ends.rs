use memchr::memchr2_iter;

use crate::encodings::TextEncoding;

/// A unit that ends a line. `\r\n` is one line end of two of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineBreak {
    /// `\n`.
    Feed,
    /// `\r`.
    Return,
}

/// The line feeds and the carriage returns of `bytes`, which start at a whole unit, each with its place. In every
/// encoding here but UTF-16 neither byte is ever a part of another character.
pub(crate) fn line_breaks(
    encoding: TextEncoding,
    bytes: &[u8],
) -> impl DoubleEndedIterator<Item = (usize, LineBreak)> + '_ {
    memchr2_iter(b'\n', b'\r', bytes).filter_map(move |at| {
        let at = at - at % encoding.unit();
        break_at(encoding, bytes, at).map(|line_break| (at, line_break))
    })
}

/// The line break that the unit at `at` is, if it is one.
pub(crate) fn break_at(encoding: TextEncoding, bytes: &[u8], at: usize) -> Option<LineBreak> {
    let unit = bytes.get(at..at.checked_add(encoding.unit())?)?;
    let byte = match *unit {
        [byte] => byte,
        [low, 0] if encoding == TextEncoding::UTF_16_LE => low,
        [0, low] if encoding == TextEncoding::UTF_16_BE => low,
        _ => return None,
    };
    match byte {
        b'\n' => Some(LineBreak::Feed),
        b'\r' => Some(LineBreak::Return),
        _ => None,
    }
}
