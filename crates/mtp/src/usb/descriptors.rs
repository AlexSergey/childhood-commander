//! What a phone's descriptors say, for the probes alone (plan 023): the ports do not carry it.

use std::time::Duration;

use commander_core::{PhoneInterface, UsbId};
use nusb::MaybeFuture;
use nusb::descriptors::TransferType;

use super::limited::limited;
use super::{devices, shown_by};

/// The longest the descriptors may take.
const LIMIT: Duration = Duration::from_secs(5);

/// An endpoint of the interface of files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SeenPipe {
    pub(crate) interrupt: bool,
    /// Its packet's size.
    pub(crate) packet: usize,
}

/// Class, subclass and protocol of the interface of files, from the system's registry: nothing is opened.
pub(crate) fn class_of(phone: UsbId) -> Option<(u8, u8, u8)> {
    let devices = devices()?;
    let device = devices.iter().find(|device| device.registry_entry_id() == phone.get())?;
    let Some(PhoneInterface::Files { number }) = shown_by(device) else { return None };
    let interface = device.interfaces().find(|interface| interface.interface_number() == number)?;
    Some((interface.class(), interface.subclass(), interface.protocol()))
}

/// The endpoints of the interface of files. It opens the device, as a claim does, and claims nothing.
pub(crate) fn pipes_of(phone: UsbId) -> Option<Vec<SeenPipe>> {
    limited("commander-usb-descriptors", LIMIT, move || {
        let devices = devices()?;
        let found = devices.iter().find(|device| device.registry_entry_id() == phone.get())?;
        let Some(PhoneInterface::Files { number }) = shown_by(found) else { return None };
        let device = found.open().wait().ok()?;
        let configuration = device.active_configuration().ok()?;
        let interface = configuration
            .interface_alt_settings()
            .find(|interface| interface.interface_number() == number && interface.alternate_setting() == 0)?;
        let pipes = interface.endpoints().map(|endpoint| SeenPipe {
            interrupt: endpoint.transfer_type() == TransferType::Interrupt,
            packet: endpoint.max_packet_size(),
        });
        Some(pipes.collect())
    })
    .flatten()
}
