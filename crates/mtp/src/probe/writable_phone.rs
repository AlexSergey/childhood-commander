//! An invented phone that keeps what it is sent, for the writing probe's tests. The user's objects are there too.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::codec::{Decoder, Encoder};
use crate::codes::{FORMAT_FOLDER, FORMAT_UNDEFINED, OK, Op};
use crate::container::ContainerKind;
use crate::datasets::ObjectInfo;
use crate::properties::Property;
use crate::session::scripted_link::{ScriptedLink, Transfer, answered, container};

pub(super) const STORAGE: u32 = 0x0001_0001;
/// The folder the user made for the probe.
pub(super) const USERS: u32 = 3;
pub(super) const USERS_NAME: &str = "CANARY-probe";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Kept {
    pub(super) handle: u32,
    /// 0 in the root.
    pub(super) parent: u32,
    pub(super) name: String,
    /// `None` is a folder.
    pub(super) bytes: Option<Vec<u8>>,
    pub(super) date: String,
}

pub(super) struct Phone {
    pub(super) objects: Vec<Kept>,
    /// The handles given to what was sent.
    pub(super) given: Vec<u32>,
    pub(super) access: u16,
    pub(super) free: u64,
    /// The last one announced, whose bytes come next.
    announced: Option<u32>,
    next: u32,
    /// The oddity answered the last command, so its data, if any comes, is thrown away.
    answered: bool,
    /// Finds names as Android's source does: only the exact case is looked up, but the file system ignores the case, so a
    /// file sent, renamed or moved onto another case of a name becomes one file with two handles.
    pub(super) ignores_case: bool,
    /// The pairs of handles that are one file by now.
    one_file: Vec<(u32, u32)>,
    /// The handles still listed whose file is gone.
    ghosts: Vec<u32>,
    /// What the phone makes of the storage, the parent and the handle it answers to `SendObjectInfo`.
    pub(super) misplaces: Option<Misplaces>,
}

pub(super) type Misplaces = Box<dyn FnMut([u32; 3]) -> Vec<u32> + Send>;

/// What a phone does its own way, before it answers; `None` leaves the question to the ordinary phone.
pub(super) type Oddity = Box<dyn FnMut(&mut Phone, u16, u32, &[u32]) -> Option<Vec<Transfer>> + Send>;

/// The phone as a test looks at it after a run.
#[derive(Clone)]
pub(super) struct Shared(Arc<Mutex<Phone>>);

impl Shared {
    pub(super) fn lock(&self) -> MutexGuard<'_, Phone> {
        self.0.lock().unwrap()
    }
}

pub(super) fn kept(handle: u32, parent: u32, name: &str, bytes: Option<&[u8]>) -> Kept {
    let date = "20210101T000000".to_owned();
    Kept { handle, parent, name: name.to_owned(), bytes: bytes.map(<[u8]>::to_vec), date }
}

/// Its photos, and the empty folder for the probe.
pub(super) fn users_objects() -> Vec<Kept> {
    vec![
        kept(1, 0, "CANARY-photos", None),
        kept(2, 1, "a.bin", Some(b"CANARY")),
        kept(USERS, 0, USERS_NAME, None),
        kept(4, 0, "CANARY.txt", Some(b"CANARY")),
    ]
}

/// The phone with `objects`, and the link to it.
pub(super) fn writable_phone(objects: Vec<Kept>, mut oddity: Oddity) -> (Shared, ScriptedLink) {
    let phone = Phone {
        objects,
        given: Vec::new(),
        access: 0,
        free: 1 << 40,
        announced: None,
        next: 100,
        answered: false,
        ignores_case: false,
        one_file: Vec::new(),
        ghosts: Vec::new(),
        misplaces: None,
    };
    let shared = Shared(Arc::new(Mutex::new(phone)));
    let (asked, sent) = (shared.clone(), shared.clone());
    let link = ScriptedLink::answering(512, move |op, transaction, params| {
        let phone = &mut *asked.lock();
        let odd = oddity(phone, op, transaction, params);
        phone.answered = odd.is_some();
        if let Some(transfers) = odd {
            return transfers;
        }
        if [Op::SendObjectInfo, Op::SendObject, Op::SetObjectPropValue, Op::SendPartialObject]
            .map(Op::code)
            .contains(&op)
        {
            return Vec::new();
        }
        phone.answer(op, transaction, params)
    })
    .taking(move |op, transaction, params, data| {
        let phone = &mut *sent.lock();
        if phone.answered {
            return Vec::new();
        }
        let answer = phone.take(op, params, data);
        vec![match answer {
            Ok(params) => answered(OK, transaction, &params),
            Err(code) => answered(code, transaction, &[]),
        }]
    });
    (shared, link)
}

/// An answer with `bytes` before it.
pub(super) fn with_data(op: u16, transaction: u32, bytes: &[u8]) -> Vec<Transfer> {
    vec![Transfer::Bytes(container(ContainerKind::Data, op, transaction, bytes)), answered(OK, transaction, &[])]
}

fn list(values: &[u32]) -> Vec<u8> {
    let mut encoder = Encoder::new();
    encoder.u32(u32::try_from(values.len()).unwrap());
    for value in values {
        encoder.u32(*value);
    }
    encoder.finish()
}

fn text(said: &str) -> Vec<u8> {
    let mut encoder = Encoder::new();
    encoder.string(said).unwrap();
    encoder.finish()
}

fn length(bytes: &[u8]) -> u64 {
    bytes.len() as u64
}

impl Kept {
    fn format(&self) -> u16 {
        if self.bytes.is_some() { FORMAT_UNDEFINED } else { FORMAT_FOLDER }
    }

    fn size(&self) -> u64 {
        self.bytes.as_deref().map_or(0, length)
    }

    pub(super) fn info(&self) -> Vec<u8> {
        let mut encoder = Encoder::new();
        encoder.u32(STORAGE);
        encoder.u16(self.format());
        encoder.u16(0);
        encoder.u32(u32::try_from(self.size()).unwrap());
        encoder.u16(0);
        for _ in 0..6 {
            encoder.u32(0);
        }
        encoder.u32(self.parent);
        encoder.u16(0);
        encoder.u32(0);
        encoder.u32(0);
        for said in [&self.name, "", &self.date, ""] {
            encoder.string(said).unwrap();
        }
        encoder.finish()
    }

    fn element(&self, property: u16, encoder: &mut Encoder) {
        encoder.u32(self.handle);
        encoder.u16(property);
        if property == Property::Size.code() {
            encoder.u16(0x0008);
            encoder.u64(self.size());
        } else if property == Property::Format.code() {
            encoder.u16(0x0004);
            encoder.u16(self.format());
        } else {
            encoder.u16(0xFFFF);
            encoder.string(if property == Property::Name.code() { &self.name } else { &self.date }).unwrap();
        }
    }
}

const NO_SUCH_OBJECT: u16 = 0x2009;

impl Phone {
    pub(super) fn find(&mut self, handle: u32) -> Option<&mut Kept> {
        self.objects.iter_mut().find(|object| object.handle == handle)
    }

    /// What is in `parent`, 0 for the root.
    pub(super) fn children(&self, parent: u32) -> Vec<u32> {
        self.objects.iter().filter(|object| object.parent == parent).map(|object| object.handle).collect()
    }

    /// Another object takes the name `name` in `parent`; one with the exact name there is in the way.
    fn takes_the_name(&mut self, handle: u32, parent: u32, name: &str) -> Result<(), u16> {
        if !self.ignores_case {
            return Ok(());
        }
        let there = |object: &&Kept| object.handle != handle && object.parent == parent;
        if self.objects.iter().filter(there).any(|object| object.name == name) {
            return Err(0x2002);
        }
        let other = self.objects.iter().filter(there).find(|object| object.name.eq_ignore_ascii_case(name));
        self.one_file.extend(other.map(|other| (handle, other.handle)));
        Ok(())
    }

    /// The bytes of `handle` are those of every handle of the same file.
    fn share_the_bytes(&mut self, handle: u32) {
        let bytes = self.find(handle).and_then(|object| object.bytes.clone());
        for (one, other) in self.one_file.clone() {
            if one == handle || other == handle {
                let twin = if one == handle { other } else { one };
                if let Some(twin) = self.find(twin) {
                    twin.bytes.clone_from(&bytes);
                }
            }
        }
    }

    fn answer(&mut self, op: u16, transaction: u32, params: &[u32]) -> Vec<Transfer> {
        match self.data(op, params) {
            Err(code) => vec![answered(code, transaction, &[])],
            Ok(None) => vec![answered(OK, transaction, &[])],
            Ok(Some(bytes)) => with_data(op, transaction, &bytes),
        }
    }

    fn data(&mut self, op: u16, params: &[u32]) -> Result<Option<Vec<u8>>, u16> {
        let param = |index: usize| params.get(index).copied().unwrap_or(0);
        let is = |operation: Op| operation.code() == op;
        if is(Op::OpenSession) || is(Op::CloseSession) {
            return Ok(None);
        }
        if is(Op::GetStorageIds) {
            return Ok(Some(list(&[STORAGE])));
        }
        if is(Op::GetStorageInfo) {
            let mut encoder = Encoder::new();
            for value in [4, 2, self.access] {
                encoder.u16(value);
            }
            encoder.u64(1 << 41);
            encoder.u64(self.free);
            encoder.u32(0);
            for said in ["storage CANARY", "volume CANARY"] {
                encoder.string(said).unwrap();
            }
            return Ok(Some(encoder.finish()));
        }
        if is(Op::GetObjectHandles) {
            return Ok(Some(list(&self.children(if param(2) == u32::MAX { 0 } else { param(2) }))));
        }
        if is(Op::GetObjectPropList) {
            let property = u16::try_from(param(2)).unwrap();
            // The folder's own entry comes with those inside.
            let shown = |object: &&Kept| object.handle == param(0) || object.parent == param(0);
            let mut encoder = Encoder::new();
            encoder.u32(u32::try_from(self.objects.iter().filter(shown).count()).unwrap());
            for object in self.objects.iter().filter(shown) {
                object.element(property, &mut encoder);
            }
            return Ok(Some(encoder.finish()));
        }
        let object = self.find(param(0)).ok_or(NO_SUCH_OBJECT)?;
        if is(Op::GetObjectInfo) {
            return Ok(Some(object.info()));
        }
        if is(Op::GetObjectPropValue) {
            let size = param(1) == u32::from(Property::Size.code());
            return Ok(Some(if size { object.size().to_le_bytes().to_vec() } else { text(&object.date) }));
        }
        if is(Op::GetObject) {
            return Ok(Some(object.bytes.clone().ok_or(0x2002_u16)?));
        }
        if is(Op::GetPartialObject64) {
            let bytes = object.bytes.as_ref().ok_or(0x2002_u16)?;
            let from = usize::try_from(param(1)).unwrap().min(bytes.len());
            let to = (from + usize::try_from(param(3)).unwrap()).min(bytes.len());
            return Ok(Some(bytes[from..to].to_vec()));
        }
        if is(Op::MoveObject) {
            let name = object.name.clone();
            self.takes_the_name(param(0), param(2), &name)?;
            self.find(param(0)).ok_or(NO_SUCH_OBJECT)?.parent = param(2);
            self.share_the_bytes(param(0));
        } else if is(Op::TruncateObject) {
            object.bytes.as_mut().unwrap().truncate(usize::try_from(param(1)).unwrap());
        } else if is(Op::DeleteObject) {
            if self.ghosts.contains(&param(0)) {
                return Err(0x2012);
            }
            for (one, other) in &self.one_file {
                if *one == param(0) || *other == param(0) {
                    self.ghosts.push(if *one == param(0) { *other } else { *one });
                }
            }
            // As the phones do it: with all that is inside.
            let mut gone = vec![param(0)];
            while let Some(handle) = gone.pop() {
                gone.extend(self.children(handle));
                self.objects.retain(|object| object.handle != handle);
            }
        } else if !is(Op::BeginEditObject) && !is(Op::EndEditObject) {
            return Err(0x2005);
        }
        Ok(None)
    }

    /// An operation whose data is whole.
    fn take(&mut self, op: u16, params: &[u32], data: &[u8]) -> Result<Vec<u32>, u16> {
        let param = |index: usize| params.get(index).copied().unwrap_or(0);
        if op == Op::SendObjectInfo.code() {
            let info = ObjectInfo::read(data).unwrap();
            let folder = info.format == FORMAT_FOLDER;
            if self.objects.iter().any(|object| object.parent == param(1) && object.name == info.name) {
                return Err(0x2002);
            }
            let handle = self.next;
            self.next += 1;
            let bytes = (!folder).then(Vec::new);
            let modified = info.modified.trim_end_matches('Z').to_owned();
            self.objects.push(Kept { handle, parent: param(1), name: info.name, bytes, date: modified });
            self.given.push(handle);
            self.announced = (!folder).then_some(handle);
            let answer = [param(0), param(1), handle];
            return Ok(self.misplaces.as_mut().map_or(answer.to_vec(), |misplaces| misplaces(answer)));
        }
        if op == Op::SendObject.code() {
            let announced = self.announced.take().ok_or(0x2015_u16)?;
            let object = self.find(announced).ok_or(NO_SUCH_OBJECT)?;
            object.bytes = Some(data.to_vec());
            let (parent, name) = (object.parent, object.name.clone());
            self.takes_the_name(announced, parent, &name)?;
            self.share_the_bytes(announced);
            return Ok(Vec::new());
        }
        let object = self.find(param(0)).ok_or(NO_SUCH_OBJECT)?;
        if op == Op::SetObjectPropValue.code() {
            let (parent, name) = (object.parent, Decoder::new(data).string().unwrap());
            self.takes_the_name(param(0), parent, &name)?;
            self.find(param(0)).ok_or(NO_SUCH_OBJECT)?.name = name;
            self.share_the_bytes(param(0));
        } else {
            let (bytes, offset) = (object.bytes.as_mut().unwrap(), usize::try_from(param(1)).unwrap());
            bytes.resize(bytes.len().max(offset + data.len()), 0);
            bytes[offset..offset + data.len()].copy_from_slice(data);
        }
        Ok(Vec::new())
    }
}
