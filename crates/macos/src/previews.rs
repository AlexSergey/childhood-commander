//! The pictures only macOS makes: those `ImageIO` decodes, and the system's thumbnail of a file.

use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
use std::time::Duration;

use commander_core::{CancelToken, PREVIEW_WAIT, Picture, PreviewError, Previews};
use objc2::rc::autoreleasepool;

use crate::ffi::previews::{Frame, Source, Thumbnail};

/// More pixels than this are not decoded at all.
const DECODE_PIXELS: u64 = 400_000_000;

/// How many frames of an ICNS are looked at for the largest: the format has fewer kinds of them.
const ICON_FRAMES: usize = 64;

/// The pictures `ImageIO` decodes, and the thumbnails of the system's own service.
#[derive(Clone, Copy, Debug, Default)]
pub struct MacPreviews;

impl Previews for MacPreviews {
    fn picture(&self, bytes: &[u8], side: u32) -> Result<Picture, PreviewError> {
        // The caller's thread has no pool of its own: what `ImageIO` leaves in one would stay until the thread ends.
        autoreleasepool(|_| decoded(bytes, side))
    }

    /// The one place that asks for a thumbnail: no test calls it, as the service is one of a logged-in session.
    fn thumbnail(&self, path: &Path, side: u32, cancel: &CancelToken) -> Result<Picture, PreviewError> {
        autoreleasepool(|_| {
            let thumbnail = Thumbnail::of(path, side).ok_or(PreviewError::Unreadable)?;
            answered(PREVIEW_WAIT, cancel, |answer| thumbnail.ask(answer), || thumbnail.cancel())
        })
    }
}

/// How long the wait for a thumbnail goes on after its cancel: a token wakes nobody, so it is looked at again and
/// again. Shorter than a person notices, and a hundred looks in the longest wait.
const CANCEL_LOOK: Duration = Duration::from_millis(50);

/// What `ask` is told through its sender within `wait`, unless `cancel` is cancelled first. In time or not, nobody
/// hears a later answer; one that did not come in time is `Silent`, and `give_up` says that it is waited for no more.
fn answered(
    wait: Duration,
    cancel: &CancelToken,
    ask: impl FnOnce(SyncSender<Result<Picture, PreviewError>>),
    give_up: impl FnOnce(),
) -> Result<Picture, PreviewError> {
    if cancel.is_cancelled() {
        return Err(PreviewError::Silent);
    }
    let (answer, told) = sync_channel(1);
    ask(answer);
    let mut left = wait;
    while !cancel.is_cancelled() {
        let look = left.min(CANCEL_LOOK);
        match told.recv_timeout(look) {
            Ok(said) => return said,
            // The system let go of the block without a word.
            Err(RecvTimeoutError::Disconnected) => return Err(PreviewError::Silent),
            Err(RecvTimeoutError::Timeout) => left -= look,
        }
        if left.is_zero() {
            break;
        }
    }
    give_up();
    Err(PreviewError::Silent)
}

/// The sides of a thumbnail asked for in a square of `side` pixels: a larger one is not what was asked for.
pub(crate) fn thumbnail_sides(width: usize, height: usize, side: u32) -> Result<(u32, u32), PreviewError> {
    let within = |given: usize| u32::try_from(given).ok().filter(|given| *given <= side).ok_or(PreviewError::TooLarge);
    match (within(width)?, within(height)?) {
        (0, _) | (_, 0) => Err(PreviewError::Unreadable),
        sides => Ok(sides),
    }
}

/// The size is judged before anything is decoded. `ImageIO` calls some files that were cut off complete (PNG, JPEG, BMP,
/// PSD) and gives what there is of them, as the window does.
fn decoded(bytes: &[u8], side: u32) -> Result<Picture, PreviewError> {
    let source = Source::of(bytes).ok_or(PreviewError::Unreadable)?;
    let index = shown_frame(&source);
    if index >= source.frames() || !source.is_complete(index) {
        return Err(PreviewError::Unreadable);
    }
    let frame = source.frame(index).ok_or(PreviewError::Unreadable)?;
    let (width, height) = upright_sides(frame)?;
    let png = source.png(index, side.min(width.max(height))).ok_or(PreviewError::Unreadable)?;
    Ok(Picture { png, width, height })
}

/// The first frame; of a HEIF, the one it names its primary picture; of an ICNS, whose frames are one picture in several
/// sizes, the largest.
fn shown_frame(source: &Source) -> usize {
    if !source.is_icon() {
        return source.primary();
    }
    let pixels = |index: usize| source.frame(index).map_or(0, |frame| frame.width.saturating_mul(frame.height));
    // `max_by_key` gives the last of equal ones: the first is taken by going from the end.
    (0..source.frames().min(ICON_FRAMES)).rev().max_by_key(|index| pixels(*index)).unwrap_or(0)
}

/// The sides of the frame as it is seen, once they are sides a picture may have to be decoded.
fn upright_sides(frame: Frame) -> Result<(u32, u32), PreviewError> {
    let side = |side: i64| u64::try_from(side).ok().filter(|side| *side > 0).ok_or(PreviewError::Unreadable);
    let (width, height) = (side(frame.width)?, side(frame.height)?);
    if width.checked_mul(height).is_none_or(|pixels| pixels > DECODE_PIXELS) {
        return Err(PreviewError::TooLarge);
    }
    let side = |side: u64| u32::try_from(side).map_err(|_| PreviewError::TooLarge);
    let (width, height) = (side(width)?, side(height)?);
    // 5 to 8 are the quarter turns, mirrored or not.
    Ok(if (5..=8).contains(&frame.orientation) { (height, width) } else { (width, height) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::previews::{converted, profile_name, second_is_primary};

    const SIDE: u32 = 8_192;
    const TIFF: &str = "public.tiff";
    const BMP: &str = "com.microsoft.bmp";
    const HEIC: &str = "public.heic";
    const ICNS: &str = "com.apple.icns";

    const RED: [u8; 3] = [255, 0, 0];
    const BLUE: [u8; 3] = [0, 0, 255];

    /// A BMP of a header that says these sides and bits a pixel, then `pixels` as they are.
    fn bmp(width: u32, height: u32, bits: u16, pixels: &[u8]) -> Vec<u8> {
        let mut file = b"BM".to_vec();
        for field in [54 + u32::try_from(pixels.len()).unwrap(), 0, 54, 40, width, height] {
            file.extend(field.to_le_bytes());
        }
        file.extend(1_u16.to_le_bytes());
        file.extend(bits.to_le_bytes());
        file.extend([0; 24]);
        file.extend(pixels);
        file
    }

    /// A BMP of `width` × `height`, its left half red and its right half blue.
    fn halves(width: u32, height: u32) -> Vec<u8> {
        let mut row = Vec::new();
        for x in 0..width {
            row.extend(if x < width / 2 { [0, 0, 255] } else { [255, 0, 0] });
        }
        row.resize(row.len().next_multiple_of(4), 0);
        bmp(width, height, 24, &row.repeat(usize::try_from(height).unwrap()))
    }

    /// `halves` as a TIFF turned by `orientation`.
    fn tiff(width: u32, height: u32, orientation: i32) -> Vec<u8> {
        converted(&[&halves(width, height)], TIFF, orientation).expect("every Mac writes a TIFF")
    }

    /// A TIFF of 8 × 8 without a profile, each pixel the values `pixel`, each of `bits`; `photometric` says what they
    /// are.
    fn plain_tiff(photometric: u32, bits: u16, pixel: &[u8]) -> Vec<u8> {
        tiff_with_profile(photometric, bits, pixel, &[])
    }

    /// `plain_tiff` with a colour profile; an empty one is none.
    fn tiff_with_profile(photometric: u32, bits: u16, pixel: &[u8], profile: &[u8]) -> Vec<u8> {
        const VALUES_AT: u32 = 8 + 2 + 11 * 12 + 4;
        let samples = u32::try_from(pixel.len()).unwrap() * 8 / u32::from(bits);
        let data = pixel.repeat(64);
        let mut file = [&b"II\x2a\0"[..], &8_u32.to_le_bytes(), &11_u16.to_le_bytes()].concat();
        for (tag, count, value) in [
            (256, 1, 8),
            (257, 1, 8),
            (258, samples, VALUES_AT),
            (259, 1, 1),
            (262, 1, photometric),
            (273, 1, VALUES_AT + samples * 2),
            (277, 1, samples),
            (278, 1, 8),
            (279, 1, u32::try_from(data.len()).unwrap()),
            (284, 1, 1),
            // A tag of nobody's stands where there is no profile.
            (
                if profile.is_empty() { 65_000 } else { 34_675 },
                u32::try_from(profile.len()).unwrap().max(1),
                VALUES_AT + samples * 2 + u32::try_from(data.len()).unwrap(),
            ),
        ] {
            // The bits of each value are 16-bit numbers, a profile is bytes; whatever else is told may be 32-bit ones.
            let kind: u16 = match tag {
                258 => 3,
                34_675 => 7,
                _ => 4,
            };
            file.extend([u16::to_le_bytes(tag), kind.to_le_bytes()].concat());
            file.extend([u32::to_le_bytes(count), value.to_le_bytes()].concat());
        }
        file.extend([0; 4]);
        file.extend(bits.to_le_bytes().repeat(usize::try_from(samples).unwrap()));
        file.extend(data);
        file.extend(profile);
        file
    }

    /// The bits of a value of a PNG and the kind of its colours: 2 is RGB, 6 is RGB with transparency.
    fn depth_and_kind(png: &[u8]) -> (u8, u8) {
        (png[24], png[25])
    }

    /// The sides a PNG's header says.
    fn sides(png: &[u8]) -> (u32, u32) {
        assert_eq!(png.get(..8), Some(&b"\x89PNG\r\n\x1a\n"[..]));
        let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        (side(16), side(20))
    }

    /// The colour of the PNG at `x`, `y`, counted from the upper left: `ImageIO` writes it as a BMP, which is read here.
    fn colour(png: &[u8], x: usize, y: usize) -> [u8; 3] {
        let file = converted(&[png], BMP, 1).expect("every Mac writes a BMP");
        let field = |at: usize| i32::from_le_bytes(file[at..at + 4].try_into().unwrap());
        let (width, height) = (usize::try_from(field(18)).unwrap(), usize::try_from(field(22).abs()).unwrap());
        let bytes = usize::from(u16::from_le_bytes([file[28], file[29]])) / 8;
        let row = if field(22) > 0 { height - 1 - y } else { y };
        let at = usize::try_from(field(10)).unwrap() + row * (width * bytes).next_multiple_of(4) + x * bytes;
        [file[at + 2], file[at + 1], file[at]]
    }

    /// Whether `seen` is `wanted` but for what a colour profile or a lossy format changes.
    fn is_near(seen: [u8; 3], wanted: [u8; 3]) -> bool {
        seen.iter().zip(wanted).all(|(seen, wanted)| seen.abs_diff(wanted) < 48)
    }

    /// A picture of these sides, whose PNG is empty.
    fn picture_of(width: u32, height: u32) -> Picture {
        Picture { png: Vec::new(), width, height }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_thumbnail_that_does_not_come_in_time_is_silent_and_cancelled_and_its_late_answer_is_dropped() {
            let (mut late, mut is_cancelled) = (None, false);

            let said =
                answered(Duration::ZERO, &CancelToken::new(), |answer| late = Some(answer), || is_cancelled = true);

            assert_eq!((said, is_cancelled), (Err(PreviewError::Silent), true));
            assert!(late.unwrap().try_send(Ok(picture_of(1, 1))).is_err());
        }

        #[test]
        fn a_wait_ends_with_its_token_and_its_late_answer_is_dropped() {
            let (cancel, mut late, mut is_cancelled) = (CancelToken::new(), None, false);

            let said = answered(
                Duration::MAX,
                &cancel,
                |answer| {
                    late = Some(answer);
                    cancel.cancel();
                },
                || is_cancelled = true,
            );

            assert_eq!((said, is_cancelled), (Err(PreviewError::Silent), true));
            assert!(late.unwrap().try_send(Ok(picture_of(1, 1))).is_err());
        }

        #[test]
        fn a_thumbnail_cancelled_before_it_is_asked_for_is_not_asked_for() {
            let cancel = CancelToken::new();
            cancel.cancel();

            let said =
                answered(Duration::MAX, &cancel, |_| unreachable!("not asked"), || unreachable!("nothing to cancel"));

            assert_eq!(said, Err(PreviewError::Silent));
        }

        #[test]
        fn a_thumbnail_nobody_will_answer_for_is_silent_at_once() {
            let mut is_cancelled = false;

            assert_eq!(
                answered(Duration::MAX, &CancelToken::new(), drop, || is_cancelled = true),
                Err(PreviewError::Silent)
            );

            assert!(!is_cancelled, "there is nothing left to cancel");
        }

        #[test]
        fn a_second_answer_is_dropped_and_waits_for_nobody() {
            let mut second = None;

            let said = answered(
                Duration::MAX,
                &CancelToken::new(),
                |answer| {
                    answer.try_send(Ok(picture_of(1, 1))).unwrap();
                    second = Some(answer.try_send(Ok(picture_of(2, 2))).is_err());
                },
                || unreachable!("it came in time"),
            );

            assert_eq!((said, second), (Ok(picture_of(1, 1)), Some(true)));
        }

        #[test]
        fn a_thumbnail_larger_than_asked_for_or_of_no_side_is_refused() {
            for (width, height) in [(1_025, 1), (1, 1_025), (usize::MAX, 1)] {
                assert_eq!(thumbnail_sides(width, height, 1_024), Err(PreviewError::TooLarge));
            }
            for (width, height) in [(0, 1), (1, 0)] {
                assert_eq!(thumbnail_sides(width, height, 1_024), Err(PreviewError::Unreadable));
            }
        }

        fn refusal(bytes: &[u8]) -> Option<PreviewError> {
            MacPreviews.picture(bytes, SIDE).err()
        }

        #[test]
        fn bytes_that_are_no_picture_are_unreadable() {
            for bytes in [&b"a text, and no picture"[..], &[0; 4096], b"II\x2a\0", b"\0\0\0\x18ftypheic", b"8BPS\0\x01"]
            {
                assert_eq!(refusal(bytes), Some(PreviewError::Unreadable), "{bytes:?}");
            }
        }

        #[test]
        fn a_truncated_picture_is_unreadable() {
            let mut pictures = vec![tiff(60, 40, 1)];
            pictures.extend(converted(&[&halves(60, 40)], HEIC, 1));
            for whole in pictures {
                for length in [whole.len() / 10, whole.len() / 2, whole.len() * 2 / 3] {
                    assert_eq!(
                        refusal(&whole[..length]),
                        Some(PreviewError::Unreadable),
                        "{length} of {}",
                        whole.len()
                    );
                }
            }
        }

        #[test]
        fn no_bytes_are_unreadable() {
            assert_eq!(refusal(b""), Some(PreviewError::Unreadable));
        }

        #[test]
        fn a_header_of_100_001_by_100_001_pixels_is_too_large_undecoded() {
            // One bit a pixel: of a header that promises more bytes `ImageIO` says no size at all.
            let huge = bmp(100_001, 100_001, 1, &[0; 100]);

            assert_eq!(refusal(&huge), Some(PreviewError::TooLarge));
        }

        #[test]
        fn sides_that_cannot_be_are_refused_undecoded() {
            let sides = |width, height| upright_sides(Frame { width, height, orientation: 1 });

            for (width, height) in [(0, 1), (1, 0), (-1, 1), (i64::MIN, i64::MIN)] {
                assert_eq!(sides(width, height), Err(PreviewError::Unreadable), "{width} x {height}");
            }
            for (width, height) in [(20_000, 20_001), (400_000_001, 1), (i64::MAX, 1), (i64::MAX, i64::MAX)] {
                assert_eq!(sides(width, height), Err(PreviewError::TooLarge), "{width} x {height}");
            }
            assert_eq!(sides(20_000, 20_000), Ok((20_000, 20_000)));
        }

        #[test]
        fn a_side_of_0_is_unreadable() {
            assert_eq!(refusal(&bmp(0, 7, 24, &[0; 100])), Some(PreviewError::Unreadable));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_thumbnail_within_its_square_has_its_sides() {
            assert_eq!(thumbnail_sides(724, 1_024, 1_024), Ok((724, 1_024)));
        }

        /// The picture of `bytes`, at most `side` pixels a side.
        fn picture(bytes: &[u8], side: u32) -> Picture {
            MacPreviews.picture(bytes, side).unwrap()
        }

        #[test]
        fn a_tiff_becomes_a_png_of_its_size() {
            let picture = picture(&tiff(60, 40, 1), SIDE);

            assert_eq!((picture.width, picture.height, sides(&picture.png)), (60, 40, (60, 40)));
            assert!(is_near(colour(&picture.png, 2, 20), RED) && is_near(colour(&picture.png, 57, 20), BLUE));
        }

        #[test]
        fn the_fixtures_become_pngs() {
            let fixtures: [&[u8]; 5] = [
                include_bytes!("../../../fixtures/viewer/pictures/picture.jpg"),
                include_bytes!("../../../fixtures/viewer/pictures/picture.png"),
                include_bytes!("../../../fixtures/viewer/pictures/picture.gif"),
                include_bytes!("../../../fixtures/viewer/pictures/picture.webp"),
                include_bytes!("../../../fixtures/viewer/pictures/picture.bmp"),
            ];
            for (number, bytes) in fixtures.into_iter().enumerate() {
                let picture = picture(bytes, SIDE);

                assert_eq!(sides(&picture.png), (picture.width, picture.height), "{number}");
            }
        }

        #[test]
        fn a_large_picture_is_no_larger_than_the_side() {
            let picture = picture(&tiff(600, 300, 1), 100);

            assert_eq!((picture.width, picture.height, sides(&picture.png)), (600, 300, (100, 50)));
        }

        #[test]
        fn a_small_one_is_not_enlarged() {
            assert_eq!(sides(&picture(&tiff(3, 2, 1), SIDE).png), (3, 2));
        }

        #[test]
        fn a_turned_picture_stands_upright_with_its_sides_swapped() {
            // Where the red half is seen: 6 is a quarter turn to the right, 8 one to the left, 3 a half.
            for (orientation, seen, red, blue) in
                [(3, (60, 40), (57, 20), (2, 20)), (6, (40, 60), (20, 2), (20, 57)), (8, (40, 60), (20, 57), (20, 2))]
            {
                let picture = picture(&tiff(60, 40, orientation), SIDE);

                assert_eq!((picture.width, picture.height), seen, "{orientation}");
                assert_eq!(sides(&picture.png), seen, "{orientation}");
                assert!(is_near(colour(&picture.png, red.0, red.1), RED), "{orientation}");
                assert!(is_near(colour(&picture.png, blue.0, blue.1), BLUE), "{orientation}");
                let again = Source::of(&picture.png).and_then(|png| png.frame(0)).map(|frame| frame.orientation);
                assert_eq!(again, Some(1), "nobody turns the PNG again");
            }
        }

        #[test]
        fn sixteen_bits_and_transparency_are_kept() {
            let deep = picture(&plain_tiff(2, 16, &[0xff, 0xff, 0, 0, 0, 0]), SIDE).png;
            assert_eq!(depth_and_kind(&deep).0, 16);
            assert!(is_near(colour(&deep, 4, 4), RED));

            let fixture = include_bytes!("../../../fixtures/viewer/pictures/picture.png");
            let transparent = converted(&[fixture], TIFF, 1).unwrap();
            assert_eq!(depth_and_kind(&picture(&transparent, SIDE).png), (8, 6));
        }

        #[test]
        fn the_wide_colours_of_a_picture_are_kept() {
            let wide = std::fs::read("/System/Library/ColorSync/Profiles/Display P3.icc").expect("every Mac has it");
            let pixel = [200, 100, 50];

            let kept = picture(&tiff_with_profile(2, 8, &pixel, &wide), SIDE).png;
            let plain = picture(&plain_tiff(2, 8, &pixel), SIDE).png;

            assert_eq!(profile_name(&kept).as_deref(), Some("Display P3"));
            assert_ne!(profile_name(&plain).as_deref(), Some("Display P3"));
        }

        #[test]
        fn the_colours_of_a_printed_picture_are_seen_as_they_are_meant() {
            // No cyan, all magenta, all yellow, no black: red.
            let printed = picture(&plain_tiff(5, 8, &[0, 255, 255, 0]), SIDE).png;

            assert_eq!(depth_and_kind(&printed), (8, 2));
            let [red, green, blue] = colour(&printed, 4, 4);
            assert!(red > 180 && green < 90 && blue < 90, "{red} {green} {blue}");
        }

        #[test]
        fn a_file_of_several_pages_shows_the_first() {
            let pages = converted(&[&halves(60, 40), &halves(90, 80)], TIFF, 1).unwrap();

            let picture = picture(&pages, SIDE);

            assert_eq!((picture.width, picture.height, sides(&picture.png)), (60, 40, (60, 40)));
        }

        #[test]
        fn a_heif_of_several_shows_its_primary_picture() {
            // The first is the longer: of a longer one `ImageIO` makes no larger a picture than the first is.
            let Some(heif) = second_is_primary([(&halves(100, 40), 1), (&halves(90, 80), 6)], HEIC) else {
                eprintln!("this Mac has no encoder of HEIC: nothing is tested");
                return;
            };
            let source = Source::of(&heif).unwrap();
            assert_eq!((source.frames(), source.frame(0).map(|first| first.width)), (2, Some(100)));

            let whole = picture(&heif, SIDE);
            let reduced = picture(&heif, 45);

            // Its size, its quarter turn and its pixels are all the second's.
            assert_eq!((whole.width, whole.height, sides(&whole.png)), (80, 90, (80, 90)));
            assert!(is_near(colour(&whole.png, 40, 5), RED) && is_near(colour(&whole.png, 40, 84), BLUE));
            assert_eq!((reduced.width, reduced.height, sides(&reduced.png)), (80, 90, (40, 45)));
        }

        #[test]
        fn an_icon_shows_its_largest() {
            let icon = converted(&[&halves(16, 16), &halves(128, 128), &halves(32, 32)], ICNS, 1).unwrap();

            let picture = picture(&icon, SIDE);

            assert_eq!((picture.width, picture.height, sides(&picture.png)), (128, 128, (128, 128)));
        }

        #[test]
        fn a_heic_becomes_a_png() {
            let Some(heic) = converted(&[&halves(60, 40)], HEIC, 6) else {
                eprintln!("this Mac has no encoder of HEIC: nothing is tested");
                return;
            };

            let picture = picture(&heic, SIDE);

            assert_eq!((picture.width, picture.height, sides(&picture.png)), (40, 60, (40, 60)));
            assert!(is_near(colour(&picture.png, 20, 5), RED) && is_near(colour(&picture.png, 20, 54), BLUE));
        }
    }
}
