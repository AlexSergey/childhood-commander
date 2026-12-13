//! The storages of the phone, the objects it lists and the files behind them.
//!
//! An object is an entry of the phone's list; its file is apart from it. So two entries can have one file, and an entry
//! can stay without any, as on the first phone.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use commander_core::Timestamp;

use super::content::{Content, Seed};
use super::names::folded;
use super::{Leftover, LeftoverActs};
use crate::Node;

/// The parent of what lies at a storage's root.
pub(super) const ROOT: u32 = 0;
/// 2026-01-02 03:04:05 UTC: every node's date.
const NODE_DATE: u64 = 1_767_323_045;
/// 2026-06-01 00:00:00 UTC: the date the phone gives by itself.
const PHONE_DATE: u64 = 1_780_272_000;

pub(super) const GENERAL_ERROR: u16 = 0x2002;
pub(super) const INVALID_STORAGE: u16 = 0x2008;
pub(super) const INVALID_HANDLE: u16 = 0x2009;
pub(super) const STORE_FULL: u16 = 0x200C;
pub(super) const STORE_READ_ONLY: u16 = 0x200E;
const PARTIAL_DELETION: u16 = 0x2012;
pub(super) const INVALID_PARENT: u16 = 0x201A;

pub(super) fn phone_date() -> Timestamp {
    Timestamp::from_secs(PHONE_DATE)
}

/// How the phone's storage treats names and entries without their file.
#[derive(Clone, Copy)]
pub(super) struct Customs {
    pub(super) ignores_case: bool,
    /// Refuses the names with a character the first phone refused.
    pub(super) refuses_characters: bool,
    pub(super) leftover: Leftover,
    pub(super) acts: LeftoverActs,
}

pub(super) struct Storage {
    pub(super) id: u32,
    pub(super) name: String,
    pub(super) total: u64,
    /// What all its files together may take.
    capacity: u64,
    pub(super) read_only: bool,
}

pub(super) struct Object {
    pub(super) storage: u32,
    pub(super) parent: u32,
    pub(super) name: Vec<u16>,
    pub(super) body: Body,
    /// The info and the format say the other kind.
    pub(super) mistaken: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Body {
    Folder {
        modified: Timestamp,
    },
    File(u32),
    /// The entry of a folder that could not be made. On a storage that ignores case it stands for what has its name.
    NotMade {
        stands_for: Option<u32>,
        modified: Timestamp,
    },
    /// The entry of a file that is gone, with what was last said of it.
    Lost {
        size: u64,
        modified: Timestamp,
    },
}

pub(super) struct File {
    storage: u32,
    pub(super) content: Arc<Content>,
    pub(super) modified: Timestamp,
}

pub(super) struct Tree {
    /// The phone's name, a part of what its files hold.
    phone: String,
    pub(super) customs: Customs,
    pub(super) storages: Vec<Storage>,
    pub(super) objects: BTreeMap<u32, Object>,
    /// The numbers that can be no handle, each with the folder that lists it.
    pub(super) numbers: Vec<(u32, u32)>,
    files: BTreeMap<u32, File>,
    next_handle: u32,
    next_file: u32,
}

impl Tree {
    pub(super) fn new(phone: &str) -> Self {
        let customs = Customs {
            ignores_case: false,
            refuses_characters: false,
            leftover: Leftover::StillListed,
            acts: LeftoverActs::Refused,
        };
        let (objects, files) = (BTreeMap::new(), BTreeMap::new());
        let phone = phone.to_owned();
        let (storages, numbers) = (Vec::new(), Vec::new());
        Self { phone, customs, storages, objects, numbers, files, next_handle: 1, next_file: 1 }
    }

    pub(super) fn add_storage(&mut self, name: &str, free: u64, total: u64, nodes: &[Node<'_>]) {
        // The first slot without a card: one taken out and put in again has its id again.
        let id_of = |slot: u32| slot << 16 | 1;
        let mut slot = 1;
        while self.storage(id_of(slot)).is_some() {
            slot += 1;
        }
        let id = id_of(slot);
        self.storages.push(Storage { id, name: name.to_owned(), total, capacity: free, read_only: false });
        for node in nodes {
            self.make(id, *node);
        }
        let used = self.used(id);
        if let Some(storage) = self.storages.last_mut() {
            storage.capacity = free.saturating_add(used);
        }
    }

    /// False when there is no storage `name`.
    pub(super) fn lock_storage(&mut self, name: &str) -> bool {
        let storage = self.storages.iter_mut().find(|storage| storage.name == name);
        storage.map(|storage| storage.read_only = true).is_some()
    }

    /// Whether `storage` takes a change.
    pub(super) fn is_writable(&self, storage: u32) -> Result<(), u16> {
        if self.storage(storage).is_some_and(|found| found.read_only) { Err(STORE_READ_ONLY) } else { Ok(()) }
    }

    /// The card `name` is taken out with all that is on it; its id.
    pub(super) fn remove_storage(&mut self, name: &str) -> Option<u32> {
        let id = self.storage_named(name)?;
        self.storages.retain(|storage| storage.id != id);
        self.objects.retain(|_, object| object.storage != id);
        self.files.retain(|_, file| file.storage != id);
        Some(id)
    }

    /// Makes `node`, the missing folders above it first; the handles of all that was made.
    pub(super) fn make(&mut self, storage: u32, node: Node<'_>) -> Vec<u32> {
        let (path, size) = match node {
            Node::Folder(path) => (path, None),
            Node::File(path, size) => (path, Some(size)),
        };
        let mut made = Vec::new();
        let mut parent = ROOT;
        let (above, name) = path.rsplit_once('/').unwrap_or(("", path));
        for folder in above.split('/').filter(|part| !part.is_empty()) {
            parent = self.child(storage, parent, folder, true).unwrap_or_else(|| {
                let handle = self.reserve();
                self.insert_folder(handle, storage, parent, units(folder), node_date());
                made.push(handle);
                handle
            });
        }
        let handle = self.reserve();
        match size {
            None => self.insert_folder(handle, storage, parent, units(name), node_date()),
            Some(size) => {
                self.insert_file(handle, storage, parent, units(name), self.made(handle, size), node_date());
            }
        }
        made.push(handle);
        made
    }

    /// The bytes of the file that gets `handle` first.
    fn made(&self, handle: u32, length: u64) -> Content {
        Content::made(Seed::of(&self.phone, handle), length)
    }

    /// A handle nobody had.
    pub(super) fn reserve(&mut self) -> u32 {
        self.next_handle += 1;
        self.next_handle - 1
    }

    pub(super) fn insert_folder(
        &mut self,
        handle: u32,
        storage: u32,
        parent: u32,
        name: Vec<u16>,
        modified: Timestamp,
    ) {
        let body = Body::Folder { modified };
        self.objects.insert(handle, Object { storage, parent, name, body, mistaken: false });
    }

    /// A folder announced under `name` was refused: by Android's source it is listed before it is made, and stays in the
    /// list when it cannot be made. Not so when the phone saw at once that the name is none, or has the very same one.
    pub(super) fn leave_entry_of_folder(&mut self, storage: u32, parent: u32, name: Vec<u16>, modified: Timestamp) {
        let there = self.children(storage, parent);
        if is_no_name(&name) || there.iter().any(|handle| self.objects[handle].name == name) {
            return;
        }
        let same = |handle: &u32| self.customs.ignores_case && folded(&self.objects[handle].name) == folded(&name);
        let body = Body::NotMade { stands_for: there.into_iter().find(same), modified };
        let handle = self.reserve();
        self.objects.insert(handle, Object { storage, parent, name, body, mistaken: false });
    }

    pub(super) fn insert_file(
        &mut self,
        handle: u32,
        storage: u32,
        parent: u32,
        name: Vec<u16>,
        content: Content,
        modified: Timestamp,
    ) {
        let file = self.next_file;
        self.next_file += 1;
        self.files.insert(file, File { storage, content: Arc::new(content), modified });
        self.objects.insert(handle, Object { storage, parent, name, body: Body::File(file), mistaken: false });
    }

    /// A second entry `name` beside `handle`, of the same file; false when it is no file.
    pub(super) fn add_second_entry(&mut self, handle: u32, name: &str) -> bool {
        let Some(Object { storage, parent, body: body @ Body::File(_), .. }) = self.objects.get(&handle) else {
            return false;
        };
        let second = Object { storage: *storage, parent: *parent, name: units(name), body: *body, mistaken: false };
        let new = self.reserve();
        self.objects.insert(new, second);
        true
    }

    /// A second object of the name of `handle`, 7 bytes long.
    pub(super) fn add_twin(&mut self, handle: u32) -> Option<u32> {
        let object = self.objects.get(&handle)?;
        let (storage, parent, name) = (object.storage, object.parent, object.name.clone());
        let twin = self.reserve();
        self.insert_file(twin, storage, parent, name, self.made(twin, 7), node_date());
        Some(twin)
    }

    pub(super) fn storage(&self, id: u32) -> Option<&Storage> {
        self.storages.iter().find(|storage| storage.id == id)
    }

    pub(super) fn storage_named(&self, name: &str) -> Option<u32> {
        self.storages.iter().find(|storage| storage.name == name).map(|storage| storage.id)
    }

    fn used(&self, storage: u32) -> u64 {
        self.files.values().filter(|file| file.storage == storage).map(|file| file.content.length()).sum()
    }

    pub(super) fn free(&self, storage: u32) -> u64 {
        self.storage(storage).map_or(0, |found| found.capacity.saturating_sub(self.used(storage)))
    }

    pub(super) fn children(&self, storage: u32, parent: u32) -> Vec<u32> {
        let mine = |object: &Object| object.storage == storage && object.parent == parent;
        self.objects.iter().filter(|(_, object)| mine(object)).map(|(handle, _)| *handle).collect()
    }

    /// The first object of this name, as text.
    fn child(&self, storage: u32, parent: u32, name: &str, folder: bool) -> Option<u32> {
        self.children(storage, parent).into_iter().find(|handle| {
            let object = &self.objects[handle];
            String::from_utf16_lossy(&object.name) == name && (!folder || object.is_folder())
        })
    }

    /// The first object at `storage name/path`.
    pub(super) fn find(&self, path: &str) -> Option<u32> {
        let (storage, path) = path.split_once('/')?;
        let storage = self.storage_named(storage)?;
        let mut parts = path.split('/').peekable();
        let mut at = ROOT;
        while let Some(part) = parts.next() {
            at = self.child(storage, at, part, parts.peek().is_some())?;
        }
        Some(at)
    }

    /// The path of `handle` in its storage.
    pub(super) fn path(&self, handle: u32) -> String {
        let mut parts = Vec::new();
        let mut at = handle;
        while let Some(object) = self.objects.get(&at) {
            parts.push(String::from_utf16_lossy(&object.name));
            at = object.parent;
        }
        parts.reverse();
        parts.join("/")
    }

    /// The file behind `handle`.
    pub(super) fn file(&self, handle: u32) -> Option<&File> {
        match self.objects.get(&handle)?.body {
            Body::File(file) => self.files.get(&file),
            Body::Folder { .. } | Body::NotMade { .. } | Body::Lost { .. } => None,
        }
    }

    pub(super) fn file_mut(&mut self, handle: u32) -> Option<&mut File> {
        match self.objects.get(&handle)?.body {
            Body::File(file) => self.files.get_mut(&file),
            Body::Folder { .. } | Body::NotMade { .. } | Body::Lost { .. } => None,
        }
    }

    /// The size and the date the phone has for `handle`; a folder has no size.
    pub(super) fn facts(&self, object: &Object) -> (Option<u64>, Timestamp) {
        match object.body {
            Body::Folder { modified } | Body::NotMade { modified, .. } => (None, modified),
            Body::Lost { size, modified } => (Some(size), modified),
            Body::File(file) => self
                .files
                .get(&file)
                .map_or((Some(0), phone_date()), |file| (Some(file.content.length()), file.modified)),
        }
    }

    /// The entry of a folder that was not made: listed as empty, a guess and the harder one, and it can hold nothing.
    pub(super) fn is_unmade_folder(&self, storage: u32, handle: u32) -> bool {
        let unmade = |object: &Object| object.storage == storage && matches!(object.body, Body::NotMade { .. });
        self.objects.get(&handle).is_some_and(unmade)
    }

    /// Whether `parent` can hold something in `storage`.
    pub(super) fn holds(&self, storage: u32, parent: u32) -> Result<(), u16> {
        if self.storage(storage).is_none() {
            return Err(INVALID_STORAGE);
        }
        let folder = |object: &Object| object.storage == storage && matches!(object.body, Body::Folder { .. });
        if parent == ROOT || self.objects.get(&parent).is_some_and(folder) { Ok(()) } else { Err(INVALID_PARENT) }
    }

    /// The phone's own check of a name before it takes it: the very same one only, so another case passes.
    ///
    /// On a storage that ignores case, where a folder is part of it and the name is there in any form that `folded` holds
    /// for the same (another case, another form of an accent, `ß` beside `ss`, a character nobody sees), it is refused.
    /// Not measured, and perhaps kinder than a phone: a folder renamed or moved onto an empty one of such a name may take
    /// its place in silence. So what this refuses proves nothing of a client's own check.
    pub(super) fn takes_name(
        &self,
        storage: u32,
        parent: u32,
        name: &[u16],
        folder: bool,
        moving: Option<u32>,
    ) -> Result<(), u16> {
        const REFUSED: &str = "\"*:<>?\\|";
        let refused =
            |unit: &u16| *unit < 0x20 || *unit == 0x7F || REFUSED.encode_utf16().any(|refused| refused == *unit);
        let bad = is_no_name(name) || self.customs.refuses_characters && name.iter().any(refused);
        let taken = self.children(storage, parent).into_iter().any(|handle| {
            let there = &self.objects[&handle];
            let another_kind = moving != Some(handle) && (folder || there.is_folder());
            there.name == name || self.customs.ignores_case && another_kind && folded(&there.name) == folded(name)
        });
        if bad || taken { Err(GENERAL_ERROR) } else { Ok(()) }
    }

    /// Another file of `length` bytes stands at the place of `handle`.
    pub(super) fn rewrite(&mut self, handle: u32, length: u64) {
        let content = Arc::new(self.made(handle, length));
        let Some(object) = self.objects.get_mut(&handle) else { return };
        let file = self.next_file;
        self.next_file += 1;
        self.files.insert(file, File { storage: object.storage, content, modified: phone_date() });
        object.body = Body::File(file);
        self.settle(handle, false);
    }

    pub(super) fn rename(&mut self, handle: u32, name: Vec<u16>) {
        if let Some(object) = self.objects.get_mut(&handle) {
            object.name = name;
        }
        self.settle(handle, false);
    }

    /// Moves `handle`, a folder with everything in it, to a place that can hold it.
    pub(super) fn relocate(&mut self, handle: u32, storage: u32, parent: u32) {
        if let Some(object) = self.objects.get_mut(&handle) {
            object.parent = parent;
        }
        for moved in self.with_everything_in_it(handle) {
            if let Some(object) = self.objects.get_mut(&moved) {
                object.storage = storage;
            }
            if let Some(file) = self.file_mut(moved) {
                file.storage = storage;
            }
        }
        self.settle(handle, false);
    }

    /// An object is announced, its file not there yet: by Android's source it is listed at once, without a file, and has
    /// its name from now on, also when nothing more comes. Where the storage holds the name for that of a file, what is
    /// done to the new entry is done to that file.
    pub(super) fn announce(&mut self, handle: u32, storage: u32, parent: u32, name: Vec<u16>, modified: Timestamp) {
        let same = |object: &Object| {
            object.storage == storage && object.parent == parent && folded(&object.name) == folded(&name)
        };
        let mut there = self.objects.values().filter(|_| self.customs.ignores_case).filter(|object| same(object));
        let body = there.find_map(Object::file).map_or(Body::Lost { size: 0, modified }, Body::File);
        self.objects.insert(handle, Object { storage, parent, name, body, mistaken: false });
    }

    /// The file of `handle` came to its place. The other entries of it whose name is not the place's lose it, and those
    /// whose name is have it now: what they had is replaced, in silence. `same_name`: also those of the very same name,
    /// on a phone that tells names apart by case.
    pub(super) fn settle(&mut self, handle: u32, same_name: bool) {
        let Some(Object { storage, parent, name, body: Body::File(file), .. }) = self.objects.get(&handle) else {
            return;
        };
        let (storage, parent, name, file) = (*storage, *parent, name.clone(), *file);
        let ignores_case = self.customs.ignores_case;
        let (mut left, mut takes) = (Vec::new(), Vec::new());
        for (other, object) in self.objects.iter().filter(|(other, _)| **other != handle) {
            let one_folder = object.storage == storage && object.parent == parent;
            let one_case = one_folder && folded(&object.name) == folded(&name);
            if matches!(object.body, Body::File(theirs) if theirs == file) {
                if !one_case {
                    left.push(*other);
                }
            } else if !object.is_folder() && one_case && (ignores_case || same_name && object.name == name) {
                takes.push(*other);
            }
        }
        for other in left {
            self.lose(other);
        }
        for other in takes {
            if let Some(object) = self.objects.get_mut(&other) {
                object.body = Body::File(file);
            }
        }
        self.forget_files();
    }

    /// The entry `handle` stays, its file is not its own any more.
    fn lose(&mut self, handle: u32) {
        let Some((Some(size), modified)) = self.objects.get(&handle).map(|object| self.facts(object)) else {
            return;
        };
        if let Some(object) = self.objects.get_mut(&handle) {
            object.body = Body::Lost { size, modified };
        }
    }

    /// Removes the files no entry has.
    fn forget_files(&mut self) {
        let had: BTreeSet<u32> = self.objects.values().filter_map(Object::file).collect();
        self.files.retain(|file, _| had.contains(file));
    }

    /// `handle` and, of a folder, everything below it.
    fn with_everything_in_it(&self, handle: u32) -> Vec<u32> {
        let mut all = vec![handle];
        let mut next = 0;
        while let Some(parent) = all.get(next).copied() {
            all.extend(self.objects.iter().filter(|(_, object)| object.parent == parent).map(|(handle, _)| *handle));
            next += 1;
        }
        all
    }

    /// The bytes of `handle`, of a folder with everything in it.
    pub(super) fn size_of(&self, handle: u32) -> u64 {
        self.with_everything_in_it(handle)
            .into_iter()
            .filter_map(|handle| self.file(handle))
            .map(|file| file.content.length())
            .sum()
    }

    pub(super) fn is_inside(&self, handle: u32, folder: u32) -> bool {
        self.with_everything_in_it(folder).contains(&handle)
    }

    /// Removes the entry `handle`, with everything in it, and their files; the other entries of them are left without.
    pub(super) fn remove(&mut self, handle: u32) {
        let removed: BTreeSet<u32> = self
            .with_everything_in_it(handle)
            .into_iter()
            .filter_map(|gone| self.objects.remove(&gone))
            .filter_map(|object| object.file())
            .collect();
        let left: Vec<u32> = self
            .objects
            .iter()
            .filter(|(_, object)| object.file().is_some_and(|file| removed.contains(&file)))
            .map(|(handle, _)| *handle)
            .collect();
        for other in left {
            self.lose(other);
        }
        self.forget_files();
    }

    /// What a delete of `handle` does when the client asks for it.
    pub(super) fn delete(&mut self, handle: u32) -> Result<(), u16> {
        match (self.objects.get(&handle).map(|object| object.body), self.customs.leftover) {
            (None, _) | (Some(Body::Lost { .. }), Leftover::Unknown) => Err(INVALID_HANDLE),
            (Some(Body::Lost { .. }), Leftover::StillListed) => Ok(()),
            (Some(Body::Lost { .. }), Leftover::Refused) => Err(PARTIAL_DELETION),
            (Some(Body::NotMade { stands_for, .. }), _) => {
                self.remove(handle);
                // The path is the same: what has the name goes, a folder with everything in it.
                if let Some(old) = stands_for {
                    self.remove(old);
                }
                Ok(())
            }
            (Some(_), _) => {
                self.remove(handle);
                Ok(())
            }
        }
    }

    /// Every object gets the next number, so an old handle means another one.
    pub(super) fn move_handles_on(&mut self) {
        self.objects = std::mem::take(&mut self.objects)
            .into_iter()
            .map(|(handle, object)| {
                let parent = if object.parent == ROOT { ROOT } else { object.parent + 1 };
                let body = match object.body {
                    Body::NotMade { stands_for, modified } => {
                        Body::NotMade { stands_for: stands_for.map(|old| old + 1), modified }
                    }
                    body => body,
                };
                (handle + 1, Object { parent, body, ..object })
            })
            .collect();
        self.next_handle += 1;
    }
}

impl Object {
    pub(super) fn is_folder(&self) -> bool {
        matches!(self.body, Body::Folder { .. } | Body::NotMade { .. })
    }

    /// Whether it can be renamed or moved: an entry of a folder that was not made is refused, as nothing was seen of it.
    pub(super) fn has_a_place(&self) -> Result<(), u16> {
        if matches!(self.body, Body::NotMade { .. }) { Err(GENERAL_ERROR) } else { Ok(()) }
    }

    pub(super) fn is_lost(&self) -> bool {
        matches!(self.body, Body::Lost { .. })
    }

    fn file(&self) -> Option<u32> {
        match self.body {
            Body::File(file) => Some(file),
            Body::Folder { .. } | Body::NotMade { .. } | Body::Lost { .. } => None,
        }
    }
}

fn node_date() -> Timestamp {
    Timestamp::from_secs(NODE_DATE)
}

pub(super) fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// By Android's source a path is made of a name, and these would lead elsewhere.
fn is_no_name(name: &[u16]) -> bool {
    name.is_empty() || name == units(".") || name == units("..") || name.contains(&u16::from(b'/'))
}
