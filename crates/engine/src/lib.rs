//! The engine of Childhood Commander: the module registry, the event bus, the zones, the panels and their listings.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod actions;
mod bus;
mod dictionary;
mod engine;
mod error;
mod ids;
mod listing;
mod locale;
mod masks;
mod operations;
mod panels;
mod questions;
mod registry;
mod settings;
mod state;
#[cfg(test)]
mod testing;
mod workers;
mod zones;

pub use bus::EventBus;
pub use engine::{Engine, EngineConfig, MAX_WINDOW, Ports};
pub use error::EngineError;
pub use registry::{Registry, RegistryError};
