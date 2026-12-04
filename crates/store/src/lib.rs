//! The app's own data folder: where settings and other versioned files live, written atomically.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod atomic;
mod data_folder;
mod migrate;
mod settings_file;
mod versioned;

pub use data_folder::{DataFolder, DataFolderError};
pub use settings_file::FileSettingsStore;
