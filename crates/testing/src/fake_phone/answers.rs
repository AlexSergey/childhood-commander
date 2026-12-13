//! What each operation does to the phone and what it answers.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::content::Content;
use super::fault::PhoneOperation as Op;
use super::names::cut;
use super::state::{Announcement, Edited, KEEPS_PARTIAL, Session, State};
use super::tree::{
    GENERAL_ERROR, INVALID_HANDLE, INVALID_PARENT, INVALID_STORAGE, Object, ROOT, STORE_FULL, phone_date,
};
use super::wire::{self, ALL, DeviceFacts, ObjectFacts, Writer};
use super::{Leftover, LeftoverActs};

pub(super) const OK: u16 = 0x2001;
const SESSION_NOT_OPEN: u16 = 0x2003;
const INVALID_TRANSACTION: u16 = 0x2004;
const NOT_SUPPORTED: u16 = 0x2005;
/// The data was not whole.
pub(super) const INCOMPLETE: u16 = 0x2007;
const ACCESS_DENIED: u16 = 0x200F;
const BY_FORMAT_UNSUPPORTED: u16 = 0x2014;
const NOTHING_ANNOUNCED: u16 = 0x2015;
const SESSION_ALREADY_OPEN: u16 = 0x201E;
const INVALID_PROPERTY: u16 = 0xA801;
const BY_GROUP_UNSUPPORTED: u16 = 0xA807;
const BY_DEPTH_UNSUPPORTED: u16 = 0xA808;

/// "Done", with the data for the host and the response's parameters; or the code of a refusal.
pub(super) type Answer = Result<Given, u16>;

#[derive(Default)]
pub(super) struct Given {
    pub(super) data: Option<Part>,
    pub(super) parameters: Vec<u32>,
}

impl Given {
    fn bytes(bytes: Vec<u8>) -> Self {
        Self { data: Some(Part::bytes(bytes)), parameters: Vec::new() }
    }
}

/// The bytes of a content from one place on.
pub(super) struct Part {
    pub(super) content: Arc<Content>,
    pub(super) from: u64,
    pub(super) length: u64,
}

impl Part {
    pub(super) fn whole(content: Arc<Content>) -> Self {
        Self { from: 0, length: content.length(), content }
    }

    pub(super) fn bytes(bytes: Vec<u8>) -> Self {
        Self::whole(Arc::new(Content::kept(bytes)))
    }

    pub(super) fn read(&self, offset: u64, most: u64) -> Vec<u8> {
        self.content.read(self.from + offset, most.min(self.length.saturating_sub(offset)))
    }
}

/// What the data on its way to the phone is for.
pub(super) enum Job {
    /// The data is taken and nothing is done.
    Refused(u16),
    Announce {
        storage: u32,
        parent: u32,
    },
    Rename {
        handle: u32,
    },
    /// The bytes go into the file as they come, at most `room` of them.
    Object {
        handle: u32,
        room: u64,
        announced: Option<u64>,
    },
    Edit {
        handle: u32,
        offset: u64,
        size: u64,
    },
}

/// The parameter `at`; one that was not sent is 0.
fn parameter(parameters: &[u32], at: usize) -> u32 {
    parameters.get(at).copied().unwrap_or_default()
}

/// The 64 bits of two parameters, the low half first.
fn long(parameters: &[u32], at: usize) -> u64 {
    u64::from(parameter(parameters, at)) | u64::from(parameter(parameters, at + 1)) << 32
}

impl State {
    /// Whether the phone takes this command at all: its session, its number, its ability.
    pub(super) fn admits(&mut self, op: Op, transaction: u32) -> Result<(), u16> {
        // These two come before a session and have no number of their own.
        if transaction == 0 && matches!(op, Op::GetDeviceInfo | Op::OpenSession) {
            return Ok(());
        }
        let Some(session) = &mut self.session else {
            return if op == Op::GetDeviceInfo { Ok(()) } else { Err(SESSION_NOT_OPEN) };
        };
        // After the last number the count starts at 1 again.
        let again = session.last == ALL - 1 && transaction == 1;
        if transaction == 0 || transaction == ALL || transaction <= session.last && !again {
            let last = session.last;
            self.broke(format!("the transaction {transaction} after the transaction {last}"));
            return Err(INVALID_TRANSACTION);
        }
        session.last = transaction;
        if self.offers(op) { Ok(()) } else { Err(NOT_SUPPORTED) }
    }

    /// Does `op`, one without data for the phone.
    pub(super) fn act(&mut self, op: Op, parameters: &[u32]) -> Answer {
        let first = parameter(parameters, 0);
        match op {
            Op::GetDeviceInfo => {
                let operations = self.operations();
                let serial = self.serial.as_deref().unwrap_or_default();
                Ok(Given::bytes(wire::device_info(&DeviceFacts {
                    operations: &operations,
                    tells_changes: self.habits.tells_changes,
                    model: &self.model,
                    serial,
                })))
            }
            Op::OpenSession => self.open_session(),
            Op::CloseSession => {
                self.session = None;
                Ok(Given::default())
            }
            Op::GetStorageIds => Ok(Given::bytes(self.storage_ids())),
            Op::GetStorageInfo => self.storage_info(first),
            Op::GetObjectHandles => self.handles(parameters),
            Op::GetObjectInfo => self.said(first).map(|facts| Given::bytes(wire::object_info(&facts))),
            Op::GetObject => {
                let content = self.readable(first)?;
                Ok(Given { data: Some(Part::whole(content)), parameters: Vec::new() })
            }
            Op::GetPartialObject64 => self.part(first, long(parameters, 1), parameter(parameters, 3)),
            Op::DeleteObject => self.delete(first),
            Op::MoveObject => self.move_object(first, parameter(parameters, 1), parameter(parameters, 2)),
            Op::GetPropertiesSupported => {
                let codes = wire::PROPERTIES.iter().filter_map(|code| u16::try_from(*code).ok());
                let mut writer = Writer::default();
                writer.u16s(&codes.collect::<Vec<u16>>());
                Ok(Given::bytes(writer.0))
            }
            Op::GetPropertyValue => {
                let facts = self.said(first)?;
                let (_, value) = wire::property(&facts, parameter(parameters, 1)).ok_or(INVALID_PROPERTY)?;
                Ok(Given::bytes(value))
            }
            Op::GetPropertyList => self.property_list(parameters),
            Op::BeginEditObject => self.begin_edit(first),
            Op::TruncateObject => self.truncate(first, long(parameters, 1)),
            Op::EndEditObject => self.end_edit(first),
            Op::SendObjectInfo | Op::SendObject | Op::SetPropertyValue | Op::SendPartialObject | Op::Other(_) => {
                Err(NOT_SUPPORTED)
            }
        }
    }

    fn open_session(&mut self) -> Answer {
        if self.session.is_some() {
            return Err(SESSION_ALREADY_OPEN);
        }
        self.session = Some(Session {
            last: 0,
            storages_late: self.habits.storages_late,
            edited: BTreeMap::new(),
            announced: None,
        });
        Ok(Given::default())
    }

    fn shows_storages(&self) -> bool {
        !self.locked && !self.session.as_ref().is_some_and(|session| session.storages_late)
    }

    fn storage_ids(&mut self) -> Vec<u8> {
        let mut ids = Vec::new();
        if self.shows_storages() {
            ids.extend(self.tree.storages.iter().map(|storage| storage.id));
        } else if !self.locked {
            if let Some(session) = &mut self.session {
                session.storages_late = false;
            }
            self.tell_of_storages();
        }
        let mut writer = Writer::default();
        writer.u32s(&ids);
        writer.0
    }

    fn storage_info(&self, id: u32) -> Answer {
        let storage = self.tree.storage(id).filter(|_| self.shows_storages()).ok_or(INVALID_STORAGE)?;
        let kind = if self.habits.fixed_memory { 3 } else { 4 };
        Ok(Given::bytes(wire::storage_info(kind, storage.read_only, storage.total, self.tree.free(id), &storage.name)))
    }

    fn handles(&mut self, parameters: &[u32]) -> Answer {
        let (storage, format, parent) = (parameter(parameters, 0), parameter(parameters, 1), parameter(parameters, 2));
        self.place(storage, ROOT)?;
        if format != 0 {
            return Err(BY_FORMAT_UNSUPPORTED);
        }
        let handles = match parent {
            0 => {
                self.broke("GetObjectHandles with the parent 0, which means every object of the storage");
                let mine = self.tree.objects.iter().filter(|(_, object)| object.storage == storage);
                mine.map(|(handle, _)| *handle).collect()
            }
            ALL => self.tree.children(storage, ROOT),
            folder => {
                if !self.tree.is_unmade_folder(storage, folder) {
                    self.place(storage, folder)?;
                }
                let numbers = self.tree.numbers.iter().filter(|(listed_in, _)| *listed_in == folder);
                let numbers = numbers.map(|(_, number)| *number);
                self.tree.children(storage, folder).into_iter().chain(numbers).collect()
            }
        };
        let mut writer = Writer::default();
        writer.u32s(&handles);
        Ok(Given::bytes(writer.0))
    }

    /// Whether something can be put there.
    fn place(&self, storage: u32, parent: u32) -> Result<(), u16> {
        if self.shows_storages() { self.tree.holds(storage, parent) } else { Err(INVALID_STORAGE) }
    }

    /// The object of `handle`, when the phone says anything of it.
    fn object(&self, handle: u32) -> Result<&Object, u16> {
        let unknown = |object: &&Object| object.is_lost() && self.tree.customs.leftover == Leftover::Unknown;
        let found = self.tree.objects.get(&handle).filter(|_| self.shows_storages());
        found.filter(|object| !unknown(object)).ok_or(INVALID_HANDLE)
    }

    /// What the phone says of `handle`.
    fn said(&self, handle: u32) -> Result<ObjectFacts, u16> {
        let object = self.object(handle)?;
        let (size, modified) = self.tree.facts(object);
        let empty = object.is_lost() && self.tree.customs.leftover == Leftover::Refused;
        let modified = wire::date(modified, self.habits.zone);
        let edited = self.session.as_ref().and_then(|session| session.edited.get(&handle));
        let size = edited.map_or(size, |edited| Some(edited.size_before));
        Ok(ObjectFacts {
            storage: if self.habits.names_storages { object.storage } else { 0 },
            parent: object.parent,
            folder: object.is_folder() != object.mistaken,
            size: size.filter(|_| !empty).unwrap_or_default(),
            name: object.name.clone(),
            created: if self.habits.says_when_made { modified.clone() } else { String::new() },
            modified,
        })
    }

    /// Whether a rename or a move, or a read, of an entry without its file is answered as done.
    fn acts_on_lost(&self) -> Result<(), u16> {
        let customs = &self.tree.customs;
        let done = customs.leftover == Leftover::StillListed && customs.acts == LeftoverActs::Done;
        if done { Ok(()) } else { Err(GENERAL_ERROR) }
    }

    fn readable(&self, handle: u32) -> Result<Arc<Content>, u16> {
        let object = self.object(handle)?;
        if object.is_lost() {
            self.acts_on_lost()?;
            return Ok(Arc::default());
        }
        self.tree.file(handle).map(|file| Arc::clone(&file.content)).ok_or(GENERAL_ERROR)
    }

    fn part(&self, handle: u32, from: u64, most: u32) -> Answer {
        let mut content = self.readable(handle)?;
        let mut from = from;
        if from > content.length() && !self.object(handle)?.is_lost() {
            // By Android's source the length left runs over there, and what comes is not the file's. A guess, the harder.
            content = Arc::new(Content::zeros(u64::from(most)));
            from = 0;
        }
        let length = content.length().saturating_sub(from).min(most.min(self.habits.most_of_a_part).into());
        let came = u32::try_from(length).unwrap_or(most);
        Ok(Given { data: Some(Part { content, from, length }), parameters: vec![came] })
    }

    fn delete(&mut self, handle: u32) -> Answer {
        if handle == 0 || handle == ALL {
            self.broke(format!("a delete of {handle:#X}, which can mean every object"));
            return Err(INVALID_HANDLE);
        }
        self.tree.is_writable(self.object(handle)?.storage)?;
        self.tree.delete(handle)?;
        Ok(Given::default())
    }

    fn move_object(&mut self, handle: u32, storage: u32, parent: u32) -> Answer {
        let object = self.object(handle)?;
        let (name, folder, from) = (object.name.clone(), object.is_folder(), object.storage);
        object.has_a_place()?;
        self.place(storage, parent)?;
        self.tree.is_writable(from).and_then(|()| self.tree.is_writable(storage))?;
        if self.tree.is_inside(parent, handle) {
            return Err(INVALID_PARENT);
        }
        if object.is_lost() {
            self.acts_on_lost()?;
        }
        self.tree.takes_name(storage, parent, &name, folder, Some(handle))?;
        if storage != from && self.tree.size_of(handle) > self.tree.free(storage) {
            return Err(STORE_FULL);
        }
        self.tree.relocate(handle, storage, parent);
        Ok(Given::default())
    }

    fn property_list(&self, parameters: &[u32]) -> Answer {
        let (handle, property) = (parameter(parameters, 0), parameter(parameters, 2));
        if parameter(parameters, 1) != 0 {
            return Err(BY_FORMAT_UNSUPPORTED);
        }
        if parameter(parameters, 3) != 0 {
            return Err(BY_GROUP_UNSUPPORTED);
        }
        let depth = parameter(parameters, 4);
        if depth > 1 {
            return Err(BY_DEPTH_UNSUPPORTED);
        }
        let storage = self.object(handle)?.storage;
        let mut listed = if depth == 1 { self.tree.children(storage, handle) } else { Vec::new() };
        let own = if self.habits.own_entry_last { listed.len() } else { 0 };
        listed.insert(own, handle);
        // One the phone says nothing of is not among them.
        let facts: Vec<(u32, ObjectFacts)> =
            listed.into_iter().filter_map(|handle| Some((handle, self.said(handle).ok()?))).collect();
        let mut writer = Writer::default();
        writer.count(facts.len());
        for (handle, facts) in facts {
            let (kind, value) = wire::property(&facts, property).ok_or(INVALID_PROPERTY)?;
            writer.u32(handle).u16(u16::try_from(property).unwrap_or_default()).u16(kind);
            writer.0.extend(value);
        }
        Ok(Given::bytes(writer.0))
    }

    fn begin_edit(&mut self, handle: u32) -> Answer {
        self.tree.is_writable(self.object(handle)?.storage)?;
        let size_before = self.tree.file(handle).ok_or(GENERAL_ERROR)?.content.length();
        let session = self.session.as_mut().filter(|session| !session.edited.contains_key(&handle));
        session.ok_or(GENERAL_ERROR)?.edited.insert(handle, Edited { size_before, is_asked_to_end: false });
        Ok(Given::default())
    }

    fn edited(&self, handle: u32) -> Result<(), u16> {
        self.object(handle)?;
        let edited = self.session.as_ref().is_some_and(|session| session.edited.contains_key(&handle));
        if edited { Ok(()) } else { Err(GENERAL_ERROR) }
    }

    fn truncate(&mut self, handle: u32, length: u64) -> Answer {
        self.edited(handle)?;
        let object = self.object(handle)?;
        let free = self.tree.free(object.storage);
        let file = self.tree.file_mut(handle).ok_or(GENERAL_ERROR)?;
        if length.saturating_sub(file.content.length()) > free {
            return Err(STORE_FULL);
        }
        Arc::make_mut(&mut file.content).resize(length);
        Ok(Given::default())
    }

    fn end_edit(&mut self, handle: u32) -> Answer {
        self.edited(handle)?;
        if let Some(session) = &mut self.session {
            session.edited.remove(&handle);
        }
        self.tree.file_mut(handle).ok_or(GENERAL_ERROR)?.modified = phone_date();
        Ok(Given::default())
    }

    /// The command of an operation with data came: what its data will be for.
    pub(super) fn begin(&mut self, op: Op, parameters: &[u32], announced: Option<Announcement>) -> Job {
        let (first, second) = (parameter(parameters, 0), parameter(parameters, 1));
        let job = match op {
            Op::SendObjectInfo => {
                let parent = match second {
                    ALL => Ok(ROOT),
                    ROOT => Err(INVALID_PARENT),
                    folder => Ok(folder),
                };
                parent.and_then(|parent| {
                    self.place(first, parent)?;
                    self.tree.is_writable(first)?;
                    Ok(Job::Announce { storage: first, parent })
                })
            }
            Op::SendObject => announced.ok_or(NOTHING_ANNOUNCED).and_then(|announced| self.begin_object(announced)),
            Op::SetPropertyValue => self
                .object(first)
                .and_then(|object| self.tree.is_writable(object.storage))
                .and_then(|()| match second {
                    wire::NAME => Ok(Job::Rename { handle: first }),
                    known if wire::PROPERTIES.contains(&known) => Err(ACCESS_DENIED),
                    _ => Err(INVALID_PROPERTY),
                }),
            _ => self.begin_part(first, long(parameters, 1), u64::from(parameter(parameters, 3))),
        };
        job.unwrap_or_else(Job::Refused)
    }

    /// The file is there from now on, empty: what had its name, in another case too, is emptied with it.
    fn begin_object(&mut self, announced: Announcement) -> Result<Job, u16> {
        let Announcement { handle, storage, parent, name, modified, size } = announced;
        self.place(storage, parent)?;
        self.tree.insert_file(handle, storage, parent, name, Content::default(), modified);
        self.tree.settle(handle, true);
        Ok(Job::Object { handle, room: self.tree.free(storage), announced: size })
    }

    fn begin_part(&self, handle: u32, offset: u64, size: u64) -> Result<Job, u16> {
        self.edited(handle)?;
        let length = self.tree.file(handle).ok_or(GENERAL_ERROR)?.content.length();
        let grows = offset.saturating_add(size).saturating_sub(length);
        if offset > length {
            Err(GENERAL_ERROR)
        } else if grows > self.tree.free(self.object(handle)?.storage) {
            Err(STORE_FULL)
        } else {
            Ok(Job::Edit { handle, offset, size })
        }
    }

    /// The bytes of a file go where they belong as they come; `before` came already.
    pub(super) fn store(&mut self, job: &Job, before: u64, bytes: &[u8]) {
        let (handle, offset, most) = match *job {
            Job::Object { handle, room, .. } => (handle, 0, room),
            Job::Edit { handle, offset, size } => (handle, offset, size),
            Job::Refused(_) | Job::Announce { .. } | Job::Rename { .. } => return,
        };
        let fits = usize::try_from(most.saturating_sub(before)).unwrap_or(usize::MAX).min(bytes.len());
        if let Some(file) = self.tree.file_mut(handle) {
            Arc::make_mut(&mut file.content).write(offset + before, &bytes[..fits]);
        }
    }

    /// All the data came, `came` bytes, `first` of them with the header; `kept` are those of a dataset.
    pub(super) fn finish(&mut self, job: &Job, came: u64, first: u64, kept: &[u8]) -> Answer {
        match *job {
            Job::Refused(code) => Err(code),
            Job::Announce { storage, parent } => self.announce(storage, parent, kept),
            Job::Rename { handle } => self.rename(handle, kept),
            Job::Object { room, announced, .. } => {
                let another = announced.filter(|announced| *announced != came);
                if let Some(announced) = another {
                    self.broke(format!("a send of {came} bytes after {announced} were announced"));
                }
                if came <= room && another.is_none() {
                    return Ok(Given::default());
                }
                self.undo(job);
                Err(if came > room { STORE_FULL } else { INCOMPLETE })
            }
            Job::Edit { size, .. } if came != size => Err(INCOMPLETE),
            // By Android's source the bytes that came with the header are not counted.
            Job::Edit { .. } => Ok(Given { data: None, parameters: vec![u32::try_from(came - first).unwrap_or(ALL)] }),
        }
    }

    /// The data was cut short: a file sent is gone, unless the phone keeps what came. An edit stays as far as it came.
    pub(super) fn undo(&mut self, job: &Job) {
        let Job::Object { handle, .. } = job else { return };
        if self.habits.keeps_partial {
            self.unused.remove(KEEPS_PARTIAL);
        } else {
            self.tree.remove(*handle);
        }
    }

    fn announce(&mut self, storage: u32, parent: u32, dataset: &[u8]) -> Answer {
        let mut announced = wire::read_object_info(dataset).ok_or(INCOMPLETE)?;
        announced.name = cut(announced.name);
        self.place(storage, parent)?;
        let taken = self.tree.takes_name(storage, parent, &announced.name, announced.folder, None);
        if taken.is_err() && announced.folder {
            self.tree.leave_entry_of_folder(storage, parent, announced.name.clone(), phone_date());
        }
        taken?;
        if announced.size != ALL && u64::from(announced.size) > self.tree.free(storage) {
            return Err(STORE_FULL);
        }
        let sent = wire::read_date(&announced.modified, self.habits.zone).filter(|_| self.habits.keeps_dates);
        let modified = sent.unwrap_or_else(phone_date);
        let handle = self.tree.reserve();
        if announced.folder {
            self.tree.insert_folder(handle, storage, parent, announced.name, modified);
        } else {
            self.tree.announce(handle, storage, parent, announced.name.clone(), modified);
            let size = (announced.size != ALL).then(|| u64::from(announced.size));
            let next = Announcement { handle, storage, parent, name: announced.name, modified, size };
            if let Some(session) = &mut self.session {
                session.announced = Some(next);
            }
        }
        Ok(Given { data: None, parameters: vec![storage, parent, handle] })
    }

    fn rename(&mut self, handle: u32, value: &[u8]) -> Answer {
        let name = cut(wire::read_text(value).ok_or(INCOMPLETE)?);
        let object = self.object(handle)?;
        object.has_a_place()?;
        if object.is_lost() {
            self.acts_on_lost()?;
        }
        self.tree.takes_name(object.storage, object.parent, &name, object.is_folder(), Some(handle))?;
        self.tree.rename(handle, name);
        Ok(Given::default())
    }
}
