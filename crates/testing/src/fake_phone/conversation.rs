//! One transaction after another, packet by packet: what the phone takes, what it gives, what a fault makes of it.
//!
//! No time passes here: with nothing to give the answer is `TimedOut` at once, and the next `receive` goes on.

use std::collections::VecDeque;
use std::sync::Arc;

use commander_core::UsbError;

use super::PhoneCall;
use super::answers::{Answer, Given, INCOMPLETE, Job, OK, Part};
use super::fault::{Act, Cued, Fault, PhoneOperation};
use super::state::{NO_CANCEL, State};
use super::wire::{self, ALL, DATA, HEADER};
use crate::gate::Gate;

/// The answer to a status request while a cancel is under way.
const BUSY: u16 = 0x2019;

/// The transaction that is not answered to its end.
pub(super) struct Running {
    operation: PhoneOperation,
    transaction: u32,
    cued: Cued,
    /// The bytes of the data phase that passed, its header not counted.
    passed: u64,
    /// A cancel came and nothing came of it.
    ignores: bool,
    stage: Stage,
}

impl Running {
    pub(super) fn unused_cues(&self) -> Vec<String> {
        self.cued.unused(self.operation)
    }

    pub(super) fn forget_cues(&mut self) {
        self.cued = Cued::default();
    }
}

enum Stage {
    Taking(Taking),
    Giving {
        row: VecDeque<Outgoing>,
        /// The bytes of the data phase.
        total: u64,
    },
    /// The pipe to the phone is halted; this response comes once that is cleared.
    Halted(Vec<u8>),
}

/// A data phase on its way to the phone.
struct Taking {
    job: Job,
    started: bool,
    /// How many of its bytes came in the first packet, with the header.
    first: u64,
    /// How many bytes its header said; `None` for "more than a `u32` tells".
    says: Option<u64>,
    /// The bytes of a dataset.
    kept: Vec<u8>,
    told_of_the_empty_packet: bool,
}

impl Taking {
    /// Every byte came, and the empty packet that ends it did not.
    fn waits_for_the_empty_packet(&self, passed: u64) -> bool {
        self.started && self.says == Some(passed)
    }
}

/// One container on its way to the host.
struct Outgoing {
    head: Vec<u8>,
    head_alone: bool,
    part: Option<Part>,
    at: u64,
    /// One that divides by the packet ends with an empty packet.
    ends_short: bool,
}

/// What one look into an `Outgoing` gave.
struct Came {
    length: usize,
    /// Those of them that are data.
    data: u64,
    /// A short packet, perhaps an empty one, was the last.
    short: bool,
    /// Nothing of the container is left.
    ended: bool,
}

impl Outgoing {
    fn response(bytes: Vec<u8>) -> Self {
        Self { head: bytes, head_alone: false, part: None, at: 0, ends_short: true }
    }

    /// The next packets, as many as `into` holds.
    fn give(&mut self, into: &mut [u8], packet: usize) -> Came {
        let head = self.head.len() as u64;
        let data = self.part.as_ref().map_or(0, |part| part.length);
        if self.head_alone && self.at == 0 {
            into[..self.head.len()].copy_from_slice(&self.head);
            self.at = head;
            return Came { length: self.head.len(), data: 0, short: true, ended: data == 0 };
        }
        let before = self.at.saturating_sub(head);
        let mut bytes = self.head.get(usize::try_from(self.at).unwrap_or(usize::MAX)..).unwrap_or_default().to_vec();
        bytes.truncate(into.len());
        if let Some(part) = &self.part {
            bytes.extend(part.read(before, (into.len() - bytes.len()) as u64));
        }
        let length = bytes.len();
        into[..length].copy_from_slice(&bytes);
        self.at += length as u64;
        let all = self.at == head + data;
        let cut = !length.is_multiple_of(packet);
        // The empty packet comes in the same transfer when there is room for it.
        let short = cut || all && self.ends_short && length < into.len();
        Came { length, data: self.at.saturating_sub(head) - before, short, ended: all && (short || !self.ends_short) }
    }
}

impl Cued {
    /// Cancels the tokens whose bytes have passed. One whose bytes never come stays, and is told.
    fn cancel_those_due(&mut self, passed: u64) {
        self.cancels.retain(|(bytes, token)| {
            let due = passed >= *bytes;
            if due {
                token.cancel();
            }
            !due
        });
    }

    /// The fault did what it is for.
    fn fault_is_done(&mut self) {
        self.fault = None;
    }

    /// Where a fault ends the data phase.
    fn ends_after(&self) -> Option<u64> {
        match self.fault {
            Some(Fault::UnplugAfter { bytes, .. } | Fault::Ends { bytes, .. }) => Some(bytes),
            _ => None,
        }
    }

    fn unplugs(&self) -> bool {
        matches!(self.fault, Some(Fault::UnplugAfter { .. }))
    }
}

impl State {
    /// A transfer comes: when it is a command, it is written down and the acts the test wants before it are given.
    pub(super) fn before(&mut self, bytes: &[u8]) -> Vec<Act> {
        if self.silent || self.running.is_some() {
            return Vec::new();
        }
        let Some((header, parameters)) = wire::read_command(bytes) else { return Vec::new() };
        let operation = PhoneOperation::of(header.code);
        self.calls.push(PhoneCall { operation, parameters, transaction: header.transaction });
        self.cues.acts(operation)
    }

    /// One transfer from the host.
    pub(super) fn take(&mut self, bytes: &[u8]) -> Result<(), UsbError> {
        if self.silent || self.is_in_the_middle {
            return Err(UsbError::TimedOut);
        }
        match self.running.take() {
            None => self.command(bytes),
            Some(Running { stage: Stage::Taking(taking), operation, transaction, cued, passed, ignores }) => {
                let stage = Stage::Giving { row: VecDeque::new(), total: 0 };
                self.data(Running { operation, transaction, cued, passed, ignores, stage }, taking, bytes)
            }
            halted @ Some(Running { stage: Stage::Halted(_), .. }) => {
                self.running = halted;
                Err(UsbError::Stalled)
            }
            giving => {
                self.running = giving;
                self.broke("a command while another transaction runs");
                Ok(())
            }
        }
    }

    fn command(&mut self, bytes: &[u8]) -> Result<(), UsbError> {
        let Some((header, parameters)) = wire::read_command(bytes) else {
            self.broke("a container whose length is wrong, or no command where one is due");
            return Ok(());
        };
        let (operation, transaction) = (PhoneOperation::of(header.code), header.transaction);
        let mut cued = self.cues.due(operation);
        if operation.takes_data() {
            cued.cancel_those_due(0);
        }
        let announced = self.session.as_mut().and_then(|session| session.announced.take());
        self.hear_the_end_of_an_edit(operation, &parameters);
        let mut refused = self.admits(operation, transaction).err();
        if let (None, Some(Fault::Refuse { code, .. })) = (refused, &cued.fault) {
            refused = Some(*code);
            cued.fault_is_done();
        }
        let has_data = operation.takes_data() || operation.gives_data();
        if cued.unplugs() && (!has_data || cued.ends_after() == Some(0)) {
            cued.cancel_those_due(0);
            cued.fault_is_done();
            self.wasted.extend(cued.unused(operation));
            self.leave_by_itself();
            return Err(UsbError::Gone);
        }
        let stage = Stage::Giving { row: VecDeque::new(), total: 0 };
        let mut running = Running { operation, transaction, cued, passed: 0, ignores: false, stage };
        if operation.takes_data() {
            let job = match refused {
                Some(code) => Job::Refused(code),
                None => self.begin(operation, &parameters, announced),
            };
            let taking =
                Taking { job, started: false, first: 0, says: None, kept: Vec::new(), told_of_the_empty_packet: false };
            self.running = Some(Running { stage: Stage::Taking(taking), ..running });
            return Ok(());
        }
        let answer = match refused {
            Some(code) => Err(code),
            None => self.act(operation, &parameters),
        };
        let no_bytes = answer.as_ref().map_or(true, |given| given.data.as_ref().is_none_or(|part| part.length == 0));
        if running.cued.unplugs() && no_bytes {
            running.cued.cancel_those_due(0);
            running.cued.fault_is_done();
            self.wasted.extend(running.unused_cues());
            self.leave_by_itself();
            return Err(UsbError::Gone);
        }
        self.answer(running, answer);
        Ok(())
    }

    /// A client asks once to end an edit, whatever comes of it, and never closes the session before.
    fn hear_the_end_of_an_edit(&mut self, operation: PhoneOperation, parameters: &[u32]) {
        let Some(session) = &mut self.session else { return };
        if operation == PhoneOperation::EndEditObject {
            let edited = parameters.first().and_then(|handle| session.edited.get_mut(handle));
            if let Some(edited) = edited {
                edited.is_asked_to_end = true;
            }
        } else if operation == PhoneOperation::CloseSession
            && let Some((handle, _)) = session.edited.iter().find(|(_, edited)| !edited.is_asked_to_end)
        {
            let rule = format!("the session closed with {handle} open for editing");
            self.broke(rule);
        }
    }

    /// One transfer of a data phase.
    fn data(&mut self, mut running: Running, mut taking: Taking, bytes: &[u8]) -> Result<(), UsbError> {
        let ends = bytes.is_empty() || !bytes.len().is_multiple_of(self.packet);
        let payload = if taking.started {
            if taking.waits_for_the_empty_packet(running.passed) && !bytes.is_empty() {
                self.tell_of_the_empty_packet(&mut taking);
                self.incomplete(running, &taking);
                return Ok(());
            }
            bytes
        } else {
            let mine = wire::read_header(bytes).filter(|header| {
                (header.kind, header.code, header.transaction) == (DATA, running.operation.code(), running.transaction)
            });
            let Some(header) = mine else {
                self.broke_the_phase(bytes);
                self.incomplete(running, &taking);
                return Ok(());
            };
            let says = u64::from(header.length).checked_sub(HEADER as u64);
            let Some(says) = says else {
                self.broke_the_phase(bytes);
                self.incomplete(running, &taking);
                return Ok(());
            };
            taking.started = true;
            taking.says = (header.length != ALL).then_some(says);
            let payload = &bytes[HEADER..];
            taking.first = payload.len().min(self.packet.saturating_sub(HEADER)) as u64;
            payload
        };

        let limit = running.cued.ends_after();
        let left = limit.map_or(u64::MAX, |limit| limit.saturating_sub(running.passed));
        let taken = usize::try_from(left).unwrap_or(usize::MAX).min(payload.len());
        self.store(&taking.job, running.passed, &payload[..taken]);
        if matches!(taking.job, Job::Announce { .. } | Job::Rename { .. }) {
            taking.kept.extend_from_slice(&payload[..taken]);
        }
        running.passed += taken as u64;
        // The data of a refused operation is taken for nothing: no token is cancelled in the middle of it.
        if !matches!(taking.job, Job::Refused(_)) {
            running.cued.cancel_those_due(running.passed);
        }

        if limit.is_some_and(|limit| ends || running.passed >= limit) {
            self.undo(&taking.job);
            let unplugs = running.cued.unplugs();
            running.cued.fault_is_done();
            if unplugs {
                self.wasted.extend(running.unused_cues());
                self.leave_by_itself();
                return if taken < payload.len() { Err(UsbError::Gone) } else { Ok(()) };
            }
            let response = wire::response(INCOMPLETE, running.transaction, &[]);
            self.running = Some(Running { stage: Stage::Halted(response), ..running });
            return Err(UsbError::Stalled);
        }
        if !ends {
            self.running = Some(Running { stage: Stage::Taking(taking), ..running });
            return Ok(());
        }
        if taking.says.is_some_and(|says| says != running.passed) {
            self.broke_the_phase(bytes);
            self.incomplete(running, &taking);
            return Ok(());
        }
        let answer = self.finish(&taking.job, running.passed, taking.first, &taking.kept);
        self.answer(running, answer);
        Ok(())
    }

    /// The bytes of a data phase are not what it says: a command came in the middle, or its length is wrong.
    fn broke_the_phase(&mut self, bytes: &[u8]) {
        if wire::read_command(bytes).is_some() {
            self.broke("a command while another transaction runs");
        } else {
            self.broke("a container whose length is wrong, or no data where it is due");
        }
    }

    fn tell_of_the_empty_packet(&mut self, taking: &mut Taking) {
        if !std::mem::replace(&mut taking.told_of_the_empty_packet, true) {
            self.broke("a missing empty packet after a data phase that divides by the packet");
        }
    }

    fn incomplete(&mut self, running: Running, taking: &Taking) {
        self.undo(&taking.job);
        self.answer(running, Err(INCOMPLETE));
    }

    /// Lays out what the phone gives, as the fault wants it.
    fn answer(&mut self, mut running: Running, answer: Answer) {
        let fault = running.cued.fault.take();
        if matches!(fault, Some(Fault::Silent { .. })) {
            // The answer is as good as held for ever: a gate is still come to, a token still cancelled.
            self.silent = true;
            running.cued.cancel_those_due(0);
            self.running = Some(running);
            return;
        }
        let mut done = matches!(fault, None | Some(Fault::Malformed { .. }));
        let (code, Given { data, mut parameters }) = match answer {
            Ok(given) => (OK, given),
            Err(code) => (code, Given::default()),
        };
        if let Some(Fault::PutsElsewhere { storage, parent, handle }) = fault {
            for (parameter, said) in parameters.iter_mut().zip([storage, parent, handle]) {
                done |= said.is_some_and(|said| said != *parameter);
                *parameter = said.unwrap_or(*parameter);
            }
        }
        let malformed = matches!(fault, Some(Fault::Malformed { .. }));
        let mut wrong_number = malformed;
        let mut row = VecDeque::new();
        let mut total = 0;
        if let Some(mut part) = data {
            if matches!(fault, Some(Fault::TrailingBytes { .. })) {
                let mut bytes = part.read(0, u64::MAX);
                bytes.extend([1, 0, 0, 0]);
                done = true;
                part = Part::bytes(bytes);
            }
            let mut length = part.length + HEADER as u64;
            if malformed && running.operation.gives_a_count() {
                part = Part::bytes(four_more(part.read(0, u64::MAX)));
                wrong_number = false;
            } else if malformed {
                length += 4;
                // A length of all ones says no number that could be wrong.
                wrong_number = length >= u64::from(ALL);
            }
            let cut = matches!(fault, Some(Fault::Ends { .. }));
            if let Some(Fault::Ends { bytes, .. }) = fault {
                done = bytes < part.length;
                part.length = part.length.min(bytes);
            }
            total = part.length;
            row.push_back(Outgoing {
                head: wire::header(DATA, running.operation.code(), running.transaction, length),
                head_alone: self.habits.splits_headers,
                part: Some(part),
                at: 0,
                ends_short: self.habits.empty_packets || cut,
            });
        }
        let number = if wrong_number { running.transaction.wrapping_add(1) } else { running.transaction };
        row.push_back(Outgoing::response(wire::response(code, number, &parameters)));
        if !running.operation.takes_data() {
            running.cued.cancel_those_due(0);
            // An unplug waits for the bytes to pass.
            if matches!(fault, Some(Fault::UnplugAfter { .. })) {
                running.cued.fault.clone_from(&fault);
                done = true;
            }
        }
        self.wasted.extend(fault.filter(|_| !done).map(|fault| format!("{fault:?} changed nothing")));
        self.running = Some(Running { stage: Stage::Giving { row, total }, ..running });
    }

    /// The gate the answer waits at, once it is ready.
    pub(super) fn gate(&mut self) -> Option<Arc<Gate>> {
        let running = self.running.as_mut().filter(|running| matches!(running.stage, Stage::Giving { .. }))?;
        let gate = running.cued.gate.take()?.upgrade();
        if gate.is_none() {
            self.wasted.push(format!("hold_at {:?}: the test let go of its gate before", running.operation));
        }
        gate
    }

    /// One transfer to the host: whole packets until the buffer is full or a short one came.
    pub(super) fn give(&mut self, into: &mut [u8]) -> Result<usize, UsbError> {
        let (length, packet) = (into.len(), self.packet);
        if length == 0 || !length.is_multiple_of(packet) {
            self.broke(format!("a buffer of {length} bytes, no multiple of the packet"));
            return Err(UsbError::Failed);
        }
        if let Some(before) = self.under_way.filter(|before| *before != length) {
            self.broke(format!("a buffer of {length} bytes while one of {before} is under way"));
            return Err(UsbError::Failed);
        }
        self.under_way = Some(length);
        if self.silent {
            return Err(UsbError::TimedOut);
        }
        let Some(mut running) = self.running.take() else { return Err(UsbError::TimedOut) };
        if let Stage::Taking(taking) = &mut running.stage
            && taking.waits_for_the_empty_packet(running.passed)
        {
            self.tell_of_the_empty_packet(taking);
        }
        let ready = !running.ignores && running.cued.polls == 0;
        let Stage::Giving { row, total } = &mut running.stage else {
            self.running = Some(running);
            return Err(UsbError::TimedOut);
        };
        if !ready {
            running.cued.slowed |= running.cued.polls > 0;
            running.cued.polls = running.cued.polls.saturating_sub(1);
            self.running = Some(running);
            return Err(UsbError::TimedOut);
        }

        let mut filled = 0;
        while let Some(next) = row.front_mut().filter(|_| filled < length) {
            let came = next.give(&mut into[filled..], packet);
            filled += came.length;
            running.passed += came.data;
            if came.ended {
                row.pop_front();
            }
            if came.short {
                break;
            }
        }
        self.under_way = None;
        let (over, total) = (row.is_empty(), *total);
        if running.operation.gives_data() {
            running.cued.cancel_those_due(running.passed);
        }
        let passed = running.passed;
        let gone_after = running.cued.ends_after().filter(|_| running.cued.unplugs()).map(|bytes| bytes.min(total));
        let gone = gone_after.filter(|limit| passed >= *limit);
        if gone.is_some() {
            running.cued.fault_is_done();
        }
        if over {
            self.wasted.extend(running.unused_cues());
        } else {
            self.running = Some(running);
        }
        if let Some(limit) = gone {
            self.leave_by_itself();
            if passed > limit {
                return Err(UsbError::Gone);
            }
        }
        Ok(filled)
    }

    /// The cancel request for `transaction`.
    pub(super) fn cancel(&mut self, transaction: u32) -> Result<(), UsbError> {
        if self.silent {
            return Err(UsbError::TimedOut);
        }
        // Of a transaction whose link was dropped nobody knows the number any more.
        let is_meant = |running: &&mut Running| running.transaction == transaction || self.is_in_the_middle;
        let Some(running) = self.running.as_mut().filter(is_meant) else {
            return Ok(());
        };
        if self.habits.ignores_cancel {
            running.ignores = true;
            self.unused.remove(NO_CANCEL);
        } else {
            self.cut();
            self.busy = self.habits.busy_answers;
        }
        Ok(())
    }

    pub(super) fn status(&mut self) -> Result<u16, UsbError> {
        if self.silent {
            return Err(UsbError::TimedOut);
        }
        if self.running.as_ref().is_some_and(|running| running.ignores) {
            return Ok(BUSY);
        }
        let busy = self.busy > 0;
        self.busy = self.busy.saturating_sub(1);
        if busy { Ok(BUSY) } else { Ok(OK) }
    }

    pub(super) fn clear_halts(&mut self) {
        self.under_way = None;
        if let Some(Running { stage, .. }) = &mut self.running
            && let Stage::Halted(response) = stage
        {
            let row = VecDeque::from([Outgoing::response(std::mem::take(response))]);
            *stage = Stage::Giving { row, total: 0 };
        }
    }

    /// Ends the running transaction where it is, without a response.
    pub(super) fn cut(&mut self) {
        self.is_in_the_middle = false;
        let Some(running) = self.running.take() else { return };
        self.wasted.extend(running.unused_cues());
        if let Stage::Taking(taking) = running.stage {
            self.undo(&taking.job);
        }
    }
}

/// The first count, 4 larger.
fn four_more(mut bytes: Vec<u8>) -> Vec<u8> {
    if let Some(count) = bytes.first_chunk_mut::<4>() {
        *count = u32::from_le_bytes(*count).saturating_add(4).to_le_bytes();
    }
    bytes
}
