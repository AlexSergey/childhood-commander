//! The bytes of one new file: read through the app, or copied by the device itself.

use std::io::Read;

use commander_core::{CancelToken, REPORT_SKIPPED_CHANGED, ZoneError, ZoneItem};

use super::check::Keeping;
use super::copy::{Acting, Stop};
use super::place::midway;
use super::proof::{Proof, Proving, proof_of};
use super::route::Route;
use super::run::{ItemEnd, said};
use super::side::Side;

/// Where the bytes of a new file come from.
pub(super) enum Bytes<'r> {
    /// Through the app.
    Read(Box<Proving<Keeping<'r>>>),
    /// The device copies them itself, from a source that gave this.
    Within(Proof),
}

impl<'r> Bytes<'r> {
    pub(super) fn of(reader: Box<dyn Read + Send + 'r>) -> Bytes<'r> {
        Bytes::Read(Box::new(Proving::new(Keeping::new(reader))))
    }

    /// What the source gave, once every byte was sent.
    pub(super) fn proof(&self) -> Proof {
        match self {
            Bytes::Read(reader) => reader.proof(),
            Bytes::Within(proof) => proof.clone(),
        }
    }

    /// Whether it was a read of the source that failed.
    pub(super) fn has_failed(&self) -> bool {
        matches!(self, Bytes::Read(reader) if reader.reader.failed().is_some())
    }
}

/// The bytes of the file `source`. One that the device copies itself is read here, and the reader is gone again: an
/// entry without its file costs nothing then.
pub(super) fn opened<'r>(acting: &Acting<'r>, source: &ZoneItem, cancel: &'r CancelToken) -> Result<Bytes<'r>, Stop> {
    let from = acting.from;
    if acting.way == Route::Within {
        return proof_of(from, source, cancel).map(Bytes::Within).map_err(|error| midway(from, error, source));
    }
    let reader = from.files().open(source, cancel).map_err(|error| unopened(from, source, error))?;
    Ok(Bytes::of(reader))
}

/// `error` of the source before anything was made of it.
pub(super) fn unopened(from: &Side, source: &ZoneItem, error: ZoneError) -> Stop {
    match error {
        ZoneError::Changed | ZoneError::NotFound => ItemEnd::Skip(said(REPORT_SKIPPED_CHANGED, &source.path)).into(),
        error => Stop::of(from, error),
    }
}
