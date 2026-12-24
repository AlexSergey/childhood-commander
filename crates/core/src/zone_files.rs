//! The files of a zone that is not on the disk: the one port such a zone is read and written through.

use std::ffi::{OsStr, OsString};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::cancel::CancelToken;
use crate::content::{ContentError, Head, read_blocks};
use crate::entry::EntryKind;
use crate::run_policies::Why;
use crate::size::{ByteSize, Timestamp};
use crate::source::SourceError;
use crate::text::{Text, TextArg};
use crate::texts::{
    REPORT_FAILED_BESIDE_SIDECAR, REPORT_FAILED_CANCELLED, REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS,
    REPORT_FAILED_FAILED, REPORT_FAILED_GONE, REPORT_FAILED_NO_SPACE, REPORT_FAILED_PERMISSION_DENIED,
    REPORT_FAILED_SILENT, REPORT_FAILED_TOO_LARGE, REPORT_FAILED_UNSUPPORTED, REPORT_KEPT_NEW_ITEMS, REPORT_LEFT_ASIDE,
    REPORT_LEFT_EMPTY, REPORT_SKIPPED_CHANGED, REPORT_SKIPPED_SIDECAR, REPORT_UNKNOWN, core_text,
};
use crate::volume::DestinationLimits;

/// So many of a file's first bytes prove it; a phone's reader asks for no more first.
pub const FIRST_BYTES: u64 = 64 * 1024;

/// How much of a file `zone_whole` asks for before it looks at its token again.
const BLOCK: u64 = 64 * 1024;

/// The kind of a failed write whose entry the zone put into another place than it was sent to, or under a number that is
/// known already. It may be there still.
pub const PUT_ELSEWHERE: &str = "put-elsewhere";
/// The kind of a failed write that the zone then shows otherwise than it was sent. It may be there still.
pub const NOT_AS_SENT: &str = "not-as-sent";

/// What makes an item itself, opaque: equal only for the same item within one connection of its zone.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ItemId(String);

impl ItemId {
    /// Wraps the zone's own name of an item.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The name as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An item of a zone, as the zone told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneItem {
    /// Its path in the zone.
    pub path: PathBuf,
    /// What it is.
    pub kind: EntryKind,
    /// Its size.
    pub size: ByteSize,
    /// Its last change, when the zone knows it.
    pub modified: Option<Timestamp>,
    /// What makes it itself.
    pub id: ItemId,
    /// Asked before it is replaced.
    pub protected: Option<Why>,
    /// The listed names of the other entries of its folder whose names are one with its own by the zone's rule, written
    /// otherwise: perhaps one file with several entries. Empty on the disk.
    pub one_file_with: Vec<OsString>,
    /// The listed names of the other items of its folder with exactly its name on the zone. Empty on the disk.
    pub twins: Vec<OsString>,
    /// Whether it is listed under the name it has on the zone. `true` on the disk.
    pub own_name: bool,
}

/// How a finished file takes its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placing {
    /// An atomic swap (the disk).
    Swap,
    /// A rename onto a free name (a phone that renames, a server).
    Rename,
    /// Only by writing under the real name.
    Direct,
}

/// What a zone is to the operations and what it takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneFacts {
    /// Two zones with one value share one connection: bytes are never streamed between them. `None` for the disk.
    pub device: Option<String>,
    /// Whether the zone refuses writes.
    pub read_only: bool,
    /// The space still free, when known.
    pub free: Option<ByteSize>,
    /// The names and sizes the zone accepts.
    pub limits: DestinationLimits,
    /// How a finished file takes its name.
    pub placing: Placing,
    /// Moves an item between its folders by itself.
    pub moves: bool,
    /// Copies an item within the device (`copy_within`).
    pub copies_within: bool,
    /// Whether a written file keeps its date; `None` until a write was read back.
    pub keeps_dates: Option<bool>,
}

/// A file to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewFile {
    /// Exactly how many bytes it has.
    pub size: ByteSize,
    /// The date it is to have.
    pub modified: Option<Timestamp>,
}

/// What a failed write left behind; the deletion point removes it, never the adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leftover {
    /// Nothing.
    Nothing,
    /// This item; boxed, so the `Result` of a write stays small.
    Item(Box<ZoneItem>),
    /// Perhaps something, and nobody knows where: the zone went away before it could be asked, or what was written was
    /// moved away meanwhile.
    Unknown,
}

/// A write that failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the write failed: {error}")]
pub struct WriteFailure {
    /// Why.
    pub error: ZoneError,
    /// What it left behind.
    pub left: Leftover,
}

/// Why a zone did not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ZoneError {
    /// The token was cancelled.
    #[error("cancelled")]
    Cancelled,
    /// The zone went away.
    #[error("the zone is gone")]
    Gone,
    /// The zone stopped answering and nothing was changed by the question; an act is `Unconfirmed` instead.
    #[error("the zone stopped answering")]
    Silent,
    /// An act was sent and nobody knows whether it was done, in whole or in part. Never taken for "not done", never
    /// sent again by itself.
    #[error("the zone did not say whether it was done")]
    Unconfirmed,
    /// Another program holds the zone.
    #[error("the zone is in use")]
    Busy,
    /// The zone does not give access to its files.
    #[error("the zone is locked")]
    Locked,
    /// The item is not there.
    #[error("the item is not there")]
    NotFound,
    /// The item is no longer the one that was looked at.
    #[error("the item changed")]
    Changed,
    /// The name is taken.
    #[error("the name is taken")]
    Exists,
    /// The folder is not empty.
    #[error("the folder is not empty")]
    NotEmpty,
    /// There is no space left.
    #[error("no space is left")]
    NoSpace,
    /// The file is larger than the zone takes.
    #[error("the file is too large for the zone")]
    TooLarge,
    /// The zone refused it.
    #[error("permission denied")]
    PermissionDenied,
    /// The zone has no way to do it.
    #[error("the zone cannot do that")]
    Unsupported,
    /// An act was answered as done, and the zone shows otherwise.
    #[error("the zone said it was done and shows otherwise")]
    OnlySaid,
    /// An act failed, and an empty file of ours stays under the name `name`.
    #[error("an empty file was left")]
    LeftEmpty {
        /// The name.
        name: String,
    },
    /// A replacement stopped with the old item at `path`. `placed`: the new one has the name.
    #[error("the old item was left aside")]
    LeftAside {
        /// Where the old item was seen last.
        path: PathBuf,
        /// The new one has the name.
        placed: bool,
        /// The name of an empty file of ours that stays too.
        empty: Option<String>,
    },
    /// Nothing was made: the name is `._x` and `of` (`x`) is there, whose marks it would turn into.
    #[error("the name is that of the marks of another item")]
    SidecarOf {
        /// The name of the item whose marks it would be.
        of: String,
    },
    /// Nothing was removed or replaced: the file `sidecar` (`._x`) of the user's lies beside the item `x`, and macOS
    /// would remove it with `x`.
    #[error("a file of the user's would go with the item")]
    BesideSidecar {
        /// Its name.
        sidecar: String,
    },
    /// Any other failure, by the kind the system or the protocol gives it.
    #[error("failed: {kind}")]
    Failed {
        /// The kind.
        kind: String,
    },
}

impl ZoneError {
    /// What a report says of the item `name` on the zone named `zone`.
    pub fn text(&self, name: &str, zone: &str) -> Text {
        let named = |key| core_text(key).with("name", TextArg::Text(name.to_owned()));
        let zoned = |key| named(key).with("zone", TextArg::Text(zone.to_owned()));
        match self {
            Self::Cancelled => named(REPORT_FAILED_CANCELLED),
            Self::Gone | Self::Locked | Self::Busy => named(REPORT_FAILED_GONE),
            Self::Silent => zoned(REPORT_FAILED_SILENT),
            Self::Unconfirmed => zoned(REPORT_UNKNOWN),
            Self::NotFound | Self::Changed => named(REPORT_SKIPPED_CHANGED),
            Self::OnlySaid => named(REPORT_FAILED_CHANGED),
            Self::Exists => named(REPORT_FAILED_EXISTS),
            Self::LeftEmpty { name } => core_text(REPORT_LEFT_EMPTY).with("name", TextArg::Text(name.clone())),
            Self::LeftAside { path, .. } => {
                named(REPORT_LEFT_ASIDE).with("old", TextArg::Path(path.to_string_lossy().into_owned()))
            }
            Self::NotEmpty => named(REPORT_KEPT_NEW_ITEMS),
            Self::NoSpace => named(REPORT_FAILED_NO_SPACE),
            Self::PermissionDenied => named(REPORT_FAILED_PERMISSION_DENIED),
            Self::TooLarge => zoned(REPORT_FAILED_TOO_LARGE),
            Self::Unsupported => zoned(REPORT_FAILED_UNSUPPORTED),
            Self::SidecarOf { of } => named(REPORT_SKIPPED_SIDECAR).with("of", TextArg::Text(of.clone())),
            Self::BesideSidecar { sidecar } => {
                named(REPORT_FAILED_BESIDE_SIDECAR).with("sidecar", TextArg::Text(sidecar.clone()))
            }
            Self::Failed { kind } => named(REPORT_FAILED_FAILED).with("kind", TextArg::Text(kind.clone())),
        }
    }

    /// The error as a listing says it.
    pub fn source(&self) -> SourceError {
        match self {
            Self::Cancelled => SourceError::Cancelled,
            Self::Gone => SourceError::Gone,
            Self::Silent => SourceError::Silent,
            Self::Busy => SourceError::Busy,
            Self::Locked => SourceError::Locked,
            Self::NotFound | Self::Changed => SourceError::NotFound,
            Self::PermissionDenied => SourceError::PermissionDenied,
            Self::Unconfirmed
            | Self::Exists
            | Self::NotEmpty
            | Self::NoSpace
            | Self::TooLarge
            | Self::Unsupported
            | Self::OnlySaid
            | Self::LeftEmpty { .. }
            | Self::LeftAside { .. }
            | Self::SidecarOf { .. }
            | Self::BesideSidecar { .. }
            | Self::Failed { .. } => SourceError::Failed,
        }
    }

    /// The error as a reader returns it. Never of the kind `Interrupted`, which a reader's caller tries again.
    pub fn into_io(self) -> io::Error {
        io::Error::other(self)
    }

    /// The `ZoneError` inside `error`, else `Failed` with the error's kind.
    pub fn of(error: &io::Error) -> Self {
        let held = error.get_ref().and_then(|inner| inner.downcast_ref::<Self>());
        held.cloned().unwrap_or_else(|| Self::Failed { kind: error.kind().to_string() })
    }
}

/// The files of one zone that is not on the disk. Every act takes the `ZoneItem` the plan saw; an adapter refuses with
/// `Changed` one whose `id` is of an earlier connection or whose name, folder, kind or size is no longer the same.
pub trait ZoneFiles: Send + Sync {
    /// What the zone takes.
    fn facts(&self) -> Result<ZoneFacts, ZoneError>;

    /// `ZoneFacts::keeps_dates` as the zone knows it now, nothing else asked of it: never its free space. Of the facts
    /// where nothing cheaper is there.
    fn keeps_dates(&self) -> Result<Option<bool>, ZoneError> {
        self.facts().map(|facts| facts.keeps_dates)
    }

    /// The item at `path`, asked of the zone now, by the zone's own rule of equal names.
    fn look(&self, path: &Path, cancel: &CancelToken) -> Result<Option<ZoneItem>, ZoneError>;

    /// The items of `folder`.
    fn children(&self, folder: &ZoneItem, cancel: &CancelToken) -> Result<Vec<ZoneItem>, ZoneError>;

    /// The bytes of `item` from its start; a failure inside `read` is an `io::Error` holding the `ZoneError`. A phone
    /// is asked for a byte of an empty file before this answers.
    fn open<'a>(&'a self, item: &ZoneItem, cancel: &'a CancelToken) -> Result<Box<dyn Read + Send + 'a>, ZoneError>;

    /// Writes exactly `new.size` bytes as a new file; `Exists` when the name is taken, nothing sent.
    fn write_new(
        &self,
        path: &Path,
        new: &NewFile,
        bytes: &mut dyn Read,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure>;

    /// Makes the folder `path`; `Exists` when the name is taken.
    fn make_folder(&self, path: &Path) -> Result<ZoneItem, ZoneError>;

    /// Onto a free name of the same folder; never replaces.
    fn rename(&self, item: &ZoneItem, name: &OsStr) -> Result<ZoneItem, ZoneError>;

    /// Into `folder` of the same device under its own name; never replaces.
    fn move_to(&self, item: &ZoneItem, folder: &ZoneItem) -> Result<ZoneItem, ZoneError>;

    /// A file, or a folder found empty right before.
    fn remove(&self, item: &ZoneItem) -> Result<(), ZoneError>;

    /// Whether two items of this zone are at one place: by their ids, unless the zone knows better. Asks nothing.
    fn same_place(&self, a: &ZoneItem, b: &ZoneItem) -> bool {
        a.id == b.id
    }

    /// The same for every path that is one with `path` by the zone's rule of names, whatever is listed there, and for no
    /// other: each name on its own, joined by `/`. Asks nothing. Two wrongly held for one cost a refusal; two that are
    /// missed may cost a file.
    fn path_key(&self, path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }

    /// `new` and `old` take each other's names at once.
    fn swap(&self, new: &ZoneItem, old: &ZoneItem) -> Result<(), ZoneError> {
        let _ = (new, old);
        Err(ZoneError::Unsupported)
    }

    /// `item` of another zone of the same `device` (or of this one), copied to the free `path`.
    fn copy_within(
        &self,
        item: &ZoneItem,
        path: &Path,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        let _ = (item, path, cancel, written);
        Err(WriteFailure { error: ZoneError::Unsupported, left: Leftover::Nothing })
    }

    /// Gives `item` the permissions `mode`.
    fn set_permissions(&self, item: &ZoneItem, mode: u32) -> Result<(), ZoneError> {
        let _ = (item, mode);
        Err(ZoneError::Unsupported)
    }
}

/// At most `limit` bytes of the file `path`, as `ContentSource::read_head` answers. The reader's end says whether it is
/// `whole`, never the size the zone told.
pub fn zone_head(files: &dyn ZoneFiles, path: &Path, limit: u64, cancel: &CancelToken) -> Result<Head, ContentError> {
    let item = file_at(files, path, cancel)?;
    let reader = files.open(&item, cancel).map_err(|error| content_error(&error))?;
    let mut bytes = Vec::new();
    // One byte more than asked tells whether the file goes on.
    let read = reader.take(limit.saturating_add(1)).read_to_end(&mut bytes);
    read.map_err(|error| content_error(&ZoneError::of(&error)))?;
    let wanted = usize::try_from(limit).unwrap_or(usize::MAX);
    let whole = bytes.len() <= wanted;
    bytes.truncate(wanted);
    Ok(Head { bytes, whole })
}

/// The file `path` of a zone, whole: read 64 KiB at a time, `cancel` looked at between two; `TooLarge` above `limit`,
/// by the size the zone tells before a byte is asked for, and by the bytes that came.
pub fn zone_whole(
    files: &dyn ZoneFiles,
    path: &Path,
    limit: u64,
    cancel: &CancelToken,
) -> Result<Vec<u8>, ContentError> {
    let item = file_at(files, path, cancel)?;
    if item.size.get() > limit {
        return Err(ContentError::TooLarge);
    }
    let reader = files.open(&item, cancel).map_err(|error| content_error(&error))?;
    read_blocks(reader, Vec::new(), BLOCK, limit, cancel, |error| content_error(&ZoneError::of(error)))
}

/// What is at `path`, asked of the zone now.
pub fn zone_item(files: &dyn ZoneFiles, path: &Path, cancel: &CancelToken) -> Result<ZoneItem, ContentError> {
    files.look(path, cancel).map_err(|error| content_error(&error))?.ok_or(ContentError::NotFound)
}

/// The file at `path`, asked of the zone now; `NotAFile` for anything else.
fn file_at(files: &dyn ZoneFiles, path: &Path, cancel: &CancelToken) -> Result<ZoneItem, ContentError> {
    let item = zone_item(files, path, cancel)?;
    if item.kind == EntryKind::File { Ok(item) } else { Err(ContentError::NotAFile) }
}

fn content_error(error: &ZoneError) -> ContentError {
    match error {
        ZoneError::NotFound => ContentError::NotFound,
        ZoneError::PermissionDenied => ContentError::PermissionDenied,
        _ => ContentError::Failed,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::dictionary::Dictionary;
    use crate::locale::Locale;
    use crate::texts::core_dictionary;

    /// `super::BLOCK` as a length.
    const BLOCK: usize = 64 * 1024;

    fn failed(kind: &str) -> ZoneError {
        ZoneError::Failed { kind: kind.to_owned() }
    }

    /// Every error with the key of its text, and whether the text names the zone. A `match` without a wildcard: a new
    /// error does not compile until it has its words here.
    fn expected(error: &ZoneError) -> (&'static str, bool) {
        match error {
            ZoneError::Cancelled => ("core.report.failed.cancelled", false),
            ZoneError::Gone | ZoneError::Locked | ZoneError::Busy => ("core.report.failed.gone", false),
            ZoneError::Silent => ("core.report.failed.silent", true),
            ZoneError::Unconfirmed => ("core.report.unknown", true),
            ZoneError::NotFound | ZoneError::Changed => ("core.report.skipped.changed", false),
            ZoneError::OnlySaid => ("core.report.failed.changed", false),
            ZoneError::LeftEmpty { .. } => ("core.report.left-empty", false),
            ZoneError::LeftAside { .. } => ("core.report.left-aside", false),
            ZoneError::Exists => ("core.report.failed.exists", false),
            ZoneError::NotEmpty => ("core.report.kept.new-items", false),
            ZoneError::NoSpace => ("core.report.failed.no-space", false),
            ZoneError::PermissionDenied => ("core.report.failed.permission-denied", false),
            ZoneError::TooLarge => ("core.report.failed.too-large", true),
            ZoneError::Unsupported => ("core.report.failed.unsupported", true),
            ZoneError::SidecarOf { .. } => ("core.report.skipped.sidecar", false),
            ZoneError::BesideSidecar { .. } => ("core.report.failed.beside-sidecar", false),
            ZoneError::Failed { .. } => ("core.report.failed.failed", false),
        }
    }

    fn every_error() -> Vec<ZoneError> {
        vec![
            ZoneError::Cancelled,
            ZoneError::Gone,
            ZoneError::Silent,
            ZoneError::Unconfirmed,
            ZoneError::Busy,
            ZoneError::Locked,
            ZoneError::NotFound,
            ZoneError::Changed,
            ZoneError::Exists,
            ZoneError::NotEmpty,
            ZoneError::NoSpace,
            ZoneError::TooLarge,
            ZoneError::PermissionDenied,
            ZoneError::Unsupported,
            ZoneError::OnlySaid,
            ZoneError::LeftEmpty { name: "a.jpg".to_owned() },
            ZoneError::LeftAside { path: "/.a.jpg.ccold-0-1".into(), placed: false, empty: None },
            ZoneError::SidecarOf { of: "a.jpg".to_owned() },
            ZoneError::BesideSidecar { sidecar: "._a.jpg".to_owned() },
            failed("not-as-sent"),
        ]
    }

    /// A zone of the one file `/a`, that tells `told` for its size and gives `bytes`; it cancels `stops` once it gave
    /// so many.
    struct OneFile {
        told: u64,
        bytes: Vec<u8>,
        stops: Option<(usize, CancelToken)>,
        opened: AtomicUsize,
        given: AtomicUsize,
    }

    impl OneFile {
        fn new(told: u64, bytes: Vec<u8>) -> Self {
            Self { told, bytes, stops: None, opened: AtomicUsize::new(0), given: AtomicUsize::new(0) }
        }

        fn given(&self) -> usize {
            self.given.load(Ordering::SeqCst)
        }

        fn whole(&self, limit: u64, cancel: &CancelToken) -> Result<Vec<u8>, ContentError> {
            zone_whole(self, Path::new("/a"), limit, cancel)
        }
    }

    /// Gives a few bytes a call, as a phone's reader may.
    struct Given<'a>(&'a OneFile);

    impl Read for Given<'_> {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            let at = self.0.given();
            let few = into.len().min(1000);
            let read = self.0.bytes[at..].as_ref().read(&mut into[..few])?;
            self.0.given.fetch_add(read, Ordering::SeqCst);
            if let Some((after, cancel)) = &self.0.stops
                && at + read >= *after
            {
                cancel.cancel();
            }
            Ok(read)
        }
    }

    /// What no read of a file asks.
    fn not_asked<T>() -> T {
        unreachable!("a read of a file asks for the file alone")
    }

    impl ZoneFiles for OneFile {
        fn look(&self, path: &Path, _: &CancelToken) -> Result<Option<ZoneItem>, ZoneError> {
            Ok(Some(ZoneItem {
                path: path.to_path_buf(),
                kind: EntryKind::File,
                size: ByteSize::new(self.told),
                modified: None,
                id: ItemId::new("a"),
                protected: None,
                one_file_with: Vec::new(),
                twins: Vec::new(),
                own_name: true,
            }))
        }

        fn open<'a>(&'a self, _: &ZoneItem, _: &'a CancelToken) -> Result<Box<dyn Read + Send + 'a>, ZoneError> {
            self.opened.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(Given(self)))
        }

        fn facts(&self) -> Result<ZoneFacts, ZoneError> {
            not_asked()
        }

        fn children(&self, _: &ZoneItem, _: &CancelToken) -> Result<Vec<ZoneItem>, ZoneError> {
            not_asked()
        }

        fn write_new(
            &self,
            _: &Path,
            _: &NewFile,
            _: &mut dyn Read,
            _: &CancelToken,
            _: &mut dyn FnMut(u64),
        ) -> Result<ZoneItem, WriteFailure> {
            not_asked()
        }

        fn make_folder(&self, _: &Path) -> Result<ZoneItem, ZoneError> {
            not_asked()
        }

        fn rename(&self, _: &ZoneItem, _: &OsStr) -> Result<ZoneItem, ZoneError> {
            not_asked()
        }

        fn move_to(&self, _: &ZoneItem, _: &ZoneItem) -> Result<ZoneItem, ZoneError> {
            not_asked()
        }

        fn remove(&self, _: &ZoneItem) -> Result<(), ZoneError> {
            not_asked()
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_file_above_the_limit_is_not_opened() {
            let zone = OneFile::new(11, vec![b'x'; 11]);

            assert_eq!(zone.whole(10, &CancelToken::new()), Err(ContentError::TooLarge));

            assert_eq!(zone.opened.load(Ordering::SeqCst), 0);
        }

        #[test]
        fn a_file_longer_than_the_zone_told_is_too_large() {
            let zone = OneFile::new(1, vec![b'x'; 1_000_000]);

            assert_eq!(zone.whole(10, &CancelToken::new()), Err(ContentError::TooLarge));

            assert!(zone.given() <= BLOCK, "{} bytes were taken", zone.given());
        }

        #[test]
        fn a_cancelled_read_stops_between_two_blocks() {
            let cancel = CancelToken::new();
            let bytes = vec![b'x'; 4 * BLOCK];
            let zone = OneFile { stops: Some((BLOCK + 1, cancel.clone())), ..OneFile::new(4 * BLOCK as u64, bytes) };

            assert_eq!(zone.whole(u64::MAX, &cancel), Err(ContentError::Failed));

            assert_eq!(zone.given(), 2 * BLOCK);
        }

        #[test]
        fn a_zone_error_in_a_reader_is_never_interrupted() {
            for error in every_error() {
                assert_ne!(error.into_io().kind(), io::ErrorKind::Interrupted);
            }
        }

        #[test]
        fn an_io_error_without_a_zone_error_is_failed_with_its_kind() {
            let plain = io::Error::from(io::ErrorKind::UnexpectedEof);
            assert_eq!(ZoneError::of(&plain), failed("unexpected end of file"));
            let other = io::Error::other("something else");
            assert_eq!(ZoneError::of(&other), failed("other error"));
        }

        #[test]
        fn an_act_nobody_knows_the_end_of_is_never_called_silent() {
            let unknown = ZoneError::Unconfirmed.text("a.jpg", "My phone");
            assert_ne!(unknown.key(), ZoneError::Silent.text("a.jpg", "My phone").key());
            assert_eq!(
                core_dictionary(&Locale::english()).unwrap().unwrap().words(&unknown),
                "My phone did not say whether “a.jpg” was done. Look at it again."
            );
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_file_of_a_zone_is_read_whole() {
            for size in [0, 1, BLOCK - 1, BLOCK, BLOCK + 1, 3 * BLOCK] {
                let bytes: Vec<u8> = (0..size).map(|at| u8::try_from(at % 251).unwrap()).collect();
                let zone = OneFile::new(size as u64, bytes.clone());

                assert!(zone.whole(size as u64, &CancelToken::new()) == Ok(bytes), "{size} bytes");
            }
        }

        #[test]
        fn a_zone_error_comes_back_from_an_io_error() {
            for error in every_error() {
                assert_eq!(ZoneError::of(&error.clone().into_io()), error);
            }
        }

        #[test]
        fn every_zone_error_has_a_listings_word() {
            for error in every_error() {
                let expected = match &error {
                    ZoneError::Cancelled => SourceError::Cancelled,
                    ZoneError::Gone => SourceError::Gone,
                    ZoneError::Silent => SourceError::Silent,
                    ZoneError::Busy => SourceError::Busy,
                    ZoneError::Locked => SourceError::Locked,
                    ZoneError::NotFound | ZoneError::Changed => SourceError::NotFound,
                    ZoneError::PermissionDenied => SourceError::PermissionDenied,
                    ZoneError::Unconfirmed
                    | ZoneError::Exists
                    | ZoneError::NotEmpty
                    | ZoneError::NoSpace
                    | ZoneError::TooLarge
                    | ZoneError::Unsupported
                    | ZoneError::OnlySaid
                    | ZoneError::LeftEmpty { .. }
                    | ZoneError::LeftAside { .. }
                    | ZoneError::SidecarOf { .. }
                    | ZoneError::BesideSidecar { .. }
                    | ZoneError::Failed { .. } => SourceError::Failed,
                };
                assert_eq!(error.source(), expected, "{error:?}");
            }
        }

        #[test]
        fn every_zone_error_has_its_text() {
            let english = core_dictionary(&Locale::english()).unwrap().unwrap();
            for error in every_error() {
                let (key, names_zone) = expected(&error);
                let text = error.text("a.jpg", "My phone");
                assert_eq!(text.key().as_str(), key, "{error:?}");
                assert_eq!(text.args().get("name"), Some(&TextArg::Text("a.jpg".to_owned())), "{error:?}");
                assert_eq!(text.args().contains_key("zone"), names_zone, "{error:?}");
                for placeholder in Dictionary::placeholders(english.get(key).unwrap()) {
                    assert!(text.args().contains_key(placeholder.as_str()), "{key} lacks {placeholder}");
                }
            }
            assert_eq!(
                failed("not-as-sent").text("a.jpg", "My phone").args().get("kind"),
                Some(&TextArg::Text("not-as-sent".to_owned()))
            );
        }
    }
}
