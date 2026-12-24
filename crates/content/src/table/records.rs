//! The records of a table one after the other, within bounds.

use std::cell::Cell;
use std::io::{self, Read};

use commander_core::CancelToken;
use csv::{ByteRecord, Reader, ReaderBuilder, StringRecord};

use super::{NoTable, TABLE_COLUMNS};

/// How many separators of one record are read before its fields are counted: the reader holds the record it is in, and
/// where each of its fields ends, and tells nothing of it before its end.
const UNCOUNTED: usize = 8_000_000;

/// The records of a text, whose fields a separator parts.
pub(super) struct Records<'a> {
    reader: Reader<Fed<'a>>,
    shared: &'a Shared,
}

/// What the reader of the records and the one that feeds it tell each other.
#[derive(Default)]
pub(super) struct Shared {
    /// Where the record under way starts.
    record: Cell<usize>,
    /// Why nothing more is fed.
    end: Cell<Option<NoTable>>,
}

impl<'a> Records<'a> {
    pub(super) fn of(text: &'a str, separator: u8, shared: &'a Shared, cancel: &'a CancelToken) -> Self {
        let fed = Fed { text: text.as_bytes(), at: 0, separator, shared, counted: 0, uncounted: 0, cancel };
        Self { reader: reader_of(fed, separator), shared }
    }

    /// Reads the next one into `record`; `false` after the last.
    pub(super) fn next(&mut self, record: &mut StringRecord) -> Result<bool, NoTable> {
        let more = self.reader.read_record(record);
        self.shared.record.set(usize::try_from(self.reader.position().byte()).unwrap_or(usize::MAX));
        // A text in memory fails for no other cause than the one it was ended for.
        more.map_err(|_| self.shared.end.take().unwrap_or(NoTable::NotATable))
    }
}

fn reader_of<R: Read>(from: R, separator: u8) -> Reader<R> {
    ReaderBuilder::new().has_headers(false).flexible(true).delimiter(separator).from_reader(from)
}

/// Feeds a text to the reader a block at a time, until it is cancelled or a record has too many fields.
struct Fed<'a> {
    text: &'a [u8],
    at: usize,
    separator: u8,
    shared: &'a Shared,
    /// The start of the record whose separators are counted.
    counted: usize,
    /// Its separators since its fields were counted.
    uncounted: usize,
    cancel: &'a CancelToken,
}

impl Fed<'_> {
    fn end(&self, why: NoTable) -> io::Error {
        self.shared.end.set(Some(why));
        io::Error::other(why)
    }

    /// Whether the record under way has too many fields already. Its separators do not tell: some may be quoted.
    fn is_too_wide(&self) -> bool {
        let so_far = self.text.get(self.counted..self.at).unwrap_or_default();
        let mut record = ByteRecord::new();
        let read = reader_of(so_far, self.separator).read_byte_record(&mut record);
        read.is_ok() && record.len() > TABLE_COLUMNS as usize
    }
}

impl Read for Fed<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.cancel.is_cancelled() {
            return Err(self.end(NoTable::Cancelled));
        }
        if self.counted != self.shared.record.get() {
            self.counted = self.shared.record.get();
            self.uncounted = 0;
        }
        if self.uncounted >= UNCOUNTED {
            self.uncounted = 0;
            if self.is_too_wide() {
                return Err(self.end(NoTable::TooManyColumns));
            }
        }
        let mut rest = self.text.get(self.at..).unwrap_or_default();
        let read = rest.read(into)?;
        self.at += read;
        self.uncounted += memchr::memchr_iter(self.separator, &into[..read]).count();
        Ok(read)
    }
}
