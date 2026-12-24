//! The reads of a file shown: each counted as a reader of its zone, none begun once its work was cancelled.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use commander_content::{Bytes, INDEX_BLOCK, TextEncoding};
use commander_core::{
    CancelToken, ContentError, ContentSource, FileStamp, InTheCloud, ZoneItem, ZoneKey, zone_item, zone_whole,
};

use crate::engine::Inner;

/// The largest file shown as a table or a tree: the `limit` they give to `whole_text`.
pub(crate) const STRUCTURED_LIMIT: u64 = 50_000_000;

/// How much of a file that is read whole is read at once: its work's token is looked at between two.
const BLOCK: u64 = 1024 * 1024;

/// One read, inside `readers.enter(&zone)`, the token looked at after entering, so an eject that set it waits for
/// nothing more. `Failed` once cancelled: nobody reads the answer of a work that was.
fn enter<T>(
    inner: &Inner,
    zone: &ZoneKey,
    cancel: &CancelToken,
    read: impl FnOnce() -> Result<T, ContentError>,
) -> Result<T, ContentError> {
    let _reading = inner.readers.enter(zone);
    if cancel.is_cancelled() { Err(ContentError::Failed) } else { read() }
}

/// One read of a disk through the port, by `enter`.
pub(super) fn read<T>(
    inner: &Inner,
    zone: &ZoneKey,
    cancel: &CancelToken,
    read: impl FnOnce(&dyn ContentSource) -> Result<T, ContentError>,
) -> Result<T, ContentError> {
    enter(inner, zone, cancel, || read(&*inner.ports.content))
}

/// The file `path` of a zone that is not on the disk, whole, by `enter`; `TooLarge` above `limit`.
pub(super) fn read_whole(
    inner: &Inner,
    zone: &ZoneKey,
    cancel: &CancelToken,
    path: &Path,
    limit: u64,
) -> Result<Vec<u8>, ContentError> {
    enter(inner, zone, cancel, || {
        let files = inner.ports.zones.files(zone).ok_or(ContentError::Failed)?;
        zone_whole(&*files, path, limit, cancel)
    })
}

/// What is at `path` of a zone that is not on the disk, by `enter`; none of its bytes are read.
pub(super) fn item_of(
    inner: &Inner,
    zone: &ZoneKey,
    cancel: &CancelToken,
    path: &Path,
) -> Result<ZoneItem, ContentError> {
    enter(inner, zone, cancel, || {
        let files = inner.ports.zones.files(zone).ok_or(ContentError::Failed)?;
        zone_item(&*files, path, cancel)
    })
}

/// The engine's `Bytes` of a file shown: `ContentSource::read_at` with its stamp, each by `read`, or a phone's file
/// that is held whole.
pub(crate) struct ShownBytes {
    from: From,
    grown: AtomicBool,
}

enum From {
    Disk { inner: Arc<Inner>, zone: ZoneKey, cancel: CancelToken, path: PathBuf, stamp: FileStamp },
    Held(Arc<Vec<u8>>),
}

impl ShownBytes {
    /// The bytes of the file `path` of the disk `zone`, as it was when `stamp` was taken.
    pub(super) fn of_disk(
        inner: &Arc<Inner>,
        zone: &ZoneKey,
        cancel: &CancelToken,
        path: PathBuf,
        stamp: FileStamp,
    ) -> Self {
        let from = From::Disk { inner: Arc::clone(inner), zone: zone.clone(), cancel: cancel.clone(), path, stamp };
        Self { from, grown: AtomicBool::new(false) }
    }

    /// The bytes of a phone's file.
    pub(super) fn held(bytes: &Arc<Vec<u8>>) -> Self {
        Self { from: From::Held(Arc::clone(bytes)), grown: AtomicBool::new(false) }
    }

    /// The same bytes, whose reads end with `cancel`.
    pub(super) fn until(&self, cancel: &CancelToken) -> Self {
        match &self.from {
            From::Disk { inner, zone, path, stamp, .. } => Self::of_disk(inner, zone, cancel, path.clone(), *stamp),
            From::Held(bytes) => Self::held(bytes),
        }
    }

    /// All of the file, as long as its stamp says, a block at a time; what is held already is not copied. Who asks has
    /// looked at its size.
    pub(super) fn whole(&self) -> Result<Arc<Vec<u8>>, ContentError> {
        if let From::Held(bytes) = &self.from {
            return Ok(Arc::clone(bytes));
        }
        let size = self.size();
        let mut bytes = Vec::with_capacity(usize::try_from(size).map_err(|_| ContentError::TooLarge)?);
        let mut read = 0;
        while read < size {
            let block = self.read_at(read, u32::try_from(BLOCK.min(size - read)).unwrap_or(u32::MAX))?;
            if block.is_empty() {
                return Err(ContentError::Changed);
            }
            bytes.extend_from_slice(&block);
            read = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        }
        Ok(Arc::new(bytes))
    }

    /// All of the file, which is `inside` the folder `root`, and that folder resolved, which is done first: so it is the
    /// folder of these very bytes, whatever took its place meanwhile. A phone's file has no folder here. `TooLarge`
    /// above `limit`.
    pub(super) fn whole_below(
        &self,
        root: &Path,
        inside: &Path,
        limit: u64,
    ) -> Result<(Option<PathBuf>, Arc<Vec<u8>>), ContentError> {
        if self.size() > limit {
            return Err(ContentError::TooLarge);
        }
        let (inner, zone, cancel) = match &self.from {
            From::Held(bytes) => return Ok((None, Arc::clone(bytes))),
            From::Disk { inner, zone, cancel, .. } => (inner, zone, cancel),
        };
        let root = read(inner, zone, cancel, |content| content.resolve(root)).map_err(not_there_by_now)?;
        let below = |content: &dyn ContentSource| content.read_below(&root, inside, InTheCloud::Fetched, limit, cancel);
        let bytes = read(inner, zone, cancel, below).map_err(not_there_by_now)?;
        // Read without its stamp: what is there must still be the file that was looked at.
        self.look_below(&root, inside)?;
        Ok((Some(root), Arc::new(bytes)))
    }

    /// Whether the file `inside` the folder `root` is the one of the stamp, which it says by a read of one byte.
    fn look_below(&self, root: &Path, inside: &Path) -> Result<(), ContentError> {
        let From::Disk { inner, zone, cancel, stamp, .. } = &self.from else { return Ok(()) };
        let there = Self::of_disk(inner, zone, cancel, root.join(inside), *stamp);
        there.read_at(0, 1).map_err(not_there_by_now)?;
        self.grown.fetch_or(there.has_grown(), Ordering::Relaxed);
        Ok(())
    }

    /// Whether a read found the file longer than its stamp says.
    pub(super) fn has_grown(&self) -> bool {
        self.grown.load(Ordering::Relaxed)
    }
}

/// A file that was there a moment ago and is not, or is a link by now, has changed.
fn not_there_by_now(error: ContentError) -> ContentError {
    match error {
        ContentError::NotFound | ContentError::NotAFile | ContentError::Outside => ContentError::Changed,
        other => other,
    }
}

impl Bytes for ShownBytes {
    fn size(&self) -> u64 {
        match &self.from {
            From::Disk { stamp, .. } => stamp.size,
            From::Held(bytes) => bytes.size(),
        }
    }

    fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
        match &self.from {
            From::Disk { inner, zone, cancel, path, stamp } => {
                let chunk = read(inner, zone, cancel, |content| content.read_at(path, stamp, offset, len))?;
                self.grown.fetch_or(chunk.grown, Ordering::Relaxed);
                Ok(chunk.bytes)
            }
            From::Held(bytes) => bytes.read_at(offset, len),
        }
    }
}

/// Why a text is not given whole.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NotWhole {
    TooLarge,
    Cancelled,
    Content(ContentError),
}

/// The whole file decoded, without its byte order mark, read `INDEX_BLOCK` at a time with the token looked at between
/// two. A file larger than `limit` is `TooLarge` and nothing of it is read. The table and the trees use it too.
pub(crate) fn whole_text(
    bytes: &dyn Bytes,
    encoding: TextEncoding,
    limit: u64,
    cancel: &CancelToken,
) -> Result<String, NotWhole> {
    let size = bytes.size();
    if size > limit {
        return Err(NotWhole::TooLarge);
    }
    let mut all = Vec::with_capacity(usize::try_from(size).map_err(|_| NotWhole::TooLarge)?);
    while let Some(left) = size.checked_sub(all.len() as u64).filter(|left| *left > 0) {
        if cancel.is_cancelled() {
            return Err(NotWhole::Cancelled);
        }
        let len = u32::try_from(left).map_or(INDEX_BLOCK, |left| left.min(INDEX_BLOCK));
        let block = bytes.read_at(all.len() as u64, len).map_err(NotWhole::Content)?;
        // A file that ends before its size was cut under its reader.
        if block.is_empty() {
            return Err(NotWhole::Content(ContentError::Changed));
        }
        all.extend_from_slice(&block);
    }
    let mut text = encoding.decode(&all);
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// It says it has `size` bytes, gives those of `file` and counts the reads; a read cancels `cancels`.
    struct Counted {
        file: Vec<u8>,
        size: u64,
        reads: Cell<u32>,
        cancels: CancelToken,
    }

    impl Counted {
        fn of(file: Vec<u8>, size: u64) -> Self {
            Self { file, size, reads: Cell::new(0), cancels: CancelToken::new() }
        }
    }

    impl Bytes for Counted {
        fn size(&self) -> u64 {
            self.size
        }

        fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
            self.reads.set(self.reads.get() + 1);
            self.cancels.cancel();
            self.file.read_at(offset, len)
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_file_above_the_limit_is_not_read() {
            let file = Counted::of(b"hello".to_vec(), 5);

            let text = whole_text(&file, TextEncoding::UTF_8, 4, &CancelToken::new());

            assert_eq!((text, file.reads.get()), (Err(NotWhole::TooLarge), 0));
        }

        #[test]
        fn a_cancelled_read_stops_at_the_next_block() {
            let size = u64::from(INDEX_BLOCK) * 3;
            let file = Counted::of(vec![b'a'; usize::try_from(size).unwrap()], size);

            let text = whole_text(&file, TextEncoding::UTF_8, size, &file.cancels);

            assert_eq!((text, file.reads.get()), (Err(NotWhole::Cancelled), 1));
        }

        #[test]
        fn a_file_that_ends_before_its_size_has_changed() {
            let file = Counted::of(b"ab".to_vec(), 9);

            let text = whole_text(&file, TextEncoding::UTF_8, 9, &CancelToken::new());

            assert_eq!(text, Err(NotWhole::Content(ContentError::Changed)));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_character_over_a_blocks_border_stays_whole() {
            let written = format!("{}é😀", "a".repeat(usize::try_from(INDEX_BLOCK).unwrap() - 1));
            let file = written.clone().into_bytes();

            let text = whole_text(&file, TextEncoding::UTF_8, 2_000_000, &CancelToken::new());

            assert_eq!(text, Ok(written));
        }

        #[test]
        fn the_byte_order_mark_is_no_part_of_the_text() {
            for (name, bytes) in [("UTF-8", &b"\xef\xbb\xbfa"[..]), ("UTF-16LE", b"\xff\xfea\0")] {
                let encoding = TextEncoding::named(name).unwrap();

                let text = whole_text(&bytes.to_vec(), encoding, 9, &CancelToken::new());

                assert_eq!(text, Ok("a".to_owned()), "{name}");
            }
        }
    }
}
