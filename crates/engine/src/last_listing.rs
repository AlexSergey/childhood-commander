//! What a network zone held when it last answered, kept in memory for an open that it does not answer.

use std::path::PathBuf;

use commander_core::Entry;

/// What a folder of a network zone held when it last answered.
#[derive(Debug)]
pub(crate) struct LastListing {
    pub(crate) folder: PathBuf,
    /// As the source gave them: in no order, and with no id.
    pub(crate) entries: Vec<Entry>,
}
