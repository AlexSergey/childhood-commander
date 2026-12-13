//! Two storages of one phone, each a zone of its own: the folders `/1` and `/2` of one zone in memory. So the calls of
//! both are in one list, and an item of the one may be handed to the other.

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{CancelToken, ItemId, Leftover, NewFile, WriteFailure, ZoneError, ZoneFacts, ZoneFiles, ZoneItem};
use commander_testing::{MemoryZoneFiles, move_item, remove_item, rename_item};

/// The folder `root` of `phone` as a zone.
pub(super) struct Storage {
    phone: Arc<MemoryZoneFiles>,
    root: &'static str,
}

impl Storage {
    pub(super) fn new(phone: &Arc<MemoryZoneFiles>, root: &'static str) -> Arc<Storage> {
        Arc::new(Storage { phone: Arc::clone(phone), root })
    }

    fn at(&self, path: &Path) -> PathBuf {
        Path::new(self.root).join(path.strip_prefix("/").unwrap())
    }

    /// `item` of the phone as this zone tells it: its id says whose it is.
    fn told(&self, item: ZoneItem) -> ZoneItem {
        let path = Path::new("/").join(item.path.strip_prefix(self.root).unwrap());
        ZoneItem { path, id: ItemId::new(format!("{}|{}", self.root, item.id.as_str())), ..item }
    }

    fn failed(&self, failure: WriteFailure) -> WriteFailure {
        let left = match failure.left {
            Leftover::Item(item) => Leftover::Item(Box::new(self.told(*item))),
            left => left,
        };
        WriteFailure { left, ..failure }
    }
}

/// `item`, told by either storage, as the phone has it.
fn of_the_phone(item: &ZoneItem) -> ZoneItem {
    let (root, id) = item.id.as_str().split_once('|').unwrap();
    let path = Path::new(root).join(item.path.strip_prefix("/").unwrap());
    ZoneItem { path, id: ItemId::new(id), ..item.clone() }
}

impl ZoneFiles for Storage {
    fn facts(&self) -> Result<ZoneFacts, ZoneError> {
        self.phone.facts()
    }

    fn look(&self, path: &Path, cancel: &CancelToken) -> Result<Option<ZoneItem>, ZoneError> {
        Ok(self.phone.look(&self.at(path), cancel)?.map(|item| self.told(item)))
    }

    fn children(&self, folder: &ZoneItem, cancel: &CancelToken) -> Result<Vec<ZoneItem>, ZoneError> {
        let inside = self.phone.children(&of_the_phone(folder), cancel)?;
        Ok(inside.into_iter().map(|item| self.told(item)).collect())
    }

    fn open<'a>(&'a self, item: &ZoneItem, cancel: &'a CancelToken) -> Result<Box<dyn Read + Send + 'a>, ZoneError> {
        self.phone.open(&of_the_phone(item), cancel)
    }

    fn write_new(
        &self,
        path: &Path,
        new: &NewFile,
        bytes: &mut dyn Read,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        let written = self.phone.write_new(&self.at(path), new, bytes, cancel, written);
        written.map(|item| self.told(item)).map_err(|failure| self.failed(failure))
    }

    fn make_folder(&self, path: &Path) -> Result<ZoneItem, ZoneError> {
        self.phone.make_folder(&self.at(path)).map(|item| self.told(item))
    }

    fn rename(&self, item: &ZoneItem, name: &OsStr) -> Result<ZoneItem, ZoneError> {
        rename_item(&*self.phone, &of_the_phone(item), name).map(|item| self.told(item))
    }

    fn move_to(&self, item: &ZoneItem, folder: &ZoneItem) -> Result<ZoneItem, ZoneError> {
        move_item(&*self.phone, &of_the_phone(item), &of_the_phone(folder)).map(|item| self.told(item))
    }

    fn remove(&self, item: &ZoneItem) -> Result<(), ZoneError> {
        remove_item(&*self.phone, &of_the_phone(item))
    }

    fn same_place(&self, a: &ZoneItem, b: &ZoneItem) -> bool {
        self.phone.same_place(&of_the_phone(a), &of_the_phone(b))
    }

    fn path_key(&self, path: &Path) -> String {
        self.phone.path_key(&self.at(path))
    }

    fn copy_within(
        &self,
        item: &ZoneItem,
        path: &Path,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        let copy = self.phone.copy_within(&of_the_phone(item), &self.at(path), cancel, written);
        copy.map(|item| self.told(item)).map_err(|failure| self.failed(failure))
    }
}
