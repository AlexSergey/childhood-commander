//! One transaction after another for the caller who has the turn: the command, the data either way, the answer.

use std::io::Read;
use std::time::Duration;

use commander_core::{CancelToken, UsbError};

use super::limits::{Cut, Limits};
use super::wire::{Stop, Watch, Wire};
use super::{Flow, SessionEnd};
use crate::codec::Decoder;
use crate::codes::{OK, Op, SESSION_NOT_OPEN};
use crate::container::{Container, ContainerKind, HEADER, Payload};
use crate::error::MtpError;

/// What a phone gets to answer after its halted pipe was cleared.
const HALTED: Duration = Duration::from_secs(5);
/// The most bytes read for nothing after a `Break`, where the phase is no cancel's to cut; more is cut all the same.
const UNSEEN: u64 = 16 * 1024 * 1024;

/// The phone, for the time of one turn: one or more transactions that nobody comes between.
///
/// An error that leaves the phone in the middle of a transaction is settled here: it is brought back, or the session is
/// over and everything asked after that is refused unsent.
pub(crate) struct Turn<'a> {
    pub(super) wire: &'a mut Wire,
    pub(super) watch: Watch<'a>,
}

impl<'a> Turn<'a> {
    pub(super) fn new(wire: &'a mut Wire, watch: Watch<'a>) -> Self {
        Self { wire, watch }
    }

    /// The same turn under another token: what has to be asked after a cancel.
    pub(crate) fn with_token<'b>(&'b mut self, cancel: &'b CancelToken) -> Turn<'b> {
        Turn { watch: Watch { cancel, ..self.watch }, wire: self.wire }
    }

    /// Whether the session is over: nothing more is sent, and no handle means anything.
    pub(crate) fn is_over(&self) -> bool {
        self.wire.end.is_some()
    }

    /// An operation without data; the answer's parameters, those not sent as 0. Outside the session one
    /// goes by `act`, as each changes the phone.
    pub(super) fn ask(&mut self, op: Op, params: &[u32]) -> Result<[u32; 5], MtpError> {
        self.may_send()?;
        let limits = Limits::of(op);
        let cut = self.when_cut(limits.cut);
        let done = self.command(op, params, limits).and_then(|number| self.answer(number, limits.answer, cut));
        self.settled(done)
    }

    /// An operation with data for us, given in blocks of at most 512 KiB as they come. `Break` is `Cancelled`: the
    /// phone is brought back, or, where a cancel may not cut, the rest is read unseen.
    pub(crate) fn read(
        &mut self,
        op: Op,
        params: &[u32],
        data: &mut dyn FnMut(&[u8]) -> Flow,
    ) -> Result<[u32; 5], MtpError> {
        self.read_at_most(op, params, None, data, Limits::of(op).cut)
    }

    /// `read`, with when a `Break` and the token cut the phase. More than `most` bytes is `Malformed`: the session is
    /// over at once, and what is too much is neither read on nor handed on.
    pub(super) fn read_at_most(
        &mut self,
        op: Op,
        params: &[u32],
        most: Option<u64>,
        data: &mut dyn FnMut(&[u8]) -> Flow,
        cut: Cut,
    ) -> Result<[u32; 5], MtpError> {
        // Its answer would be taken for the data's, and `ActError` would be lost: an act goes by `act` alone.
        if op.changes() {
            return Err(UsbError::Failed.into());
        }
        self.may_send()?;
        let (cut, mut unseen) = (self.when_cut(cut), None);
        let done = self.phases(op, params, most, data, cut, &mut unseen);
        match self.settled(done) {
            Ok(_) | Err(MtpError::Refused { .. }) if unseen.is_some() => Err(MtpError::Cancelled),
            done => done,
        }
    }

    /// `read` into memory; more than `most` bytes is `Malformed`.
    pub(crate) fn read_all(&mut self, op: Op, params: &[u32], most: usize) -> Result<Vec<u8>, MtpError> {
        let mut all = Vec::new();
        let gather = &mut |block: &[u8]| {
            all.extend_from_slice(block);
            Flow::Continue(())
        };
        self.read_at_most(op, params, Some(most as u64), gather, Limits::of(op).cut)?;
        Ok(all)
    }

    /// An operation with exactly `size` bytes of `data` for the phone; `written` gets each block's bytes once taken.
    /// Outside the session one goes by `act_with`, as each changes the phone.
    ///
    /// A source that fails or ends early is a cancel, then `SourceEnded`: a short object is never left as if whole.
    pub(super) fn write(
        &mut self,
        op: Op,
        params: &[u32],
        size: u64,
        data: &mut dyn Read,
        written: &mut dyn FnMut(u64),
    ) -> Result<[u32; 5], MtpError> {
        self.may_send()?;
        let done = self.sent(op, params, size, data, written);
        self.settled(done)
    }

    /// What was made of an answer's bytes: one that cannot be understood is the session's end, as the phone's next one
    /// is worth no more.
    pub(super) fn understood<T>(&mut self, read: Result<T, MtpError>) -> Result<T, MtpError> {
        if matches!(read, Err(MtpError::Malformed)) {
            self.end(SessionEnd::Silent);
        }
        read
    }

    /// Brings the phone back after an error that ended the session, so that this turn goes on with it.
    pub(super) fn go_on_again(&mut self) -> Result<(), MtpError> {
        let back = self.wire.recover(self.watch);
        if self.watch.opening && self.watch.cancel.is_cancelled() {
            return Err(MtpError::Cancelled);
        }
        back?;
        self.wire.end = None;
        Ok(())
    }

    /// Whether a command may go out at all; after an `Err` of this nothing was sent.
    fn may_send(&self) -> Result<(), MtpError> {
        if let Some(end) = self.wire.end {
            return Err(end.error());
        }
        if self.watch.is_over() {
            return Err(UsbError::Gone.into());
        }
        if self.watch.cancel.is_cancelled() { Err(MtpError::Cancelled) } else { Ok(()) }
    }

    fn when_cut(&self, cut: Cut) -> Cut {
        if self.watch.opening { Cut::Always } else { cut }
    }

    fn command(&mut self, op: Op, params: &[u32], limits: Limits) -> Result<u32, Stop> {
        Ok(self.wire.command(op, params, limits)?)
    }

    /// The command, the data from the phone and the answer. `unseen` counts the bytes read since a `Break` that cuts
    /// nothing.
    fn phases(
        &mut self,
        op: Op,
        params: &[u32],
        most: Option<u64>,
        data: &mut dyn FnMut(&[u8]) -> Flow,
        cut: Cut,
        unseen: &mut Option<u64>,
    ) -> Result<[u32; 5], Stop> {
        let limits = Limits::of(op);
        let transaction = self.command(op, params, limits)?;
        // One packet, to know the length.
        let mut asked = self.wire.packet;
        let mut came = self.wire.receive(asked, limits.first, self.watch, cut)?;
        if self.wire.is_late(came) {
            came = self.wire.receive(asked, limits.first, self.watch, cut)?;
        }
        let (container, payload) = Container::read(self.wire.came(came))?;
        if container.kind == ContainerKind::Response {
            return Ok(parameters(self.wire.came(came), transaction)?);
        }
        if container != (Container { kind: ContainerKind::Data, code: op.code(), transaction }) {
            return Err(MtpError::Malformed.into());
        }
        let mut left = match payload {
            Payload::Known(length) => Some(length),
            Payload::UntilShort => None,
        };
        let is_too_much = |bytes: u64| most.is_some_and(|most| bytes > most);
        if left.is_some_and(is_too_much) {
            return Err(MtpError::Malformed.into());
        }
        let mut all = 0;
        let mut start = HEADER;
        let mut short = came < asked && came != HEADER;
        loop {
            let block = self.wire.came(came).get(start..).ok_or(MtpError::Malformed)?;
            if let Some(left) = &mut left {
                *left = left.checked_sub(block.len() as u64).ok_or(MtpError::Malformed)?;
            }
            all += block.len() as u64;
            if is_too_much(all) {
                return Err(MtpError::Malformed.into());
            }
            match unseen {
                Some(unseen) => {
                    *unseen += block.len() as u64;
                    if *unseen > UNSEEN {
                        return Err(Stop::Cut(MtpError::Cancelled));
                    }
                }
                None if !block.is_empty() && data(block).is_break() => {
                    if cut == Cut::Always {
                        return Err(Stop::Cut(MtpError::Cancelled));
                    }
                    *unseen = Some(0);
                }
                None => {}
            }
            match left {
                Some(0) => break,
                Some(_) if short => return Err(MtpError::Malformed.into()),
                None if short => break,
                _ => {}
            }
            asked = self.wire.next_block(left);
            let cut = if unseen.is_some() { Cut::Unwanted } else { cut };
            came = self.wire.receive(asked, limits.block, self.watch, cut)?;
            start = 0;
            short = came < asked;
        }
        let cut = if unseen.is_some() { Cut::Unwanted } else { cut };
        self.answer(transaction, limits.answer, cut)
    }

    /// The command, the data for the phone and the answer.
    fn sent(
        &mut self,
        op: Op,
        params: &[u32],
        size: u64,
        data: &mut dyn Read,
        written: &mut dyn FnMut(u64),
    ) -> Result<[u32; 5], Stop> {
        let limits = Limits::of(op);
        let cuts = limits.cut != Cut::Never;
        let transaction = self.command(op, params, limits)?;
        let most = self.wire.next_block(None).max(HEADER);
        self.wire.make_room(usize::try_from(size).map_or(most, |size| most.min(HEADER.saturating_add(size))));
        let header = Container { kind: ContainerKind::Data, code: op.code(), transaction }.header(size);
        self.wire.buffer[..HEADER].copy_from_slice(&header);
        let (mut left, mut start) = (size, HEADER);
        loop {
            self.watch.look(cuts)?;
            let length = usize::try_from(left).map_or(most - start, |left| left.min(most - start));
            let end = start + length;
            if data.read_exact(&mut self.wire.buffer[start..end]).is_err() {
                return Err(Stop::Cut(MtpError::SourceEnded));
            }
            // The source may have taken its time.
            self.watch.look(cuts)?;
            self.wire.handed_data |= length > 0;
            self.wire.link.send(&self.wire.buffer[..end], limits.send)?;
            if length > 0 {
                written(length as u64);
            }
            left -= length as u64;
            if left == 0 {
                if end.is_multiple_of(self.wire.packet) {
                    self.wire.link.send(&[], limits.send)?;
                }
                break;
            }
            start = 0;
        }
        self.answer(transaction, limits.answer, Cut::Never)
    }

    /// The answer of `transaction`. One empty transfer, the end of a phase that filled its packets, is read past, and
    /// so is the answer of the transaction cancelled just before.
    fn answer(&mut self, transaction: u32, limit: Duration, cut: Cut) -> Result<[u32; 5], Stop> {
        let mut empty = false;
        loop {
            let came = self.wire.receive(self.wire.packet, limit, self.watch, cut)?;
            if came == 0 && !empty {
                empty = true;
            } else if !self.wire.is_late(came) {
                return Ok(parameters(self.wire.came(came), transaction)?);
            }
        }
    }

    /// The step's table: what each way to end makes of the session, and what the caller gets.
    fn settled<T>(&mut self, done: Result<T, Stop>) -> Result<T, MtpError> {
        let error = match done {
            Ok(done) => {
                self.wire.finished();
                return Ok(done);
            }
            Err(Stop::Cut(error)) => return Err(self.cut(error)),
            Err(Stop::Failed(error)) => error,
        };
        match error {
            MtpError::Refused { code } => self.refused(code),
            MtpError::Link(UsbError::Stalled) => return Err(self.halted()),
            MtpError::Link(UsbError::Gone) => self.end(SessionEnd::Gone),
            _ => self.end(SessionEnd::Silent),
        }
        Err(error)
    }

    /// A refusal is an answer; but a phone that knows of no session has lost ours.
    fn refused(&mut self, code: u16) {
        self.wire.finished();
        if code == SESSION_NOT_OPEN {
            self.end(SessionEnd::Silent);
        }
    }

    /// Brings the phone back from a transaction we stopped; `error` is what the caller asked for, whether it came back
    /// or is stuck.
    fn cut(&mut self, error: MtpError) -> MtpError {
        if self.watch.opening {
            self.end(SessionEnd::Closed);
            return error;
        }
        match self.wire.recover(self.watch) {
            Ok(()) => error,
            Err(failed @ UsbError::Gone) => {
                self.end(SessionEnd::Gone);
                failed.into()
            }
            // Perhaps a phone that left: it is said as failed first.
            Err(failed @ UsbError::Failed) => {
                self.end(SessionEnd::Silent);
                failed.into()
            }
            Err(_) => {
                self.end(SessionEnd::Stuck);
                error
            }
        }
    }

    /// The phone halted a pipe: it says why once the halt is cleared, or the session is over.
    fn halted(&mut self) -> MtpError {
        self.wire.count_a_halt(HALTED);
        let cleared = self.wire.clear_halts().map_err(Stop::from);
        let said = cleared.and_then(|()| self.answer(self.wire.last_sent, HALTED, Cut::Never));
        match said {
            Err(Stop::Failed(refused @ MtpError::Refused { code })) => {
                self.refused(code);
                return refused;
            }
            Err(Stop::Failed(gone @ MtpError::Link(UsbError::Gone))) => {
                self.end(SessionEnd::Gone);
                return gone;
            }
            // "Done", after a halt: the phone is in step again, but nobody knows what it did.
            Ok(_) => self.wire.finished(),
            Err(_) => self.end(SessionEnd::Silent),
        }
        UsbError::Stalled.into()
    }

    /// The first end stays.
    fn end(&mut self, end: SessionEnd) {
        self.wire.end.get_or_insert(end);
    }
}

/// The parameters of the answer in `bytes`; a code that is not `OK` is `Refused`.
fn parameters(bytes: &[u8], transaction: u32) -> Result<[u32; 5], MtpError> {
    let (container, payload) = Container::read(bytes)?;
    let sent = bytes.get(HEADER..).ok_or(MtpError::Malformed)?;
    let whole = payload == Payload::Known(sent.len() as u64) && sent.len().is_multiple_of(4);
    if container.kind != ContainerKind::Response || container.transaction != transaction || !whole {
        return Err(MtpError::Malformed);
    }
    if container.code != OK {
        return Err(MtpError::Refused { code: container.code });
    }
    let mut params = [0; 5];
    let mut decoder = Decoder::new(sent);
    for param in params.iter_mut().take(sent.len() / 4) {
        *param = decoder.u32()?;
    }
    if decoder.rest().is_empty() { Ok(params) } else { Err(MtpError::Malformed) }
}

#[cfg(test)]
mod tests;
