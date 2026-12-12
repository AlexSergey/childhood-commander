//! A volume probe that never asks the system: two devices and one fixed space.

use std::path::{Path, PathBuf};

use commander_core::{ByteSize, Space};
use commander_system::VolumeProbe;

/// Device `2` for the USB stick's folder and below, device `1` for every other path (the disk and the volumes
/// folder itself); the same space for every path.
pub(crate) struct Probe {
    usb: PathBuf,
}

impl Probe {
    pub(crate) fn new(usb: PathBuf) -> Self {
        Self { usb }
    }

    /// The space every path reports.
    pub(crate) fn space() -> Space {
        Space { free: ByteSize::new(59_870_000_000), total: ByteSize::new(494_380_000_000) }
    }
}

impl VolumeProbe for Probe {
    fn device(&self, path: &Path) -> Option<u64> {
        Some(if path.starts_with(&self.usb) { 2 } else { 1 })
    }

    fn space(&self, _: &Path) -> Option<Space> {
        Some(Self::space())
    }
}
