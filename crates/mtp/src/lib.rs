//! The client of the phones' file protocol (MTP) over USB.
//!
//! The only crate that reaches USB (`deny.toml`). A phone is never trusted: every length and count it sends is checked
//! against the bytes that came, every wait has a limit, and its serial number is never logged or shown.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod abilities;
mod acts;
mod codec;
mod codes;
mod container;
mod datasets;
mod dates;
mod error;
mod events;
mod files;
mod folders;
#[cfg(test)]
mod fuzz;
mod host;
mod names;
#[cfg(test)]
mod probe;
mod properties;
mod session;
mod tree;
mod usb;
mod zones;

pub use host::HostRules;
pub use usb::NusbBus;
pub use zones::PhoneZones;
