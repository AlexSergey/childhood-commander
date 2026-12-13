//! The phones on the Mac's USB: the list of them and the bytes to and from one, as ports without IO.

use std::fmt;
use std::time::Duration;

/// A phone for as long as it stays plugged in; another plug gives another id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UsbId(u64);

impl UsbId {
    /// Wraps the number the bus gave the phone.
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// The number the bus gave the phone.
    pub fn get(self) -> u64 {
        self.0
    }
}

/// A phone plugged in, as the system knows it without opening it.
#[derive(Clone, PartialEq, Eq)]
pub struct UsbPhone {
    /// This plug of the phone.
    pub id: UsbId,
    /// The maker's number.
    pub vendor: u16,
    /// The product's number; a phone changes it with its USB mode.
    pub product: u16,
    /// The serial number: never logged, shown or written down.
    pub serial: Option<String>,
    /// The maker's name.
    pub maker: Option<String>,
    /// The model's name.
    pub model: Option<String>,
    /// What the phone offers over the cable.
    pub shows: PhoneInterface,
}

impl fmt::Debug for UsbPhone {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let serial = if self.serial.is_some() { "[serial]" } else { "None" };
        formatter
            .debug_struct("UsbPhone")
            .field("id", &self.id)
            .field("vendor", &self.vendor)
            .field("product", &self.product)
            .field("serial", &format_args!("{serial}"))
            .field("maker", &self.maker)
            .field("model", &self.model)
            .field("shows", &self.shows)
            .finish()
    }
}

/// What a phone offers over the cable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoneInterface {
    /// Its files, on the interface of this number.
    Files {
        /// The interface's number.
        number: u8,
    },
    /// No files, only the debugging interface: the phone is charging.
    Debugging,
}

/// The Mac's USB, as far as phones go.
pub trait UsbBus: Send + Sync {
    /// The phones plugged in now; nothing is opened. A list that cannot be read is the last one that was.
    fn phones(&self) -> Vec<UsbPhone>;

    /// Calls `changed` after every plug and unplug, and again some moments later, from a thread of the bus, never by
    /// polling, until the bus is dropped; a later one replaces it. Started before the first `phones`, so nothing is
    /// missed. It never blocks.
    fn watch(&self, changed: Box<dyn Fn() + Send + Sync>);

    /// Calls `changed` again a few times, some moments apart, then no more: a phone said that it is gone, and the list
    /// may not say so yet, or it may be coming back. It never blocks.
    fn look_again(&self);

    /// Claims the interface, within 5 s (`TimedOut`); never takes it from its holder (`Busy`).
    #[expect(clippy::type_complexity, reason = "the two halves of one phone, named in this one signature")]
    fn open(&self, phone: UsbId) -> Result<(Box<dyn UsbLink>, Box<dyn UsbEvents>), UsbError>;
}

/// The bytes to and from one phone; the interface is released when the link and its events are both dropped.
pub trait UsbLink: Send {
    /// The size of a packet: a transfer shorter than whole packets ends a phase.
    fn packet(&self) -> usize;

    /// One transfer; an empty one is a zero-length packet. Only the last of a phase may be short.
    fn send(&mut self, bytes: &[u8], limit: Duration) -> Result<(), UsbError>;

    /// Up to `into.len()` bytes (a multiple of the packet), fewer when a short packet came.
    ///
    /// After `TimedOut` the transfer is still under way and no byte is lost: the next `receive`, with a buffer of the
    /// same length, takes it up, and `clear_halts` drops it. So a long wait is cut in slices.
    fn receive(&mut self, into: &mut [u8], limit: Duration) -> Result<usize, UsbError>;

    /// The still-image class's cancel request (0x64) for `transaction`.
    fn cancel(&mut self, transaction: u32, limit: Duration) -> Result<(), UsbError>;

    /// The still-image class's status request (0x67): the code the phone answers.
    fn status(&mut self, limit: Duration) -> Result<u16, UsbError>;

    /// Clears the halts of both pipes.
    fn clear_halts(&mut self) -> Result<(), UsbError>;
}

/// What a phone says by itself.
pub trait UsbEvents: Send {
    /// The next event's bytes; `None` when none came within `limit`, and none is lost by that.
    fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, UsbError>;
}

/// Why the USB did not do what was asked.
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum UsbError {
    /// Another program holds the interface.
    #[error("another program holds the phone")]
    Busy,
    /// The phone was unplugged.
    #[error("the phone is not plugged in any more")]
    Gone,
    /// Nothing came, or not all went, within the limit.
    #[error("the phone did not answer in time")]
    TimedOut,
    /// The phone halted the pipe: it refuses to go on.
    #[error("the phone halted the transfer")]
    Stalled,
    /// Anything else.
    #[error("the USB transfer failed")]
    Failed,
}

#[cfg(test)]
mod tests {
    use super::{PhoneInterface, UsbId, UsbPhone};

    fn phone(serial: Option<&str>) -> UsbPhone {
        UsbPhone {
            id: UsbId::new(7),
            vendor: 0x1234,
            product: 0x5678,
            serial: serial.map(str::to_owned),
            maker: Some("Fake".to_owned()),
            model: Some("My phone".to_owned()),
            shows: PhoneInterface::Files { number: 0 },
        }
    }

    mod negative {
        use super::phone;

        #[test]
        fn a_phones_debug_never_holds_its_serial_number() {
            let plain = format!("{:?}", phone(Some("canary-7f3a")));
            let pretty = format!("{:#?}", phone(Some("canary-7f3a")));

            assert!(!plain.contains("canary"), "{plain}");
            assert!(!pretty.contains("canary"), "{pretty}");
        }
    }

    mod positive {
        use super::phone;

        #[test]
        fn a_phones_debug_says_whether_it_has_a_serial_number() {
            assert_eq!(
                format!("{:?}", phone(Some("canary-7f3a"))),
                "UsbPhone { id: UsbId(7), vendor: 4660, product: 22136, serial: [serial], maker: Some(\"Fake\"), \
                 model: Some(\"My phone\"), shows: Files { number: 0 } }"
            );
            assert!(format!("{:?}", phone(None)).contains("serial: None"));
        }
    }
}
