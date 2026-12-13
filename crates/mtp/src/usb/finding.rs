//! The pure rules of finding a phone: which interface is a phone's, which endpoints are its pipes, and what the
//! library's errors mean.

use commander_core::{PhoneInterface, UsbError};
use nusb::ErrorKind;
use nusb::transfer::TransferError;

/// Class, subclass and protocol of a still-image interface, the one the protocol belongs to.
const STILL_IMAGE: (u8, u8, u8) = (6, 1, 1);
/// The class of an interface only its maker knows.
const VENDOR_CLASS: u8 = 255;
/// Class, subclass and protocol of Android's debugging interface.
const DEBUGGING: (u8, u8, u8) = (255, 66, 1);
/// The text of an interface that shows files. Without it a still-image interface is a camera, or a phone that shows
/// its photos, and is left to the system.
const FILES_TEXT: &str = "MTP";
/// The bit of an endpoint's address that says "to the Mac".
const TO_THE_MAC: u8 = 0x80;

/// An interface as the system lists it, without opening the device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SeenInterface {
    pub(crate) number: u8,
    /// Class, subclass, protocol.
    pub(crate) class: (u8, u8, u8),
    pub(crate) text: Option<String>,
}

impl SeenInterface {
    fn shows_files(&self) -> bool {
        (self.class == STILL_IMAGE || self.class.0 == VENDOR_CLASS) && self.text.as_deref() == Some(FILES_TEXT)
    }
}

/// What a device with these interfaces shows; `None` when it is no phone to us.
pub(crate) fn shows(interfaces: &[SeenInterface]) -> Option<PhoneInterface> {
    if let Some(files) = interfaces.iter().find(|interface| interface.shows_files()) {
        return Some(PhoneInterface::Files { number: files.number });
    }
    interfaces.iter().any(|interface| interface.class == DEBUGGING).then_some(PhoneInterface::Debugging)
}

/// The texts of a device, as the system lists it without opening it: the serial number, the maker, the model.
pub(crate) type Texts = [Option<String>; 3];

/// A device where it stands on the bus. No `Debug`: it holds the serial number.
#[derive(Clone)]
pub(crate) struct SeenDevice {
    pub(crate) bus: String,
    /// The ports from the Mac to it; that of a hub is the beginning of the ports of all that hangs on it.
    pub(crate) ports: Vec<u8>,
    pub(crate) texts: Texts,
}

/// The texts that are the device's own, `all` being every device of the same list.
///
/// For a text a device does not have the library gives that of the nearest device above it, so a phone without a
/// serial number may get its hub's. What was found above the hub would be said of the hub too: a text the hub does not
/// share is the device's own. One both truly have is given up, and so is every text behind a hub that is not listed, as
/// nothing tells there: its key is then for this plug alone.
pub(crate) fn own_texts(device: &SeenDevice, all: &[SeenDevice]) -> Texts {
    let hub = hub_of(&device.ports);
    if hub.is_empty() {
        return device.texts.clone();
    }
    let hubs: Vec<&SeenDevice> = all.iter().filter(|other| other.bus == device.bus && other.ports == hub).collect();
    let mut own = device.texts.clone();
    for (place, text) in own.iter_mut().enumerate() {
        if hubs.is_empty() || hubs.iter().any(|hub| hub.texts[place] == *text) {
            *text = None;
        }
    }
    own
}

/// The ports of the hub a device hangs on; none when that is the Mac itself.
fn hub_of(ports: &[u8]) -> &[u8] {
    let above = ports.split_last().map_or(ports, |(_, above)| above);
    // No port is called 0: it is a part of a longer number.
    let end = above.iter().rposition(|port| *port != 0).map_or(0, |last| last + 1);
    &above[..end]
}

/// What was read, kept in `last`; a reading that failed is no empty list but the last one that did not.
pub(crate) fn or_the_last<T: Clone>(last: &mut Vec<T>, read: Option<Vec<T>>) -> Vec<T> {
    if let Some(read) = read {
        *last = read;
    }
    last.clone()
}

/// How an endpoint moves its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PipeKind {
    Bulk,
    Interrupt,
    /// Control or isochronous: never of this protocol.
    Other,
}

/// An endpoint of an interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SeenEndpoint {
    pub(crate) address: u8,
    pub(crate) kind: PipeKind,
}

/// The addresses of the three pipes of the protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pipes {
    pub(crate) bulk_in: u8,
    pub(crate) bulk_out: u8,
    pub(crate) interrupt: u8,
}

/// The three pipes; `None` unless there is exactly one of each and nothing else.
pub(crate) fn pipes(endpoints: &[SeenEndpoint]) -> Option<Pipes> {
    if endpoints.len() != 3 {
        return None;
    }
    let find = |kind: PipeKind, direction: u8| {
        endpoints
            .iter()
            .find(|endpoint| endpoint.kind == kind && endpoint.address & TO_THE_MAC == direction)
            .map(|endpoint| endpoint.address)
    };
    Some(Pipes {
        bulk_in: find(PipeKind::Bulk, TO_THE_MAC)?,
        bulk_out: find(PipeKind::Bulk, 0)?,
        interrupt: find(PipeKind::Interrupt, TO_THE_MAC)?,
    })
}

/// What an error outside a transfer means: opening, claiming, clearing a halt.
pub(crate) fn opening_error(kind: ErrorKind) -> UsbError {
    match kind {
        ErrorKind::Busy => UsbError::Busy,
        ErrorKind::Disconnected | ErrorKind::NotFound => UsbError::Gone,
        _ => UsbError::Failed,
    }
}

/// What a transfer's error means.
pub(crate) fn transfer_error(error: TransferError) -> UsbError {
    match error {
        TransferError::Cancelled => UsbError::TimedOut,
        TransferError::Stall => UsbError::Stalled,
        TransferError::Disconnected => UsbError::Gone,
        TransferError::Fault | TransferError::InvalidArgument | TransferError::Unknown(_) => UsbError::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::{PipeKind, SeenDevice, SeenEndpoint, SeenInterface, Texts, own_texts};

    const STILL_IMAGE: (u8, u8, u8) = (6, 1, 1);
    const VENDOR: (u8, u8, u8) = (255, 255, 0);
    const DEBUGGING: (u8, u8, u8) = (255, 66, 1);

    fn interface(number: u8, class: (u8, u8, u8), text: Option<&str>) -> SeenInterface {
        SeenInterface { number, class, text: text.map(str::to_owned) }
    }

    fn endpoints(seen: &[(u8, PipeKind)]) -> Vec<SeenEndpoint> {
        seen.iter().map(|&(address, kind)| SeenEndpoint { address, kind }).collect()
    }

    /// A device of the bus `02`, its texts the serial number, the maker and the model.
    fn device(ports: &[u8], texts: [Option<&str>; 3]) -> SeenDevice {
        SeenDevice { bus: "02".to_owned(), ports: ports.to_vec(), texts: texts.map(|text| text.map(str::to_owned)) }
    }

    /// The own texts of `device` among `others`, itself in the list too.
    fn own(device: &SeenDevice, others: &[SeenDevice]) -> Texts {
        own_texts(device, &[others, std::slice::from_ref(device)].concat())
    }

    const HUB: [Option<&str>; 3] = [Some("H1"), Some("Hubs"), Some("Hub")];
    const NOTHING: Texts = [None, None, None];

    mod negative {
        use super::{HUB, NOTHING, STILL_IMAGE, SeenDevice, VENDOR, device, endpoints, interface, own};
        use crate::usb::finding::{PipeKind, or_the_last, pipes, shows};

        #[test]
        fn a_list_that_cannot_be_read_is_the_last_one() {
            let mut last: Vec<u8> = Vec::new();

            assert_eq!(or_the_last(&mut last, None), [] as [u8; 0]);
            assert_eq!(or_the_last(&mut last, Some(vec![1, 2])), [1, 2]);
            assert_eq!(or_the_last(&mut last, None), [1, 2]);
            assert_eq!(or_the_last(&mut last, Some(Vec::new())), [] as [u8; 0], "an empty list is read as one");
        }

        #[test]
        fn the_texts_of_a_hub_are_none_of_the_phones() {
            let hub = device(&[1], HUB);

            assert_eq!(own(&device(&[1, 4], HUB), &[hub]), NOTHING);
        }

        #[test]
        fn the_texts_of_a_hub_above_a_hub_without_texts_are_none_of_the_phones() {
            // The hub in the middle has none of its own either, so the list says the first one's of it too.
            let hubs = [device(&[1], HUB), device(&[1, 2], HUB)];

            assert_eq!(own(&device(&[1, 2, 3], HUB), &hubs), NOTHING);
        }

        #[test]
        fn nothing_is_believed_behind_a_hub_that_is_not_listed() {
            let phone = device(&[1, 2, 3], [Some("H2"), Some("Hubs"), Some("Hub")]);

            assert_eq!(own(&phone, &[]), NOTHING);
            assert_eq!(own(&phone, &[device(&[1], HUB)]), NOTHING, "the hub above the hub does not tell");
            let elsewhere = SeenDevice { bus: "01".to_owned(), ..device(&[1, 2], HUB) };
            assert_eq!(own(&phone, &[elsewhere]), NOTHING, "another bus");
        }

        #[test]
        fn a_still_image_interface_without_the_text_is_no_phone() {
            for text in [None, Some(""), Some("PTP"), Some("mtp"), Some("MTP ")] {
                assert_eq!(shows(&[interface(0, STILL_IMAGE, text)]), None, "{text:?}");
            }
        }

        #[test]
        fn a_vendor_interface_with_another_text_is_no_phone() {
            assert_eq!(shows(&[interface(0, VENDOR, Some("Control"))]), None);
            assert_eq!(shows(&[interface(0, VENDOR, None)]), None);
        }

        #[test]
        fn a_device_without_such_interfaces_is_no_phone() {
            assert_eq!(shows(&[]), None);
            // A keyboard, a disk named as a phone's interface.
            assert_eq!(shows(&[interface(0, (3, 1, 1), None), interface(1, (8, 6, 80), Some("MTP"))]), None);
        }

        #[test]
        fn an_interface_with_two_or_four_endpoints_has_no_pipes() {
            let two = [(0x81, PipeKind::Bulk), (0x01, PipeKind::Bulk)];
            let four =
                [(0x81, PipeKind::Bulk), (0x01, PipeKind::Bulk), (0x82, PipeKind::Interrupt), (0x83, PipeKind::Other)];

            assert_eq!(pipes(&endpoints(&[])), None);
            assert_eq!(pipes(&endpoints(&two)), None);
            assert_eq!(pipes(&endpoints(&four)), None);
        }

        #[test]
        fn two_bulk_endpoints_of_one_direction_are_no_pipes() {
            let both_in = [(0x81, PipeKind::Bulk), (0x82, PipeKind::Bulk), (0x83, PipeKind::Interrupt)];
            let interrupt_out = [(0x81, PipeKind::Bulk), (0x01, PipeKind::Bulk), (0x02, PipeKind::Interrupt)];

            assert_eq!(pipes(&endpoints(&both_in)), None);
            assert_eq!(pipes(&endpoints(&interrupt_out)), None);
        }
    }

    mod positive {
        use commander_core::{PhoneInterface, UsbError};
        use nusb::ErrorKind;
        use nusb::transfer::TransferError;

        use super::{DEBUGGING, HUB, NOTHING, STILL_IMAGE, VENDOR, device, endpoints, interface, own};
        use crate::usb::finding::{PipeKind, Pipes, opening_error, pipes, shows, transfer_error};

        #[test]
        fn a_phone_behind_a_hub_keeps_the_texts_that_are_its_own() {
            let hubs = [device(&[1], HUB), device(&[1, 2], HUB)];
            let phone = device(&[1, 2, 3], [Some("S1"), Some("Hubs"), Some("One")]);

            assert_eq!(own(&phone, &hubs), [Some("S1".to_owned()), None, Some("One".to_owned())]);
        }

        #[test]
        fn a_phone_on_the_mac_itself_has_its_own_texts() {
            let texts = [Some("S1"), None, Some("One")];
            let phone = device(&[4], texts);

            assert_eq!(own(&phone, &[device(&[1], HUB)]), phone.texts);
            assert_eq!(own(&device(&[4], [None; 3]), &[]), NOTHING);
            // A port of two digits leaves a zero between them, which is no hub.
            assert_eq!(own(&device(&[0, 4], texts), &[]), phone.texts);
        }

        #[test]
        fn the_still_image_interface_named_mtp_shows_files() {
            let beside_a_serial_pair = [
                interface(0, STILL_IMAGE, Some("MTP")),
                interface(1, (2, 2, 1), Some("CDC Abstract Control Model (ACM)")),
                interface(2, (10, 0, 0), Some("CDC ACM Data")),
            ];

            assert_eq!(shows(&beside_a_serial_pair), Some(PhoneInterface::Files { number: 0 }));
        }

        #[test]
        fn a_vendor_interface_named_mtp_shows_files() {
            assert_eq!(shows(&[interface(3, VENDOR, Some("MTP"))]), Some(PhoneInterface::Files { number: 3 }));
        }

        #[test]
        fn files_win_over_debugging() {
            let both = [interface(0, DEBUGGING, Some("ADB Interface")), interface(1, STILL_IMAGE, Some("MTP"))];

            assert_eq!(shows(&both), Some(PhoneInterface::Files { number: 1 }));
        }

        #[test]
        fn the_debugging_interface_alone_is_charging() {
            assert_eq!(shows(&[interface(0, DEBUGGING, None)]), Some(PhoneInterface::Debugging));
        }

        #[test]
        fn one_endpoint_of_each_kind_are_the_pipes() {
            let seen = [(0x83, PipeKind::Interrupt), (0x01, PipeKind::Bulk), (0x82, PipeKind::Bulk)];

            assert_eq!(pipes(&endpoints(&seen)), Some(Pipes { bulk_in: 0x82, bulk_out: 0x01, interrupt: 0x83 }));
        }

        #[test]
        fn each_usb_error_has_its_word() {
            for (kind, word) in [
                (ErrorKind::Busy, UsbError::Busy),
                (ErrorKind::Disconnected, UsbError::Gone),
                (ErrorKind::NotFound, UsbError::Gone),
                (ErrorKind::PermissionDenied, UsbError::Failed),
                (ErrorKind::Unsupported, UsbError::Failed),
                (ErrorKind::Other, UsbError::Failed),
            ] {
                assert_eq!(opening_error(kind), word, "{kind:?}");
            }
            for (error, word) in [
                (TransferError::Cancelled, UsbError::TimedOut),
                (TransferError::Stall, UsbError::Stalled),
                (TransferError::Disconnected, UsbError::Gone),
                (TransferError::Fault, UsbError::Failed),
                (TransferError::InvalidArgument, UsbError::Failed),
                (TransferError::Unknown(1), UsbError::Failed),
            ] {
                assert_eq!(transfer_error(error), word, "{error:?}");
            }
        }
    }
}
