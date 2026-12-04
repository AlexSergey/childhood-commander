//! Why the engine could not start.

use commander_core::SchemaError;

/// Why `Engine::new` refused to start.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// The zones list no startup disk, so the panels have no home to start in.
    #[error("no startup disk is listed among the zones")]
    NoStartupDisk,
    /// The session ids ran out while the zones were read.
    #[error("the engine's session ids ran out")]
    IdsExhausted,
    /// Two settings declare the same key.
    #[error("the settings are refused: {0}")]
    Settings(SchemaError),
    /// A thread of the engine could not be started.
    #[error("cannot start a thread of the engine: {message}")]
    Spawn {
        /// What the system said.
        message: String,
    },
}
