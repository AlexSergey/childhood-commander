//! The size a picture's header says, read without decoding it.

use crate::detect::{FileKind, PictureKind, detect};

/// The width and the height the header says; `None` when it does not say them in `head`, and for an SVG.
pub fn picture_size(head: &[u8]) -> Option<(u32, u32)> {
    // By the first bytes alone, as `detect` tells these kinds: the name says nothing of them.
    let FileKind::Picture(kind) = detect(head, true, "") else { return None };
    match kind {
        PictureKind::Jpeg => jpeg_size(head),
        PictureKind::Png => png_size(head),
        PictureKind::Gif => Some((le16(head, 6)?.into(), le16(head, 8)?.into())),
        PictureKind::WebP => webp_size(head),
        PictureKind::Bmp => bmp_size(head),
        PictureKind::Svg | PictureKind::System => None,
    }
}

/// The `N` bytes from `at`.
pub(crate) fn array<const N: usize>(head: &[u8], at: usize) -> Option<[u8; N]> {
    head.get(at..)?.first_chunk().copied()
}

pub(crate) fn be16(head: &[u8], at: usize) -> Option<u16> {
    array(head, at).map(u16::from_be_bytes)
}

pub(crate) fn be32(head: &[u8], at: usize) -> Option<u32> {
    array(head, at).map(u32::from_be_bytes)
}

pub(crate) fn le16(head: &[u8], at: usize) -> Option<u16> {
    array(head, at).map(u16::from_le_bytes)
}

pub(crate) fn le32(head: &[u8], at: usize) -> Option<u32> {
    array(head, at).map(u32::from_le_bytes)
}

fn le24(head: &[u8], at: usize) -> Option<u32> {
    array::<3>(head, at).map(|[low, middle, high]| u32::from_le_bytes([low, middle, high, 0]))
}

/// The first chunk of a PNG is `IHDR`, which begins with the two sides.
fn png_size(head: &[u8]) -> Option<(u32, u32)> {
    head.get(12..16).filter(|name| *name == b"IHDR")?;
    Some((be32(head, 16)?, be32(head, 20)?))
}

/// The first chunk says which of the three layouts it is.
fn webp_size(head: &[u8]) -> Option<(u32, u32)> {
    match &array::<4>(head, 12)? {
        // Lossy: a key frame's tag, its start code, then 14 bits a side under 2 of scaling.
        b"VP8 " => {
            head.get(23..26).filter(|code| *code == [0x9d, 0x01, 0x2a])?;
            Some(((le16(head, 26)? & 0x3fff).into(), (le16(head, 28)? & 0x3fff).into()))
        }
        // Lossless: a signature, then each side less 1 in 14 bits.
        b"VP8L" => {
            head.get(20).filter(|signature| **signature == 0x2f)?;
            let sides = le32(head, 21)?;
            Some(((sides & 0x3fff) + 1, ((sides >> 14) & 0x3fff) + 1))
        }
        // Extended: the canvas, each side less 1 in 24 bits.
        b"VP8X" => Some((le24(head, 24)? + 1, le24(head, 27)? + 1)),
        _ => None,
    }
}

/// The first header of the format, of 12 bytes, has sides of 16 bits; a later one of 32, its height negative when the
/// rows are stored from the top.
fn bmp_size(head: &[u8]) -> Option<(u32, u32)> {
    if le32(head, 14)? == 12 {
        return Some((le16(head, 18)?.into(), le16(head, 20)?.into()));
    }
    let width = le32(head, 18)?.cast_signed();
    let height = le32(head, 22)?.cast_signed();
    Some((u32::try_from(width).ok()?, height.unsigned_abs()))
}

/// The sides of the first frame.
fn jpeg_size(head: &[u8]) -> Option<(u32, u32)> {
    // `C4`, `C8` and `CC` are no frames.
    let (_, at) = jpeg_segments(head)
        .find(|(marker, _)| matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf))?;
    Some((be16(head, at + 7)?.into(), be16(head, at + 5)?.into()))
}

/// The segments of a JPEG with a length, each by its marker and where it starts; each step moves on, and none reads
/// outside `head`.
pub(crate) fn jpeg_segments(head: &[u8]) -> impl Iterator<Item = (u8, usize)> {
    let mut next = Some(2_usize);
    std::iter::from_fn(move || {
        let mut at = next.take()?;
        loop {
            let &[0xff, marker] = head.get(at..)?.first_chunk()? else { return None };
            match marker {
                // A fill byte before a marker.
                0xff => at += 1,
                // Markers that stand alone.
                0x01 | 0xd0..=0xd8 => at += 2,
                // The end, or the picture's data.
                0x00 | 0xd9 | 0xda => return None,
                _ => {
                    next = be16(head, at + 2).filter(|length| *length >= 2).map(|length| at + 2 + usize::from(length));
                    return Some((marker, at));
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const PNG: &[u8] = include_bytes!("../../../fixtures/viewer/pictures/picture.png");
    const JPEG: &[u8] = include_bytes!("../../../fixtures/viewer/pictures/picture.jpg");
    const GIF: &[u8] = include_bytes!("../../../fixtures/viewer/pictures/picture.gif");
    const WEBP: &[u8] = include_bytes!("../../../fixtures/viewer/pictures/picture.webp");
    const BMP: &[u8] = include_bytes!("../../../fixtures/viewer/pictures/picture.bmp");
    const SVG: &[u8] = include_bytes!("../../../fixtures/viewer/pictures/picture.svg");

    /// A `WebP` of the chunk `name` that holds `data`.
    fn webp(name: &[u8], data: &[u8]) -> Vec<u8> {
        [b"RIFF\0\0\0\0WEBP", name, &[0; 4], data].concat()
    }

    /// `WebP` of the two other layouts: lossy, 300 x 200, and the extended one, 70 000 x 3.
    fn other_webps() -> [(Vec<u8>, (u32, u32)); 2] {
        let lossy = [&[0, 0, 0, 0x9d, 0x01, 0x2a][..], &300_u16.to_le_bytes(), &200_u16.to_le_bytes()].concat();
        let extended = [&[0; 4][..], &69_999_u32.to_le_bytes()[..3], &2_u32.to_le_bytes()[..3]].concat();
        [(webp(b"VP8 ", &lossy), (300, 200)), (webp(b"VP8X", &extended), (70_000, 3))]
    }

    /// A BMP whose header is `header`.
    fn bmp(header: &[u8]) -> Vec<u8> {
        let length = u32::try_from(header.len() + 4).unwrap();
        [&b"BM"[..], &[0; 12], &length.to_le_bytes(), header].concat()
    }

    /// A JPEG of `segments`.
    fn jpeg(segments: &[&[u8]]) -> Vec<u8> {
        [&b"\xff\xd8"[..], &segments.concat()].concat()
    }

    /// A JPEG segment of `marker` that holds `data`.
    fn segment(marker: u8, data: &[u8]) -> Vec<u8> {
        let length = u16::try_from(data.len() + 2).unwrap().to_be_bytes();
        [&[0xff, marker][..], &length, data].concat()
    }

    /// The frame of a picture `width` x `height`.
    fn frame(marker: u8, width: u16, height: u16) -> Vec<u8> {
        segment(marker, &[&[8][..], &height.to_be_bytes(), &width.to_be_bytes(), &[1, 1, 0x11, 0]].concat())
    }

    /// Each fixture and layout, and its size.
    fn pictures() -> Vec<(Vec<u8>, (u32, u32))> {
        let core = bmp(&[&32_u16.to_le_bytes()[..], &7_u16.to_le_bytes(), &[1, 0, 24, 0]].concat());
        let mut pictures = vec![
            (PNG.to_vec(), (1200, 800)),
            (JPEG.to_vec(), (48, 32)),
            (GIF.to_vec(), (24, 16)),
            (WEBP.to_vec(), (20, 12)),
            (BMP.to_vec(), (16, 10)),
            (core, (32, 7)),
        ];
        pictures.extend(other_webps());
        pictures
    }

    mod negative {
        use super::*;

        #[test]
        fn a_truncated_header_has_no_size() {
            for (bytes, size) in pictures() {
                let needed = (0..=bytes.len()).find(|&length| picture_size(&bytes[..length]).is_some());
                let needed = needed.expect("the whole header says its size");
                for length in 0..=bytes.len() {
                    let said = picture_size(&bytes[..length]);
                    assert_eq!(said, (length >= needed).then_some(size), "{size:?} cut at {length}");
                }
            }
        }

        #[test]
        fn a_jpeg_without_a_frame_has_no_size() {
            let table = segment(0xc4, &[0; 20]);
            let scan = segment(0xda, &[0; 6]);
            // A frame behind the scan is inside the picture's data.
            let late = frame(0xc0, 5, 5);
            for bytes in [jpeg(&[&table]), jpeg(&[&table, b"\xff\xd9", &late]), jpeg(&[&scan, &late])] {
                assert_eq!(picture_size(&bytes), None, "{bytes:?}");
            }
        }

        #[test]
        fn a_jpeg_segment_of_length_0_ends_the_search() {
            for length in [0, 1] {
                let bytes = jpeg(&[&[0xff, 0xe1, 0, length], &frame(0xc0, 5, 5)]);

                assert_eq!(picture_size(&bytes), None, "{length}");
            }
        }

        #[test]
        fn a_png_that_does_not_begin_with_its_header_has_no_size() {
            let mut bytes = PNG.to_vec();
            bytes[12..16].copy_from_slice(b"IDAT");

            assert_eq!(picture_size(&bytes), None);
        }

        #[test]
        fn an_svg_has_no_size() {
            assert_eq!(picture_size(SVG), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_size_of_every_kind() {
            for (bytes, size) in pictures() {
                assert_eq!(picture_size(&bytes), Some(size));
            }
        }

        #[test]
        fn a_bmp_stored_from_the_top_has_its_height() {
            let header = [&640_i32.to_le_bytes()[..], &(-480_i32).to_le_bytes(), &[1, 0, 24, 0], &[0; 24]].concat();

            assert_eq!(picture_size(&bmp(&header)), Some((640, 480)));
        }

        #[test]
        fn a_jpeg_with_a_long_preview_has_its_size() {
            // The preview is a picture of its own, inside a segment that is passed over whole.
            let preview = segment(0xe1, &[jpeg(&[&frame(0xc0, 160, 120)]), vec![0; 16_000]].concat());
            let profile = segment(0xe2, &vec![0; 60_000]);
            let bytes = jpeg(&[&preview, &profile, b"\xff\xff\xff", &frame(0xc2, 4032, 3024)[1..]]);

            assert_eq!(picture_size(&bytes), Some((4032, 3024)));
        }

        proptest! {
            #[test]
            fn any_bytes_give_a_size_or_none(
                magic in prop::sample::select(vec![
                    &b""[..], b"\xff\xd8\xff", b"\x89PNG\r\n\x1a\n", b"GIF89a", b"RIFF\0\0\0\0WEBPVP8 ",
                    b"RIFF\0\0\0\0WEBPVP8L", b"RIFF\0\0\0\0WEBPVP8X", b"BM\0\0\0\0\0\0\0\0\0\0\0\0\x28\0\0\0",
                ]),
                rest in prop::collection::vec(prop_oneof![any::<u8>(), Just(0xff_u8), Just(0)], 0..200),
            ) {
                let bytes = [magic, &rest].concat();

                let _ = picture_size(&bytes);
            }
        }
    }
}
