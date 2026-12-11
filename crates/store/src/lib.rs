//! The app's own data folder: where settings and other versioned files live, written atomically, the remembered lists
//! (`recent.json`) and the list file of a user command's selection.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod atomic;
mod data_folder;
mod migrate;
mod recent_file;
mod selection_list;
mod settings_file;
mod versioned;

pub use data_folder::{DataFolder, DataFolderError};
pub use recent_file::{FileRecentStore, RECENT_FILE};
pub use selection_list::{FileSelectionList, SELECTION_FILE};
pub use settings_file::FileSettingsStore;
