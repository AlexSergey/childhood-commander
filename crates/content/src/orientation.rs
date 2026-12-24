//! The EXIF orientation of a picture, read from its head: the web view turns the picture by it.

use crate::{
    detect::{FileKind, PictureKind, detect},
    picture::{array, be16, be32, jpeg_segments, le16, le32},
};

/// Whether the picture is seen with its sides swapped: its EXIF orientation is 5 to 8. One that cannot be read from
/// `head` counts as 1.
pub fn picture_quarter_turned(head: &[u8]) -> bool {
    matches!(exif(head).and_then(orientation), Some(5..=8))
}

/// The EXIF of `head`, a TIFF, where the web view looks for it.
fn exif(head: &[u8]) -> Option<&[u8]> {
    // By the first bytes alone, as for the size.
    let FileKind::Picture(kind) = detect(head, true, "") else { return None };
    match kind {
        PictureKind::Jpeg => jpeg_exif(head),
        PictureKind::Png => png_exif(head),
        PictureKind::WebP => webp_exif(head),
        PictureKind::Gif | PictureKind::Bmp | PictureKind::Svg | PictureKind::System => None,
    }
}

/// The `len` bytes from `start`; as many as there are when `head` is cut before their end.
fn within(head: &[u8], start: usize, len: usize) -> Option<&[u8]> {
    let rest = head.get(start..)?;
    Some(rest.get(..len).unwrap_or(rest))
}

/// An `APP1` segment that says it is EXIF.
fn jpeg_exif(head: &[u8]) -> Option<&[u8]> {
    jpeg_segments(head).filter(|(marker, _)| *marker == 0xe1).find_map(|(_, at)| {
        let length = usize::from(be16(head, at + 2)?).checked_sub(2)?;
        within(head, at + 4, length)?.strip_prefix(b"Exif\0\0")
    })
}

/// The `eXIf` chunk, only before the data: the web view reads none behind it.
fn png_exif(head: &[u8]) -> Option<&[u8]> {
    let mut at = 8_usize;
    loop {
        let length = usize::try_from(be32(head, at)?).ok()?;
        match &array::<4>(head, at + 4)? {
            b"eXIf" => return within(head, at + 8, length),
            b"IDAT" | b"IEND" => return None,
            // The length, the name and the check beside the data.
            _ => at = at.checked_add(length)?.checked_add(12)?,
        }
    }
}

/// The `EXIF` chunk, with or without the prefix of a JPEG's segment.
fn webp_exif(head: &[u8]) -> Option<&[u8]> {
    let mut at = 12_usize;
    loop {
        let name = array::<4>(head, at)?;
        let length = usize::try_from(le32(head, at + 4)?).ok()?;
        if &name == b"EXIF" {
            let data = within(head, at + 8, length)?;
            return Some(data.strip_prefix(b"Exif\0\0").unwrap_or(data));
        }
        // A chunk of an odd length is padded to an even one.
        at = at.checked_add(8)?.checked_add(length)?.checked_add(length % 2)?;
    }
}

/// The orientation the first directory of `tiff` says. No other directory is followed, so no offset leads in a circle.
fn orientation(tiff: &[u8]) -> Option<u16> {
    let big = match tiff.get(..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let short = |at| if big { be16(tiff, at) } else { le16(tiff, at) };
    let long = |at| if big { be32(tiff, at) } else { le32(tiff, at) };
    short(2).filter(|magic| *magic == 42)?;
    // The header is 8 bytes long, and the directory lies behind it.
    let directory = usize::try_from(long(4)?).ok().filter(|at| *at >= 8)?;
    let entry = (0..usize::from(short(directory)?))
        .map(|number| directory.saturating_add(2 + 12 * number))
        .map_while(|at| short(at).map(|tag| (at, tag)))
        .find_map(|(at, tag)| (tag == 0x0112).then_some(at))?;
    // One `SHORT`, which lies in the entry itself.
    short(entry + 2).filter(|kind| *kind == 3)?;
    short(entry + 8)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const JPEG: &[u8] = include_bytes!("../../../fixtures/viewer/pictures/picture.jpg");
    const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n";

    /// A big-endian TIFF whose only entry says `orientation`.
    fn tiff(orientation: u16) -> Vec<u8> {
        let entry = [&[0x01, 0x12, 0, 3, 0, 0, 0, 1][..], &orientation.to_be_bytes(), &[0; 2]].concat();
        [&b"MM\0\x2a\0\0\0\x08\0\x01"[..], &entry, &[0; 4]].concat()
    }

    /// The same in the other byte order.
    fn little_tiff(orientation: u16) -> Vec<u8> {
        let entry = [&[0x12, 0x01, 3, 0, 1, 0, 0, 0][..], &orientation.to_le_bytes(), &[0; 2]].concat();
        [&b"II\x2a\0\x08\0\0\0\x01\0"[..], &entry, &[0; 4]].concat()
    }

    /// A JPEG segment.
    fn segment(marker: u8, data: &[u8]) -> Vec<u8> {
        let length = u16::try_from(data.len() + 2).unwrap();
        [&[0xff, marker][..], &length.to_be_bytes(), data].concat()
    }

    /// A JPEG whose APP1 holds `tiff`.
    fn jpeg(tiff: &[u8]) -> Vec<u8> {
        [&[0xff, 0xd8][..], &segment(0xe1, &[b"Exif\0\0", tiff].concat()), &[0xff, 0xda]].concat()
    }

    fn png_chunk(name: &[u8], data: &[u8]) -> Vec<u8> {
        let length = u32::try_from(data.len()).unwrap();
        [&length.to_be_bytes()[..], name, data, &[0; 4]].concat()
    }

    fn riff_chunk(name: &[u8], data: &[u8]) -> Vec<u8> {
        let length = u32::try_from(data.len()).unwrap();
        let pad = vec![0; data.len() % 2];
        [name, &length.to_le_bytes(), data, &pad].concat()
    }

    fn webp(chunks: &[Vec<u8>]) -> Vec<u8> {
        [&b"RIFF\0\0\0\0WEBP"[..], &chunks.concat()].concat()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_cut_segment_counts_as_upright() {
            let whole = jpeg(&tiff(6));
            // The value of the tag ends at the 32nd byte.
            for length in 0..32 {
                assert!(!picture_quarter_turned(&whole[..length]), "{length}");
            }
        }

        #[test]
        fn a_tag_behind_the_end_of_its_segment_is_not_read() {
            let mut short = jpeg(&tiff(6));
            short[4..6].copy_from_slice(&20_u16.to_be_bytes());
            assert!(!picture_quarter_turned(&short));
        }

        #[test]
        fn an_offset_past_the_end_counts_as_upright() {
            for offset in [1000_u32, u32::MAX, 0, 4] {
                let mut bytes = tiff(6);
                bytes[4..8].copy_from_slice(&offset.to_be_bytes());
                assert!(!picture_quarter_turned(&jpeg(&bytes)), "{offset}");
            }
        }

        #[test]
        fn a_loop_of_offsets_ends() {
            // No entry says the orientation, and the next directory is this one again.
            let looping = b"MM\0\x2a\0\0\0\x08\0\0\0\0\0\x08";
            assert!(!picture_quarter_turned(&jpeg(looping)));
            // As many entries as the count can say, none there.
            assert!(!picture_quarter_turned(&jpeg(b"MM\0\x2a\0\0\0\x08\xff\xff")));
        }

        #[test]
        fn a_wrong_byte_order_counts_as_upright() {
            let big = tiff(6);
            for order in [&b"II"[..], b"XX", b"MI"] {
                assert!(!picture_quarter_turned(&jpeg(&[order, &big[2..]].concat())), "{order:?}");
            }
        }

        #[test]
        fn an_orientation_that_swaps_nothing() {
            for orientation in [0, 1, 2, 3, 4, 9, 0x0600, u16::MAX] {
                assert!(!picture_quarter_turned(&jpeg(&tiff(orientation))), "{orientation}");
            }
        }

        #[test]
        fn a_tag_that_is_no_short_counts_as_upright() {
            let mut bytes = tiff(6);
            bytes[13] = 4;
            assert!(!picture_quarter_turned(&jpeg(&bytes)));
        }

        #[test]
        fn a_tag_the_web_view_does_not_turn_by_counts_as_upright() {
            // A PNG's `eXIf` behind the data, an APP1 of something else, and a kind without EXIF.
            let late =
                [PNG_START, &png_chunk(b"IHDR", &[0; 13]), &png_chunk(b"IDAT", b""), &png_chunk(b"eXIf", &tiff(6))];
            assert!(!picture_quarter_turned(&late.concat()));
            let other = [&[0xff, 0xd8][..], &segment(0xe1, &[b"Exit\0\0", &tiff(6)[..]].concat())].concat();
            assert!(!picture_quarter_turned(&other));
            assert!(!picture_quarter_turned(&[&b"GIF89a"[..], &tiff(6)].concat()));
            assert!(!picture_quarter_turned(&tiff(6)));
        }

        #[test]
        fn a_chunk_longer_than_the_file_ends_the_walk() {
            let png = [PNG_START, &u32::MAX.to_be_bytes(), b"tEXt"].concat();
            assert!(!picture_quarter_turned(&png));
            let webp = webp(&[[&b"VP8L"[..], &u32::MAX.to_le_bytes()].concat()]);
            assert!(!picture_quarter_turned(&webp));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_turned_fixture_is_seen_with_its_sides_swapped() {
            assert!(picture_quarter_turned(JPEG));
        }

        #[test]
        fn the_orientations_of_a_quarter_turn_in_both_byte_orders() {
            for orientation in 5..=8 {
                assert!(picture_quarter_turned(&jpeg(&tiff(orientation))), "{orientation}");
                assert!(picture_quarter_turned(&jpeg(&little_tiff(orientation))), "{orientation}");
            }
        }

        #[test]
        fn a_jpeg_cut_behind_the_tag_still_says_it() {
            assert!(picture_quarter_turned(&jpeg(&tiff(6))[..32]));
        }

        #[test]
        fn an_app1_behind_another_one_is_found() {
            let bytes = jpeg(&tiff(6));
            let other = [&bytes[..2], &segment(0xe1, b"http://ns\0"), &bytes[2..]].concat();
            assert!(picture_quarter_turned(&other));
        }

        #[test]
        fn a_png_says_it_before_its_data() {
            let png = [PNG_START, &png_chunk(b"IHDR", &[0; 13]), &png_chunk(b"eXIf", &tiff(6))].concat();
            assert!(picture_quarter_turned(&png));
        }

        #[test]
        fn a_webp_says_it_with_and_without_the_prefix() {
            for data in [tiff(6), [b"Exif\0\0", &tiff(6)[..]].concat()] {
                let bytes =
                    webp(&[riff_chunk(b"VP8X", &[0; 10]), riff_chunk(b"VP8L", b"odd"), riff_chunk(b"EXIF", &data)]);
                assert!(picture_quarter_turned(&bytes));
            }
        }
    }

    proptest! {
        #[test]
        fn any_bytes_are_answered(bytes in prop::collection::vec(any::<u8>(), 0..512), start in 0..3_usize) {
            let starts: [&[u8]; 3] = [b"\xff\xd8\xff\xe1", PNG_START, b"RIFF\0\0\0\0WEBPEXIF"];
            picture_quarter_turned(&[starts[start], &bytes].concat());
        }
    }
}
