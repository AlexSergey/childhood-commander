//! A new file of a zone in memory: announced, then sent block by block with no lock held.

use std::io::{self, Read};
use std::path::Path;
use std::sync::Arc;

use commander_core::{CancelToken, Leftover, NewFile, WriteFailure, ZoneError, ZoneItem};

use super::cues::{Fault, Stop};
use super::port::not_cancelled;
use super::state::{Begun, State, failed, own_date};
use super::tree::{Chain, FileNode};
use super::{LeftBehind, MemoryZoneFiles, ZoneCallKind};
use crate::lock::locked;

const BLOCK: u64 = 64 * 1024;

/// A file that is being sent.
struct Sending {
    chain: Chain,
    epoch: u64,
    stop: Option<Stop>,
    bytes: Vec<u8>,
    size: u64,
}

impl Sending {
    fn sent(&self) -> u64 {
        u64::try_from(self.bytes.len()).unwrap_or(u64::MAX)
    }

    fn stops_here(&self) -> bool {
        self.stop.as_ref().is_some_and(|stop| stop.bytes == self.sent())
    }

    /// How many bytes come next: a block, less where the file ends or the test stops it.
    fn next(&self) -> usize {
        let until = self.stop.as_ref().map_or(self.size, |stop| stop.bytes.min(self.size));
        usize::try_from((until - self.sent()).min(BLOCK)).unwrap_or(usize::MAX)
    }
}

impl MemoryZoneFiles {
    /// Writes the new file `path`. The entry is there from its announcement on, its bytes from the end of the send on,
    /// whole or not: what stops it leaves the entry, with the bytes that came.
    #[expect(clippy::too_many_arguments, reason = "those of `write_new`, and the call it is part of")]
    pub(super) fn send(
        &self,
        kind: ZoneCallKind,
        (mut state, fault): Begun<'_>,
        path: &Path,
        new: &NewFile,
        source: &mut dyn Read,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        let mut sending = match state.announce(path, new) {
            Ok(sending) => sending,
            Err(error) => {
                state.missed(kind, fault.as_ref(), &error);
                return Err(WriteFailure { error, left: Leftover::Nothing });
            }
        };
        drop(state);

        let mut stopped = None;
        while stopped.is_none() && !sending.stops_here() && sending.sent() < sending.size {
            let block = self.still_there(&sending).and_then(|()| {
                not_cancelled(cancel)?;
                read_block(source, sending.next())
            });
            match block {
                Ok(block) => {
                    let length = u64::try_from(block.len()).unwrap_or(u64::MAX);
                    sending.bytes.extend(block);
                    written(length);
                }
                Err(error) => stopped = Some(error),
            }
        }
        let mut state = locked(&self.state);
        match stopped {
            Some(error) => {
                state.unfired(kind, fault.as_ref(), &sending, &error);
                Err(state.cut(sending, error, new))
            }
            None if sending.stops_here() => Err(state.stop(kind, fault.as_ref(), sending, new)),
            None => state.sent(kind, fault.as_ref(), sending, new),
        }
    }

    /// The cable is in since the announcement.
    fn still_there(&self, sending: &Sending) -> Result<(), ZoneError> {
        if locked(&self.state).lost(sending) { Err(ZoneError::Gone) } else { Ok(()) }
    }
}

fn unknown(error: ZoneError) -> WriteFailure {
    WriteFailure { error, left: Leftover::Unknown }
}

/// At least one byte and at most `length`; a source that ends early changed.
fn read_block(source: &mut dyn Read, length: usize) -> Result<Vec<u8>, ZoneError> {
    let mut block = vec![0; length];
    loop {
        match source.read(&mut block) {
            Ok(0) => return Err(ZoneError::Changed),
            Ok(read) => {
                block.truncate(read);
                return Ok(block);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(ZoneError::of(&error)),
        }
    }
}

impl State {
    fn announce(&mut self, path: &Path, new: &NewFile) -> Result<Sending, ZoneError> {
        let (folder, name) = self.new_place(path)?;
        if self.facts.limits.check_size(new.size).is_err() {
            return Err(ZoneError::TooLarge);
        }
        if self.facts.free.is_some_and(|free| free < new.size) {
            return Err(ZoneError::NoSpace);
        }
        let number = self.tree.announce(&folder, name, Some(own_date())).ok_or(ZoneError::NotFound)?;
        self.made.insert(number);
        let chain = [folder.as_slice(), &[number]].concat();
        Ok(Sending { chain, epoch: self.epoch, stop: self.cues.stop_due(), bytes: Vec::new(), size: new.size.get() })
    }

    /// The connection the file was announced in is over.
    fn lost(&self, sending: &Sending) -> bool {
        self.gone || self.epoch != sending.epoch
    }

    /// The bytes that came are the file, whole or not.
    fn keep(&mut self, sending: &mut Sending, new: &NewFile) {
        let Some(number) = sending.chain.last() else { return };
        let modified = new.modified.filter(|_| !self.drops_dates).or(Some(own_date()));
        self.use_space(sending.sent(), 0);
        let bytes = Arc::from(std::mem::take(&mut sending.bytes));
        self.tree.write(*number, FileNode { bytes, modified, protected: None });
    }

    /// A cue that the end of this write left without its moment.
    fn unfired(&mut self, kind: ZoneCallKind, fault: Option<&Fault>, sending: &Sending, error: &ZoneError) {
        if let Some(stop) = &sending.stop {
            self.cues.unkept(format!("{stop:?} at {kind:?}, which was {error:?} before"));
        }
        self.missed(kind, fault, error);
    }

    /// The send ended early: its entry stays, without a file when no byte came.
    fn cut(&mut self, mut sending: Sending, error: ZoneError, new: &NewFile) -> WriteFailure {
        if sending.sent() > 0 {
            self.keep(&mut sending, new);
        }
        if self.lost(&sending) {
            return unknown(error);
        }
        let there = self.tree.holds(&sending.chain).then(|| self.item(&sending.chain).ok()).flatten();
        WriteFailure { error, left: there.map_or(Leftover::Nothing, |item| Leftover::Item(Box::new(item))) }
    }

    /// The test's own stop.
    fn stop(&mut self, kind: ZoneCallKind, fault: Option<&Fault>, mut sending: Sending, new: &NewFile) -> WriteFailure {
        let Some(Stop { error, left, .. }) = sending.stop.take() else { return unknown(ZoneError::Unconfirmed) };
        self.unfired(kind, fault, &sending, &error);
        let number = sending.chain.last().copied();
        let failure = self.cut(sending, error, new);
        self.gone |= failure.error == ZoneError::Gone;
        match left {
            LeftBehind::TheItem => failure,
            LeftBehind::Unknown => unknown(failure.error),
            LeftBehind::Nothing => {
                if let Some(number) = number {
                    self.tree.forget(number);
                }
                WriteFailure { left: Leftover::Nothing, ..failure }
            }
        }
    }

    /// Every byte came.
    fn sent(
        &mut self,
        kind: ZoneCallKind,
        fault: Option<&Fault>,
        mut sending: Sending,
        new: &NewFile,
    ) -> Result<ZoneItem, WriteFailure> {
        if let Some(stop) = &sending.stop {
            self.cues.unkept(format!("{stop:?} at {kind:?}, which had fewer bytes"));
        }
        self.keep(&mut sending, new);
        if self.lost(&sending) {
            self.missed(kind, fault, &ZoneError::Gone);
            return Err(unknown(ZoneError::Gone));
        }
        if !self.tree.holds(&sending.chain) {
            let error = failed("not-as-sent");
            self.missed(kind, fault, &error);
            return Err(WriteFailure { error, left: Leftover::Nothing });
        }
        let item = self.item(&sending.chain);
        if let (Some(asked), Ok(item)) = (new.modified, &item) {
            let kept = item.modified == Some(asked);
            self.facts.keeps_dates = Some(kept && self.facts.keeps_dates != Some(false));
        }
        self.answered(kind, fault, item).map_err(unknown)
    }
}
