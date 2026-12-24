//! The window of rows the bytes of a file are shown by: told by arithmetic and read at once, whatever the size of the
//! file.

use commander_content::{Bytes, HEX_ROW, hex_rows};
use commander_core::{ContentError, HexBody, HexRow, VIEWER_ROWS, ViewerPlace};

use super::text::{Marker, place_in};

/// The start of the row that holds the byte `offset`.
pub(super) fn hex_row_start(offset: u64) -> u64 {
    offset / HEX_ROW * HEX_ROW
}

/// Where a row ends.
pub(super) fn hex_row_end(row: &HexRow) -> u64 {
    row.offset.saturating_add(u64::try_from(row.bytes.len()).unwrap_or(u64::MAX))
}

/// The start of the row of a file of `size` bytes that `at` names; the last one past the end.
pub(super) fn hex_row_at(size: u64, at: &ViewerPlace) -> u64 {
    hex_row_start(place_in(size, at).min(size.saturating_sub(1)))
}

/// The window about `at`, which is no line: at most `before` rows above the one at the place, and rows below; at the
/// end of the file more rows above take the room that is left. One read of the rows, and two small ones for `marker`.
pub(super) fn hex_body(
    bytes: &dyn Bytes,
    at: &ViewerPlace,
    before: u32,
    marker: Option<&Marker>,
) -> Result<HexBody, ContentError> {
    let size = bytes.size();
    let window = u64::from(VIEWER_ROWS) * HEX_ROW;
    let anchor = hex_row_at(size, at);
    let above = u64::from(before.min(VIEWER_ROWS - 1)) * HEX_ROW;
    let last_start = hex_row_at(size, &ViewerPlace::End).saturating_sub(window - HEX_ROW);
    let start = anchor.saturating_sub(above).min(last_start);
    let mut rows = hex_rows(bytes, start, VIEWER_ROWS)?;
    // A file that ends before its size has no more rows; with none of these it is another file.
    let size = match rows.last() {
        Some(last) if hex_row_end(last) < size.min(start.saturating_add(window)) => hex_row_end(last),
        None if size > 0 => return Err(ContentError::Changed),
        _ => size,
    };
    if let Some(marker) = marker {
        marker.mark_bytes(bytes, &mut rows)?;
    }
    let anchor = anchor.min(rows.last().map_or(0, |last| last.offset));
    Ok(HexBody { rows, size, anchor, answers: 0, gone: 0, read: 0 })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// Zeros, as many as told; a read past `until` is short. It keeps what is read.
    struct Zeros {
        size: u64,
        until: u64,
        reads: RefCell<Vec<(u64, u32)>>,
    }

    impl Zeros {
        fn new(size: u64, until: u64) -> Self {
            Self { size, until, reads: RefCell::default() }
        }
    }

    impl Bytes for Zeros {
        fn size(&self) -> u64 {
            self.size
        }

        fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
            self.reads.borrow_mut().push((offset, len));
            let len = self.until.saturating_sub(offset).min(u64::from(len));
            Ok(vec![0; usize::try_from(len).unwrap()])
        }
    }

    const fn offset(offset: u64) -> ViewerPlace {
        ViewerPlace::Offset { offset }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_file_that_ends_within_the_window_is_as_long_as_it_is() {
            let body = hex_body(&Zeros::new(10_000, 100), &offset(200), 0, None);
            assert_eq!(body, Err(ContentError::Changed), "none of the rows are there");

            let body = hex_body(&Zeros::new(4_096, 100), &offset(200), 0, None).unwrap();
            assert_eq!((body.size, body.anchor, body.rows.len()), (100, 96, 7));
        }

        #[test]
        fn an_empty_file_is_not_read() {
            let file = Zeros::new(0, 0);

            let body = hex_body(&file, &ViewerPlace::End, 96, None).unwrap();

            assert_eq!((body.rows.len(), body.size, body.anchor), (0, 0, 0));
            assert_eq!(file.reads.take(), []);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_last_row_of_the_largest_file_is_shown() {
            for size in [u64::MAX, (1 << 53) + 3, (1 << 32) + 1, 1 << 32] {
                let file = Zeros::new(size, size);
                let last = (size - 1) / 16 * 16;

                let body = hex_body(&file, &ViewerPlace::End, 0, None).unwrap();

                assert_eq!((body.anchor, body.size, body.rows.len()), (last, size, 256), "{size}");
                assert_eq!(body.rows.last().map(hex_row_end), Some(size));
                assert_eq!(file.reads.take(), [(last - 255 * 16, 4_096)]);
            }
        }
    }
}
