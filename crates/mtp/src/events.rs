//! What a phone says by itself.

use crate::codec::Decoder;
use crate::codes::{OBJECT_ADDED, OBJECT_CHANGED, OBJECT_REMOVED, STORAGE_ADDED, STORAGE_CHANGED, STORAGE_REMOVED};
use crate::container::{Container, ContainerKind, HEADER, Payload};
use crate::datasets::Handle;

/// An event of a phone's. It is a hint: one may come late, or never.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PhoneEvent {
    Added(Handle),
    Removed(Handle),
    Changed(Handle),
    /// A storage came, left or has another space.
    Storages,
    /// One the client does nothing for.
    Other,
}

/// The longest event: its header and three parameters.
pub(crate) const LONGEST_EVENT: usize = HEADER + 3 * 4;
/// The bytes of a header that tell an event: its length, its kind and its code.
const TELLING: usize = 8;

/// Reads the events out of one transfer after another: those that fill their packets come joined, and the last of them
/// may go on in the next transfer.
#[derive(Debug, Default)]
pub(crate) struct EventReader {
    /// The start of an event whose end did not come yet.
    start: Vec<u8>,
}

impl EventReader {
    /// Every event that `transfer` ends, in order. Bytes that are no event are left out with all after them, as nothing
    /// tells where the next one begins: an event is a hint, a bad one never ends a session.
    pub(crate) fn read(&mut self, transfer: &[u8]) -> Vec<PhoneEvent> {
        let mut bytes = std::mem::take(&mut self.start);
        if length_of(transfer).is_some_and(|length| length <= transfer.len()) {
            // A whole event: the end of the one before was lost.
            bytes.clear();
        }
        bytes.extend_from_slice(transfer);
        let (mut events, mut left) = (Vec::new(), bytes.as_slice());
        while let Some(length) = length_of(left) {
            let Some((event, after)) = left.split_at_checked(length) else {
                self.start = left.to_vec();
                break;
            };
            events.extend(decode_event(event));
            left = after;
        }
        events
    }
}

/// The length that the event at the start of `bytes` says; `None` when no event begins there.
fn length_of(bytes: &[u8]) -> Option<usize> {
    let mut header = Decoder::new(bytes.get(..TELLING)?);
    let length = usize::try_from(header.u32().ok()?).ok()?;
    let is_event = header.u16().ok()? == ContainerKind::Event as u16;
    (is_event && (HEADER..=LONGEST_EVENT).contains(&length)).then_some(length)
}

/// `None` for bytes that are no event. Those after the event are left out.
fn decode_event(bytes: &[u8]) -> Option<PhoneEvent> {
    let (container, payload) = Container::read(bytes).ok()?;
    let Payload::Known(length) = payload else { return None };
    let parameters = Decoder::new(bytes.get(HEADER..)?).bytes(usize::try_from(length).ok()?).ok()?;
    if container.kind != ContainerKind::Event {
        return None;
    }
    let handle = || Handle::new(Decoder::new(parameters).u32().ok()?);
    match container.code {
        OBJECT_ADDED => handle().map(PhoneEvent::Added),
        OBJECT_REMOVED => handle().map(PhoneEvent::Removed),
        OBJECT_CHANGED => handle().map(PhoneEvent::Changed),
        STORAGE_ADDED | STORAGE_REMOVED | STORAGE_CHANGED => Some(PhoneEvent::Storages),
        _ => Some(PhoneEvent::Other),
    }
}

#[cfg(test)]
mod tests {
    use crate::container::{Container, ContainerKind};

    fn event(code: u16, payload: &[u8]) -> Vec<u8> {
        let header = Container { kind: ContainerKind::Event, code, transaction: 0 }.header(payload.len() as u64);
        [&header, payload].concat()
    }

    mod negative {
        use commander_testing::hex_fixture;

        use super::event;
        use crate::events::{EventReader, decode_event};

        #[test]
        fn what_is_no_event_never_hides_the_next_transfer() {
            let good = event(0x4002, &[7, 0, 0, 0]);
            let mut endless = good.clone();
            endless[..4].fill(0xFF);
            let cut = event(0x4002, &[8, 0, 0, 0])[..12].to_vec();
            for (case, bytes) in [
                ("nothing", Vec::new()),
                ("a length of all ones", endless),
                ("another kind", hex_fixture("response-ok").unwrap()),
                ("half a header", good[..6].to_vec()),
                ("an event whose end never comes", cut),
            ] {
                let mut reader = EventReader::default();
                assert_eq!(reader.read(&bytes), [], "{case}");
                assert_eq!(reader.read(&good).len(), 1, "{case}");
            }
        }

        #[test]
        fn an_event_without_its_handle_does_not_hide_the_one_joined_to_it() {
            let whole = event(0x4002, &[7, 0, 0, 0]);
            for bad in [event(0x4007, &[]), event(0x4007, &[0, 0, 0, 0])] {
                assert_eq!(EventReader::default().read(&[bad, whole.clone()].concat()).len(), 1);
            }
        }

        #[test]
        fn a_bad_event_is_none() {
            let whole = event(0x4002, &[7, 0, 0, 0]);
            for length in 0..whole.len() {
                assert_eq!(decode_event(&whole[..length]), None, "{length} bytes");
            }
            let mut endless = whole.clone();
            endless[..4].fill(0xFF);
            for (case, bytes) in [
                ("a length of all ones", endless),
                ("another kind", hex_fixture("response-ok").unwrap()),
                ("no handle", event(0x4002, &[])),
                ("a handle cut short", event(0x4003, &[7, 0])),
                ("no handle, and the next event", [event(0x4007, &[]), whole.clone()].concat()),
                ("half a handle, and the next event", [event(0x4007, &[7, 0]), whole].concat()),
                ("a handle that can be none", event(0x4002, &[0, 0, 0, 0])),
                ("every handle", event(0x4003, &[0xFF; 4])),
            ] {
                assert_eq!(decode_event(&bytes), None, "{case}");
            }
        }
    }

    mod positive {
        use commander_core::UsbBus;
        use commander_testing::{FakePhone, FakeUsbBus, Node};

        use super::event;
        use crate::datasets::Handle;
        use crate::events::{EventReader, PhoneEvent, decode_event};

        #[test]
        fn joined_events_are_all_read_however_the_transfers_cut_them() {
            let numbers = 1..=5_u32;
            let all: Vec<u8> = numbers.clone().flat_map(|number| event(0x4007, &number.to_le_bytes())).collect();
            for room in [8, 16, 24, 32, 80] {
                let mut reader = EventReader::default();
                let read: Vec<_> = all.chunks(room).flat_map(|transfer| reader.read(transfer)).collect();
                let expected: Vec<_> =
                    numbers.clone().map(|number| PhoneEvent::Changed(Handle::new(number).unwrap())).collect();
                assert_eq!(read, expected, "{room}");
            }
        }

        #[test]
        fn each_event_is_read() {
            let seven = Handle::new(7).unwrap();
            for (code, read) in [
                (0x4002, PhoneEvent::Added(seven)),
                (0x4003, PhoneEvent::Removed(seven)),
                (0x4004, PhoneEvent::Storages),
                (0x4005, PhoneEvent::Storages),
                (0x4007, PhoneEvent::Changed(seven)),
                (0x400C, PhoneEvent::Storages),
                (0x4008, PhoneEvent::Other),
                (0xC801, PhoneEvent::Other),
            ] {
                let bytes = event(code, &[7, 0, 0, 0]);
                assert_eq!(decode_event(&bytes), Some(read), "{code:#06x}");
                let joined = [bytes, event(0x4002, &[8, 0, 0, 0])].concat();
                assert_eq!(decode_event(&joined), Some(read), "{code:#06x} and another after it");
            }
        }

        #[test]
        fn the_events_of_a_phone_are_read() {
            let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &[Node::File("a.jpg", 3)]);
            let bus = FakeUsbBus::new().with(&phone);
            let (link, mut events) = bus.open(bus.phones()[0].id).unwrap();
            phone.add_on_phone("Internal", Node::File("b.jpg", 3));
            phone.rename_on_phone("Internal/a.jpg", "c.jpg");
            phone.remove_on_phone("Internal/c.jpg");

            let mut next = || decode_event(&events.next(std::time::Duration::ZERO).unwrap().unwrap());
            let (first, second) = (Handle::new(1).unwrap(), Handle::new(2).unwrap());
            assert_eq!(next(), Some(PhoneEvent::Added(second)));
            assert_eq!(next(), Some(PhoneEvent::Changed(first)));
            assert_eq!(next(), Some(PhoneEvent::Removed(first)));
            drop(link);
            phone.assert_kept();
        }
    }
}
