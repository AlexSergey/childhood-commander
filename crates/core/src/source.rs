//! The port every place of files is read through.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::cancel::CancelToken;
use crate::entry::Entry;
use crate::text::TextKey;
use crate::texts;

/// Something a source can do; operations and dialogs follow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    /// Renames an item in place.
    Rename,
    /// Leaves no half-written file behind a failed write.
    PartialWrites,
    /// Keeps the dates of an item it copies.
    KeepsDates,
    /// Moves an item to the Trash.
    Trash,
}

/// The set of what a source can do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capabilities(BTreeSet<Capability>);

impl Capabilities {
    /// A set holding exactly `held`.
    pub fn new(held: &[Capability]) -> Self {
        Self(held.iter().copied().collect())
    }

    /// A source that can do nothing extra.
    pub fn none() -> Self {
        Self::default()
    }

    /// A source that can do everything.
    pub fn all() -> Self {
        Self::new(&[Capability::Rename, Capability::PartialWrites, Capability::KeepsDates, Capability::Trash])
    }

    /// Whether the source can do `capability`.
    pub fn has(&self, capability: Capability) -> bool {
        self.0.contains(&capability)
    }
}

/// Receives a listing in pages; a slow source sends many small ones.
pub trait ListingSink {
    /// Takes the next page of entries.
    fn page(&mut self, entries: Vec<Entry>);

    /// The source has read one more entry, whether it lists it or not; its page comes when it is full. For who waits no
    /// longer than a limit; a source need not tell.
    fn entry_read(&mut self) {}
}

impl ListingSink for Vec<Entry> {
    fn page(&mut self, entries: Vec<Entry>) {
        self.extend(entries);
    }
}

/// A place shown as a folder: the local disk, a volume, later an archive, a phone, a server.
pub trait FolderSource: Send + Sync {
    /// What this source can do.
    fn capabilities(&self) -> Capabilities;

    /// Lists `folder` into `sink`, checking `cancel` between pages; links are listed as links, never followed.
    fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError>;

    /// Whether `path` is a folder now, looked at by itself, never followed: `Ok(true)` a folder, `Ok(false)` something
    /// else (a file, a link wherever it points), `Err(SourceError::NotFound)` nothing at all there (ruling C18). By
    /// default `Err(SourceError::Failed)`: the source cannot tell, and nothing is looked at.
    fn is_folder(&self, path: &Path) -> Result<bool, SourceError> {
        let _ = path;
        Err(SourceError::Failed)
    }

    /// `path` as the disk itself names it, for one the user typed: each name as it is written there (a disk that
    /// ignores case finds the others too), every link on the way resolved. Of something that is no folder, its folder's
    /// real path and its own name there. By default the path itself.
    fn real_path(&self, path: &Path) -> Result<PathBuf, SourceError> {
        Ok(path.to_path_buf())
    }
}

/// Why a source could not list; `code()` is kebab-case, `text()` is `core.source.<code>`.
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum SourceError {
    /// The folder does not exist.
    #[error("the folder does not exist")]
    NotFound,
    /// The path is not a folder.
    #[error("the path is not a folder")]
    NotAFolder,
    /// The user may not read the folder.
    #[error("permission denied")]
    PermissionDenied,
    /// The source disappeared (an unplugged disk, a lost connection).
    #[error("the source is gone")]
    Gone,
    /// The listing was cancelled.
    #[error("the listing was cancelled")]
    Cancelled,
    /// Any other failure.
    #[error("the listing failed")]
    Failed,
    /// The phone shows no storage: the access to its files is not allowed, or it is not set to File transfer.
    #[error("the phone gives no access to its files")]
    Locked,
    /// The phone only charges: it shows the debugging interface alone. Not seen on the first phone.
    #[error("the phone is only charging")]
    Charging,
    /// Another program holds the phone.
    #[error("another program holds the phone")]
    Busy,
    /// It stopped answering.
    #[error("the phone stopped answering")]
    Silent,
    /// The zone answers now: its storages are listed as zones of their own.
    #[error("the zone answers now and is listed as others")]
    Answered,
    /// The volume did not answer within the limit.
    #[error("the volume did not answer")]
    NotAnswering,
    /// The disk is being ejected or unmounted.
    #[error("the disk is being ejected")]
    Leaving,
    /// The volume is not mounted.
    #[error("the volume is not mounted")]
    NotMounted,
}

impl SourceError {
    /// The kebab-case code of the error.
    pub fn code(self) -> &'static str {
        match self {
            Self::NotFound => "not-found",
            Self::NotAFolder => "not-a-folder",
            Self::PermissionDenied => "permission-denied",
            Self::Gone => "gone",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::Locked => "locked",
            Self::Charging => "charging",
            Self::Busy => "busy",
            Self::Silent => "silent",
            Self::Answered => "answered",
            Self::NotAnswering => "not-answering",
            Self::Leaving => "leaving",
            Self::NotMounted => "not-mounted",
        }
    }

    /// Whether it is about the whole source, not the folder that was asked: every other folder would answer it too, and
    /// each question may be a new try to open the phone, or wait for the volume's limit again.
    pub fn is_of_the_source(self) -> bool {
        match self {
            Self::Gone
            | Self::Locked
            | Self::Charging
            | Self::Busy
            | Self::Silent
            | Self::Answered
            | Self::NotAnswering
            | Self::Leaving
            | Self::NotMounted => true,
            Self::NotFound | Self::NotAFolder | Self::PermissionDenied | Self::Cancelled | Self::Failed => false,
        }
    }

    /// The text key the UI translates: `core.source.<code>`.
    pub fn text(self) -> TextKey {
        TextKey::core(match self {
            Self::NotFound => texts::SOURCE_NOT_FOUND.as_str(),
            Self::NotAFolder => texts::SOURCE_NOT_A_FOLDER.as_str(),
            Self::PermissionDenied => texts::SOURCE_PERMISSION_DENIED.as_str(),
            Self::Gone => texts::SOURCE_GONE.as_str(),
            Self::Cancelled => texts::SOURCE_CANCELLED.as_str(),
            Self::Failed => texts::SOURCE_FAILED.as_str(),
            Self::Locked => texts::SOURCE_LOCKED.as_str(),
            Self::Charging => texts::SOURCE_CHARGING.as_str(),
            Self::Busy => texts::SOURCE_BUSY.as_str(),
            Self::Silent => texts::SOURCE_SILENT.as_str(),
            Self::Answered => texts::SOURCE_ANSWERED.as_str(),
            Self::NotAnswering => texts::SOURCE_NOT_ANSWERING.as_str(),
            Self::Leaving => texts::SOURCE_LEAVING.as_str(),
            Self::NotMounted => texts::SOURCE_NOT_MOUNTED.as_str(),
        })
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn no_capabilities_has_none() {
            let none = Capabilities::none();
            for capability in [Capability::Rename, Capability::PartialWrites, Capability::KeepsDates, Capability::Trash]
            {
                assert!(!none.has(capability));
            }
        }

        #[test]
        fn a_volume_that_does_not_answer_ends_a_walk_of_it() {
            assert!(SourceError::NotAnswering.is_of_the_source());
            assert!(SourceError::Leaving.is_of_the_source());
            assert!(SourceError::NotMounted.is_of_the_source());
            assert!(!SourceError::Failed.is_of_the_source());
        }
    }

    mod positive {
        use std::sync::Arc;

        use super::super::*;
        use crate::EntryKind;

        struct TwoPages;

        impl FolderSource for TwoPages {
            fn capabilities(&self) -> Capabilities {
                Capabilities::new(&[Capability::Trash])
            }

            fn list(&self, _: &Path, _: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
                sink.page(vec![Entry::new("b", EntryKind::File, 1)]);
                sink.page(vec![Entry::new("a", EntryKind::File, 2)]);
                Ok(())
            }
        }

        #[test]
        fn a_vec_sink_keeps_pages_in_order() {
            let source: Arc<dyn FolderSource> = Arc::new(TwoPages);
            let mut sink: Vec<Entry> = Vec::new();
            source.list(Path::new("/"), &CancelToken::new(), &mut sink).unwrap();
            let names: Vec<&str> = sink.iter().map(|entry| entry.name.as_str()).collect();
            assert_eq!(names, ["b", "a"]);
            assert!(source.capabilities().has(Capability::Trash));
        }

        #[test]
        fn capabilities_answer_what_they_hold() {
            let held = Capabilities::new(&[Capability::Rename, Capability::Trash]);
            assert!(held.has(Capability::Rename));
            assert!(held.has(Capability::Trash));
            assert!(!held.has(Capability::KeepsDates));
            assert!(Capabilities::all().has(Capability::PartialWrites));
        }

        #[test]
        fn source_errors_have_their_text_keys() {
            assert_eq!(SourceError::NotFound.text().as_str(), "core.source.not-found");
            assert_eq!(SourceError::PermissionDenied.text().as_str(), "core.source.permission-denied");
            assert_eq!(SourceError::NotMounted.text().as_str(), "core.source.not-mounted");
            for error in [
                SourceError::NotFound,
                SourceError::NotAFolder,
                SourceError::PermissionDenied,
                SourceError::Gone,
                SourceError::Cancelled,
                SourceError::Failed,
                SourceError::Locked,
                SourceError::Charging,
                SourceError::Busy,
                SourceError::Silent,
                SourceError::Answered,
                SourceError::NotAnswering,
                SourceError::Leaving,
                SourceError::NotMounted,
            ] {
                assert_eq!(error.text().as_str(), format!("core.source.{}", error.code()));
            }
        }
    }
}
