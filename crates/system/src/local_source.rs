//! The local disk, read only.

use std::ffi::OsStr;
use std::fs::{self, FileType, Metadata};
use std::io;
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use commander_core::{
    CancelToken, Capabilities, Capability, Entry, EntryKind, FolderSource, ListingSink, SourceError, Timestamp,
};

use crate::local_volumes::is_mounted_at;
use crate::sidecars::Sidecars;

/// The pages of a disk on a cable.
const DISK_PAGES: Pages = Pages { size: 256, strict: false };

/// The BSD file flag macOS sets on a hidden file (`chflags hidden`).
const UF_HIDDEN: u32 = 0x8000;

/// The local disk, read only. Lists with `read_dir` and `symlink_metadata`: a link is `EntryKind::Link` with size 0,
/// never followed; entries go to the sink in pages of 256, the cancel checked after each entry read and each page. An
/// entry that cannot be read is left out. A folder at which another volume is mounted is marked `Entry::other_volume`.
/// A folder whose own read breaks off, or that went away meanwhile, is an error, never a part shown as the whole. On a volume with `._` files, a `._x` that holds the marks of its `x` beside it is
/// left out (`Sidecars`). Capabilities: rename, partial writes, keeps dates, Trash.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalFolderSource;

impl FolderSource for LocalFolderSource {
    fn capabilities(&self) -> Capabilities {
        DISK_PAGES.capabilities()
    }

    fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
        DISK_PAGES.list(folder, cancel, sink)
    }

    /// By `symlink_metadata`: a link is no folder, wherever it points; nothing there, or a file in the path, is
    /// `NotFound`, but right below a link it is `Failed`: what the link leads to may be on a volume that is not here.
    fn is_folder(&self, path: &Path) -> Result<bool, SourceError> {
        match fs::symlink_metadata(path) {
            Ok(metadata) => Ok(metadata.file_type().is_dir()),
            Err(error) if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => {
                let above = path.ancestors().skip(1).find_map(|above| fs::symlink_metadata(above).ok());
                let is_link = above.is_some_and(|above| above.file_type().is_symlink());
                Err(if is_link { SourceError::Failed } else { SourceError::NotFound })
            }
            Err(error) => Err(source_error(&error)),
        }
    }

    /// By `realpath`, which gives each name as the disk has it. A link to something that is no folder is that link, in
    /// the real path of its own folder.
    fn real_path(&self, path: &Path) -> Result<PathBuf, SourceError> {
        let real = |path: &Path| fs::canonicalize(path).map_err(|error| source_error(&error));
        let is_link = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink());
        if is_link
            && fs::metadata(path).is_ok_and(|metadata| !metadata.is_dir())
            && let (Some(folder), Some(name)) = (path.parent(), path.file_name())
        {
            return Ok(real(folder)?.join(name));
        }
        real(path)
    }
}

/// `LocalFolderSource` with the folder's entries in pages of `size`; `strict`: an entry that fails by anything but
/// "gone" or "not allowed" ends the listing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pages {
    pub(crate) size: usize,
    pub(crate) strict: bool,
}

impl FolderSource for Pages {
    fn capabilities(&self) -> Capabilities {
        Capabilities::new(&[Capability::Rename, Capability::PartialWrites, Capability::KeepsDates, Capability::Trash])
    }

    /// The listed folder itself is resolved (a link passed as the folder is followed); its entries are not.
    fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
        self.list_with(folder, Sidecars::of, cancel, sink)
    }
}

impl Pages {
    /// `list`, the files `._x` of the folder taken by what `sidecars` gives for it, once it is known to be a folder.
    pub(crate) fn list_with(
        self,
        folder: &Path,
        sidecars: impl FnOnce(&Path) -> Option<Sidecars>,
        cancel: &CancelToken,
        sink: &mut dyn ListingSink,
    ) -> Result<(), SourceError> {
        if cancel.is_cancelled() {
            return Err(SourceError::Cancelled);
        }
        let metadata = fs::metadata(folder).map_err(|error| source_error(&error))?;
        if !metadata.is_dir() {
            return Err(SourceError::NotAFolder);
        }
        let entries = fs::read_dir(folder).map_err(|error| source_error(&error))?;
        let device = metadata.dev();
        let entries =
            entries.map(|next| next.map(|entry| entry_of(folder, &entry.file_name(), entry.metadata(), device)));
        if self.send(entries, sidecars(folder), cancel, sink)? {
            // A folder that is removed loses its entries first: what came may be a part of one that is no more.
            let now = fs::metadata(folder).map_err(|error| source_error(&error))?;
            if (now.dev(), now.ino()) != (metadata.dev(), metadata.ino()) {
                return Err(SourceError::Failed);
            }
        }
        Ok(())
    }

    /// Hands `entries` on in pages: an outer error is of the folder's own read, an inner one of one entry. Whether
    /// one was left out as gone. A cancel is heard at once: a thread nobody waits for any more tells of no other
    /// entry, so it does not say again and again that its disk answers. The files `._x` that `sidecars` holds back come
    /// last.
    pub(crate) fn send(
        self,
        entries: impl Iterator<Item = io::Result<io::Result<Entry>>>,
        mut sidecars: Option<Sidecars>,
        cancel: &CancelToken,
        sink: &mut dyn ListingSink,
    ) -> Result<bool, SourceError> {
        let mut is_one_gone = false;
        let mut page = Vec::with_capacity(self.size);
        for next in entries {
            let entry = match next.map_err(|error| source_error(&error))? {
                Ok(entry) => Some(entry),
                // The disk answered: the entry is gone meanwhile, or the user may not look at it.
                Err(error) if is_answered(&error) => {
                    is_one_gone |= error.kind() == io::ErrorKind::NotFound;
                    None
                }
                Err(error) if self.strict => return Err(source_error(&error)),
                Err(_) => continue,
            };
            sink.entry_read();
            if cancel.is_cancelled() {
                return Err(SourceError::Cancelled);
            }
            let entry = match sidecars.as_mut() {
                Some(sidecars) => entry.and_then(|entry| sidecars.pass(entry)),
                None => entry,
            };
            page.extend(entry);
            self.send_full(&mut page, cancel, sink)?;
        }
        for entry in sidecars.map(Sidecars::left).unwrap_or_default() {
            page.push(entry);
            self.send_full(&mut page, cancel, sink)?;
        }
        if !page.is_empty() {
            sink.page(page);
        }
        Ok(is_one_gone)
    }

    /// Hands `page` on once it is full; the cancel is heard right after.
    fn send_full(
        self,
        page: &mut Vec<Entry>,
        cancel: &CancelToken,
        sink: &mut dyn ListingSink,
    ) -> Result<(), SourceError> {
        if page.len() == self.size {
            sink.page(std::mem::replace(page, Vec::with_capacity(self.size)));
            if cancel.is_cancelled() {
                return Err(SourceError::Cancelled);
            }
        }
        Ok(())
    }
}

/// The entry named `name` of `folder`, on the device `folder_device`, or why its metadata could not be read; a folder at
/// which another volume is mounted (`local_volumes::is_mounted_at`) is marked so. `DirEntry::metadata` does not follow
/// links.
fn entry_of(folder: &Path, name: &OsStr, metadata: io::Result<Metadata>, folder_device: u64) -> io::Result<Entry> {
    let metadata = metadata?;
    let kind = kind_of(metadata.file_type());
    let size = if kind == EntryKind::File { metadata.len() } else { 0 };
    let entry = Entry::from_os(name, kind, size).with_hidden(hidden_by_flags(metadata.st_flags()));
    let other_volume = kind == EntryKind::Folder && is_mounted_at(&folder.join(name), metadata.dev(), folder_device);
    let entry = if other_volume { entry.with_other_volume() } else { entry };
    Ok(match modified_of(metadata.modified()) {
        Some(at) => entry.with_modified(at),
        None => entry,
    })
}

/// The last change in whole seconds; `None` when the system does not know it or it lies before 1970.
fn modified_of(at: io::Result<SystemTime>) -> Option<Timestamp> {
    let elapsed = at.ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(Timestamp::from_secs(elapsed.as_secs()))
}

fn hidden_by_flags(flags: u32) -> bool {
    flags & UF_HIDDEN != 0
}

fn kind_of(file_type: FileType) -> EntryKind {
    if file_type.is_symlink() {
        EntryKind::Link
    } else if file_type.is_dir() {
        EntryKind::Folder
    } else {
        EntryKind::File
    }
}

fn is_answered(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied)
}

fn source_error(error: &io::Error) -> SourceError {
    match error.kind() {
        io::ErrorKind::NotFound => SourceError::NotFound,
        io::ErrorKind::NotADirectory => SourceError::NotAFolder,
        io::ErrorKind::PermissionDenied => SourceError::PermissionDenied,
        _ => SourceError::Failed,
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::fs;
        use std::io::{self, ErrorKind};
        use std::os::unix::fs::{PermissionsExt, symlink};
        use std::time::{Duration, UNIX_EPOCH};

        use commander_core::{CancelToken, Entry, EntryKind, FolderSource, ListingSink, SourceError};
        use commander_testing::{FixtureTree, Node};

        use super::super::{LocalFolderSource, Pages};

        struct CancelsOnFirstPage<'a> {
            cancel: &'a CancelToken,
            pages: usize,
        }

        impl ListingSink for CancelsOnFirstPage<'_> {
            fn page(&mut self, _: Vec<Entry>) {
                self.pages += 1;
                self.cancel.cancel();
            }
        }

        #[test]
        fn a_fifo_is_listed_as_a_file() {
            let tree = FixtureTree::build(&[]).unwrap();
            tree.fifo("pipe").unwrap();
            let mut listed = Vec::new();

            LocalFolderSource.list(tree.root(), &CancelToken::new(), &mut listed).unwrap();

            let listed: Vec<_> = listed.iter().map(|entry| (entry.name.as_str(), entry.kind, entry.size)).collect();
            assert_eq!(listed, [("pipe", EntryKind::File, 0)]);
        }

        #[test]
        fn a_date_before_1970_is_none() {
            let tree = FixtureTree::build(&[Node::File("old", 1)]).unwrap();
            let file = fs::File::options().write(true).open(tree.root().join("old")).unwrap();
            file.set_modified(UNIX_EPOCH - Duration::from_hours(24)).unwrap();
            let mut listed = Vec::new();
            LocalFolderSource.list(tree.root(), &CancelToken::new(), &mut listed).unwrap();
            assert_eq!(listed[0].modified, None);
        }

        #[test]
        fn an_unknown_date_is_none() {
            let unknown = Err(io::Error::from(ErrorKind::Unsupported));
            assert_eq!(super::super::modified_of(unknown), None);
        }

        /// The entry `name` of the tree's root as `entry_of` makes it, the root's device taken as `folder_device`.
        fn marked(tree: &FixtureTree, name: &str, folder_device: u64) -> bool {
            let metadata = fs::symlink_metadata(tree.root().join(name));
            let entry = super::super::entry_of(tree.root(), std::ffi::OsStr::new(name), metadata, folder_device);
            entry.unwrap().other_volume
        }

        #[test]
        fn a_file_on_another_device_is_not_another_volume() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();
            let device = std::os::unix::fs::MetadataExt::dev(&fs::metadata(tree.root()).unwrap());

            assert!(!marked(&tree, "a.txt", device + 1));
        }

        #[test]
        fn a_folder_on_the_same_device_is_not_another_volume() {
            let tree = FixtureTree::build(&[Node::Folder("dir")]).unwrap();
            let device = std::os::unix::fs::MetadataExt::dev(&fs::metadata(tree.root()).unwrap());

            assert!(!marked(&tree, "dir", device));
        }

        #[test]
        fn a_folder_on_another_device_that_is_no_mount_point_is_not_another_volume() {
            let tree = FixtureTree::build(&[Node::Folder("dir")]).unwrap();
            let device = std::os::unix::fs::MetadataExt::dev(&fs::metadata(tree.root()).unwrap());

            assert!(!marked(&tree, "dir", device + 1));
        }

        #[test]
        fn flags_without_uf_hidden_are_not_hidden() {
            assert!(!super::super::hidden_by_flags(0));
            assert!(!super::super::hidden_by_flags(0x7fff));
        }

        #[expect(clippy::unnecessary_wraps, reason = "it stands in a row of made-up results")]
        fn file(name: &str) -> io::Result<io::Result<Entry>> {
            Ok(Ok(Entry::new(name, EntryKind::File, 1)))
        }

        /// What pages of two make of `read`, and the names that came.
        fn sent(strict: bool, read: Vec<io::Result<io::Result<Entry>>>) -> (Result<(), SourceError>, Vec<String>) {
            let mut listed: Vec<Entry> = Vec::new();
            let result = Pages { size: 2, strict }.send(read.into_iter(), None, &CancelToken::new(), &mut listed);
            (result.map(|_| ()), listed.into_iter().map(|entry| entry.name).collect())
        }

        #[test]
        fn an_entry_that_cannot_be_read_is_left_out() {
            for kind in [ErrorKind::NotFound, ErrorKind::PermissionDenied, ErrorKind::TimedOut] {
                let read = vec![file("a"), Ok(Err(kind.into())), file("b")];

                assert_eq!(sent(false, read), (Ok(()), vec!["a".to_owned(), "b".to_owned()]), "{kind}");
            }
        }

        #[test]
        fn a_strict_listing_ends_at_an_entry_the_disk_could_not_read() {
            for kind in [ErrorKind::TimedOut, ErrorKind::StaleNetworkFileHandle, ErrorKind::Other] {
                let read = vec![file("a"), file("b"), file("c"), Ok(Err(kind.into())), file("d")];

                assert_eq!(
                    sent(true, read),
                    (Err(SourceError::Failed), vec!["a".to_owned(), "b".to_owned()]),
                    "{kind}"
                );
            }
        }

        #[test]
        fn a_strict_listing_leaves_out_an_entry_that_is_gone() {
            for kind in [ErrorKind::NotFound, ErrorKind::PermissionDenied] {
                let read = vec![file("a"), Ok(Err(kind.into())), file("b")];

                assert_eq!(sent(true, read), (Ok(()), vec!["a".to_owned(), "b".to_owned()]), "{kind}");
            }
        }

        /// Does `act` at the first page.
        struct ActsOnFirstPage<'a> {
            act: Option<Box<dyn FnOnce() + 'a>>,
            listed: usize,
        }

        impl ListingSink for ActsOnFirstPage<'_> {
            fn page(&mut self, entries: Vec<Entry>) {
                self.listed += entries.len();
                if let Some(act) = self.act.take() {
                    act();
                }
            }
        }

        /// Lists a folder of 20 files in pages of two, `act` done to its tree at the first.
        fn changed_meanwhile(strict: bool, act: fn(&FixtureTree)) -> (Result<(), SourceError>, usize) {
            let names: Vec<String> = (0..20).map(|n| format!("folder/f{n}")).collect();
            let mut nodes: Vec<Node<'_>> = names.iter().map(|name| Node::File(name, 1)).collect();
            nodes.push(Node::Folder("other"));
            let tree = FixtureTree::build(&nodes).unwrap();
            let mut sink = ActsOnFirstPage { act: Some(Box::new(|| act(&tree))), listed: 0 };
            let result = Pages { size: 2, strict }.list(&tree.root().join("folder"), &CancelToken::new(), &mut sink);
            (result, sink.listed)
        }

        fn take_the_files_out(tree: &FixtureTree) {
            for n in 0..20 {
                tree.rename(&format!("folder/f{n}"), &format!("other/f{n}")).unwrap();
            }
        }

        #[test]
        fn a_folder_that_went_away_while_it_was_read_is_not_shown_as_whole() {
            for strict in [false, true] {
                let (result, listed) = changed_meanwhile(strict, |tree| {
                    take_the_files_out(tree);
                    tree.rename("folder", "gone").unwrap();
                });

                assert_eq!((result, listed), (Err(SourceError::NotFound), 2), "{strict}");
            }
        }

        #[test]
        fn a_folder_put_in_place_of_the_one_read_fails_the_listing() {
            for strict in [false, true] {
                let (result, listed) = changed_meanwhile(strict, |tree| {
                    take_the_files_out(tree);
                    tree.rename("folder", "gone").unwrap();
                    tree.rename("other", "folder").unwrap();
                });

                assert_eq!((result, listed), (Err(SourceError::Failed), 2), "{strict}");
            }
        }

        #[test]
        fn entries_that_went_away_from_a_folder_that_stays_fail_nothing() {
            for strict in [false, true] {
                assert_eq!(changed_meanwhile(strict, take_the_files_out), (Ok(()), 2), "{strict}");
            }
        }

        #[test]
        fn every_entry_the_disk_answered_for_is_told_as_read() {
            struct Read(usize);
            impl ListingSink for Read {
                fn page(&mut self, _: Vec<Entry>) {}
                fn entry_read(&mut self) {
                    self.0 += 1;
                }
            }
            let gone = |kind: ErrorKind| Ok(Err(kind.into()));
            let read = vec![
                file("a"),
                gone(ErrorKind::NotFound),
                gone(ErrorKind::PermissionDenied),
                gone(ErrorKind::TimedOut),
            ];
            let mut sink = Read(0);

            let result = Pages { size: 32, strict: true }.send(read.into_iter(), None, &CancelToken::new(), &mut sink);

            assert!(result.is_err());
            assert_eq!(sink.0, 3, "not the one that timed out");
        }

        /// Cancels at the first entry it is told of, as the waiter of a listing it gave up.
        struct CancelsOnFirstEntry<'a> {
            cancel: &'a CancelToken,
            told: usize,
            pages: usize,
        }

        impl ListingSink for CancelsOnFirstEntry<'_> {
            fn page(&mut self, _: Vec<Entry>) {
                self.pages += 1;
            }
            fn entry_read(&mut self) {
                self.told += 1;
                self.cancel.cancel();
            }
        }

        #[test]
        fn a_cancelled_listing_reads_no_other_entry() {
            for first in [file("a"), Ok(Err(ErrorKind::NotFound.into()))] {
                let cancel = CancelToken::new();
                let mut sink = CancelsOnFirstEntry { cancel: &cancel, told: 0, pages: 0 };
                let mut read = vec![first, file("b"), file("c")].into_iter();

                let result = Pages { size: 32, strict: true }.send(&mut read, None, &cancel, &mut sink);

                assert_eq!((result, sink.told, sink.pages), (Err(SourceError::Cancelled), 1, 0));
                assert_eq!(read.len(), 2, "the entries left unread");
            }
        }

        #[test]
        fn an_error_of_the_folders_own_read_ends_the_listing() {
            let errors = [
                (ErrorKind::Other, SourceError::Failed),
                (ErrorKind::NotFound, SourceError::NotFound),
                (ErrorKind::PermissionDenied, SourceError::PermissionDenied),
            ];
            for (strict, (kind, error)) in [false, true].into_iter().flat_map(|strict| errors.map(|e| (strict, e))) {
                let read = vec![file("a"), Err(kind.into()), file("b")];

                assert_eq!(sent(strict, read), (Err(error), Vec::new()), "{strict} {kind}");
            }
        }

        #[test]
        fn a_listing_cancelled_before_it_starts_sends_nothing() {
            let tree = FixtureTree::build(&[Node::File("a", 1)]).unwrap();
            let cancel = CancelToken::new();
            cancel.cancel();
            let mut listed = Vec::new();
            assert_eq!(LocalFolderSource.list(tree.root(), &cancel, &mut listed), Err(SourceError::Cancelled));
            assert_eq!(listed.len(), 0);
        }

        #[test]
        fn a_not_a_directory_error_is_not_a_folder() {
            let error = io::Error::from(ErrorKind::NotADirectory);
            assert_eq!(super::super::source_error(&error), SourceError::NotAFolder);
        }

        #[test]
        fn listing_a_missing_folder_is_not_found() {
            let tree = FixtureTree::build(&[]).unwrap();
            let result = LocalFolderSource.list(&tree.root().join("missing"), &CancelToken::new(), &mut Vec::new());
            assert_eq!(result, Err(SourceError::NotFound));
        }

        #[test]
        fn listing_a_file_is_not_a_folder() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();
            let result = LocalFolderSource.list(&tree.root().join("a.txt"), &CancelToken::new(), &mut Vec::new());
            assert_eq!(result, Err(SourceError::NotAFolder));
        }

        #[test]
        fn an_unreadable_folder_is_permission_denied() {
            let tree = FixtureTree::build(&[Node::Folder("locked")]).unwrap();
            let locked = tree.root().join("locked");
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
            let result = LocalFolderSource.list(&locked, &CancelToken::new(), &mut Vec::new());
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(result, Err(SourceError::PermissionDenied));
        }

        #[test]
        fn a_link_is_listed_as_a_link_and_not_followed() {
            let outside = FixtureTree::build(&[Node::File("secret.txt", 9)]).unwrap();
            let tree = FixtureTree::build(&[]).unwrap();
            symlink(outside.root(), tree.root().join("away")).unwrap();
            let mut listed = Vec::new();
            LocalFolderSource.list(tree.root(), &CancelToken::new(), &mut listed).unwrap();
            let listed: Vec<_> = listed.iter().map(|entry| (entry.name.as_str(), entry.kind, entry.size)).collect();
            assert_eq!(listed, [("away", EntryKind::Link, 0)]);
        }

        #[test]
        fn a_link_to_a_folder_is_no_folder() {
            let tree = FixtureTree::build(&[Node::Folder("real")]).unwrap();
            symlink(tree.root().join("real"), tree.root().join("link")).unwrap();
            assert_eq!(LocalFolderSource.is_folder(&tree.root().join("link")), Ok(false));
        }

        #[test]
        fn below_a_link_that_leads_nowhere_nothing_can_be_told() {
            let tree = FixtureTree::build(&[Node::Folder("real")]).unwrap();
            symlink("/Volumes/a stick that is not there", tree.root().join("stick")).unwrap();
            for below in ["stick/Photos", "stick/Photos/2024"] {
                assert_eq!(LocalFolderSource.is_folder(&tree.root().join(below)), Err(SourceError::Failed), "{below}");
            }
            assert_eq!(LocalFolderSource.is_folder(&tree.root().join("stick")), Ok(false));
        }

        #[test]
        fn a_path_to_nothing_has_no_real_path() {
            let tree = FixtureTree::build(&[]).unwrap();
            symlink("nowhere", tree.root().join("link")).unwrap();
            for path in ["missing", "missing/below", "link", "link/below"] {
                assert_eq!(LocalFolderSource.real_path(&tree.root().join(path)), Err(SourceError::NotFound), "{path}");
            }
        }

        #[test]
        fn a_missing_path_is_not_found() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();
            for missing in ["missing", "missing/below", "a.txt/below"] {
                assert_eq!(
                    LocalFolderSource.is_folder(&tree.root().join(missing)),
                    Err(SourceError::NotFound),
                    "{missing}"
                );
            }
        }

        #[test]
        fn a_file_is_no_folder() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();
            assert_eq!(LocalFolderSource.is_folder(&tree.root().join("a.txt")), Ok(false));
        }

        #[test]
        fn a_cancelled_listing_stops_between_pages() {
            let nodes: Vec<String> = (0..600).map(|n| format!("f{n}")).collect();
            let nodes: Vec<Node<'_>> = nodes.iter().map(|name| Node::File(name, 0)).collect();
            let tree = FixtureTree::build(&nodes).unwrap();
            let cancel = CancelToken::new();
            let mut sink = CancelsOnFirstPage { cancel: &cancel, pages: 0 };
            let result = LocalFolderSource.list(tree.root(), &cancel, &mut sink);
            assert_eq!(result, Err(SourceError::Cancelled));
            assert_eq!(sink.pages, 1);
        }
    }

    mod positive {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::symlink;
        use std::path::PathBuf;
        use std::process::Command;
        use std::time::{Duration, UNIX_EPOCH};

        use commander_core::{CancelToken, Capabilities, Entry, EntryKind, FolderSource, ListingSink, Timestamp};
        use commander_testing::{FixtureTree, Node};

        use super::super::LocalFolderSource;

        struct PageSizes(Vec<usize>);

        impl ListingSink for PageSizes {
            fn page(&mut self, entries: Vec<Entry>) {
                self.0.push(entries.len());
            }
        }

        #[test]
        fn the_real_path_is_as_the_disk_spells_it_with_its_links_resolved() {
            let tree = FixtureTree::build(&[Node::File("Projects/Notes.txt", 1)]).unwrap();
            let root = tree.root().canonicalize().unwrap();
            symlink("Projects", root.join("work")).unwrap();
            symlink("Projects/Notes.txt", root.join("note")).unwrap();
            let real = |path: &str| LocalFolderSource.real_path(&root.join(path));

            assert_eq!(real("Projects"), Ok(root.join("Projects")));
            assert_eq!(real("work"), Ok(root.join("Projects")));
            assert_eq!(real("work/Notes.txt"), Ok(root.join("Projects/Notes.txt")));
            assert_eq!(real("note"), Ok(root.join("note")), "a link to a file is that link in its folder");
            // A disk that tells the cases apart has no folder of the other spelling.
            if root.join("projects").exists() {
                assert_eq!(real("projects"), Ok(root.join("Projects")));
                assert_eq!(real("WORK/notes.TXT"), Ok(root.join("Projects/Notes.txt")));
            }
        }

        #[test]
        fn a_folder_is_a_folder() {
            let tree = FixtureTree::build(&[Node::Folder("a")]).unwrap();
            assert_eq!(LocalFolderSource.is_folder(tree.root()), Ok(true));
            assert_eq!(LocalFolderSource.is_folder(&tree.root().join("a")), Ok(true));
        }

        #[test]
        fn lists_a_utf8_name_without_exact() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();
            let mut listed = Vec::new();
            LocalFolderSource.list(tree.root(), &CancelToken::new(), &mut listed).unwrap();
            assert_eq!(listed[0].exact, None);
        }

        #[test]
        fn lists_the_modification_time_in_seconds() {
            let tree = FixtureTree::build(&[Node::File("a", 1)]).unwrap();
            let file = std::fs::File::options().write(true).open(tree.root().join("a")).unwrap();
            file.set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000)).unwrap();
            let mut listed = Vec::new();
            LocalFolderSource.list(tree.root(), &CancelToken::new(), &mut listed).unwrap();
            assert_eq!(listed[0].modified, Some(Timestamp::from_secs(1_000_000)));
        }

        #[test]
        fn a_file_marked_hidden_is_hidden() {
            let tree = FixtureTree::build(&[Node::File("shown", 1), Node::File("secret", 1)]).unwrap();
            let status = Command::new("chflags").arg("hidden").arg(tree.root().join("secret")).status().unwrap();
            assert!(status.success());
            let mut listed = Vec::new();
            LocalFolderSource.list(tree.root(), &CancelToken::new(), &mut listed).unwrap();
            listed.sort_by(|left, right| left.name.cmp(&right.name));
            assert_eq!(listed.iter().map(|entry| entry.hidden).collect::<Vec<_>>(), [true, false]);
        }

        #[test]
        fn the_mount_point_of_a_volume_listed_from_another_device_is_another_volume() {
            let tree = FixtureTree::build(&[]).unwrap();
            let stat = rustix::fs::statfs(tree.root()).unwrap();
            let point = PathBuf::from(OsStr::from_bytes(&crate::local_volumes::until_nul(&stat.f_mntonname)));
            let (Some(above), Some(name)) = (point.parent(), point.file_name()) else {
                return; // The volume is mounted at `/`: no folder lists it.
            };
            let metadata = std::fs::symlink_metadata(&point);
            let device = std::os::unix::fs::MetadataExt::dev(metadata.as_ref().unwrap());

            let entry = super::super::entry_of(above, name, metadata, device + 1).unwrap();

            assert!(entry.other_volume);
        }

        #[test]
        fn a_folder_of_a_temporary_tree_is_on_its_folders_volume() {
            let tree = FixtureTree::build(&[Node::Folder("dir"), Node::File("dir/a.txt", 1)]).unwrap();
            let mut listed = Vec::new();
            LocalFolderSource.list(tree.root(), &CancelToken::new(), &mut listed).unwrap();
            assert_eq!(listed.iter().map(|entry| entry.other_volume).collect::<Vec<_>>(), [false]);
        }

        #[test]
        fn hidden_by_flags_reads_uf_hidden() {
            assert!(super::super::hidden_by_flags(0x8000));
            assert!(super::super::hidden_by_flags(0x8001));
        }

        #[test]
        fn holds_rename_partial_writes_dates_and_trash() {
            let held = LocalFolderSource.capabilities();
            assert_eq!(held, Capabilities::all());
        }

        #[test]
        fn lists_files_folders_and_their_sizes() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 42), Node::Folder("dir")]).unwrap();
            let mut listed = Vec::new();
            LocalFolderSource.list(tree.root(), &CancelToken::new(), &mut listed).unwrap();
            listed.sort_by(|left, right| left.name.cmp(&right.name));
            let listed: Vec<_> = listed.iter().map(|entry| (entry.name.as_str(), entry.kind, entry.size)).collect();
            assert_eq!(listed, [("a.txt", EntryKind::File, 42), ("dir", EntryKind::Folder, 0)]);
        }

        #[test]
        fn lists_a_big_folder_in_pages() {
            let names: Vec<String> = (0..600).map(|n| format!("f{n}")).collect();
            let nodes: Vec<Node<'_>> = names.iter().map(|name| Node::File(name, 0)).collect();
            let tree = FixtureTree::build(&nodes).unwrap();
            let mut sink = PageSizes(Vec::new());
            LocalFolderSource.list(tree.root(), &CancelToken::new(), &mut sink).unwrap();
            assert_eq!(sink.0, vec![256, 256, 88]);
        }
    }
}
