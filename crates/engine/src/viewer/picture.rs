//! Which pictures the window draws itself, the one rule of the look at a file and of the view channel, and which macOS
//! decodes for it.

use std::panic::{AssertUnwindSafe, catch_unwind};

use commander_content::{FileKind, PictureKind, picture_quarter_turned, picture_size, text_of_xml};
use commander_core::{Previews, Text, TextArg, VIEWER_NOTE_NOT_XML, VIEWER_NOTE_TOO_DEEP, core_text};
use commander_html::{NotDrawn, check_svg};

use super::channel::PICTURE_LIMIT;

/// The most pixels a picture may have to be given to the window.
pub(crate) const PICTURE_PIXELS: u64 = 100_000_000;

/// The longest side of a picture macOS decodes for the window, in pixels.
pub(crate) const PICTURE_SIDE: u32 = 8_192;

/// How far a header is read for its size: a JPEG may hold a preview and a colour profile before it.
pub(crate) const PICTURE_HEAD: u32 = 1024 * 1024;

/// The size of a picture as it is seen, by its header, its EXIF orientation counted; none for an SVG. No more of
/// `head` is looked at than a look at a file reads, so the look and the channel answer alike.
pub(super) fn size_of(kind: FileKind, head: &[u8]) -> Option<(u32, u32)> {
    if !matches!(kind, FileKind::Picture(kind) if !matches!(kind, PictureKind::Svg | PictureKind::System)) {
        return None;
    }
    let looked = usize::try_from(PICTURE_HEAD).unwrap_or(usize::MAX);
    let head = head.get(..looked).unwrap_or(head);
    let (width, height) = picture_size(head)?;
    Some(if picture_quarter_turned(head) { (height, width) } else { (width, height) })
}

/// Why the picture of `kind` with these `bytes`, all of them, is not given to the window: an SVG of which a browser
/// would make too much, or nobody knows how much. The one rule of the look at a file and of the view channel; `None`
/// for any other kind.
pub(super) fn refusal_of(kind: FileKind, bytes: &[u8]) -> Option<Text> {
    if kind != FileKind::Picture(PictureKind::Svg) {
        return None;
    }
    let not_xml = |line: u64| core_text(VIEWER_NOTE_NOT_XML).with("line", TextArg::Count(line));
    // An encoding that cannot be read is named on the first line.
    let Some(text) = text_of_xml(bytes) else { return Some(not_xml(1)) };
    match check_svg(&text) {
        Ok(()) => None,
        Err(NotDrawn::TooMuch) => Some(core_text(VIEWER_NOTE_TOO_DEEP)),
        Err(NotDrawn::Invalid { line }) => Some(not_xml(line)),
    }
}

/// Whether a file of `kind`, `len` bytes long and of the header's `size`, is drawn by the window.
pub(super) fn is_drawn(kind: FileKind, size: Option<(u32, u32)>, len: u64) -> bool {
    let FileKind::Picture(kind) = kind else { return false };
    let fits =
        |(width, height): (u32, u32)| width > 0 && height > 0 && u64::from(width) * u64::from(height) <= PICTURE_PIXELS;
    len <= PICTURE_LIMIT
        && match kind {
            PictureKind::Svg => true,
            PictureKind::System => false,
            PictureKind::Jpeg | PictureKind::Png | PictureKind::Gif | PictureKind::WebP | PictureKind::Bmp => {
                size.is_some_and(fits)
            }
        }
}

/// Whether macOS decodes a file of `kind`, `len` bytes long and of the header's `size`: any picture the window is not
/// given as it is, but no SVG and none above the limit.
pub(super) fn is_decoded(kind: FileKind, size: Option<(u32, u32)>, len: u64) -> bool {
    matches!(kind, FileKind::Picture(kind) if kind != PictureKind::Svg)
        && len <= PICTURE_LIMIT
        && !is_drawn(kind, size, len)
}

/// How far a picture that macOS decodes is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Decoding {
    /// The file is none, as far as it is known.
    #[default]
    None,
    /// It is one, and there is no answer yet.
    Waiting,
    /// It is given out.
    Done,
    /// It cannot be drawn.
    Refused,
}

impl Decoding {
    /// Whether macOS has answered: it is not asked again for the same file.
    pub(super) fn is_answered(self) -> bool {
        matches!(self, Self::Done | Self::Refused)
    }
}

/// A picture macOS decoded, and what it is of.
pub(super) struct Decoded {
    pub(super) png: Vec<u8>,
    /// The sides of the original, as it is seen.
    pub(super) size: (u32, u32),
    /// Whether the PNG has fewer pixels than the original.
    pub(super) is_scaled: bool,
}

/// The picture of `bytes` as macOS decodes it, at most `PICTURE_SIDE` a side; `None` when it cannot, or panics. A PNG
/// above the limit is asked for once more with half the side. It takes as long as it takes and cannot be stopped: no
/// lock and no reader is held.
pub(super) fn decode(previews: &dyn Previews, bytes: &[u8]) -> Option<Decoded> {
    let fits = |png: &[u8]| u64::try_from(png.len()).is_ok_and(|len| len <= PICTURE_LIMIT);
    let asked = |side| previews.picture(bytes, side).ok();
    let decoded = || match asked(PICTURE_SIDE)? {
        picture if fits(&picture.png) => Some(picture),
        too_heavy => {
            drop(too_heavy);
            asked(PICTURE_SIDE / 2).filter(|picture| fits(&picture.png))
        }
    };
    let picture = catch_unwind(AssertUnwindSafe(decoded)).ok()??;
    let (width, height) = picture_size(&picture.png)?;
    let is_scaled = width < picture.width || height < picture.height;
    Some(Decoded { png: picture.png, size: (picture.width, picture.height), is_scaled })
}
