//! The engine of Childhood Commander: the module registry, the event bus, the zones, the panels and their listings.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod actions;
mod agent;
mod breakdown;
mod bus;
mod buttons;
mod compare;
mod dictionary;
mod engine;
mod error;
mod ids;
mod keys;
mod last_listing;
mod listing;
mod lists;
mod locale;
mod masks;
mod menus;
mod navigation;
mod operations;
mod palette;
mod panels;
mod programs;
mod questions;
mod quit;
mod readers;
mod registry;
mod selection;
mod settings;
mod sizes;
mod sorting;
mod state;
#[cfg(test)]
mod testing;
mod viewer;
mod walk;
mod workers;
mod zone_acts;
mod zone_worker;
mod zones;

pub use bus::EventBus;
pub use engine::{Engine, EngineConfig, MAX_WINDOW, Ports, Served};
pub use error::EngineError;
pub use registry::{Registry, RegistryError};
pub use viewer::HUNG_VIEWERS;
