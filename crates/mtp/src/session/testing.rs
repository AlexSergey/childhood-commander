//! What only a test build asks of a session: the probes measure on it, the tests look inside it.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use commander_core::{CancelToken, UsbBus, UsbLink};
use commander_testing::{FakePhone, FakeUsbBus, Node, PhoneOperation, phone_byte};

use super::limits::Cut;
use super::queue::Queue;
use super::wire::Wire;
use super::{Epochs, Flow, Notice, Notify, Session, SessionEnd, Turn, opening};
use crate::codes::Op;
use crate::datasets::{DeviceInfo, Handle, NewObject};
use crate::error::MtpError;

/// A guard against a hang, never a timing assumption.
const GUARD: Duration = Duration::from_secs(10);

impl Session {
    /// A session on a link nothing was asked on yet: what opens it is asked, and measured, in its turn.
    pub(crate) fn unopened(link: Box<dyn UsbLink>) -> Self {
        let nothing =
            DeviceInfo { operations: Vec::new(), events: Vec::new(), maker: String::new(), model: String::new() };
        Self::of(Wire::new(link), nothing, Epochs::default().next(), Box::new(|_| {}))
    }

    /// One turn that nobody cancels on a link of its own, which is dropped after it; nothing is asked but by `work`.
    pub(crate) fn alone<T>(
        link: Box<dyn UsbLink>,
        work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>,
    ) -> Result<T, MtpError> {
        Self::unopened(link).turn(&CancelToken::new(), work)
    }

    /// Returns once `count` callers wait for the turn.
    pub(crate) fn until_waiting(&self, count: u64) {
        self.until(|queue| queue.waiting() == count);
    }

    /// Returns once nobody has the turn and nobody waits for it.
    pub(crate) fn until_free(&self) {
        self.until(Queue::is_free);
    }

    /// Does `work` while nobody can get the turn, or be told that it is taken.
    pub(crate) fn standing_still<T>(&self, work: impl FnOnce() -> T) -> T {
        let queue = self.lock();
        let done = work();
        drop(queue);
        done
    }

    /// Returns once the session is over.
    pub(super) fn until_over(&self) {
        self.until(|queue| queue.end.is_some());
    }

    fn until(&self, there: impl Fn(&Queue) -> bool) {
        let waited = self.changed.wait_timeout_while(self.lock(), GUARD, |queue| !there(queue));
        assert!(!waited.unwrap_or_else(PoisonError::into_inner).1.timed_out(), "it never came to that");
    }
}

/// What a probe needs of a turn beside its questions: it measures how a phone goes on where the app would not.
impl Turn<'_> {
    /// The same turn, for a value that owns one.
    pub(crate) fn lent(&mut self) -> Turn<'_> {
        Turn::new(self.wire, self.watch)
    }

    /// What the session ends with as it stands now.
    pub(crate) fn end_now(&self) -> Option<SessionEnd> {
        self.wire.end
    }

    /// Asks on, as if the last error were no end.
    pub(crate) fn forget_the_end(&mut self) {
        self.wire.end = None;
    }

    /// Brings the phone back from whatever was sent last.
    pub(crate) fn recover(&mut self) -> Result<(), MtpError> {
        self.go_on_again()
    }

    /// `ask`, whatever the operation, with the plain error: for the probes alone.
    pub(crate) fn ask_plainly(&mut self, op: Op, params: &[u32]) -> Result<[u32; 5], MtpError> {
        self.ask(op, params)
    }

    /// `write`, whatever the operation, with the plain error: for the probes alone.
    #[cfg(not(debug_assertions))]
    pub(crate) fn write_plainly(
        &mut self,
        op: Op,
        params: &[u32],
        size: u64,
        data: &mut dyn std::io::Read,
        written: &mut dyn FnMut(u64),
    ) -> Result<[u32; 5], MtpError> {
        self.write(op, params, size, data, written)
    }

    /// `read`, which a `Break` cuts whatever the operation.
    pub(crate) fn read_or_cut(
        &mut self,
        op: Op,
        params: &[u32],
        data: &mut dyn FnMut(&[u8]) -> Flow,
    ) -> Result<[u32; 5], MtpError> {
        self.read_at_most(op, params, None, data, Cut::Always)
    }

    pub(crate) fn open_session(&mut self) -> Result<(), MtpError> {
        opening::open_session(self)
    }

    pub(crate) fn close_session(&mut self) -> Result<(), MtpError> {
        opening::close_session(self)
    }
}

/// A phone that asks `assert_kept` when the test is done with it.
pub(super) struct Kept(pub(super) FakePhone);

impl Drop for Kept {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.0.assert_kept();
        }
    }
}

/// What a session told.
#[derive(Clone, Default)]
pub(super) struct Told(Arc<Mutex<Vec<Notice>>>);

impl Told {
    pub(super) fn all(&self) -> Vec<Notice> {
        self.0.lock().unwrap().clone()
    }

    pub(super) fn notify(&self) -> Notify {
        let told = self.clone();
        Box::new(move |notice| told.0.lock().unwrap().push(notice))
    }
}

/// A session with a fake phone. The fields go in this order: the phone is asked last, its client gone.
pub(super) struct Opened {
    pub(super) session: Session,
    pub(super) told: Told,
    pub(super) bus: FakeUsbBus,
    pub(super) phone: Kept,
}

impl Opened {
    pub(super) fn new(phone: FakePhone) -> Self {
        let bus = FakeUsbBus::new().with(&phone);
        let (session, told) = opened_on(&bus, &CancelToken::new());
        phone.forget_calls();
        Self { session: session.unwrap(), told, bus, phone: Kept(phone) }
    }

    /// One turn that nobody cancels.
    pub(super) fn turn<T>(&self, work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>) -> Result<T, MtpError> {
        self.session.turn(&CancelToken::new(), work)
    }

    /// The operations that came since the session was opened.
    pub(super) fn operations(&self) -> Vec<PhoneOperation> {
        self.phone.0.calls().into_iter().map(|call| call.operation).collect()
    }

    /// The phone answers a question of the same session.
    #[track_caller]
    pub(super) fn assert_goes_on(&self) {
        assert_eq!(self.session.end(), None);
        assert_eq!(self.turn(|turn| turn.read_all(Op::GetStorageIds, &[], 100)).map(drop), Ok(()));
    }

    /// The session is over, told so once, and lets its link go.
    #[track_caller]
    pub(super) fn assert_over(&self, end: SessionEnd) {
        assert_eq!((self.session.end(), self.told.all()), (Some(end), vec![Notice::Ended(end)]));
        assert_eq!(self.turn(|_| Ok(())), Err(end.error()));
        assert_eq!(self.session.turn_if_free(&CancelToken::new(), |_| Ok(())), Some(Err(end.error())));
        if let Some(phone) = self.bus.phones().first() {
            assert!(self.bus.open(phone.id).is_ok(), "the link is still held");
        }
    }
}

/// A session with the one phone of `bus`, its events dropped.
pub(super) fn opened_on(bus: &FakeUsbBus, stop: &CancelToken) -> (Result<Session, MtpError>, Told) {
    let told = Told::default();
    let (link, _events) = bus.open(bus.phones()[0].id).unwrap();
    (Session::open(link, Epochs::default().next(), stop, told.notify()), told)
}

pub(super) const STORAGE: u32 = 0x0001_0001;
/// The size of `b.bin`, more than two blocks.
pub(super) const BIG: u64 = 1_500_000;

/// `DCIM` (1), `DCIM/a.jpg` (2, 3 bytes) and `DCIM/b.bin` (3, `BIG` bytes).
pub(super) fn phone() -> FakePhone {
    let nodes = [Node::Folder("DCIM"), Node::File("DCIM/a.jpg", 3), Node::File("DCIM/b.bin", BIG)];
    FakePhone::new("One").with_storage("Internal", 1 << 33, 1 << 34, &nodes)
}

pub(super) fn handle(raw: u32) -> Handle {
    Handle::new(raw).unwrap()
}

/// The bytes of the file `handle` of `phone()`.
pub(super) fn made(handle: u32, range: std::ops::Range<u64>) -> Vec<u8> {
    range.map(|offset| phone_byte("One", handle, offset)).collect()
}

/// Announces `name`, of `size` bytes, into `DCIM`.
pub(super) fn announce(turn: &mut Turn<'_>, name: &str, size: u64) -> Result<(), MtpError> {
    let info = NewObject { name, size: Some(size), modified: None }.encode()?;
    turn.write(Op::SendObjectInfo, &[STORAGE, 1], info.len() as u64, &mut info.as_slice(), &mut |_| {}).map(drop)
}

/// The bytes of the file that is sent: none like its neighbour, across the blocks too.
pub(super) fn sent_byte(offset: u64) -> u8 {
    u8::try_from(offset % 251).unwrap()
}
