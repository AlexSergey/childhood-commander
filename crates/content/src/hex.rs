//! The bytes of a file as rows of sixteen.

use commander_core::{ContentError, HexRow};

use crate::bytes::Bytes;

/// How many bytes a row has.
pub const HEX_ROW: u64 = ROW_LEN as u64;

const ROW_LEN: usize = 16;

/// At most `count` rows from the one that holds `offset`, their `marks` empty; none at the end of the file. They are
/// one read.
pub fn hex_rows(bytes: &dyn Bytes, offset: u64, count: u32) -> Result<Vec<HexRow>, ContentError> {
    if offset >= bytes.size() || count == 0 {
        return Ok(Vec::new());
    }
    let start = offset / HEX_ROW * HEX_ROW;
    let len = u32::try_from(u64::from(count).saturating_mul(HEX_ROW)).unwrap_or(u32::MAX);
    let read = bytes.read_at(start, len)?;
    let offsets = std::iter::successors(Some(start), |offset| offset.checked_add(HEX_ROW));

    Ok(offsets.zip(read.chunks(ROW_LEN)).map(|(offset, bytes)| row(offset, bytes)).collect())
}

fn row(offset: u64, bytes: &[u8]) -> HexRow {
    let text = bytes.iter().map(|byte| if matches!(byte, b' '..=b'~') { char::from(*byte) } else { '.' }).collect();
    HexRow { offset, bytes: bytes.to_vec(), text, marks: Vec::new() }
}

/// `4D 5A 90`: two capitals a byte, one space between.
pub fn hex_text(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let digit = |of: u8| DIGITS.get(usize::from(of)).copied().map_or(' ', char::from);
    let mut text = String::with_capacity(bytes.len().saturating_mul(3));
    for byte in bytes {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push(digit(byte >> 4));
        text.push(digit(byte & 0xf));
    }
    text
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use commander_core::ContentError;

    use super::*;
    use crate::bytes::recorded::{Broken, Computed};

    mod negative {
        use super::*;

        #[test]
        fn an_empty_file_has_no_row() {
            assert_eq!(hex_rows(&Vec::new(), 0, 256), Ok(Vec::new()));
            assert_eq!(hex_text(&[]), "");
        }

        #[test]
        fn an_offset_past_the_end_has_no_row() {
            for (size, offset) in [(16, 16), (17, 32), (3, 16), (3, u64::MAX)] {
                assert_eq!(hex_rows(&vec![7; size], offset, 4), Ok(Vec::new()), "{size} {offset}");
            }
        }

        #[test]
        fn a_failed_read_is_the_callers_error() {
            let file = Broken { file: vec![7; 40], size: 40, until: Cell::new(20), fails: true };

            assert_eq!(hex_rows(&file, 0, 4), Err(ContentError::Changed));
        }

        #[test]
        fn a_control_byte_is_a_dot() {
            let file = vec![0x00, 0x1f, 0x20, 0x41, 0x7e, 0x7f, 0x80, 0xa0, 0xff, b'\n'];

            assert_eq!(hex_rows(&file, 0, 1).unwrap()[0].text, ".. A~.....");
        }

        #[test]
        fn rows_not_asked_for_are_not_read() {
            let file = Computed::new(1 << 40, |_| 7);

            assert_eq!(hex_rows(&file, 1 << 33, 256).unwrap().len(), 256);
            assert_eq!((file.reads.get(), file.bytes_read.get()), (1, 4_096));
            assert_eq!(hex_rows(&file, 0, 0), Ok(Vec::new()));
        }

        #[test]
        fn a_file_that_ended_sooner_has_the_rows_it_gave() {
            let file = Broken { file: vec![7; 60], size: 60, until: Cell::new(20), fails: false };
            let lengths: Vec<usize> = hex_rows(&file, 0, 4).unwrap().iter().map(|row| row.bytes.len()).collect();

            assert_eq!(lengths, [16, 4]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_offset_inside_a_row_is_that_row() {
            let file: Vec<u8> = (0..64).collect();
            for offset in [16, 17, 31] {
                let rows = hex_rows(&file, offset, 2).unwrap();

                assert_eq!(rows.iter().map(|row| row.offset).collect::<Vec<_>>(), [16, 32], "{offset}");
                assert_eq!(rows[0].bytes, (16..32).collect::<Vec<u8>>());
                assert!(rows.iter().all(|row| row.marks.is_empty()));
            }
        }

        #[test]
        fn the_last_row_is_shorter() {
            let rows = hex_rows(&b"0123456789abcdefXYZ".to_vec(), 0, 256).unwrap();

            assert_eq!(rows.len(), 2);
            assert_eq!((rows[1].offset, rows[1].bytes.as_slice(), rows[1].text.as_str()), (16, &b"XYZ"[..], "XYZ"));
        }

        #[test]
        fn writes_bytes_as_pairs() {
            assert_eq!(hex_text(&[0x4d]), "4D");
            assert_eq!(hex_text(&[0x4d, 0x5a, 0x90, 0x00, 0xff]), "4D 5A 90 00 FF");
        }
    }
}
