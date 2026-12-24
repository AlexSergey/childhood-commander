//! `ImageIO`: a picture's frames, their size, and one of them as a PNG; and the system's thumbnail of a file.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::mpsc::SyncSender;

use block2::RcBlock;
use commander_core::{Picture, PreviewError};
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFMutableData, CFNumber, CFRetained, CFString, CFType, CGSize,
};
use objc2_core_graphics::CGImage;
use objc2_foundation::NSError;
use objc2_image_io::{CGImageDestination, CGImageSource, CGImageSourceStatus};
use objc2_quick_look_thumbnailing::{
    QLThumbnailGenerationRequest, QLThumbnailGenerationRequestRepresentationTypes, QLThumbnailGenerator,
    QLThumbnailRepresentation,
};

use super::file_url;
use crate::previews::thumbnail_sides;

/// A key of `ImageIO`.
macro_rules! key {
    ($key:ident) => {{
        // SAFETY: a constant string of the framework, set when it is loaded and never changed.
        unsafe { objc2_image_io::$key }
    }};
}

/// The type identifier of an ICNS, whose frames are one picture in several sizes.
const ICON: &str = "com.apple.icns";
/// The type identifier of a PNG.
const PNG: &str = "public.png";

/// The pictures in the bytes of a file.
pub(crate) struct Source(CFRetained<CGImageSource>);

/// What a frame's properties say, as `ImageIO` gives it: untrusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    /// Its width as it is stored, before its orientation.
    pub(crate) width: i64,
    /// Its height as it is stored.
    pub(crate) height: i64,
    /// Its EXIF orientation, 1 to 8; 1 when none is said.
    pub(crate) orientation: i64,
}

impl Source {
    /// The source over a copy of `bytes`, which it owns.
    pub(crate) fn of(bytes: &[u8]) -> Option<Self> {
        let data = CFData::from_bytes(bytes);
        // SAFETY: no options are given; the source keeps `data` alive, and nobody else holds or changes it.
        unsafe { CGImageSource::with_data(&data, None) }.map(Self)
    }

    /// How many frames it has.
    pub(crate) fn frames(&self) -> usize {
        // SAFETY: the source is alive while `self` is; the call only reads it.
        unsafe { self.0.count() }
    }

    /// The frame a HEIF names its primary picture; 0 for every other format.
    pub(crate) fn primary(&self) -> usize {
        // SAFETY: the source is alive while `self` is; the call only reads it.
        unsafe { self.0.primary_image_index() }
    }

    /// Whether it is an ICNS.
    pub(crate) fn is_icon(&self) -> bool {
        // SAFETY: the source is alive while `self` is; the string given is retained by the binding.
        unsafe { self.0.r#type() }.is_some_and(|kind| kind.to_string() == ICON)
    }

    /// Whether `ImageIO` calls the source and its frame `index` complete.
    pub(crate) fn is_complete(&self, index: usize) -> bool {
        // SAFETY: the source is alive while `self` is; the call only reads it.
        let whole = unsafe { self.0.status() };
        // SAFETY: as above; an index of no frame is answered with a status that is not complete.
        let frame = unsafe { self.0.status_at_index(index) };
        whole == CGImageSourceStatus::StatusComplete && frame == CGImageSourceStatus::StatusComplete
    }

    /// What the properties of the frame `index` say, nothing decoded; `None` when they say no size.
    pub(crate) fn frame(&self, index: usize) -> Option<Frame> {
        // SAFETY: no options are given; an index of no frame is answered with null, which is `None` here.
        let said = unsafe { self.0.properties_at_index(index, None) }?;
        // SAFETY: a frame's properties are keyed by strings and their values are Core Foundation objects; none is taken
        // for another type unasked below.
        let said: Properties = unsafe { CFRetained::cast_unchecked(said) };
        let number = |key: &CFString| said.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
        Some(Frame {
            width: number(key!(kCGImagePropertyPixelWidth))?,
            height: number(key!(kCGImagePropertyPixelHeight))?,
            orientation: number(key!(kCGImagePropertyOrientation)).unwrap_or(1),
        })
    }

    /// The frame `index` as a PNG, upright and its longer side at most `side` pixels. The full picture is never
    /// asked for, but `ImageIO` may hold it whole meanwhile. `None` when it cannot be decoded.
    pub(crate) fn png(&self, index: usize, side: u32) -> Option<Vec<u8>> {
        let (yes, side) = (CFBoolean::new(true), CFNumber::new_i64(side.into()));
        let options = CFDictionary::<CFString, CFType>::from_slices(
            &[
                key!(kCGImageSourceCreateThumbnailFromImageAlways),
                key!(kCGImageSourceCreateThumbnailWithTransform),
                key!(kCGImageSourceShouldCacheImmediately),
                key!(kCGImageSourceThumbnailMaxPixelSize),
            ],
            &[yes, yes, yes, &side],
        );
        // SAFETY: the options are keyed by the framework's own strings, their values of the types it documents: three
        // booleans and a number. The image returned is ours and released when dropped.
        let image = unsafe { self.0.thumbnail_at_index(index, Some(options.as_opaque())) }?;
        encoded(&[(image, None)], PNG, None)
    }
}

/// Properties by the keys of `ImageIO`.
type Properties = CFRetained<CFDictionary<CFString, CFType>>;

/// `images`, one frame each with its properties, as a file of the type `kind` with the properties `whole`; `None` when
/// this Mac cannot write one.
fn encoded(
    images: &[(CFRetained<CGImage>, Option<Properties>)],
    kind: &str,
    whole: Option<&Properties>,
) -> Option<Vec<u8>> {
    let data = CFMutableData::new(None, 0)?;
    // SAFETY: no options are given; the destination keeps `data` alive, and it is not read before `finalize` returned.
    let file = unsafe { CGImageDestination::with_data(&data, &CFString::from_str(kind), images.len(), None) }?;
    if let Some(whole) = whole {
        // SAFETY: the destination is alive and no image was added yet; the properties are keyed by the framework's own
        // strings.
        unsafe { file.set_properties(Some(whole.as_opaque())) };
    }
    for (image, properties) in images {
        // SAFETY: both objects are alive for the call, the image one of those the destination was made for; the
        // properties, if any, are keyed by the framework's own strings.
        unsafe { file.add_image(image, properties.as_deref().map(CFDictionary::as_opaque)) };
    }
    // SAFETY: the destination is alive and is finalized once, here; nothing is added after.
    let is_written = unsafe { file.finalize() };
    is_written.then(|| data.to_vec())
}

/// A thumbnail to be asked of the system, which makes it in a process of its own.
pub(crate) struct Thumbnail {
    request: Retained<QLThumbnailGenerationRequest>,
    side: u32,
}

impl Thumbnail {
    /// That of the file `path`, in a square of `side` pixels: its picture alone, never the icon of its kind. `None` for
    /// a path no file has.
    pub(crate) fn of(path: &Path, side: u32) -> Option<Self> {
        let url = file_url(path)?;
        let square = CGSize { width: side.into(), height: side.into() };
        let what = QLThumbnailGenerationRequestRepresentationTypes::Thumbnail;
        let request = QLThumbnailGenerationRequest::alloc();
        // SAFETY: the object is newly allocated and initialized once, here; the URL is a file's and outlives the call,
        // and the request keeps it.
        let request = unsafe {
            QLThumbnailGenerationRequest::initWithFileAtURL_size_scale_representationTypes(
                request, &url, square, 1.0, what,
            )
        };
        Some(Self { request, side })
    }

    /// Asks for it and returns at once; what comes of it is told through `answer`, from a thread of the system's, which
    /// never waits: an answer nobody waits for any more, or a second one, is dropped.
    pub(crate) fn ask(&self, answer: SyncSender<Result<Picture, PreviewError>>) {
        let side = self.side;
        let block: RcBlock<dyn Fn(*mut QLThumbnailRepresentation, *mut NSError)> =
            RcBlock::new(move |made: *mut QLThumbnailRepresentation, _: *mut NSError| {
                // No panic crosses into the system's code.
                let said = catch_unwind(AssertUnwindSafe(|| {
                    // SAFETY: the system hands a thumbnail alive for the call, or null when it made none.
                    let made = unsafe { made.as_ref() };
                    autoreleasepool(|_| pictured(made.ok_or(PreviewError::Unreadable)?, side))
                }));
                let _ = answer.try_send(said.unwrap_or(Err(PreviewError::Unreadable)));
            });
        let generator = generator();
        // SAFETY: the block owns all it uses, a number and a `SyncSender`, which may be used and dropped on any thread,
        // so it is sendable; the system keeps its own copies of the block and of the request.
        unsafe { generator.generateBestRepresentationForRequest_completionHandler(&self.request, &block) };
    }

    /// Has the system stop making it. Its answer may still come.
    pub(crate) fn cancel(&self) {
        let generator = generator();
        // SAFETY: the request is alive while `self` is; one that is done already, or was never asked, is ignored.
        unsafe { generator.cancelRequest(&self.request) };
    }
}

fn generator() -> Retained<QLThumbnailGenerator> {
    // SAFETY: takes nothing; the one generator of the process is retained by the binding.
    unsafe { QLThumbnailGenerator::sharedGenerator() }
}

/// The thumbnail `made` as a PNG, when it is no larger than it was asked for.
fn pictured(made: &QLThumbnailRepresentation, side: u32) -> Result<Picture, PreviewError> {
    // SAFETY: the thumbnail is alive for the call; the image is retained by the binding.
    let image = unsafe { made.CGImage() };
    let (width, height) = thumbnail_sides(CGImage::width(Some(&image)), CGImage::height(Some(&image)), side)?;
    let png = encoded(&[(image.into(), None)], PNG, None).ok_or(PreviewError::Unreadable)?;
    Ok(Picture { png, width, height })
}

/// The first frame of each of `files` as one file of the type `kind`, each with this orientation, the pixels as they are
/// stored; for the tests, which make their pictures with it. `None` when this Mac cannot write one.
#[cfg(test)]
pub(crate) fn converted(files: &[&[u8]], kind: &str, orientation: i32) -> Option<Vec<u8>> {
    let turned = numbers(&[(key!(kCGImagePropertyOrientation), orientation)]);
    let images = files.iter().map(|file| Some((stored(file)?, Some(turned.clone()))));
    encoded(&images.collect::<Option<Vec<_>>>()?, kind, None)
}

/// As `converted`, of two files, each with its orientation; the file made names the second its primary picture.
#[cfg(test)]
pub(crate) fn second_is_primary(files: [(&[u8], i32); 2], kind: &str) -> Option<Vec<u8>> {
    let primary = (key!(kCGImagePropertyPrimaryImage), 1);
    let [first, second] =
        files.map(|(file, orientation)| (stored(file), (key!(kCGImagePropertyOrientation), orientation)));
    let images = [(first.0?, Some(numbers(&[first.1]))), (second.0?, Some(numbers(&[second.1, primary])))];
    encoded(&images, kind, Some(&numbers(&[primary])))
}

/// The first frame of `file`, as it is stored.
#[cfg(test)]
fn stored(file: &[u8]) -> Option<CFRetained<CGImage>> {
    let source = Source::of(file)?;
    // SAFETY: no options are given; the image returned is ours, holds what it needs of the source, and is released when
    // dropped.
    unsafe { source.0.image_at_index(0, None) }
}

#[cfg(test)]
fn numbers(said: &[(&CFString, i32)]) -> Properties {
    let keys: Vec<_> = said.iter().map(|(key, _)| *key).collect();
    let values: Vec<_> = said.iter().map(|(_, value)| CFNumber::new_i32(*value)).collect();
    let values: Vec<&CFType> = values.iter().map(|value| &***value).collect();
    CFDictionary::from_slices(&keys, &values)
}

/// The name of the colour profile of the first frame of `file`; for the tests.
#[cfg(test)]
pub(crate) fn profile_name(file: &[u8]) -> Option<String> {
    let source = Source::of(file)?;
    // SAFETY: no options are given; an index of no frame is answered with null, which is `None` here.
    let said = unsafe { source.0.properties_at_index(0, None) }?;
    // SAFETY: a frame's properties are keyed by strings and their values are Core Foundation objects.
    let said: Properties = unsafe { CFRetained::cast_unchecked(said) };
    said.get(key!(kCGImagePropertyProfileName))?.downcast_ref::<CFString>().map(ToString::to_string)
}
