//! What tells that an item is still itself, and that a written file holds the bytes of its source.

use std::io::{self, ErrorKind, Read};

use commander_core::{CancelToken, CopyError, EntryKind, ZoneError, ZoneFiles, ZoneItem};

use super::side::Side;
use crate::executor::verify::hash;
use crate::executor::walk::is_renamed;

/// The same kind, size and date. A folder's date is not compared: it changes with its content.
pub(crate) fn same_facts(was: &ZoneItem, now: &ZoneItem) -> bool {
    let dated = was.kind == EntryKind::Folder || was.modified == now.modified;
    (was.kind, was.size) == (now.kind, now.size) && dated
}

/// Nothing touched the item since: its id is the same too, which on the disk changes with every act on it.
pub(crate) fn untouched(was: &ZoneItem, now: &ZoneItem) -> bool {
    was.id == now.id && same_facts(was, now)
}

/// `now` is the very item a question showed as `answered`: an answer is about nothing else.
pub(crate) fn answered_about(answered: &ZoneItem, now: &ZoneItem) -> bool {
    untouched(answered, now) && answered.protected == now.protected
}

/// `now` is `was` after an act of this run, or after a program that only looked at it: at one place, with the same
/// kind, size and date.
pub(crate) fn same_item(side: &Side, was: &ZoneItem, now: &ZoneItem) -> bool {
    side.files().same_place(was, now) && same_facts(was, now)
}

/// As `is_renamed`, of two looks at an item of `files`. `is_special`: `now` is a FIFO, a socket or a device, which a
/// zone lists as a file without bytes; it is no empty file.
pub(crate) fn is_renamed_item(files: &dyn ZoneFiles, was: &ZoneItem, now: &ZoneItem, is_special: bool) -> bool {
    let is_empty_file = now.kind == EntryKind::File && now.size.get() == 0 && !is_special;
    is_renamed(same_facts(was, now), files.same_place(was, now), is_empty_file)
}

/// `item` as it is now at its path: `NotFound` or `Changed` when it is not the same item any more.
pub(crate) fn still(side: &Side, item: &ZoneItem, cancel: &CancelToken) -> Result<ZoneItem, ZoneError> {
    let now = side.files().look(&item.path, cancel)?.ok_or(ZoneError::NotFound)?;
    if same_item(side, item, &now) { Ok(now) } else { Err(ZoneError::Changed) }
}

/// A reader that keeps its `ZoneError`: who reads it may tell another error, and would blame the other side.
pub(crate) struct Keeping<'a> {
    reader: Box<dyn Read + Send + 'a>,
    failed: Option<ZoneError>,
}

impl<'a> Keeping<'a> {
    pub(crate) fn new(reader: Box<dyn Read + Send + 'a>) -> Keeping<'a> {
        Keeping { reader, failed: None }
    }

    /// Why a read failed, if one did.
    pub(crate) fn failed(&self) -> Option<&ZoneError> {
        self.failed.as_ref()
    }
}

impl Read for Keeping<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let read = self.reader.read(into);
        if let Err(error) = &read
            && error.kind() != ErrorKind::Interrupted
        {
            self.failed = Some(ZoneError::of(error));
        }
        read
    }
}

/// Whether `written` on `to` holds what `source` gives when it is read again, each read whole; on the disk the copy is
/// read past the system's cache. The error comes with the side it is of.
pub(crate) fn same_content<'a>(
    (from, source): (&'a Side, &ZoneItem),
    (to, written): (&'a Side, &ZoneItem),
    cancel: &CancelToken,
) -> Result<bool, (ZoneError, &'a Side)> {
    let of = |side| move |error| (error, side);
    // Each reader is dropped before the next request: on some phones it holds the phone's turn.
    let original = from.files().open(source, cancel).and_then(|reader| hashed(reader, cancel)).map_err(of(from))?;
    let written = still(to, written, cancel).map_err(of(to))?;
    let reader = match &to.disk {
        Some(disk) => disk.open_written(&written),
        None => to.files().open(&written, cancel),
    };
    Ok(original == reader.and_then(|reader| hashed(reader, cancel)).map_err(of(to))?)
}

/// The hash of everything `reader` gives.
pub(crate) fn hashed(reader: Box<dyn Read + Send + '_>, cancel: &CancelToken) -> Result<blake3::Hash, ZoneError> {
    let mut reader = Keeping::new(reader);
    hash(&mut reader, cancel).map_err(|error| match (error, reader.failed) {
        (_, Some(error)) => error,
        (CopyError::Cancelled, None) => ZoneError::Cancelled,
        (CopyError::Failed { kind }, None) => ZoneError::Failed { kind },
        // A hash writes nothing and opens nothing.
        (_, None) => ZoneError::Failed { kind: "verify".to_owned() },
    })
}

#[cfg(test)]
mod tests;
