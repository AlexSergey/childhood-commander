use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    ByteSize, CancelToken, ContentError, Head, Leftover, NewFile, Placing, Timestamp, WriteFailure, ZoneError,
    ZoneFiles, ZoneItem, zone_head,
};

use super::{LeftBehind, MemoryNode, MemoryZoneFiles, ZoneCall, ZoneCallKind as Kind};
use crate::{LeftoverActs, move_item, remove_item, rename_item, swap_items};

mod negative;
mod positive;

const BOTH: [LeftoverActs; 2] = [LeftoverActs::Refused, LeftoverActs::Done];

/// The date of every file a test writes.
fn sent() -> Timestamp {
    Timestamp::from_secs(1_700_000_000)
}

fn files() -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[("/DCIM/a.txt", b"01234"), ("/DCIM/Camera/b.txt", b"")])
}

/// A zone that can do all a phone can.
fn phone() -> MemoryZoneFiles {
    files().with_facts(|facts| (facts.moves, facts.copies_within) = (true, true))
}

fn file(bytes: &[u8]) -> MemoryNode {
    MemoryNode::File { bytes: bytes.to_vec(), modified: None, protected: None }
}

fn no_file() -> ZoneError {
    ZoneError::Failed { kind: "no-file".to_owned() }
}

fn head(files: &MemoryZoneFiles, path: &str, limit: u64) -> Result<Head, ContentError> {
    zone_head(files, Path::new(path), limit, &CancelToken::new())
}

fn find(files: &MemoryZoneFiles, path: &str) -> Option<ZoneItem> {
    files.look(Path::new(path), &CancelToken::new()).unwrap()
}

#[track_caller]
fn look(files: &MemoryZoneFiles, path: &str) -> ZoneItem {
    find(files, path).unwrap()
}

fn read(files: &MemoryZoneFiles, item: &ZoneItem) -> Result<Vec<u8>, ZoneError> {
    let cancel = CancelToken::new();
    let mut bytes = Vec::new();
    files.open(item, &cancel)?.read_to_end(&mut bytes).map_err(|error| ZoneError::of(&error))?;
    Ok(bytes)
}

fn write(files: &MemoryZoneFiles, path: &str, bytes: &[u8]) -> Result<ZoneItem, WriteFailure> {
    let new = NewFile { size: ByteSize::new(bytes.len() as u64), modified: Some(sent()) };
    files.write_new(Path::new(path), &new, &mut &*bytes, &CancelToken::new(), &mut |_| ())
}

fn make_folder(files: &MemoryZoneFiles, path: &str) -> Result<ZoneItem, ZoneError> {
    files.make_folder(Path::new(path))
}

fn rename(files: &MemoryZoneFiles, path: &str, name: &str) -> Result<ZoneItem, ZoneError> {
    rename_item(files, &look(files, path), OsStr::new(name))
}

fn move_to(files: &MemoryZoneFiles, path: &str, folder: &str) -> Result<ZoneItem, ZoneError> {
    move_item(files, &look(files, path), &look(files, folder))
}

fn remove(files: &MemoryZoneFiles, path: &str) -> Result<(), ZoneError> {
    remove_item(files, &look(files, path))
}

fn copy(files: &MemoryZoneFiles, path: &str, to: &str) -> Result<ZoneItem, WriteFailure> {
    files.copy_within(&look(files, path), Path::new(to), &CancelToken::new(), &mut |_| ())
}

/// The paths of the files on the disk, no folder.
fn on_disk(files: &MemoryZoneFiles) -> Vec<String> {
    let found = files.files().into_iter().filter(|(_, node)| *node != MemoryNode::Folder);
    found.map(|(path, _)| path.display().to_string()).collect()
}

/// The bytes on the disk at `path`.
fn bytes_at(files: &MemoryZoneFiles, path: &str) -> Option<Vec<u8>> {
    match files.files().remove(Path::new(path)) {
        Some(MemoryNode::File { bytes, .. }) => Some(bytes),
        _ => None,
    }
}

fn listed(files: &MemoryZoneFiles, folder: &str) -> Vec<String> {
    let items = files.children(&look(files, folder), &CancelToken::new()).unwrap();
    items.iter().map(|item| item.path.file_name().unwrap().display().to_string()).collect()
}
