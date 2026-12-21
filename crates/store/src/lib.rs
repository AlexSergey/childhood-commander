//! The app's own data folder: where settings and other versioned files live, written atomically, the remembered lists
//! (`recent.json`), the session (`session.json`), the favourites (`favourites.json`) and the list file of a user
//! command's selection.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod aside;
mod atomic;
mod data_folder;
mod favourites_file;
mod journal;
mod kept_json;
mod migrate;
mod recent_file;
mod selection_list;
mod session_file;
mod settings_file;
mod versioned;

pub use data_folder::{DataFolder, DataFolderError};
pub use favourites_file::FAVOURITES_FILE;
pub use journal::{FileJournal, JOURNAL_FILE_BYTES, JOURNAL_FILES, JOURNAL_FOLDER, JOURNAL_READ_LINES};
pub use recent_file::{FileRecentStore, RECENT_FILE};
pub use selection_list::{FileSelectionList, SELECTION_FILE};
pub use session_file::{FileNavigationStore, SESSION_FILE};
pub use settings_file::FileSettingsStore;
