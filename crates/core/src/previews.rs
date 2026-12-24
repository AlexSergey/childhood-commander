//! The port of the pictures the system decodes.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use crate::cancel::CancelToken;

use thiserror::Error;

/// The longest wait for the system's thumbnail.
pub const PREVIEW_WAIT: Duration = Duration::from_secs(5);

/// Pictures the system makes: of bytes it decodes, or of a file. A PNG comes out; called off the engine's lock.
pub trait Previews: Send + Sync {
    /// Upright by its orientation, its longer side at most `side` pixels.
    fn picture(&self, bytes: &[u8], side: u32) -> Result<Picture, PreviewError>;

    /// The system's thumbnail of the file, its longer side at most `side` pixels. It is waited for at most
    /// `PREVIEW_WAIT` and given up as soon as `cancel` is cancelled: then `Silent`.
    fn thumbnail(&self, path: &Path, side: u32, cancel: &CancelToken) -> Result<Picture, PreviewError>;
}

/// A picture the system made.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    /// The picture as a PNG.
    pub png: Vec<u8>,
    /// The width of the original, upright; of a thumbnail, its own.
    pub width: u32,
    /// The height of the original, upright; of a thumbnail, its own.
    pub height: u32,
}

/// Prints the size of the PNG, not its bytes.
impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Picture")
            .field("png", &self.png.len())
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

/// Why the system gave no picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum PreviewError {
    /// The bytes are no picture the system can read.
    #[error("the picture could not be read")]
    Unreadable,
    /// It has too many pixels to be decoded.
    #[error("the picture is too large")]
    TooLarge,
    /// The system gave no answer in time, or before the wait was given up.
    #[error("the system did not answer")]
    Silent,
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::Picture;

        #[test]
        fn a_picture_never_prints_its_bytes() {
            let picture = Picture { png: vec![115, 101, 99], width: 7, height: 5 };

            assert_eq!(format!("{picture:?}"), "Picture { png: 3, width: 7, height: 5 }");
        }
    }
}
