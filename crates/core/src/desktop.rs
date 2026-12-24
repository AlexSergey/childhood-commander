//! What is asked of the Mac itself, beside its files.

use std::path::Path;

/// What the viewer asks of the Mac: its acts, each on the user's own act, and what it knows. Called off the engine's
/// lock.
pub trait Desktop: Send + Sync {
    /// Puts `text` on the clipboard in place of what is there.
    fn copy_text(&self, text: &str) -> Result<(), DesktopError>;

    /// Has the user's browser, or their mail program, open `address`: `http`, `https` and `mailto` alone, checked again
    /// here (`is_web_address`).
    fn open_address(&self, address: &str) -> Result<(), DesktopError>;

    /// The name of the app that opens `path`, as Finder shows it; `None` when macOS knows none.
    fn default_app(&self, path: &Path) -> Option<String>;

    /// Opens the system's Quick Look panel on `path`, or shows `path` in the open one.
    fn show_quick_look(&self, path: &Path) -> Result<(), DesktopError>;

    /// Closes the panel when it is open.
    fn close_quick_look(&self);
}

/// Why the Mac did not do what it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DesktopError {
    /// The system did not do it, or not in time.
    #[error("the system did not do it")]
    Failed,
    /// Not an address of the web, or a sandbox or a dry run.
    #[error("it is not opened from here")]
    Refused,
}
