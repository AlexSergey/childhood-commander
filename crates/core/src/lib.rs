//! The shared core of Childhood Commander: domain types, ports, events and commands.
//!
//! The core does no IO. Everything it needs from the outside world is a port (a trait) here, implemented in another
//! crate and injected by the app, so every crate can be tested with the fakes of `commander-testing`.

#![forbid(unsafe_code)]

mod app_info;
mod entry;

pub use app_info::AppInfo;
pub use entry::{Entry, EntryKind, sort_for_panel};
