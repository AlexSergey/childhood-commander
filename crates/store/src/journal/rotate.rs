//! The journal's rotation: before a run's file is made, the oldest of its files go until `JOURNAL_FILES - 1` are left.
//! Only a regular file named as a run's is ever removed: never another name, a folder or a link.

use std::fs;
use std::io;
use std::path::Path;

use super::{JOURNAL_FILES, numbered};

/// Removes the oldest run files of `folder` past `JOURNAL_FILES - 1`.
pub(super) fn rotate(folder: &Path) -> io::Result<()> {
    let files: Vec<_> = numbered(folder)?
        .into_iter()
        .filter(|(_, path)| fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file()))
        .collect();
    let over = files.len().saturating_sub(JOURNAL_FILES - 1);
    for (_, path) in &files[..over] {
        #[expect(
            clippy::disallowed_methods,
            reason = "the journal's own file in the app's data folder, never a user file"
        )]
        let removed = fs::remove_file(path);
        removed?;
    }
    Ok(())
}
