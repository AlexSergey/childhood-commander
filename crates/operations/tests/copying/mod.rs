//! Helpers of the copy's integration tests (`copy.rs`, `conflict.rs`): the copy of a sandbox's items, the ports with a
//! `FakeCopier` and the destination on its own device unless said otherwise, the answers, the report's lines, the
//! temporary names left behind and the flags cleared when a test ends.

use std::fs::{self, File};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AnswerKey, CopyOptions, CoreKey, Destination, LineKind, Operation, OperationError, OperationReport, ReportLine,
    TextArg, core_text,
};
use commander_operations::{DiskCopier, DiskPorts};
use commander_testing::{FakeCopier, FakeVolumes, ScriptedReply, apfs_volume};

use crate::support::{Sandbox, fakes};

/// The part every temporary name holds.
const TEMPORARY: &str = ".ccpart-";

/// A copy of `items` into `to`, without a mask and without the verify.
pub(crate) fn copy(sandbox: &Sandbox, items: &[&str], to: &str) -> Operation {
    Operation::Copy {
        items: items.iter().map(|item| sandbox.at(item)).collect(),
        to: Destination::Into(sandbox.at(to)),
        options: CopyOptions::default(),
    }
}

/// A copier that passes every call to the disk.
pub(crate) fn disk() -> FakeCopier {
    FakeCopier::new(Arc::new(DiskCopier))
}

/// The sandbox on `apfs_volume(1)` and `to` (relative to `home`) on `apfs_volume(2)`, so the data path runs; or on the
/// sandbox's own volume when `same_volume`. The copier is `copier`, handed back to read its calls.
pub(crate) fn ports(
    sandbox: &Sandbox,
    to: &str,
    copier: FakeCopier,
    same_volume: bool,
) -> (DiskPorts, Arc<FakeCopier>) {
    let (ports, _, _) = fakes(sandbox);
    let copier = Arc::new(copier);
    let device = if same_volume { 1 } else { 2 };
    let volumes =
        FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)).with(&sandbox.home(to), apfs_volume(device));
    (DiskPorts { copier: Arc::<FakeCopier>::clone(&copier), volumes: Arc::new(volumes), ..ports }, copier)
}

/// `answer` without "for all".
pub(crate) fn key(answer: AnswerKey) -> ScriptedReply {
    ScriptedReply::key(answer)
}

/// A report line of `kind`, `key` with `name`.
pub(crate) fn line(kind: LineKind, key: CoreKey, name: &str) -> ReportLine {
    ReportLine { kind, text: core_text(key).with("name", TextArg::Text(name.to_owned())) }
}

pub(crate) fn cancelled(result: Result<OperationReport, OperationError>) -> OperationReport {
    match result {
        Err(OperationError::Cancelled { report }) => report,
        other => unreachable!("{other:?}"),
    }
}

pub(crate) fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

pub(crate) fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Every name under the tree that holds `.ccpart-`.
pub(crate) fn temporary_names(sandbox: &Sandbox) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![sandbox.tree.root().to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name().to_string_lossy().contains(TEMPORARY) {
                found.push(entry.path());
            }
            if entry.file_type().unwrap().is_dir() {
                folders.push(entry.path());
            }
        }
    }
    found
}

/// Sets `flags` on `path`.
pub(crate) fn set_flags(path: &Path, flags: u32) {
    let file = File::open(path).unwrap();
    commander_macos::set_flags(file.as_fd(), flags).unwrap();
}

/// `st_flags` of `path`.
pub(crate) fn flags(path: &Path) -> u32 {
    use std::os::macos::fs::MetadataExt;
    fs::symlink_metadata(path).unwrap().st_flags()
}

/// Clears the flags of its paths that exist when dropped, so a locked file never outlives the test's tree.
pub(crate) struct Unlock(pub(crate) Vec<PathBuf>);

impl Drop for Unlock {
    fn drop(&mut self) {
        for path in &self.0 {
            if let Ok(file) = File::open(path) {
                let _ = commander_macos::set_flags(file.as_fd(), 0);
            }
        }
    }
}
