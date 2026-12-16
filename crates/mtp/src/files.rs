//! The files of one storage of a phone, for the operations.

mod names;
mod reading;
mod within;
mod writing;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use commander_core::{
    ByteSize, CancelToken, DestinationLimits, EntryKind, ItemId, NewFile, Placing, SourceError, UsbError, WriteFailure,
    ZoneError, ZoneFacts, ZoneFiles, ZoneItem,
};

use crate::abilities::Abilities;
use crate::acts;
use crate::codes::{
    ACCESS_DENIED, INVALID_HANDLE, INVALID_STORAGE, MORE, OBJECT_TOO_LARGE, STORE_FULL, STORE_NOT_AVAILABLE,
    STORE_READ_ONLY, WRITE_PROTECTED,
};
use crate::datasets::{Access, Handle};
use crate::error::MtpError;
use crate::folders::objects::{Said, names_of, names_something};
use crate::names::{folded, is_plain, phone_limits, same_name};
use crate::properties::encode_name;
use crate::session::{ActError, Session, Turn};
use crate::tree::{Object, Tree, Trees};
use crate::zones::{PhoneSource, RunStorage};
use names::{Names, ROUNDS};

/// How an `ItemId` names a storage's root, after the storage's id, in the place of a handle.
const ROOT: &str = "root";

/// The files of one storage of a phone, for the operations.
///
/// One is made for each side of a run. From its first question until its drop it holds the phone's session, so that the
/// phone is not opened anew between two questions. A session that ends all the same is not waited for: the next
/// question goes to the one there is then, where every item of the old one is `Changed`.
pub(crate) struct PhoneFiles {
    source: PhoneSource,
    /// The phone's own key.
    device: String,
    /// Held for a moment, never during a question, and no other lock is taken in it.
    held: Mutex<Option<Arc<Held>>>,
    /// A thread of ours has the phone's turn for as long as its reader lives (`reading::WholeReader`).
    is_read_whole: AtomicBool,
}

/// The session a run works in, and the names it read there. They end together: after a replug the same numbers may be
/// other files.
struct Held {
    storage: RunStorage,
    /// As `PhoneFiles::held`, but that it may be taken in the phone's turn.
    names: Mutex<BTreeMap<Option<Handle>, Arc<Names>>>,
    /// As `names`: the handles the phone gave to what this run announced, whatever became of it. One of them is deleted
    /// only when no other entry has its name (`found_alone`).
    announced: Mutex<BTreeSet<Handle>>,
}

/// The largest file the phone can tell the size of. Without the property a size of 4 GiB − 1 means "more than fits", and
/// no copy of it could be checked.
fn largest(can: Abilities) -> Option<ByteSize> {
    (!can.property_values).then(|| ByteSize::new(u64::from(MORE) - 1))
}

/// What ends the work of a turn before its end.
enum Halt {
    Says(ZoneError),
    /// What the phone answered, or did not.
    Asked(MtpError),
    /// An act went out, and nobody knows whether it is done.
    Unknown(MtpError),
}

impl From<ZoneError> for Halt {
    fn from(error: ZoneError) -> Self {
        Self::Says(error)
    }
}

impl From<MtpError> for Halt {
    fn from(error: MtpError) -> Self {
        Self::Asked(error)
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(kind: &str) -> ZoneError {
    ZoneError::Failed { kind: kind.to_owned() }
}

impl Held {
    fn session(&self) -> &Session {
        &self.storage.open.session
    }

    fn trees(&self) -> MutexGuard<'_, Trees> {
        locked(&self.storage.open.trees)
    }

    /// Looks into the storage's tree; a lock held for a moment, never during a question.
    fn tree<T>(&self, look: impl FnOnce(&mut Tree) -> T) -> T {
        look(self.trees().of(self.storage.id))
    }

    /// Whether `handle` was anybody's in this session: listed in any storage, or given to an announcement of this run.
    fn has_seen(&self, handle: Handle) -> bool {
        self.trees().has_listed(handle) || locked(&self.announced).contains(&handle)
    }

    fn id(&self, handle: Option<Handle>) -> ItemId {
        let epoch = self.session().epoch();
        let place = handle.map_or_else(|| self.root_id(), |handle| handle.get().to_string());
        ItemId::new(format!("{epoch}:{place}"))
    }

    /// With the storage: every storage of the phone has a root, and none has a handle.
    fn root_id(&self) -> String {
        format!("{}:{ROOT}", self.storage.id)
    }

    /// What `item`'s id says after the session; `Changed` when it is of another one.
    fn in_this_session<'a>(&self, item: &'a ZoneItem) -> Result<&'a str, ZoneError> {
        let id = item.id.as_str().split_once(':');
        id.filter(|(epoch, _)| *epoch == self.session().epoch().to_string()).map(|(_, id)| id).ok_or(ZoneError::Changed)
    }

    /// Whether `item` is of another storage of the phone; `Changed` when it is of another session.
    fn is_elsewhere(&self, item: &ZoneItem) -> Result<bool, ZoneError> {
        let id = self.in_this_session(item)?;
        let is_listed_elsewhere = |handle| self.trees().is_of_another(self.storage.id, handle);
        Ok(match id.parse().ok().and_then(Handle::new) {
            Some(handle) => is_listed_elsewhere(handle),
            None => id != self.root_id(),
        })
    }

    /// The handle of `item`, `None` for this storage's root; `Changed` when it is of another session.
    fn handle_of(&self, item: &ZoneItem) -> Result<Option<Handle>, ZoneError> {
        match self.in_this_session(item)? {
            id if id == self.root_id() => Ok(None),
            id => id.parse().ok().and_then(Handle::new).map(Some).ok_or(ZoneError::Changed),
        }
    }

    /// The file `item` of this storage or of another one of the phone: its storage and its handle. `Changed` for one of
    /// another session, so also of another phone.
    fn file_of(&self, item: &ZoneItem) -> Result<(u32, Handle), ZoneError> {
        let handle = self.in_this_session(item)?.parse().ok().and_then(Handle::new);
        let handle = handle.filter(|_| item.kind == EntryKind::File).ok_or(ZoneError::Changed)?;
        let path = names_of(&item.path).ok_or(ZoneError::Changed)?;
        let storage = self.trees().storage_of(handle, &path, self.storage.id).ok_or(ZoneError::Changed)?;
        Ok((storage, handle))
    }

    fn root(&self) -> ZoneItem {
        ZoneItem {
            path: PathBuf::from("/"),
            kind: EntryKind::Folder,
            size: ByteSize::new(0),
            modified: None,
            id: self.id(None),
            protected: None,
            one_file_with: Vec::new(),
            twins: Vec::new(),
            own_name: true,
        }
    }

    /// `object` of the folder at `folder`, whose names are `names`.
    fn item(&self, folder: &Path, names: &Names, object: &Object) -> ZoneItem {
        let (one_file_with, twins) = names.others_of(object.handle);
        ZoneItem { one_file_with, twins, ..self.only_item(folder, object) }
    }

    /// `object` of the folder at `folder`, where no other name is one with its own.
    fn only_item(&self, folder: &Path, object: &Object) -> ZoneItem {
        ZoneItem {
            path: folder.join(&object.listed),
            kind: object.kind,
            size: ByteSize::new(object.shown_size()),
            modified: object.modified,
            id: self.id(Some(object.handle)),
            protected: None,
            one_file_with: Vec::new(),
            twins: Vec::new(),
            own_name: object.listed == object.raw,
        }
    }
}

/// Work for one turn of `held`'s session. A refusal that may mean that the storages are gone has them asked in it too.
fn ask<T>(
    held: &Held,
    cancel: &CancelToken,
    work: impl FnOnce(&mut Turn<'_>) -> Result<T, Halt>,
) -> Result<Result<T, ZoneError>, MtpError> {
    held.session().turn(cancel, |turn| match work(turn) {
        Ok(done) => Ok(Ok(done)),
        Err(Halt::Says(error)) => Ok(Err(error)),
        Err(Halt::Unknown(_)) => Ok(Err(ZoneError::Unconfirmed)),
        Err(Halt::Asked(MtpError::Refused { code: code @ (STORE_NOT_AVAILABLE | INVALID_STORAGE) })) => {
            Ok(Err(if turn.storages()?.is_empty() { ZoneError::Locked } else { refusal(code) }))
        }
        Err(Halt::Asked(error)) => Err(error),
    })
}

/// What a refusal means.
fn refusal(code: u16) -> ZoneError {
    match code {
        WRITE_PROTECTED | STORE_READ_ONLY | ACCESS_DENIED => ZoneError::PermissionDenied,
        STORE_FULL => ZoneError::NoSpace,
        OBJECT_TOO_LARGE => ZoneError::TooLarge,
        INVALID_HANDLE => ZoneError::NotFound,
        STORE_NOT_AVAILABLE => failed("store-not-available"),
        code => failed(&format!("mtp-{code:04x}")),
    }
}

/// Why a phone has no session for a run.
fn unready(error: SourceError) -> ZoneError {
    match error {
        SourceError::Cancelled => ZoneError::Cancelled,
        SourceError::Gone => ZoneError::Gone,
        SourceError::Silent => ZoneError::Silent,
        SourceError::Busy => ZoneError::Busy,
        SourceError::Locked | SourceError::Charging => ZoneError::Locked,
        SourceError::NotFound
        | SourceError::NotAFolder
        | SourceError::PermissionDenied
        | SourceError::Failed
        | SourceError::Answered
        | SourceError::NotAnswering
        | SourceError::Leaving
        | SourceError::NotMounted => failed("not-ready"),
    }
}

impl PhoneFiles {
    pub(crate) fn new(source: PhoneSource, device: String) -> Self {
        Self { source, device, held: Mutex::new(None), is_read_whole: AtomicBool::new(false) }
    }

    /// The session of this run; the phone's newest when the one before is over.
    fn held(&self, cancel: &CancelToken) -> Result<Arc<Held>, ZoneError> {
        if self.is_read_whole.load(Ordering::Acquire) {
            // The reader has the turn, and may be waiting for us: nothing would ever end that.
            return Err(failed("a-file-is-being-read"));
        }
        let held = locked(&self.held).clone();
        if let Some(held) = held.filter(|held| held.session().end().is_none()) {
            return Ok(held);
        }
        let storage = self.source.for_a_run(cancel).map_err(unready)?;
        let held = Arc::new(Held { storage, names: Mutex::default(), announced: Mutex::default() });
        let before = locked(&self.held).replace(Arc::clone(&held));
        drop(before);
        Ok(held)
    }

    /// One turn of the phone, its failure in an operation's words. For a question alone: what became of an act is said
    /// by its `ActError`.
    fn turn<T>(
        held: &Held,
        cancel: &CancelToken,
        work: impl FnOnce(&mut Turn<'_>) -> Result<T, Halt>,
    ) -> Result<T, ZoneError> {
        Self::in_words(held, ask(held, cancel, work))
    }

    fn in_words<T>(held: &Held, asked: Result<Result<T, ZoneError>, MtpError>) -> Result<T, ZoneError> {
        let error = match asked {
            Ok(done) => {
                if matches!(done, Err(ZoneError::Locked)) {
                    // The tabs are to say it too.
                    held.storage.source.refresh_storages(held.session().epoch());
                }
                return done;
            }
            Err(error) => error,
        };
        Err(match error {
            MtpError::Cancelled => ZoneError::Cancelled,
            MtpError::Link(UsbError::Gone) => ZoneError::Gone,
            // A phone that left may say so as any other failure.
            MtpError::Link(_) if !held.storage.source.stays_there() => ZoneError::Gone,
            MtpError::Link(_) | MtpError::Malformed => ZoneError::Silent,
            MtpError::Refused { code } => refusal(code),
            MtpError::SourceEnded => failed("source-ended"),
        })
    }

    /// One turn that ends with an act and what is asked after it. What an act nobody knows the end of is called is said
    /// here, once the turn is over, as the bus may be asked for it. A delete, a rename or a move is not cut in its middle,
    /// so its `cancel` is a token nobody has.
    fn act<T>(
        held: &Held,
        cancel: &CancelToken,
        work: impl FnOnce(&mut Turn<'_>) -> Result<T, Halt>,
    ) -> Result<T, ZoneError> {
        let mut unknown = None;
        let done = Self::turn(held, cancel, |turn| {
            work(turn).inspect_err(|halt| {
                if let Halt::Unknown(error) = halt {
                    unknown = Some(*error);
                }
            })
        });
        match unknown {
            Some(MtpError::Link(UsbError::Gone)) => Err(ZoneError::Gone),
            // A phone that left may say so as any other failure.
            Some(MtpError::Link(UsbError::Failed)) if !held.storage.source.stays_there() => Err(ZoneError::Gone),
            _ => done,
        }
    }

    /// Finds `item` still itself and, when anybody calls it a folder, empty: the phone deletes a folder with all that is
    /// in it. Its folder. What is heard while the answers come may be newer than they are, and what came into a folder
    /// is in no list yet, so they are asked for again then, within the rounds of a reading.
    ///
    /// What this run announced itself must also be alone with its name, else it may stand for an old file.
    fn found_fit_to_go(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        handle: Handle,
        item: &ZoneItem,
    ) -> Result<Option<Handle>, Halt> {
        let mut was_a_folder = false;
        let is_announced = locked(&held.announced).contains(&handle);
        for _ in 0..=ROUNDS {
            let at = held.tree(|tree| tree.mark());
            let (parent, object) = self.same_object(turn, held, handle, item)?;
            was_a_folder |=
                held.tree(|tree| tree.object(parent, handle).is_some_and(|known| known.kind == EntryKind::Folder));
            let may_hold = object.kind == EntryKind::Folder || was_a_folder;
            let alone = if is_announced {
                let Some(until) = self.found_alone(turn, held, parent, &object)? else { continue };
                Some(until)
            } else {
                None
            };
            if may_hold && !turn.handles(held.storage.id, Some(handle))?.is_empty() {
                return Err(ZoneError::NotEmpty.into());
            }
            let is_good = held.tree(|tree| {
                let now = tree.mark();
                // The last is a net: nothing is asked after the names of a file, so only an event of this very moment is
                // seen by it, and no test can put one there.
                !tree.is_named_since(handle, at) && (!may_hold || now == at) && alone.is_none_or(|until| now == until)
            });
            if is_good {
                return Ok(parent);
            }
        }
        Err(ZoneError::Changed.into())
    }

    /// What the answer to an act on `handle`, which touched `folders`, means. One that may be done leaves nothing known.
    fn sent(held: &Held, sent: Result<(), ActError>, handle: Handle, folders: [Option<Handle>; 2]) -> Result<(), Halt> {
        sent.map_err(|error| match error {
            ActError::NotDone(error) => Halt::Asked(error),
            ActError::Unknown(error) => {
                held.doubt(handle, folders);
                Halt::Unknown(error)
            }
        })
    }

    /// After a rename or a move that was answered as done: `handle` as the phone says it now. It must be called `name`
    /// in the second of `folders`, else it is `OnlySaid`.
    fn seen_after(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        handle: Handle,
        folders: [Option<Handle>; 2],
        name: &str,
    ) -> Result<Object, Halt> {
        let [before, folder] = folders;
        let at = held.tree(|tree| tree.mark());
        let facts = match Said::of(turn, handle) {
            Ok(said) if said.is_in(held.storage.id, folder) && said.facts.raw == name => said.facts,
            said => {
                held.doubt(handle, folders);
                return Err(match said {
                    Ok(_) | Err(MtpError::Refused { .. }) => ZoneError::OnlySaid.into(),
                    // Never `Silent`, which says that nothing was changed.
                    Err(error) => Halt::Unknown(error),
                });
            }
        };
        let object = Object { listed: name.to_owned(), ..facts.object(handle, self.source.host()) };
        held.follow(handle, before, Some((folder, &object)), at, self.source.host());
        Ok(object)
    }

    /// Whether `item`, whose handle is `handle`, is still itself: the check every use of an item makes in its own turn.
    /// The phone is asked now; its raw name and its folder are compared with what the tree remembers of the handle, the
    /// rest with the item. Its folder comes with it.
    fn same_object(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        handle: Handle,
        item: &ZoneItem,
    ) -> Result<(Option<Handle>, Object), Halt> {
        self.same_object_in(turn, held, (held.storage.id, handle), item)
    }

    /// `same_object` of an item that may be in another storage of the phone, as `Held::file_of` says.
    fn same_object_in(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        (storage, handle): (u32, Handle),
        item: &ZoneItem,
    ) -> Result<(Option<Handle>, Object), Halt> {
        let path = names_of(&item.path).ok_or(ZoneError::Changed)?;
        let given = {
            let mut trees = held.trees();
            let tree = trees.of(storage);
            tree.given(handle).filter(|_| tree.is_at(handle, &path)).cloned()
        };
        // Listed anew since under another name or in another folder, it is not what was looked at.
        let given = given.filter(|given| (given.raw == given.listed) == item.own_name).ok_or(ZoneError::Changed)?;
        let said = Said::of(turn, handle)?;
        let is_there = said.is_in(storage, given.parent);
        let object = Object { listed: given.listed, ..said.facts.object(handle, self.source.host()) };
        let is_as_it_was = object.kind == EntryKind::Folder
            || (object.shown_size() == item.size.get() && object.modified == item.modified);
        let is_same = is_there && object.raw == given.raw && object.kind == item.kind && is_as_it_was;
        if is_same { Ok((given.parent, object)) } else { Err(ZoneError::Changed.into()) }
    }

    /// `handle` of the folder `parent`, which is listed as `listed` there: as the phone says it now, put into the tree
    /// anew. `None` when it is not there any more.
    fn asked_anew(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        parent: Option<Handle>,
        (handle, names): (Handle, &Names),
    ) -> Result<Option<Object>, Halt> {
        let at = held.tree(|tree| tree.mark());
        let said = match Said::of(turn, handle) {
            Err(MtpError::Refused { code: INVALID_HANDLE }) => None,
            said => Some(said?),
        };
        let here = said.filter(|said| said.is_in(held.storage.id, parent)).map(|said| said.facts);
        let entry = names.entry(handle);
        match here.map(|facts| facts.object(handle, self.source.host())).zip(entry) {
            Some((object, entry)) if object.raw == entry.raw => {
                let object = Object { listed: entry.listed.clone(), ..object };
                held.tree(|tree| {
                    if !tree.is_named_since(handle, at) {
                        tree.put(parent, object.clone());
                    }
                });
                Ok(Some(object))
            }
            other => {
                // The names are not those of the folder any more: who asks next reads them anew.
                locked(&held.names).remove(&parent);
                if other.is_some() { Err(ZoneError::Changed.into()) } else { Ok(None) }
            }
        }
    }

    /// The folder of these names, its path and, unless it is the root, what is known of it; `None` when it is not there.
    /// Nothing is written on the word of this alone.
    fn walk(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        names: &[&str],
    ) -> Result<Option<(PathBuf, Option<Object>)>, Halt> {
        let (mut path, mut last) = (PathBuf::from("/"), None::<Object>);
        for name in names {
            let at = last.map(|folder| folder.handle);
            let read = self.names_on_the_way(turn, held, at)?;
            let Some(object) = self.first_there(turn, held, at, &read, name)? else { return Ok(None) };
            if object.kind != EntryKind::Folder {
                return Ok(None);
            }
            path.push(&object.listed);
            last = Some(object);
        }
        Ok(Some((path, last)))
    }

    /// The names from the root down to `item`, each the phone's own where the tree knows it. Asks nothing.
    fn place_of(tree: Option<(&Tree, &str)>, item: &ZoneItem) -> Option<Vec<Placed>> {
        let path = names_of(&item.path)?;
        let (epoch, id) = item.id.as_str().split_once(':')?;
        let tree = tree.filter(|(_, now)| *now == epoch).map(|(tree, _)| tree);
        let mut at = id.parse().ok().and_then(Handle::new);
        let mut place = Vec::with_capacity(path.len());
        for listed in path.into_iter().rev() {
            let known = at.and_then(|handle| Some((handle, tree?.given(handle)?)));
            let known = known.filter(|(_, given)| given.listed == listed);
            at = known.and_then(|(_, given)| given.parent);
            place.push(match known {
                Some((handle, given)) if !is_plain(&given.raw) => Placed::Nameless(handle),
                Some((_, given)) => Placed::Named(given.raw.clone()),
                None => Placed::Named(listed.to_owned()),
            });
        }
        Some(place)
    }
}

/// One name of a path, for `same_place`.
enum Placed {
    Named(String),
    /// Listed by its number, as its own name is none: one with itself alone.
    Nameless(Handle),
}

impl ZoneFiles for PhoneFiles {
    fn facts(&self) -> Result<ZoneFacts, ZoneError> {
        // The question has its own limit. The wait for the turn has none, as this takes no token: it ends with the work
        // of whoever has it, each of whose questions is limited. Never called while a file of this phone is read whole.
        let never = CancelToken::new();
        let held = self.held(&never)?;
        let info = Self::turn(&held, &never, |turn| Ok(turn.storage(held.storage.id)?))?;
        let can = held.session().abilities();
        Ok(ZoneFacts {
            device: Some(self.device.clone()),
            read_only: info.access != Access::ReadWrite || !can.sends || !can.deletes,
            // All ones: the phone does not know it.
            free: (info.free != u64::MAX).then(|| ByteSize::new(info.free)),
            limits: DestinationLimits { max_file_size: largest(can), ..phone_limits() },
            placing: if can.renames { Placing::Rename } else { Placing::Direct },
            moves: can.moves,
            copies_within: can.copies_within(),
            keeps_dates: held.tree(|tree| tree.keeps_dates()),
        })
    }

    /// What the files sent in this session showed: a look into the tree, the storage not asked.
    fn keeps_dates(&self) -> Result<Option<bool>, ZoneError> {
        Ok(self.held(&CancelToken::new())?.tree(|tree| tree.keeps_dates()))
    }

    fn look(&self, path: &Path, cancel: &CancelToken) -> Result<Option<ZoneItem>, ZoneError> {
        let Some(path) = names_of(path) else { return Ok(None) };
        let held = self.held(cancel)?;
        let Some((last, above)) = path.split_last() else { return Ok(Some(held.root())) };
        Self::turn(&held, cancel, |turn| {
            let Some((folder, above)) = self.walk(turn, &held, above)? else { return Ok(None) };
            let at = above.map(|above| above.handle);
            let read = self.names(turn, &held, at)?;
            for handle in read.names.meant_by(last, self.source.host()) {
                let object = match read.asked.get(&handle) {
                    Some(object) => Some(object.clone()),
                    None => self.asked_anew(turn, &held, at, (handle, &read.names))?,
                };
                if let Some(object) = object {
                    return Ok(Some(held.item(&folder, &read.names, &object)));
                }
            }
            Ok(None)
        })
    }

    fn children(&self, folder: &ZoneItem, cancel: &CancelToken) -> Result<Vec<ZoneItem>, ZoneError> {
        let held = self.held(cancel)?;
        let parent = held.handle_of(folder)?;
        if folder.kind != EntryKind::Folder {
            return Err(ZoneError::Changed);
        }
        Self::turn(&held, cancel, |turn| {
            if let Some(handle) = parent {
                self.same_object(turn, &held, handle, folder)?;
            }
            let read = self.names(turn, &held, parent)?;
            let mut items = Vec::new();
            for handle in read.names.handles() {
                if let Some(object) = self.known_or_asked(turn, &held, parent, &read, handle)? {
                    items.push(held.item(&folder.path, &read.names, &object));
                }
            }
            if items.is_empty() && names_something(read.names.said(), parent) {
                // Never taken for an empty folder, as in a listing.
                return Err(failed("nothing-left-of-the-folder").into());
            }
            Ok(items)
        })
    }

    fn open<'a>(&'a self, item: &ZoneItem, cancel: &'a CancelToken) -> Result<Box<dyn Read + Send + 'a>, ZoneError> {
        self.open_file(item, cancel)
    }

    /// In one turn, which nothing of ours comes between: `bytes` must not be read from this phone.
    fn write_new(
        &self,
        path: &Path,
        new: &NewFile,
        bytes: &mut dyn Read,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        self.write_file(path, new, bytes, cancel, written)
    }

    /// In many turns, one for each block: `written` is called between two of them, once the phone took the block.
    fn copy_within(
        &self,
        item: &ZoneItem,
        path: &Path,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        self.copy_file(item, path, cancel, written)
    }

    /// `Unconfirmed`, and some refusals, may have left an entry: it is never ours to delete.
    fn make_folder(&self, path: &Path) -> Result<ZoneItem, ZoneError> {
        self.new_folder(path)
    }

    /// A name that is none on a phone is `Unsupported`, nothing asked.
    fn rename(&self, item: &ZoneItem, name: &OsStr) -> Result<ZoneItem, ZoneError> {
        let held = self.held(&CancelToken::new())?;
        let handle = held.handle_of(item)?.filter(|_| held.session().abilities().renames);
        let name = name.to_str().filter(|name| is_plain(name) && encode_name(name).is_ok());
        let (handle, name) = handle.zip(name).ok_or(ZoneError::Unsupported)?;
        Self::act(&held, &CancelToken::new(), |turn| {
            let at = held.tree(|tree| tree.mark());
            let (parent, object) = self.same_object(turn, &held, handle, item)?;
            let names = self.names_for_an_act(turn, &held, parent, &[(handle, item)], at)?;
            if names.entry(handle).is_none_or(|entry| entry.raw != object.raw) {
                // It went, or was renamed, while the names were read.
                return Err(ZoneError::Changed.into());
            }
            // The phone would replace another case of the name in silence.
            if names.same_as(name, self.source.host()).iter().any(|other| *other != handle) {
                return Err(ZoneError::Exists.into());
            }
            drop(names);
            #[expect(clippy::disallowed_methods, reason = "onto a name found free in this turn")]
            let sent = acts::set_file_name(turn, handle, name);
            Self::sent(&held, sent, handle, [parent; 2])?;
            let object = self.seen_after(turn, &held, handle, [parent; 2], name)?;
            Ok(held.only_item(item.path.parent().unwrap_or(Path::new("/")), &object))
        })
    }

    /// An item listed under a name that is not its own is `Unsupported`: it would land under its own, which nobody saw.
    fn move_to(&self, item: &ZoneItem, folder: &ZoneItem) -> Result<ZoneItem, ZoneError> {
        let held = self.held(&CancelToken::new())?;
        if held.is_elsewhere(item)? || held.is_elsewhere(folder)? {
            return Err(ZoneError::Unsupported);
        }
        let (handle, target) = (held.handle_of(item)?, held.handle_of(folder)?);
        let can = held.session().abilities().moves && item.own_name;
        let handle = handle.filter(|_| can).ok_or(ZoneError::Unsupported)?;
        if folder.kind != EntryKind::Folder {
            return Err(ZoneError::Changed);
        }
        Self::act(&held, &CancelToken::new(), |turn| {
            let at = held.tree(|tree| tree.mark());
            let (parent, object) = self.same_object(turn, &held, handle, item)?;
            let mut looked_at = vec![(handle, item)];
            if let Some(target) = target {
                self.same_object(turn, &held, target, folder)?;
                looked_at.push((target, folder));
            }
            let names = self.names_for_an_act(turn, &held, target, &looked_at, at)?;
            if !names.same_as(&object.raw, self.source.host()).is_empty() {
                return Err(ZoneError::Exists.into());
            }
            drop(names);
            #[expect(clippy::disallowed_methods, reason = "into a folder found without its name in this turn")]
            let sent = acts::move_object(turn, handle, held.storage.id, target);
            Self::sent(&held, sent, handle, [parent, target])?;
            let object = self.seen_after(turn, &held, handle, [parent, target], &object.raw)?;
            Ok(held.only_item(&folder.path, &object))
        })
    }

    fn remove(&self, item: &ZoneItem) -> Result<(), ZoneError> {
        let held = self.held(&CancelToken::new())?;
        let handle = held.handle_of(item)?.filter(|_| held.session().abilities().deletes);
        let handle = handle.ok_or(ZoneError::Unsupported)?;
        let done = Self::act(&held, &CancelToken::new(), |turn| {
            let parent = self.found_fit_to_go(turn, &held, handle, item)?;
            #[expect(clippy::disallowed_methods, reason = "a file, or a folder found empty in this turn")]
            let sent = acts::delete_object(turn, handle);
            Self::sent(&held, sent, handle, [parent; 2])?;
            let at = held.tree(|tree| tree.mark());
            held.follow(handle, parent, None, at, self.source.host());
            Ok(())
        });
        if matches!(done, Ok(()) | Err(ZoneError::Unconfirmed)) {
            // For the space the tabs show.
            held.storage.source.refresh_storages(held.session().epoch());
        }
        done
    }

    /// Each name under the phone's rule of names.
    fn path_key(&self, path: &Path) -> String {
        let names =
            names_of(path).map(|names| names.into_iter().map(|name| folded(name, self.source.host())).collect());
        names.map_or_else(|| path.to_string_lossy().into_owned(), |names: Vec<String>| format!("/{}", names.join("/")))
    }

    /// By the ids, or by the whole paths under the phone's rule of names: two entries of one folder make one file two
    /// paths. Too many matches only refuse.
    fn same_place(&self, a: &ZoneItem, b: &ZoneItem) -> bool {
        if a.id == b.id {
            return true;
        }
        let open = self.source.open();
        let epoch = open.as_ref().map(|(open, _)| open.session.epoch().to_string()).unwrap_or_default();
        let (one, other) = {
            let mut trees = open.as_ref().map(|(open, _)| locked(&open.trees));
            let tree = trees.as_mut().zip(open.as_ref()).map(|(trees, (_, storage))| (&*trees.of(*storage), &*epoch));
            (Self::place_of(tree, a), Self::place_of(tree, b))
        };
        let same = |(one, other): (Placed, Placed)| match (one, other) {
            (Placed::Named(one), Placed::Named(other)) => same_name(&one, &other, self.source.host()),
            (Placed::Nameless(one), Placed::Nameless(other)) => one == other,
            _ => false,
        };
        one.zip(other).is_some_and(|(one, other)| one.len() == other.len() && one.into_iter().zip(other).all(same))
    }
}
