//! A client by hand: every byte it sends is written here, none by the fake's own encoder.

use std::ops::Deref;
use std::time::Duration;

use commander_core::{UsbBus, UsbError, UsbEvents, UsbLink};

use crate::{FakePhone, FakeUsbBus, Node, PhoneOperation as Op, phone_byte};

/// The first storage of every fake.
pub(super) const STORAGE: u32 = 0x0001_0001;
/// The root as a parent, for a listing and a send.
pub(super) const ROOT: u32 = 0xFFFF_FFFF;
pub(super) const OK: u16 = 0x2001;
pub(super) const REFUSED: u16 = 0x2002;
pub(super) const NAME: u32 = 0xDC07;
pub(super) const SIZE: u32 = 0xDC04;
pub(super) const NOW: Duration = Duration::ZERO;

/// A response: its code and its parameters.
pub(super) type Answer = (u16, Vec<u32>);

/// A phone that asks `assert_kept` in the test's own thread when the test is done with it.
pub(super) struct Kept(FakePhone);

impl Deref for Kept {
    type Target = FakePhone;

    fn deref(&self) -> &FakePhone {
        &self.0
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.0.assert_kept();
        }
    }
}

pub(super) struct Hand {
    pub(super) bus: FakeUsbBus,
    pub(super) phone: Kept,
    pub(super) link: Box<dyn UsbLink>,
    pub(super) events: Box<dyn UsbEvents>,
    pub(super) transaction: u32,
}

/// A phone with `DCIM` (1) and `DCIM/a.jpg` (2, 3 bytes), 1 000 000 bytes with 999 997 of them free.
pub(super) fn phone() -> FakePhone {
    with(&[Node::Folder("DCIM"), Node::File("DCIM/a.jpg", 3)])
}

pub(super) fn with(nodes: &[Node<'_>]) -> FakePhone {
    FakePhone::new("My phone").with_storage("Internal", 999_997, 1_000_000, nodes)
}

/// The bytes of the file that got `handle` when `My phone` was made.
pub(super) fn made(handle: u32, length: u64) -> Vec<u8> {
    (0..length).map(|offset| phone_byte("My phone", handle, offset)).collect()
}

impl Hand {
    /// Plugged in and claimed, without a session.
    pub(super) fn claiming(phone: &FakePhone) -> Self {
        Self::claiming_on(FakeUsbBus::new().with(phone), phone)
    }

    pub(super) fn claiming_on(bus: FakeUsbBus, phone: &FakePhone) -> Self {
        let id = bus.phones()[0].id;
        let (link, events) = bus.open(id).unwrap();
        Self { bus, phone: Kept(phone.clone()), link, events, transaction: 0 }
    }

    /// Plugged in, claimed, the session open.
    pub(super) fn opened(phone: &FakePhone) -> Self {
        let mut hand = Self::claiming(phone);
        assert_eq!(hand.open_session(), (OK, vec![]));
        hand
    }

    /// Claims the phone again, the numbers from the start.
    pub(super) fn claimed_again(self) -> Self {
        let Self { bus, phone, link, events, .. } = self;
        drop((link, events));
        Self::claiming_on(bus, &phone)
    }

    pub(super) fn open_session(&mut self) -> Answer {
        self.command_as(0, Op::OpenSession, &[1]).unwrap();
        self.transaction = 0;
        self.answer()
    }

    pub(super) fn command_as(&mut self, transaction: u32, op: Op, parameters: &[u32]) -> Result<(), UsbError> {
        let payload: Vec<u8> = parameters.iter().flat_map(|value| value.to_le_bytes()).collect();
        self.link.send(&container(1, op.code(), transaction, &payload), NOW)
    }

    /// The command with the next number.
    pub(super) fn command(&mut self, op: Op, parameters: &[u32]) -> Result<(), UsbError> {
        self.transaction += 1;
        self.command_as(self.transaction, op, parameters)
    }

    /// One transfer of the data phase's whole container, and the empty packet when it is needed.
    pub(super) fn data(&mut self, op: Op, payload: &[u8]) -> Result<(), UsbError> {
        let bytes = container(2, op.code(), self.transaction, payload);
        self.link.send(&bytes, NOW)?;
        if bytes.len().is_multiple_of(self.link.packet()) { self.link.send(&[], NOW) } else { Ok(()) }
    }

    /// One transfer of at most `length` bytes.
    pub(super) fn receive(&mut self, length: usize) -> Result<Vec<u8>, UsbError> {
        let mut bytes = vec![0; length];
        let came = self.link.receive(&mut bytes, NOW)?;
        bytes.truncate(came);
        Ok(bytes)
    }

    /// The response of the last transaction.
    pub(super) fn answer(&mut self) -> Answer {
        let bytes = self.receive(self.link.packet()).unwrap();
        self.read_answer(&bytes)
    }

    fn read_answer(&self, bytes: &[u8]) -> Answer {
        assert_eq!((u32_at(bytes, 0) as usize, u16_at(bytes, 4)), (bytes.len(), 3), "{bytes:02X?}");
        assert_eq!(u32_at(bytes, 8), self.transaction);
        (u16_at(bytes, 6), bytes[12..].chunks(4).map(|value| u32_at(value, 0)).collect())
    }

    pub(super) fn ask(&mut self, op: Op, parameters: &[u32]) -> Answer {
        self.command(op, parameters).unwrap();
        self.answer()
    }

    /// The data of an operation for the host and its response; no data when it was refused.
    pub(super) fn read(&mut self, op: Op, parameters: &[u32]) -> (Vec<u8>, Answer) {
        self.command(op, parameters).unwrap();
        let (bytes, length) = self.phase();
        assert_eq!(length as usize, bytes.len() + 12, "the header's length");
        (bytes, self.answer())
    }

    /// The data phase as it comes: its payload, and the length its header says.
    pub(super) fn phase(&mut self) -> (Vec<u8>, u32) {
        let packet = self.link.packet();
        let mut bytes = self.receive(packet).unwrap();
        assert_eq!(u16_at(&bytes, 4), 2, "data: {bytes:02X?}");
        let mut came = bytes.len();
        while came == packet {
            let more = self.receive(packet).unwrap();
            came = more.len();
            bytes.extend(more);
        }
        (bytes[12..].to_vec(), u32_at(&bytes, 0))
    }

    pub(super) fn write(&mut self, op: Op, parameters: &[u32], payload: &[u8]) -> Answer {
        self.command(op, parameters).unwrap();
        self.data(op, payload).unwrap();
        self.answer()
    }

    /// `SendObjectInfo` in the first storage.
    pub(super) fn announce(&mut self, parent: u32, name: &str, size: u32, date: &str) -> Answer {
        self.write(Op::SendObjectInfo, &[STORAGE, parent], &object_info(0x3000, size, name, date))
    }

    /// Both steps of a send, without a date; the answer of the last one and the new handle.
    pub(super) fn send_file(&mut self, parent: u32, name: &str, bytes: &[u8]) -> (u16, u32) {
        let (code, parameters) = self.announce(parent, name, u32::try_from(bytes.len()).unwrap(), "");
        if code != OK {
            return (code, 0);
        }
        (self.write(Op::SendObject, &[], bytes).0, parameters[2])
    }

    pub(super) fn rename(&mut self, handle: u32, name: &str) -> u16 {
        self.write(Op::SetPropertyValue, &[handle, NAME], &string(name)).0
    }

    pub(super) fn handles(&mut self, parent: u32) -> Vec<u32> {
        let (bytes, answer) = self.read(Op::GetObjectHandles, &[STORAGE, 0, parent]);
        assert_eq!(answer.0, OK);
        bytes[4..].chunks(4).map(|value| u32_at(value, 0)).collect()
    }

    pub(super) fn whole(&mut self, handle: u32) -> Vec<u8> {
        let (bytes, answer) = self.read(Op::GetObject, &[handle]);
        assert_eq!(answer.0, OK);
        bytes
    }

    /// The event that is queued, its code and its parameter.
    pub(super) fn event(&mut self) -> Option<(u16, u32)> {
        let bytes = self.events.next(NOW).unwrap()?;
        assert_eq!((bytes.len(), u32_at(&bytes, 0), u16_at(&bytes, 4), u32_at(&bytes, 8)), (16, 16, 4, 0));
        Some((u16_at(&bytes, 6), u32_at(&bytes, 12)))
    }

    /// The test broke no rule, and all it asked of the phone happened.
    pub(super) fn kept_the_rules(&self) {
        self.phone.assert_kept();
    }
}

pub(super) fn container(kind: u16, code: u16, transaction: u32, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len() + 12).unwrap();
    let mut bytes = length.to_le_bytes().to_vec();
    bytes.extend(kind.to_le_bytes());
    bytes.extend(code.to_le_bytes());
    bytes.extend(transaction.to_le_bytes());
    bytes.extend(payload);
    bytes
}

/// The dataset a client sends to announce an object.
pub(super) fn object_info(format: u16, size: u32, name: &str, date: &str) -> Vec<u8> {
    let mut bytes = vec![0; 4];
    bytes.extend(format.to_le_bytes());
    bytes.extend([0; 2]);
    bytes.extend(size.to_le_bytes());
    bytes.extend([0; 40]);
    bytes.extend(string(name));
    bytes.push(0);
    bytes.extend(string(date));
    bytes.push(0);
    bytes
}

pub(super) fn string(text: &str) -> Vec<u8> {
    if text.is_empty() {
        return vec![0];
    }
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let mut bytes = vec![u8::try_from(units.len()).unwrap()];
    bytes.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    bytes
}

pub(super) fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}

pub(super) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}
