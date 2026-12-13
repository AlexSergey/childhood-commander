//! The Mac's USB, through `nusb`.
//!
//! No test reaches this file's calls: a test never lists, opens or claims a real device. No value of `nusb` is ever
//! formatted with `Debug`, as its device prints the serial number.

#[cfg(test)]
pub(crate) mod descriptors;
mod finding;
mod hot_plug;
mod limited;
mod transfers;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use commander_core::{PhoneInterface, UsbBus, UsbError, UsbEvents, UsbId, UsbLink, UsbPhone};
use nusb::descriptors::TransferType;
use nusb::transfer::{Buffer, Bulk, ControlIn, ControlOut, ControlType, In, Interrupt, Out, Recipient};
use nusb::{Device, DeviceInfo, Endpoint, Interface, MaybeFuture};

use finding::{
    PipeKind, Pipes, SeenDevice, SeenEndpoint, SeenInterface, opening_error, or_the_last, own_texts, pipes, shows,
    transfer_error,
};
use hot_plug::{Bell, drain};
use limited::limited;
use transfers::{Aborted, arrived, cancel_data, event_room, sent, status_code};

/// The longest an opening, or the clearing of the halts, may take.
const OPENING_LIMIT: Duration = Duration::from_secs(5);
/// The longest a cancelled transfer, or a request past its own limit, is waited for.
pub(crate) const RETURN_LIMIT: Duration = Duration::from_secs(1);
/// When the list is read again after news of the system: a phone's interfaces, or what it says of itself, may be there
/// only some moments after the plug is told, and nothing tells of them: the first phone was found by the first of these
/// looks more often than by the news itself (plan 023, 03/02). Nobody looks after the last one.
const LOOKS: [Duration; 3] = [Duration::from_millis(250), Duration::from_secs(1), Duration::from_secs(3)];
/// The shortest limit of a control request: the system reads zero as "no limit".
const SHORTEST_REQUEST: Duration = Duration::from_millis(1);
/// The still-image class's requests.
const CANCEL_REQUEST: u8 = 0x64;
const STATUS_REQUEST: u8 = 0x67;
/// The most bytes of a status answer.
const STATUS_ROOM: u16 = 32;

type Opened = (Box<dyn UsbLink>, Box<dyn UsbEvents>);

/// The Mac's USB through `nusb`.
#[derive(Debug, Default)]
pub struct NusbBus {
    watching: Mutex<Option<Watching>>,
    /// The phones of the last list that could be read.
    listed: Mutex<Vec<UsbPhone>>,
}

impl NusbBus {
    /// The bus; nothing is listed, opened or watched yet.
    pub fn new() -> Self {
        Self::default()
    }
}

/// The thread `commander-usb`. Its drop ends and joins it.
#[derive(Debug)]
struct Watching {
    bell: Arc<Bell>,
    thread: Option<JoinHandle<()>>,
}

impl Watching {
    /// `None` when the system or the thread cannot start: the phones that are there now are all there will be.
    fn start(changed: Box<dyn Fn() + Send + Sync>) -> Option<Self> {
        // It starts a thread of its own, and panics when it cannot.
        let events = catch_unwind(nusb::watch_devices).ok()?.ok()?;
        let bell = Arc::new(Bell::default());
        let theirs = Arc::clone(&bell);
        let watch = move || {
            let _ = catch_unwind(AssertUnwindSafe(|| drain(events, &theirs, &LOOKS, &changed)));
        };
        let thread = thread::Builder::new().name("commander-usb".to_owned()).spawn(watch).ok()?;
        Some(Self { bell, thread: Some(thread) })
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.bell.stop();
        let Some(thread) = self.thread.take() else { return };
        // Dropped by what it called, it ends after the call.
        if thread.thread().id() != thread::current().id() {
            let _ = thread.join();
        }
    }
}

impl UsbBus for NusbBus {
    fn phones(&self) -> Vec<UsbPhone> {
        let mut listed = self.listed.lock().unwrap_or_else(PoisonError::into_inner);
        or_the_last(&mut listed, devices().map(|devices| phones_of(&devices)))
    }

    /// The system is asked before this returns, so a `phones` after it misses nothing.
    fn watch(&self, changed: Box<dyn Fn() + Send + Sync>) {
        let watching = Watching::start(changed);
        let before = std::mem::replace(&mut *self.watching.lock().unwrap_or_else(PoisonError::into_inner), watching);
        drop(before);
    }

    fn look_again(&self) {
        if let Some(watching) = &*self.watching.lock().unwrap_or_else(PoisonError::into_inner) {
            watching.bell.ring();
        }
    }

    fn open(&self, phone: UsbId) -> Result<Opened, UsbError> {
        limited("commander-usb-open", OPENING_LIMIT, move || open_phone(phone)).unwrap_or(Err(UsbError::TimedOut))
    }
}

/// The devices plugged in, from the system's registry; nothing is opened. `None` when it cannot be read.
fn devices() -> Option<Vec<DeviceInfo>> {
    nusb::list_devices().wait().map(Iterator::collect).ok()
}

fn phones_of(devices: &[DeviceInfo]) -> Vec<UsbPhone> {
    let seen: Vec<SeenDevice> = devices.iter().map(seen).collect();
    devices.iter().zip(&seen).filter_map(|(device, mine)| phone_of(device, mine, &seen)).collect()
}

/// What the device shows, by the texts the system already has.
fn shown_by(device: &DeviceInfo) -> Option<PhoneInterface> {
    let interfaces: Vec<SeenInterface> = device
        .interfaces()
        .map(|interface| SeenInterface {
            number: interface.interface_number(),
            class: (interface.class(), interface.subclass(), interface.protocol()),
            text: interface.interface_string().map(str::to_owned),
        })
        .collect();
    shows(&interfaces)
}

fn seen(device: &DeviceInfo) -> SeenDevice {
    let texts = [device.serial_number(), device.manufacturer_string(), device.product_string()];
    SeenDevice {
        bus: device.bus_id().to_owned(),
        ports: device.port_chain().to_vec(),
        texts: texts.map(|text| text.map(str::to_owned)),
    }
}

/// `seen` is the device, `all` every device of the list: the library may give a phone the texts of its hub.
fn phone_of(device: &DeviceInfo, seen: &SeenDevice, all: &[SeenDevice]) -> Option<UsbPhone> {
    let [serial, maker, model] = own_texts(seen, all);
    Some(UsbPhone {
        id: UsbId::new(device.registry_entry_id()),
        vendor: device.vendor_id(),
        product: device.product_id(),
        serial,
        maker,
        model,
        shows: shown_by(device)?,
    })
}

/// Opens the device and claims its one interface of files; an error drops, and so releases, what was taken.
fn open_phone(phone: UsbId) -> Result<Opened, UsbError> {
    let devices = devices().ok_or(UsbError::Failed)?;
    let found = devices.iter().find(|device| device.registry_entry_id() == phone.get()).ok_or(UsbError::Gone)?;
    let Some(PhoneInterface::Files { number }) = shown_by(found) else { return Err(UsbError::Failed) };
    let device = found.open().wait().map_err(|error| opening_error(error.kind()))?;
    let pipes = pipes_of(&device, number).ok_or(UsbError::Failed)?;
    let interface = device.claim_interface(number).wait().map_err(|error| opening_error(error.kind()))?;
    let events = NusbEvents::new(&interface, pipes)?;
    let link = NusbLink::new(interface, pipes)?;
    Ok((Box::new(link), Box::new(events)))
}

/// The three pipes of the interface as it is set now, read before anything is claimed.
fn pipes_of(device: &Device, number: u8) -> Option<Pipes> {
    let configuration = device.active_configuration().ok()?;
    let interface = configuration
        .interface_alt_settings()
        .find(|interface| interface.interface_number() == number && interface.alternate_setting() == 0)?;
    let endpoints: Vec<SeenEndpoint> = interface
        .endpoints()
        .map(|endpoint| SeenEndpoint {
            address: endpoint.address(),
            kind: match endpoint.transfer_type() {
                // A pipe without a packet is none of ours, and the library panics on one.
                _ if endpoint.max_packet_size() == 0 => PipeKind::Other,
                TransferType::Bulk => PipeKind::Bulk,
                TransferType::Interrupt => PipeKind::Interrupt,
                TransferType::Control | TransferType::Isochronous => PipeKind::Other,
            },
        })
        .collect();
    pipes(&endpoints)
}

/// The two bulk pipes of a claimed interface and its class requests.
struct NusbLink {
    interface: Interface,
    bulk_in: Endpoint<Bulk, In>,
    bulk_out: Endpoint<Bulk, Out>,
    /// The length of the `receive` still under way.
    receiving: Option<usize>,
    /// Something did not come back within its limit: nothing more is asked on this link.
    lost: bool,
}

impl NusbLink {
    fn new(interface: Interface, pipes: Pipes) -> Result<Self, UsbError> {
        let bulk_in = interface.endpoint::<Bulk, In>(pipes.bulk_in).map_err(|error| opening_error(error.kind()))?;
        let bulk_out = interface.endpoint::<Bulk, Out>(pipes.bulk_out).map_err(|error| opening_error(error.kind()))?;
        if bulk_in.max_packet_size() == 0 {
            return Err(UsbError::Failed);
        }
        Ok(Self { interface, bulk_in, bulk_out, receiving: None, lost: false })
    }

    fn not_lost(&self) -> Result<(), UsbError> {
        if self.lost { Err(UsbError::Failed) } else { Ok(()) }
    }

    /// `work`, a blocking call of the library, within `limit`; one that does not come back loses the link.
    fn within<T: Send + 'static>(
        &mut self,
        limit: Duration,
        work: impl FnOnce() -> Result<T, UsbError> + Send + 'static,
    ) -> Result<T, UsbError> {
        limited("commander-usb-request", limit, work).unwrap_or_else(|| {
            self.lost = true;
            Err(UsbError::Failed)
        })
    }
}

impl UsbLink for NusbLink {
    fn packet(&self) -> usize {
        self.bulk_in.max_packet_size()
    }

    fn send(&mut self, bytes: &[u8], limit: Duration) -> Result<(), UsbError> {
        self.not_lost()?;
        if u32::try_from(bytes.len()).is_err() {
            return Err(UsbError::Failed);
        }
        self.bulk_out.submit(Buffer::from(bytes));
        if let Some(done) = self.bulk_out.wait_next_complete(limit) {
            return sent(&done, bytes.len());
        }
        self.bulk_out.cancel_all();
        let Some(done) = self.bulk_out.wait_next_complete(RETURN_LIMIT) else {
            self.lost = true;
            return Err(UsbError::TimedOut);
        };
        sent(&done, bytes.len())
    }

    fn receive(&mut self, into: &mut [u8], limit: Duration) -> Result<usize, UsbError> {
        self.not_lost()?;
        match self.receiving {
            Some(length) if length == into.len() => {}
            Some(_) => return Err(UsbError::Failed),
            None => {
                let whole = !into.is_empty() && into.len().is_multiple_of(self.packet());
                if !whole || u32::try_from(into.len()).is_err() {
                    return Err(UsbError::Failed);
                }
                self.bulk_in.submit(Buffer::new(into.len()));
                self.receiving = Some(into.len());
            }
        }
        let done = self.bulk_in.wait_next_complete(limit).ok_or(UsbError::TimedOut)?;
        self.receiving = None;
        let bytes = arrived(&done)?;
        into.get_mut(..bytes.len()).ok_or(UsbError::Failed)?.copy_from_slice(bytes);
        Ok(bytes.len())
    }

    fn cancel(&mut self, transaction: u32, limit: Duration) -> Result<(), UsbError> {
        self.not_lost()?;
        let interface = self.interface.clone();
        let limit = limit.max(SHORTEST_REQUEST);
        self.within(limit.saturating_add(RETURN_LIMIT), move || {
            let request = ControlOut {
                control_type: ControlType::Class,
                recipient: Recipient::Interface,
                request: CANCEL_REQUEST,
                value: 0,
                index: u16::from(interface.interface_number()),
                data: &cancel_data(transaction),
            };
            interface.control_out(request, limit).wait().map_err(transfer_error)
        })
    }

    fn status(&mut self, limit: Duration) -> Result<u16, UsbError> {
        self.not_lost()?;
        let interface = self.interface.clone();
        let limit = limit.max(SHORTEST_REQUEST);
        let answer = self.within(limit.saturating_add(RETURN_LIMIT), move || {
            let request = ControlIn {
                control_type: ControlType::Class,
                recipient: Recipient::Interface,
                request: STATUS_REQUEST,
                value: 0,
                index: u16::from(interface.interface_number()),
                length: STATUS_ROOM,
            };
            interface.control_in(request, limit).wait().map_err(transfer_error)
        })?;
        status_code(&answer)
    }

    fn clear_halts(&mut self) -> Result<(), UsbError> {
        self.not_lost()?;
        if self.receiving.take().is_some() {
            self.bulk_in.cancel_all();
            if self.bulk_in.wait_next_complete(RETURN_LIMIT).is_none() {
                self.lost = true;
                return Err(UsbError::Failed);
            }
        }
        let from_phone = self.bulk_in.clear_halt();
        let to_phone = self.bulk_out.clear_halt();
        self.within(OPENING_LIMIT, move || {
            // Both are cleared, whatever the first one says.
            let first = from_phone.wait();
            let second = to_phone.wait();
            first.and(second).map_err(|error| opening_error(error.kind()))
        })
    }
}

/// The interrupt pipe of a claimed interface.
struct NusbEvents {
    interrupt: Endpoint<Interrupt, In>,
    aborted: Aborted,
}

impl NusbEvents {
    fn new(interface: &Interface, pipes: Pipes) -> Result<Self, UsbError> {
        let interrupt =
            interface.endpoint::<Interrupt, In>(pipes.interrupt).map_err(|error| opening_error(error.kind()))?;
        if interrupt.max_packet_size() == 0 {
            return Err(UsbError::Failed);
        }
        Ok(Self { interrupt, aborted: Aborted::default() })
    }

    fn ask(&mut self) {
        self.interrupt.submit(Buffer::new(event_room(self.interrupt.max_packet_size())));
    }
}

impl UsbEvents for NusbEvents {
    fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, UsbError> {
        if self.interrupt.pending() == 0 {
            self.ask();
        }
        let Some(done) = self.interrupt.wait_next_complete(limit) else {
            self.aborted = Aborted::default();
            return Ok(None);
        };
        match arrived(&done) {
            Ok(event) => {
                self.aborted = Aborted::default();
                // Asked again at once, so one transfer waits for the phone between two calls.
                self.ask();
                Ok(Some(event.to_vec()))
            }
            Err(UsbError::TimedOut) => self.aborted.once_more().map(|()| None),
            Err(error) => Err(error),
        }
    }
}
