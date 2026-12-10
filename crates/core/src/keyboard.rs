//! The keyboard preferences port.

use crate::keymaps::FunctionKeys;

/// The system's keyboard preferences; `commander-macos` reads them, `commander-testing` fakes them.
pub trait KeyboardSettings: Send + Sync {
    /// Read now: the global preference "Use F1, F2, etc. keys as standard function keys".
    fn function_keys(&self) -> FunctionKeys;
}
