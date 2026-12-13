//! New files and folders on a phone, and what a stopped send leaves there.
//!
//! From the announcement on the phone may list the new entry, also when no byte follows; and where the storage ignores
//! case, an entry that came onto another case of a name stands for the old file there. So what is left is handed back
//! to be deleted only when the phone itself, asked anew, says of it all that was sent.

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    CancelToken, EntryKind, FIRST_BYTES, Leftover, NOT_AS_SENT, NewFile, PUT_ELSEWHERE, WriteFailure, ZoneError,
    ZoneItem,
};

use super::reading::gives_a_byte;
use super::{Halt, Held, PhoneFiles, failed, largest, locked};
use crate::acts;
use crate::codes::{INVALID_HANDLE, Op};
use crate::datasets::{Access, Handle, NewObject};
use crate::dates::{kept, written_date};
use crate::error::MtpError;
use crate::folders::objects::{Said, names_of};
use crate::names::is_plain;
use crate::session::questions::{ObjectSize, ROOT};
use crate::session::{ActError, Flow, Turn};
use crate::tree::{Mark, Object};

/// What is to be made, with its announcement ready: nothing is left to do between the last check and the request.
pub(super) struct New<'a> {
    /// The names of the folders down to its own.
    above: Vec<&'a str>,
    name: &'a str,
    /// `None` for a folder.
    size: Option<u64>,
    /// What the storage must have free for it; a copy within is announced empty and filled after.
    room: u64,
    dataset: Vec<u8>,
}

impl<'a> New<'a> {
    /// `None` for a path or a name that a phone cannot have.
    fn of(path: &'a Path, size: Option<u64>, modified: Option<&str>) -> Option<Self> {
        let mut above = names_of(path)?;
        let name = above.pop().filter(|name| is_plain(name))?;
        let dataset = NewObject { name, size, modified }.encode().ok()?;
        Some(Self { above, name, size, room: size.unwrap_or(0), dataset })
    }

    /// An empty file that is to be filled with `room` bytes.
    pub(super) fn to_be_filled(path: &'a Path, room: u64) -> Option<Self> {
        Self::of(path, Some(0), None).map(|new| Self { room, ..new })
    }
}

/// The entry the phone made for an announcement: its handle was checked, and no one had it before.
pub(super) struct Entry<'a> {
    folder: PathBuf,
    parent: Option<Handle>,
    name: &'a str,
    pub(super) handle: Handle,
}

/// The bytes of a file on their way: what the phone must have, if what it has is ours. Keeps the error of their reader,
/// which the session does not.
struct Source<'a> {
    bytes: &'a mut dyn Read,
    first: Vec<u8>,
    read: u64,
    failed: Option<ZoneError>,
}

impl<'a> Source<'a> {
    fn new(bytes: &'a mut dyn Read) -> Self {
        Self { bytes, first: Vec::new(), read: 0, failed: None }
    }

    /// Why it gave fewer bytes than the file has; one that only ended is not what was planned.
    fn error(self) -> ZoneError {
        self.failed.unwrap_or(ZoneError::Changed)
    }
}

impl Read for Source<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let read = self.bytes.read(into).inspect_err(|error| {
            // After this one the caller asks again.
            if error.kind() != io::ErrorKind::Interrupted {
                self.failed = Some(ZoneError::of(error));
            }
        })?;
        let wanted = size_of(FIRST_BYTES).saturating_sub(self.first.len());
        self.first.extend(into.iter().take(read.min(wanted)));
        self.read += read as u64;
        Ok(read)
    }
}

pub(super) fn size_of(bytes: u64) -> usize {
    usize::try_from(bytes).unwrap_or(usize::MAX)
}

/// The error of an act, whatever is known of its end: that is said by what is left.
fn inner(error: ActError) -> MtpError {
    match error {
        ActError::NotDone(error) | ActError::Unknown(error) => error,
    }
}

/// What a write says whose act ended so: a lost answer is never "silent", which would say that nothing was changed.
pub(super) fn stopped(error: ActError) -> Halt {
    match inner(error) {
        error @ (MtpError::Cancelled | MtpError::Refused { .. } | MtpError::SourceEnded) => Halt::Asked(error),
        error @ (MtpError::Malformed | MtpError::Link(_)) => Halt::Unknown(error),
    }
}

impl PhoneFiles {
    pub(super) fn write_file(
        &self,
        path: &Path,
        new: &NewFile,
        bytes: &mut dyn Read,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        let mut left = Leftover::Nothing;
        let done = self.written(path, new, bytes, cancel, written, &mut left);
        done.map_err(|error| WriteFailure { error, left })
    }

    fn written(
        &self,
        path: &Path,
        new: &NewFile,
        bytes: &mut dyn Read,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
        left: &mut Leftover,
    ) -> Result<ZoneItem, ZoneError> {
        let (size, date) = (new.size.get(), new.modified.and_then(written_date));
        let file = New::of(path, Some(size), date.as_deref()).ok_or(ZoneError::Unsupported)?;
        let held = self.held_to_write(cancel)?;
        if largest(held.session().abilities()).is_some_and(|largest| new.size > largest) {
            return Err(ZoneError::TooLarge);
        }
        let done = Self::act(&held, cancel, |turn| {
            let entry = self.announced(turn, &held, &file, left)?;
            let first = self.filled(turn, &held, &entry, size, bytes, written, left)?;
            // What became of it is asked whatever the user wants by now.
            let never = CancelToken::new();
            self.seen_as_sent(&mut turn.with_token(&never), &held, &entry, size, &first, left)
        });
        if let (Ok(item), Some(sent)) = (&done, new.modified.filter(|_| date.is_some())) {
            held.tree(|tree| tree.date_came_back(kept(sent, item.modified)));
        }
        if done.is_ok() || *left != Leftover::Nothing {
            // For the space the tabs show.
            held.storage.source.refresh_storages(held.session().epoch());
        }
        done
    }

    /// Sends the bytes of `entry`, which was announced right before; the first of them. An error says in `left` what is
    /// there.
    #[expect(clippy::too_many_arguments, reason = "the entry, its bytes, and what is told of them")]
    pub(super) fn filled(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        entry: &Entry<'_>,
        size: u64,
        bytes: &mut dyn Read,
        written: &mut dyn FnMut(u64),
        left: &mut Leftover,
    ) -> Result<Vec<u8>, Halt> {
        let mut source = Source::new(bytes);
        let mut taken = 0;
        #[expect(clippy::disallowed_methods, reason = "for the entry that was just announced and checked")]
        let sent = acts::send_object(turn, size, &mut source, &mut |count| {
            taken += count;
            written(count);
        });
        let Err(error) = sent else { return Ok(source.first) };
        // Of these the last block never went to the link; of any other the phone may have it.
        let error_of_it = inner(error);
        let was_read_alone = matches!(error_of_it, MtpError::Cancelled | MtpError::SourceEnded);
        let handed = if was_read_alone { taken } else { source.read };
        // Asked whatever the user wants by now.
        let never = CancelToken::new();
        *left = self.left_of(&mut turn.with_token(&never), held, entry, handed, &source.first);
        Err(if error_of_it == MtpError::SourceEnded { Halt::Says(source.error()) } else { stopped(error) })
    }

    /// No error hands an entry back, so a folder that is not as sent stays where it is: the entry may stand for an old
    /// folder of another case, and a delete of it would take that one with all that is in it.
    pub(super) fn new_folder(&self, path: &Path) -> Result<ZoneItem, ZoneError> {
        let new = New::of(path, None, None).ok_or(ZoneError::Unsupported)?;
        let never = CancelToken::new();
        let held = self.held_to_write(&never)?;
        Self::act(&held, &never, |turn| {
            let entry = self.announced(turn, &held, &new, &mut Leftover::Nothing)?;
            let at = held.tree(|tree| tree.mark());
            let said = Said::of(turn, entry.handle);
            let is_as_sent = |object: &Object| object.kind == EntryKind::Folder;
            if let Some(object) = self.object_of(&held, &entry, said.as_ref().ok()).filter(is_as_sent) {
                return Ok(self.follow_new(&held, &entry, &object, at));
            }
            held.doubt(entry.handle, [entry.parent; 2]);
            Err(not_seen(said.err()))
        })
    }

    pub(super) fn held_to_write(&self, cancel: &CancelToken) -> Result<Arc<Held>, ZoneError> {
        let held = self.held(cancel)?;
        let can = held.session().abilities();
        // What cannot be deleted cannot be cleaned up.
        if can.sends && can.deletes { Ok(held) } else { Err(ZoneError::Unsupported) }
    }

    /// Announces `new` in its folder, where the phone has just said that its name is free. An error says in `left` what
    /// may be there; the entry that is given has everything still to come, and `left` is `Unknown` until that is asked.
    pub(super) fn announced<'a>(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        new: &New<'a>,
        left: &mut Leftover,
    ) -> Result<Entry<'a>, Halt> {
        let (folder, above) = self.walk(turn, held, &new.above)?.ok_or(ZoneError::NotFound)?;
        let parent = above.as_ref().map(|above| above.handle);
        if new.size.is_some() {
            let storage = turn.storage(held.storage.id)?;
            if storage.access != Access::ReadWrite {
                return Err(ZoneError::PermissionDenied.into());
            }
            // The phone is told no size past 4 GiB, so it cannot see this. One that does not know its room says all ones,
            // the most there is.
            if storage.free < new.room {
                return Err(ZoneError::NoSpace.into());
            }
        }
        let at = held.tree(|tree| tree.mark());
        let item = above.as_ref().map(|above| {
            let folders = folder.parent().unwrap_or(Path::new("/"));
            (above.handle, held.only_item(folders, above))
        });
        if let Some((handle, item)) = &item {
            self.same_object(turn, held, *handle, item)?;
        }
        let looked_at: Vec<_> = item.iter().map(|(handle, item)| (*handle, item)).collect();
        let names = self.names_for_an_act(turn, held, parent, &looked_at, at)?;
        // The phone would replace another case of the name in silence. An entry that nobody knows the name of is passed
        // over: one dead entry would stop every write into its folder.
        if !names.same_as(new.name, self.source.host()).is_empty() {
            return Err(ZoneError::Exists.into());
        }
        #[expect(clippy::disallowed_methods, reason = "under a name found free in this turn")]
        let announced = acts::announce(turn, held.storage.id, parent, &new.dataset);
        let answer = match announced {
            Ok(answer) => answer,
            Err(ActError::NotDone(error)) => return Err(Halt::Asked(error)),
            Err(ActError::Unknown(error)) => {
                locked(&held.names).remove(&parent);
                *left = Leftover::Unknown;
                // Of a folder the error alone says that something may be there.
                let is_answer = matches!(error, MtpError::Refused { .. }) && new.size.is_some();
                return Err(if is_answer { Halt::Asked(error) } else { Halt::Unknown(error) });
            }
        };
        *left = Leftover::Unknown;
        let is_new = |handle: &Handle| names.said().binary_search(&handle.get()).is_err() && !held.has_seen(*handle);
        let Some(handle) = new_handle(answer, held.storage.id, parent).filter(is_new) else {
            locked(&held.names).remove(&parent);
            if new.size.is_some() {
                // In the place of the bytes, which would go wherever the phone put the entry: it takes none after this.
                let _ = turn.with_token(&CancelToken::new()).storage(held.storage.id);
            }
            return Err(failed(PUT_ELSEWHERE).into());
        };
        locked(&held.announced).insert(handle);
        Ok(Entry { folder, parent, name: new.name, handle })
    }

    /// After the phone said that it has every byte: the entry as it says it now, else what is left of it in `left`.
    pub(super) fn seen_as_sent(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        entry: &Entry<'_>,
        size: u64,
        first: &[u8],
        left: &mut Leftover,
    ) -> Result<ZoneItem, Halt> {
        let at = held.tree(|tree| tree.mark());
        let said = Said::of(turn, entry.handle);
        let object = self.object_of(held, entry, said.as_ref().ok());
        let is_whole = |object: &&Object| object.kind == EntryKind::File && object.size == ObjectSize::Known(size);
        if let Some(object) = object.as_ref().filter(is_whole) {
            *left = Leftover::Nothing;
            return Ok(self.follow_new(held, entry, object, at));
        }
        // One that is not found may have another handle by now, as the phone said that it was done: never "nothing".
        *left = self.handed_back(turn, held, entry, object, at, size, first);
        Err(not_seen(said.err()))
    }

    /// What a send that stopped after the announcement left, `handed` bytes of it given to the link.
    pub(super) fn left_of(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        entry: &Entry<'_>,
        handed: u64,
        first: &[u8],
    ) -> Leftover {
        let at = held.tree(|tree| tree.mark());
        let said = Said::of(turn, entry.handle);
        if matches!(said, Err(MtpError::Refused { code: INVALID_HANDLE })) {
            let listed = turn.handles(held.storage.id, entry.parent);
            held.doubt(entry.handle, [entry.parent; 2]);
            let is_gone = listed.is_ok_and(|listed| !listed.contains(&entry.handle.get()));
            return if is_gone { Leftover::Nothing } else { Leftover::Unknown };
        }
        let object = self.object_of(held, entry, said.as_ref().ok());
        self.handed_back(turn, held, entry, object, at, handed, first)
    }

    /// The entry to be deleted, when it is surely ours: `object` is under the name and in the folder that were sent, a
    /// file of no more than the bytes that were handed over, and the first of them are the first we sent. An app may have
    /// written a file of this very name, or the entry may stand for an old one of another case; then it is `Unknown`.
    #[expect(clippy::too_many_arguments, reason = "the entry, what the phone said of it, and what it must be")]
    fn handed_back(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        entry: &Entry<'_>,
        object: Option<Object>,
        at: Mark,
        handed: u64,
        first: &[u8],
    ) -> Leftover {
        let ours = object.filter(|object| {
            let ObjectSize::Known(size) = object.size else { return false };
            object.kind == EntryKind::File
                && size <= handed
                && first_bytes(turn, held, entry.handle, size).is_some_and(|there| first.starts_with(&there))
        });
        if let Some(object) = ours {
            return Leftover::Item(Box::new(self.follow_new(held, entry, &object, at)));
        }
        held.doubt(entry.handle, [entry.parent; 2]);
        Leftover::Unknown
    }

    /// What the phone said of the entry's handle, when it is in its folder and has its name.
    pub(super) fn object_of(&self, held: &Held, entry: &Entry<'_>, said: Option<&Said>) -> Option<Object> {
        let said = said.filter(|said| said.is_in(held.storage.id, entry.parent) && said.facts.raw == entry.name)?;
        let object = said.facts.clone().object(entry.handle, self.source.host());
        Some(Object { listed: entry.name.to_owned(), ..object })
    }

    /// The new `object`, asked for after `at`, for the tree and the names; its item.
    fn follow_new(&self, held: &Held, entry: &Entry<'_>, object: &Object, at: Mark) -> ZoneItem {
        held.follow(entry.handle, entry.parent, Some((entry.parent, object)), at, self.source.host());
        held.only_item(&entry.folder, object)
    }

    /// Every name in the folder `parent` of `object`, which we announced ourselves, read anew whatever was read before:
    /// no other entry may have its name, nor be without one, as ours may stand for that one's file. The events up to the
    /// mark are in it. `None` when only another reading can tell.
    pub(super) fn found_alone(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        parent: Option<Handle>,
        object: &Object,
    ) -> Result<Option<Mark>, Halt> {
        locked(&held.names).remove(&parent);
        let read = self.names(turn, held, parent)?;
        if read.names.entry(object.handle).is_none_or(|entry| entry.raw != object.raw) {
            // It went, or was renamed, while the names were read.
            return Err(ZoneError::Changed.into());
        }
        let same = read.names.same_as(&object.raw, self.source.host());
        if same.iter().any(|other| *other != object.handle) || read.names.has_nameless(parent) {
            return Err(failed("not-ours-alone").into());
        }
        Ok((!read.has_lost).then_some(read.until))
    }
}

/// What a write says when its entry was not seen as it was sent.
pub(super) fn not_seen(error: Option<MtpError>) -> Halt {
    match error {
        None | Some(MtpError::Refused { .. }) => failed(NOT_AS_SENT).into(),
        Some(error) => Halt::Unknown(error),
    }
}

/// The handle in the answer to an announcement, when the storage and the folder in it are those that were asked for.
fn new_handle(answer: [u32; 5], storage: u32, parent: Option<Handle>) -> Option<Handle> {
    let [said_storage, said_parent, handle, ..] = answer;
    let is_there = match parent {
        Some(parent) => said_parent == parent.get(),
        // By Android's source it is 0; a phone may name the root as it was asked for.
        None => said_parent == 0 || said_parent == ROOT,
    };
    Handle::new(handle).filter(|_| said_storage == storage && is_there)
}

/// The first bytes of a file that is said to have `size`, as many as prove it. `None` when others came, or none could be
/// asked; one that is said to be empty must not give a byte, and may have no file at all.
fn first_bytes(turn: &mut Turn<'_>, held: &Held, handle: Handle, size: u64) -> Option<Vec<u8>> {
    let in_blocks = held.session().abilities().partial_reads;
    let bytes = if size == 0 {
        match gives_a_byte(turn, handle, in_blocks) {
            Ok(false) | Err(MtpError::Refused { .. }) => Vec::new(),
            _ => return None,
        }
    } else {
        let wanted = size.min(FIRST_BYTES);
        let mut bytes = Vec::new();
        let is_more = |bytes: &Vec<u8>| bytes.len() as u64 > wanted || bytes.len() as u64 == wanted && size > wanted;
        let gather = &mut |block: &[u8]| {
            bytes.extend_from_slice(block);
            // Of a whole file the rest is nobody's business here.
            if !in_blocks && is_more(&bytes) { Flow::Break(()) } else { Flow::Continue(()) }
        };
        let read = if in_blocks {
            turn.whole_block(handle, 0, u32::try_from(wanted).unwrap_or(u32::MAX), gather).map(drop)
        } else {
            turn.read(Op::GetObject, &[handle.get()], gather).map(drop)
        };
        if !matches!(read, Ok(()) | Err(MtpError::Cancelled)) || (size == wanted && bytes.len() as u64 != size) {
            return None;
        }
        bytes.truncate(size_of(wanted));
        if bytes.len() as u64 != wanted {
            return None;
        }
        bytes
    };
    // The handle is worth nothing in the next session.
    (!turn.is_over()).then_some(bytes)
}
