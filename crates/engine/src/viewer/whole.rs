//! The whole text of a file shown, kept for the colours of its language, and where in it each row is.

use std::fmt;
use std::sync::Arc;

use commander_content::{TextEncoding, rows_from};
use commander_core::{CancelToken, ContentError, WHOLE_TEXT};

use super::reader::{NotWhole, ShownBytes, whole_text};

/// How far apart, in bytes of the file, the places are whose units are remembered.
const PLACE_EVERY: u64 = 4096;

/// How many rows are looked at between two looks at the token.
const PAGE: u32 = 256;

/// The text of a file, decoded, and what counting a row's place in it needs.
pub(crate) struct WholeText {
    text: Arc<str>,
    bytes: Arc<Vec<u8>>,
    encoding: TextEncoding,
    /// Starts of rows, in the file's order, each with the UTF-16 units of the text before it.
    places: Vec<(u64, u32)>,
}

/// Prints the lengths, never the text.
impl fmt::Debug for WholeText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WholeText")
            .field("text", &self.text.len())
            .field("encoding", &self.encoding)
            .field("places", &self.places.len())
            .finish_non_exhaustive()
    }
}

impl WholeText {
    /// Reads all of `bytes` once, in `encoding`, until `cancel`.
    pub(super) fn read(bytes: &ShownBytes, encoding: TextEncoding, cancel: &CancelToken) -> Result<Self, NotWhole> {
        let bytes = bytes.whole().map_err(NotWhole::Content)?;
        let text = whole_text(&*bytes, encoding, WHOLE_TEXT, cancel)?.into();
        let mut kept = Self { text, bytes, encoding, places: vec![(0, 0)] };
        kept.find_places(cancel)?;
        Ok(kept)
    }

    pub(super) fn text(&self) -> Arc<str> {
        Arc::clone(&self.text)
    }

    pub(super) fn encoding(&self) -> TextEncoding {
        self.encoding
    }

    /// The units before each of the rows from and to these bytes, which are in the file's order: counted row by row.
    /// Where a wrong byte beside a cut makes that differ from the text decoded in one go, the row is not the text at its
    /// place, and who draws it sees that.
    pub(super) fn starts(&self, rows: &[(u64, u64)]) -> Vec<u32> {
        let Some(&(first, _)) = rows.first() else { return Vec::new() };
        let after = self.places.partition_point(|(offset, _)| *offset <= first);
        let (mut at, mut units) =
            after.checked_sub(1).and_then(|index| self.places.get(index).copied()).unwrap_or_default();
        rows.iter()
            .map(|&(offset, end)| {
                units = units.saturating_add(self.units(at, offset));
                let start = units;
                units = units.saturating_add(self.units(offset, end));
                at = end;
                start
            })
            .collect()
    }

    /// How many UTF-16 units the bytes from `from` up to `to` are, without the file's byte order mark.
    fn units(&self, from: u64, to: u64) -> u32 {
        let index = |offset: u64| usize::try_from(offset).unwrap_or(usize::MAX).min(self.bytes.len());
        let bytes = self.bytes.get(index(from)..index(to)).unwrap_or_default();
        let mark = if from == 0 { self.encoding.byte_order_mark() } else { &[] };
        let text = self.encoding.decode(bytes.strip_prefix(mark).unwrap_or(bytes));
        u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX)
    }

    fn find_places(&mut self, cancel: &CancelToken) -> Result<(), NotWhole> {
        let (mut offset, mut units, mut placed) = (0, 0_u32, 0);
        loop {
            if cancel.is_cancelled() {
                return Err(NotWhole::Cancelled);
            }
            let rows = rows_from(&*self.bytes, self.encoding, offset, PAGE).map_err(NotWhole::Content)?;
            if rows.is_empty() {
                return Ok(());
            }
            for row in rows {
                if row.offset - placed >= PLACE_EVERY {
                    placed = row.offset;
                    self.places.push((row.offset, units));
                }
                units = units.saturating_add(self.units(row.offset, row.end));
                offset = row.end;
            }
        }
    }
}

/// Whether a file that could not be kept is worth another try once its rows are read again.
pub(super) fn may_be_kept_later(error: &NotWhole) -> bool {
    matches!(error, NotWhole::Cancelled | NotWhole::Content(ContentError::Changed))
}
