//! The local disk, read only.

use std::ffi::OsStr;
use std::fs::{self, FileType, Metadata};
use std::io;
use std::os::macos::fs::MetadataExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use commander_core::{
    CancelToken, Capabilities, Capability, Entry, EntryKind, FolderSource, ListingSink, SourceError, Timestamp,
};

const PAGE_SIZE: usize = 256;

/// The BSD file flag macOS sets on a hidden file (`chflags hidden`).
const UF_HIDDEN: u32 = 0x8000;

/// The local disk, read only. Lists with `read_dir` and `symlink_metadata`: a link is `EntryKind::Link` with size 0,
/// never followed; entries go to the sink in pages of 256, the cancel checked between pages. Capabilities: rename,
/// partial writes, keeps dates, Trash.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalFolderSource;

impl FolderSource for LocalFolderSource {
    fn capabilities(&self) -> Capabilities {
        Capabilities::new(&[Capability::Rename, Capability::PartialWrites, Capability::KeepsDates, Capability::Trash])
    }

    /// The listed folder itself is resolved (a link passed as the folder is followed); its entries are not.
    fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
        if cancel.is_cancelled() {
            return Err(SourceError::Cancelled);
        }
        let metadata = fs::metadata(folder).map_err(|error| source_error(&error))?;
        if !metadata.is_dir() {
            return Err(SourceError::NotAFolder);
        }
        let entries = fs::read_dir(folder).map_err(|error| source_error(&error))?;
        let mut page = Vec::with_capacity(PAGE_SIZE);
        for next in entries {
            // An entry that cannot be read (removed meanwhile, say) is left out; only the folder itself can fail.
            let Some(entry) = next.ok().and_then(|entry| entry_of(&entry.file_name(), entry.metadata())) else {
                continue;
            };
            page.push(entry);
            if page.len() == PAGE_SIZE {
                sink.page(std::mem::replace(&mut page, Vec::with_capacity(PAGE_SIZE)));
                if cancel.is_cancelled() {
                    return Err(SourceError::Cancelled);
                }
            }
        }
        if !page.is_empty() {
            sink.page(page);
        }
        Ok(())
    }
}

/// The entry named `name`, or `None` when its metadata could not be read. `DirEntry::metadata` does not follow links.
fn entry_of(name: &OsStr, metadata: io::Result<Metadata>) -> Option<Entry> {
    let metadata = metadata.ok()?;
    let kind = kind_of(metadata.file_type());
    let size = if kind == EntryKind::File { metadata.len() } else { 0 };
    let entry = Entry::from_os(name, kind, size).with_hidden(hidden_by_flags(metadata.st_flags()));
    Some(match modified_of(metadata.modified()) {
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
        use std::os::unix::fs::{PermissionsExt, symlink};
        use std::time::{Duration, UNIX_EPOCH};

        use commander_core::{CancelToken, Entry, EntryKind, FolderSource, ListingSink, SourceError};
        use commander_testing::{FixtureTree, Node};

        use super::super::LocalFolderSource;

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
            let unknown = Err(std::io::Error::from(std::io::ErrorKind::Unsupported));
            assert_eq!(super::super::modified_of(unknown), None);
        }

        #[test]
        fn flags_without_uf_hidden_are_not_hidden() {
            assert!(!super::super::hidden_by_flags(0));
            assert!(!super::super::hidden_by_flags(0x7fff));
        }

        #[test]
        fn an_entry_that_cannot_be_read_is_left_out() {
            let error = || Err(std::io::Error::from(std::io::ErrorKind::NotFound));
            assert_eq!(super::super::entry_of(std::ffi::OsStr::new("gone"), error()), None);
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
            let error = std::io::Error::from(std::io::ErrorKind::NotADirectory);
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
