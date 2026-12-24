//! The port that reads files: the start of one, any part of one, one below a folder, and what the system says of it.

use std::ffi::OsStr;
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::cancel::CancelToken;
use crate::entry::EntryKind;
use crate::size::Timestamp;

/// How much `whole_in_blocks` reads between two looks at its token.
const BLOCK: u64 = 1024 * 1024;

/// Reads files; `commander-system` reads the local disk, `commander-testing` fakes it. No file stays open between two
/// calls, and nothing is written.
pub trait ContentSource: Send + Sync {
    /// At most `limit` bytes from the start of the file `path`, never through a link; `whole` when the file ended
    /// within them.
    fn read_head(&self, path: &Path, limit: u64) -> Result<Head, ContentError>;

    /// What the system says of the file, the folder or the link `path`, never through a link; anything else is
    /// `NotAFile`.
    fn facts(&self, path: &Path) -> Result<FileFacts, ContentError>;

    /// The path with every link resolved; `NotFound` for a link to nothing.
    fn resolve(&self, path: &Path) -> Result<PathBuf, ContentError>;

    /// At most `len` bytes from `offset`; fewer only at the end. The file is opened for this read alone and its stamp
    /// compared (`FileStamp::grown_in`): `Changed` for another device or inode, a smaller size, or the same size with
    /// another time.
    fn read_at(&self, path: &Path, stamp: &FileStamp, offset: u64, len: u32) -> Result<Chunk, ContentError>;

    /// The file `inside` below the folder `root`, a resolved path, whole. Each part is opened from the one above it,
    /// never through a link: `Outside` for an absolute path, `..`, an empty part (`parts_below`) or a link anywhere, on
    /// the path of `root` too; `TooLarge` above `limit`. With `InTheCloud::Refused` the root and each part are looked
    /// at before they are opened: `NotFound` for one that is not on this Mac. The file is opened once and read by
    /// `whole_in_blocks`: `Failed` once `cancel` is cancelled.
    fn read_below(
        &self,
        root: &Path,
        inside: &Path,
        in_the_cloud: InTheCloud,
        limit: u64,
        cancel: &CancelToken,
    ) -> Result<Vec<u8>, ContentError>;
}

/// What a read does with a file, or a folder on its path, that macOS would first fetch from the cloud.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InTheCloud {
    /// It is fetched: the user opened this very file.
    Fetched,
    /// It is as one that is not there: the content of another file named it, not the user.
    Refused,
}

/// The start of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    /// The bytes read.
    pub bytes: Vec<u8>,
    /// Whether the file ended within them.
    pub whole: bool,
}

/// What tells that a path is still the file that was opened. `Debug` prints no path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileStamp {
    /// The device the file is on.
    pub device: u64,
    /// Its number on that device.
    pub inode: u64,
    /// Its size in bytes.
    pub size: u64,
    /// Its last change, in nanoseconds since the Unix epoch.
    pub modified_ns: i128,
}

impl FileStamp {
    /// Whether both are of one file, whatever was written to it between them.
    pub fn is_same_file(&self, other: &FileStamp) -> bool {
        (self.device, self.inode) == (other.device, other.inode)
    }

    /// Whether the file under the path by now, `now`, is longer than the one this stamp was taken of. In this order:
    /// `Changed` for another device or inode; `NotAFile` unless it `is_file`; `Changed` for a smaller size, or the same
    /// size with another time.
    pub fn grown_in(&self, now: &FileStamp, is_file: bool) -> Result<bool, ContentError> {
        if !self.is_same_file(now) {
            return Err(ContentError::Changed);
        }
        if !is_file {
            return Err(ContentError::NotAFile);
        }
        if now.size < self.size || (now.size == self.size && now.modified_ns != self.modified_ns) {
            return Err(ContentError::Changed);
        }
        Ok(now.size > self.size)
    }
}

/// What the system says of a file or a folder, without reading it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFacts {
    /// What it is; never `Parent`.
    pub kind: EntryKind,
    /// What tells it from another file under the same path.
    pub stamp: FileStamp,
    /// When it was made; `None` when that is not known.
    pub created: Option<Timestamp>,
    /// Its last change; `None` when that is not known.
    pub modified: Option<Timestamp>,
    /// The twelve permission bits.
    pub mode: u32,
    /// The name of the user it belongs to, else the number.
    pub owner: String,
    /// The name of its group, else the number.
    pub group: String,
    /// A link's own text.
    pub link_to: Option<PathBuf>,
    /// Whether its content is not on this Mac (`SF_DATALESS`): reading it makes macOS download it.
    pub in_the_cloud: bool,
}

/// A part of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// The bytes read.
    pub bytes: Vec<u8>,
    /// Whether the file is longer than its stamp says.
    pub grown: bool,
}

/// Why a file could not be read.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum ContentError {
    /// The path is not there.
    #[error("the file is not there")]
    NotFound,
    /// The path is a folder, a link or another thing that is not a file.
    #[error("it is not a file")]
    NotAFile,
    /// The system refused to open the file.
    #[error("the file may not be read")]
    PermissionDenied,
    /// Any other failure.
    #[error("the file could not be read")]
    Failed,
    /// The file is not the one that was opened.
    #[error("the file changed")]
    Changed,
    /// The path leaves the folder, or a link is on it.
    #[error("the file is outside the folder")]
    Outside,
    /// The file is larger than the limit.
    #[error("the file is too large")]
    TooLarge,
}

/// The names of the path `inside` a folder, from the top. `Outside` unless it is relative, has at least one part, and
/// no part is empty (`a//b`, `a/`), `.` or `..`: read from the text itself, as `Path::components` hides some of these.
pub fn parts_below(inside: &Path) -> Result<Vec<&OsStr>, ContentError> {
    let parts = inside.as_os_str().as_bytes().split(|byte| *byte == b'/');
    parts
        .map(|part| if matches!(part, b"" | b"." | b"..") { None } else { Some(OsStr::from_bytes(part)) })
        .collect::<Option<_>>()
        .ok_or(ContentError::Outside)
}

/// Everything the opened `file` of `size` bytes gives, read 1 MiB at a time, `cancel` looked at before each block:
/// `Failed` once it is cancelled. `TooLarge` above `limit`, by its size before a byte is read, and by the bytes that
/// came: a file may grow while it is read.
pub fn whole_in_blocks(file: impl Read, size: u64, limit: u64, cancel: &CancelToken) -> Result<Vec<u8>, ContentError> {
    if size > limit {
        return Err(ContentError::TooLarge);
    }
    // Room for all of it at once: a large file would else be held twice each time the room grows.
    let room = Vec::with_capacity(usize::try_from(size).unwrap_or_default());
    read_blocks(file, room, BLOCK, limit, cancel, |_| ContentError::Failed)
}

/// Reads `file` to its end after `bytes`, which are empty, `block` bytes at a time, `cancel` looked at before each:
/// `Failed` once it is cancelled, `TooLarge` when more than `limit` came.
pub(crate) fn read_blocks(
    mut file: impl Read,
    mut bytes: Vec<u8>,
    block: u64,
    limit: u64,
    cancel: &CancelToken,
    error_of: impl Fn(&io::Error) -> ContentError,
) -> Result<Vec<u8>, ContentError> {
    // One byte more than the limit tells that the file goes on past it.
    let mut left = limit.saturating_add(1);
    while !cancel.is_cancelled() {
        let block = left.min(block);
        let read = file.by_ref().take(block).read_to_end(&mut bytes).map_err(|error| error_of(&error))?;
        if u64::try_from(read).unwrap_or(u64::MAX) < block {
            return Ok(bytes);
        }
        left -= block;
        if left == 0 {
            return Err(ContentError::TooLarge);
        }
    }
    Err(ContentError::Failed)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// `super::BLOCK` as a length.
    const BLOCK: usize = 1024 * 1024;

    /// A file of `len` bytes that counts what it gave and cancels its reader once it gave the first ones.
    struct Counted<'a> {
        len: usize,
        given: &'a Cell<usize>,
        cancels: Option<&'a CancelToken>,
    }

    impl Read for Counted<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = buffer.len().min(self.len - self.given.get());
            buffer[..count].fill(b'x');
            self.given.set(self.given.get() + count);
            if let Some(cancel) = self.cancels {
                cancel.cancel();
            }
            Ok(count)
        }
    }

    const STAMP: FileStamp = FileStamp { device: 1, inode: 2, size: 3, modified_ns: 4 };

    mod negative {
        use super::*;

        #[test]
        fn a_stamp_prints_no_path() {
            assert_eq!(format!("{STAMP:?}"), "FileStamp { device: 1, inode: 2, size: 3, modified_ns: 4 }");
        }

        #[test]
        fn another_device_or_inode_is_changed_whatever_it_is() {
            for now in [FileStamp { device: 9, ..STAMP }, FileStamp { inode: 9, ..STAMP }] {
                assert_eq!(STAMP.grown_in(&now, true), Err(ContentError::Changed));
                assert_eq!(STAMP.grown_in(&now, false), Err(ContentError::Changed));
            }
        }

        #[test]
        fn the_same_folder_is_not_a_file_even_when_it_changed() {
            let now = FileStamp { size: 1, modified_ns: 9, ..STAMP };
            assert_eq!(STAMP.grown_in(&now, false), Err(ContentError::NotAFile));
        }

        #[test]
        fn a_smaller_size_or_another_time_is_changed() {
            for now in [FileStamp { size: 2, ..STAMP }, FileStamp { modified_ns: 5, ..STAMP }] {
                assert_eq!(STAMP.grown_in(&now, true), Err(ContentError::Changed));
            }
        }

        #[test]
        fn a_cancelled_read_stops_between_two_blocks() {
            let (given, cancel) = (Cell::new(0), CancelToken::new());
            let file = Counted { len: 4 * BLOCK, given: &given, cancels: Some(&cancel) };

            assert_eq!(whole_in_blocks(file, 4 << 20, 8 << 20, &cancel), Err(ContentError::Failed));

            assert_eq!(given.get(), BLOCK);
        }

        #[test]
        fn a_read_cancelled_before_it_begins_reads_nothing() {
            let (given, cancel) = (Cell::new(0), CancelToken::new());
            cancel.cancel();
            let file = Counted { len: 4, given: &given, cancels: None };

            assert_eq!(whole_in_blocks(file, 4, 9, &cancel), Err(ContentError::Failed));

            assert_eq!(given.get(), 0);
        }

        #[test]
        fn a_file_above_the_limit_is_too_large_and_not_read() {
            let given = Cell::new(0);
            let file = Counted { len: 5, given: &given, cancels: None };

            assert_eq!(whole_in_blocks(file, 5, 4, &CancelToken::new()), Err(ContentError::TooLarge));

            assert_eq!(given.get(), 0);
        }

        #[test]
        fn a_file_that_grows_above_the_limit_while_it_is_read_is_too_large() {
            for limit in [4, 1 << 20, (1 << 20) + 1] {
                let read = whole_in_blocks(io::repeat(b'x'), 0, limit, &CancelToken::new());
                assert_eq!(read, Err(ContentError::TooLarge), "{limit}");
            }
        }

        #[test]
        fn a_path_that_is_not_plain_names_is_outside() {
            for inside in ["", "/", "/a", "..", "a/..", "a/../b", ".", "./a", "a/.", "a/./b", "a//b", "a/", "//a"] {
                assert_eq!(parts_below(Path::new(inside)), Err(ContentError::Outside), "{inside:?}");
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_same_file_has_not_grown() {
            assert_eq!(STAMP.grown_in(&STAMP, true), Ok(false));
        }

        #[test]
        fn a_file_written_to_is_the_same_file() {
            assert!(STAMP.is_same_file(&FileStamp { size: 1, modified_ns: 9, ..STAMP }));
            assert!(!STAMP.is_same_file(&FileStamp { inode: 9, ..STAMP }));
            assert!(!STAMP.is_same_file(&FileStamp { device: 9, ..STAMP }));
        }

        #[test]
        fn a_longer_file_has_grown() {
            assert_eq!(STAMP.grown_in(&FileStamp { size: 9, modified_ns: 9, ..STAMP }, true), Ok(true));
        }

        #[test]
        fn a_file_of_any_number_of_blocks_is_read_whole() {
            for len in [0, 1, BLOCK - 1, BLOCK, BLOCK + 1, 3 * BLOCK] {
                let given = Cell::new(0);
                let file = Counted { len, given: &given, cancels: None };

                let read = whole_in_blocks(file, 0, 3 << 20, &CancelToken::new());

                assert_eq!(read.map(|bytes| bytes.len()), Ok(len));
            }
        }

        #[test]
        fn plain_names_are_given_from_the_top() {
            assert_eq!(parts_below(Path::new("a/..b/c.png")), Ok(["a", "..b", "c.png"].map(OsStr::new).to_vec()));
        }
    }
}
