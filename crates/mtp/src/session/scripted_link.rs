//! A link with a script, in place of a phone.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use commander_core::{UsbError, UsbLink};

use crate::codec::Decoder;
use crate::codes::OK;
use crate::container::{Container, ContainerKind, HEADER, Payload};

/// One transfer from the phone.
pub(crate) enum Transfer {
    /// One longer than the buffer it is received into is handed out in parts.
    Bytes(Vec<u8>),
    Fails(UsbError),
}

type Answer = Box<dyn FnMut(u16, u32, &[u32]) -> Vec<Transfer> + Send>;
type Taken = Box<dyn FnMut(u16, u32, &[u32], &[u8]) -> Vec<Transfer> + Send>;

/// The data on its way to the phone.
struct Phase {
    bytes: Vec<u8>,
    length: u64,
}

/// What was sent after the first command, counted and not kept.
#[derive(Debug, Default)]
pub(crate) struct Counted {
    pub(crate) bytes: u64,
    /// The length of the last transfer.
    pub(crate) last: usize,
    pub(crate) header: Option<(Container, Payload)>,
}

/// A link with a script: what was sent is kept, what is received comes from the script or from `answer`.
///
/// As on the real one, a receive that timed out stays under way: the next must have its length, or is `Failed`.
pub(crate) struct ScriptedLink {
    pub(crate) sent: Vec<Vec<u8>>,
    /// The limit of every send.
    pub(crate) send_limits: Vec<Duration>,
    /// The length of every buffer given to `receive`, and the limit.
    pub(crate) received: Vec<(usize, Duration)>,
    /// The transactions of the cancel requests.
    pub(crate) cancelled: Vec<u32>,
    /// What the next cancel requests answer; taken when none is left.
    pub(crate) cancels: VecDeque<Result<(), UsbError>>,
    /// What the next status requests answer; `OK` when none is left.
    pub(crate) statuses: VecDeque<Result<u16, UsbError>>,
    pub(crate) statuses_asked: usize,
    /// Run at each status request.
    pub(crate) at_status: Option<Box<dyn FnMut() + Send>>,
    pub(crate) halts_cleared: usize,
    /// For `counting`: the data sent, which `sent` leaves out.
    pub(crate) counted: Option<Counted>,
    packet: usize,
    transfers: VecDeque<Transfer>,
    pending: Option<usize>,
    answer: Option<Answer>,
    taken: Option<Taken>,
    last_command: (u16, u32, Vec<u32>),
    phase: Option<Phase>,
}

impl ScriptedLink {
    pub(crate) fn new(packet: usize, transfers: Vec<Transfer>) -> Self {
        Self {
            sent: Vec::new(),
            send_limits: Vec::new(),
            received: Vec::new(),
            cancelled: Vec::new(),
            cancels: VecDeque::new(),
            statuses: VecDeque::new(),
            statuses_asked: 0,
            at_status: None,
            halts_cleared: 0,
            counted: None,
            packet,
            transfers: transfers.into(),
            pending: None,
            answer: None,
            taken: None,
            last_command: (0, 0, Vec::new()),
            phase: None,
        }
    }

    /// Asks `answer(op, transaction, params)` for the transfers after each command.
    pub(crate) fn answering(
        packet: usize,
        answer: impl FnMut(u16, u32, &[u32]) -> Vec<Transfer> + Send + 'static,
    ) -> Self {
        Self { answer: Some(Box::new(answer)), ..Self::new(packet, Vec::new()) }
    }

    /// Asks `taken(op, transaction, params, data)` for the transfers after each whole data phase sent to the phone.
    #[cfg(not(debug_assertions))]
    pub(crate) fn taking(self, taken: impl FnMut(u16, u32, &[u32], &[u8]) -> Vec<Transfer> + Send + 'static) -> Self {
        Self { taken: Some(Box::new(taken)), ..self }
    }

    /// Every transfer after the first is counted and not kept, for a file larger than the memory.
    pub(crate) fn counting(packet: usize, transfers: Vec<Transfer>) -> Self {
        Self { counted: Some(Counted::default()), ..Self::new(packet, transfers) }
    }

    /// The longest buffer given to `receive`.
    pub(crate) fn longest_buffer(&self) -> usize {
        self.received.iter().map(|(length, _)| *length).max().unwrap_or(0)
    }

    /// Keeps the data a phone with `taken` is sent, and answers it when it is whole.
    fn take(&mut self, bytes: &[u8]) {
        let Some(taken) = &mut self.taken else { return };
        let mut phase = match self.phase.take() {
            Some(mut phase) => {
                phase.bytes.extend_from_slice(bytes);
                phase
            }
            None => match Container::read(bytes) {
                Ok((Container { kind: ContainerKind::Data, .. }, Payload::Known(length))) => {
                    Phase { bytes: bytes[HEADER..].to_vec(), length }
                }
                // The empty transfer after a phase that filled its packets.
                _ => return,
            },
        };
        if phase.bytes.len() as u64 >= phase.length {
            let (op, transaction, params) = &self.last_command;
            self.transfers.extend(taken(*op, *transaction, params, &std::mem::take(&mut phase.bytes)));
        } else {
            self.phase = Some(phase);
        }
    }

    /// The operation, the transaction and the parameters of each command sent.
    pub(crate) fn commands(&self) -> Vec<(u16, u32, Vec<u32>)> {
        self.sent.iter().filter_map(|bytes| command(bytes)).collect()
    }
}

fn command(bytes: &[u8]) -> Option<(u16, u32, Vec<u32>)> {
    let (container, _) = Container::read(bytes).ok()?;
    let mut decoder = Decoder::new(bytes.get(HEADER..)?);
    let params = std::iter::from_fn(|| decoder.u32().ok()).collect();
    (container.kind == ContainerKind::Command).then_some((container.code, container.transaction, params))
}

impl UsbLink for ScriptedLink {
    fn packet(&self) -> usize {
        self.packet
    }

    fn send(&mut self, bytes: &[u8], limit: Duration) -> Result<(), UsbError> {
        self.send_limits.push(limit);
        if let Some(counted) = self.counted.as_mut().filter(|_| !self.sent.is_empty()) {
            if counted.header.is_none() {
                counted.header = Container::read(bytes).ok();
            }
            counted.bytes += bytes.len() as u64;
            counted.last = bytes.len();
            return Ok(());
        }
        self.sent.push(bytes.to_vec());
        match command(bytes).filter(|_| self.phase.is_none()) {
            Some((op, transaction, params)) => {
                if let Some(answer) = &mut self.answer {
                    self.transfers.extend(answer(op, transaction, &params));
                }
                self.last_command = (op, transaction, params);
            }
            None => self.take(bytes),
        }
        Ok(())
    }

    fn receive(&mut self, into: &mut [u8], limit: Duration) -> Result<usize, UsbError> {
        self.received.push((into.len(), limit));
        if self.pending.is_some_and(|length| length != into.len()) || !into.len().is_multiple_of(self.packet) {
            return Err(UsbError::Failed);
        }
        self.pending = None;
        match self.transfers.pop_front() {
            None | Some(Transfer::Fails(UsbError::TimedOut)) => {
                self.pending = Some(into.len());
                Err(UsbError::TimedOut)
            }
            Some(Transfer::Fails(error)) => Err(error),
            Some(Transfer::Bytes(mut bytes)) => {
                if bytes.len() > into.len() {
                    self.transfers.push_front(Transfer::Bytes(bytes.split_off(into.len())));
                }
                into[..bytes.len()].copy_from_slice(&bytes);
                Ok(bytes.len())
            }
        }
    }

    fn cancel(&mut self, transaction: u32, _limit: Duration) -> Result<(), UsbError> {
        self.cancelled.push(transaction);
        self.phase = None;
        self.cancels.pop_front().unwrap_or(Ok(()))
    }

    fn status(&mut self, _limit: Duration) -> Result<u16, UsbError> {
        self.statuses_asked += 1;
        if let Some(act) = &mut self.at_status {
            act();
        }
        self.statuses.pop_front().unwrap_or(Ok(OK))
    }

    fn clear_halts(&mut self) -> Result<(), UsbError> {
        self.pending = None;
        self.halts_cleared += 1;
        Ok(())
    }
}

/// A link for a session and for the test that looks at it meanwhile and afterwards.
#[derive(Clone)]
pub(crate) struct SharedLink(Arc<Mutex<ScriptedLink>>);

impl SharedLink {
    pub(crate) fn new(link: ScriptedLink) -> Self {
        Self(Arc::new(Mutex::new(link)))
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, ScriptedLink> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the session has dropped its link.
    pub(crate) fn is_let_go(&self) -> bool {
        Arc::strong_count(&self.0) == 1
    }
}

impl UsbLink for SharedLink {
    fn packet(&self) -> usize {
        self.lock().packet()
    }

    fn send(&mut self, bytes: &[u8], limit: Duration) -> Result<(), UsbError> {
        self.lock().send(bytes, limit)
    }

    fn receive(&mut self, into: &mut [u8], limit: Duration) -> Result<usize, UsbError> {
        self.lock().receive(into, limit)
    }

    fn cancel(&mut self, transaction: u32, limit: Duration) -> Result<(), UsbError> {
        self.lock().cancel(transaction, limit)
    }

    fn status(&mut self, limit: Duration) -> Result<u16, UsbError> {
        self.lock().status(limit)
    }

    fn clear_halts(&mut self) -> Result<(), UsbError> {
        self.lock().clear_halts()
    }
}

/// Gives `link` to `work`, as a session takes it, and puts it back: all of `work` must have let go of it.
pub(crate) fn lent<T>(link: &mut ScriptedLink, work: impl FnOnce(Box<dyn UsbLink>) -> T) -> T {
    let packet = link.packet();
    let shared = SharedLink::new(std::mem::replace(link, ScriptedLink::new(packet, Vec::new())));
    let done = work(Box::new(shared.clone()));
    assert!(shared.is_let_go(), "somebody still holds the link");
    std::mem::swap(link, &mut shared.lock());
    done
}

/// The bytes of a container of the phone's: its header, then `payload`.
pub(crate) fn container(kind: ContainerKind, code: u16, transaction: u32, payload: &[u8]) -> Vec<u8> {
    let header = Container { kind, code, transaction }.header(payload.len() as u64);
    [&header, payload].concat()
}

/// The answer `code` with `params`.
pub(crate) fn answered(code: u16, transaction: u32, params: &[u32]) -> Transfer {
    let payload: Vec<u8> = params.iter().flat_map(|param| param.to_le_bytes()).collect();
    Transfer::Bytes(container(ContainerKind::Response, code, transaction, &payload))
}
