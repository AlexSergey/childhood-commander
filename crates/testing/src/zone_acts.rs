//! The tests' own way to the calls that only the single deletion point may make: on a double, or on a zone a test made.

use std::ffi::OsStr;

use commander_core::{ZoneError, ZoneFiles, ZoneItem};

/// Removes `item`, a file or an empty folder.
pub fn remove_item(files: &dyn ZoneFiles, item: &ZoneItem) -> Result<(), ZoneError> {
    #[expect(clippy::disallowed_methods, reason = "tests remove inside their own zone")]
    files.remove(item)
}

/// Gives `item` the free `name` in its own folder.
pub fn rename_item(files: &dyn ZoneFiles, item: &ZoneItem, name: &OsStr) -> Result<ZoneItem, ZoneError> {
    #[expect(clippy::disallowed_methods, reason = "tests rename inside their own zone")]
    files.rename(item, name)
}

/// Moves `item` into `folder` under its own name.
pub fn move_item(files: &dyn ZoneFiles, item: &ZoneItem, folder: &ZoneItem) -> Result<ZoneItem, ZoneError> {
    #[expect(clippy::disallowed_methods, reason = "tests move inside their own zone")]
    files.move_to(item, folder)
}

/// `new` and `old` take each other's names.
pub fn swap_items(files: &dyn ZoneFiles, new: &ZoneItem, old: &ZoneItem) -> Result<(), ZoneError> {
    #[expect(clippy::disallowed_methods, reason = "tests swap inside their own zone")]
    files.swap(new, old)
}
