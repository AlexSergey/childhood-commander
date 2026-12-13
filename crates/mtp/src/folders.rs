//! A storage of a phone as folders.

pub(crate) mod objects;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{MutexGuard, PoisonError};

use commander_core::{
    CancelToken, Capabilities, Capability, Entry, EntryKind, FolderSource, ListingSink, SourceError, UsbError,
};

use crate::codes::{ACCESS_DENIED, INVALID_HANDLE, INVALID_PARENT, INVALID_STORAGE, STORE_NOT_AVAILABLE};
use crate::datasets::Handle;
use crate::error::MtpError;
use crate::properties::{Property, PropertyEntry, Value};
use crate::session::questions::ObjectSize;
use crate::session::{Session, SessionEnd, Turn};
use crate::tree::{Object, Tree, Trees};
use crate::zones::{PhoneSource, ReadyStorage};
use objects::{Facts, children, facts_in, listed_names, names_of, names_something, property_of_all};

/// Folders with at least so many unknown objects are read by the property lists.
const LIST_BY_PROPERTIES_FROM: usize = 200;
/// So many questions of one listing are waited for before a phone whose events failed is opened anew, about 8 s on the
/// first phone; a longer listing may be cut then, and begins again in the new session.
pub(crate) const PUT_OFF: usize = 5000;
/// Entries per page.
const PAGE: usize = 64;
/// The properties of a listing, in the order of `joined`.
const PROPERTIES: [Property; 4] = [Property::Name, Property::Size, Property::Format, Property::Modified];
/// One storage of a phone as folders. Each listing follows the phone as it is then, in the session it has then.
pub(crate) struct PhoneFolders {
    pub(crate) source: PhoneSource,
}

impl FolderSource for PhoneFolders {
    /// `KeepsDates` is never said: nothing was written to this phone and read back.
    fn capabilities(&self) -> Capabilities {
        match self.source.session() {
            Some(session) if session.abilities().renames => {
                Capabilities::new(&[Capability::Rename, Capability::PartialWrites])
            }
            _ => Capabilities::none(),
        }
    }

    fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
        let names = names_of(folder).ok_or(SourceError::NotFound)?;
        let (storage, parent, children) = self.whole(&names, cancel)?;
        let listing = Listing::new(&self.source, &storage, cancel);
        for page in children.chunks(PAGE) {
            listing.look()?;
            sink.page(page.iter().map(entry).collect());
        }
        if parent.is_none() {
            listing.read_the_space();
        }
        Ok(())
    }
}

impl PhoneFolders {
    /// Everything in the folder at `names`, with the storage and the folder's handle in the session it was read in. One
    /// whose session ended for the app's own reasons, the phone still there, is read once more from the start.
    fn whole(
        &self,
        names: &[&str],
        cancel: &CancelToken,
    ) -> Result<(ReadyStorage, Option<Handle>, Vec<Object>), SourceError> {
        let mut again = true;
        loop {
            let storage = self.source.ready(cancel)?;
            let listing = Listing::new(&self.source, &storage, cancel);
            match listing.walk(names).and_then(|parent| Ok((parent, listing.read(parent)?))) {
                Ok((parent, children)) => return Ok((storage, parent, children)),
                Err(Halt::Says(error)) => return Err(error),
                Err(Halt::SessionOver) if again => {
                    again = false;
                    let epoch = storage.open.session.epoch();
                    drop(storage);
                    self.source.another_session(epoch, cancel)?;
                }
                Err(Halt::SessionOver) => return Err(SourceError::Failed),
            }
        }
    }
}

fn entry(object: &Object) -> Entry {
    let entry = Entry::new(object.listed.as_str(), object.kind, object.shown_size());
    match object.modified {
        Some(modified) => entry.with_modified(modified),
        None => entry,
    }
}

/// What ends a listing before its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Halt {
    Says(SourceError),
    /// We closed the session, or it got stuck in somebody's cancel: the phone is opened anew.
    SessionOver,
}

impl From<SourceError> for Halt {
    fn from(error: SourceError) -> Self {
        Self::Says(error)
    }
}

/// One listing under way. Each question has a turn of its own, so whatever else the phone is asked comes between two.
struct Listing<'a> {
    source: &'a PhoneSource,
    storage: &'a ReadyStorage,
    cancel: &'a CancelToken,
    /// How many questions it asked.
    asked: Cell<usize>,
}

impl<'a> Listing<'a> {
    fn new(source: &'a PhoneSource, storage: &'a ReadyStorage, cancel: &'a CancelToken) -> Self {
        Self { source, storage, cancel, asked: Cell::new(0) }
    }

    fn look(&self) -> Result<(), SourceError> {
        if self.cancel.is_cancelled() { Err(SourceError::Cancelled) } else { Ok(()) }
    }

    /// Looks into the storage's tree; a lock held for a moment, never during a question.
    fn tree<T>(&self, look: impl FnOnce(&mut Tree) -> T) -> T {
        look(self.trees().of(self.storage.id))
    }

    fn trees(&self) -> MutexGuard<'_, Trees> {
        self.storage.open.trees.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn session(&self) -> &Session {
        &self.storage.open.session
    }

    /// The folder at `names`. One whose name is not known has its folder listed first.
    fn walk(&self, names: &[&str]) -> Result<Option<Handle>, Halt> {
        let mut at = None;
        for name in names {
            let mut found = self.tree(|tree| tree.child(at, name).map(|known| (known.handle, known.kind)));
            if found.is_none() {
                let children = self.read(at)?;
                found = children.iter().find(|child| child.listed == *name).map(|child| (child.handle, child.kind));
            }
            match found {
                None => return Err(SourceError::NotFound.into()),
                Some((handle, EntryKind::Folder)) => at = Some(handle),
                Some(_) => return Err(SourceError::NotAFolder.into()),
            }
        }
        Ok(at)
    }

    /// Everything in `parent`, its handles asked now, the facts only of those not known. The tree is filled at the end
    /// alone. A folder of which the phone named something and nothing is left is an error, never an empty folder.
    fn read(&self, parent: Option<Handle>) -> Result<Vec<Object>, Halt> {
        self.look()?;
        let (at, mut known) = {
            let mut trees = self.trees();
            (trees.of(self.storage.id).mark(), trees.known(self.storage.id, parent))
        };
        let said = match self.ask(|turn| turn.handles(self.storage.id, parent)) {
            Ok(said) => said,
            Err(error) => {
                if let (Some(gone), Halt::Says(SourceError::NotFound)) = (parent, error) {
                    // Deleted, its event not heard yet: what has its name now is looked for anew.
                    self.tree(|tree| tree.forget(gone));
                }
                return Err(error);
            }
        };
        let handles = children(&said, parent);
        known.retain(|handle, _| handles.binary_search(handle).is_ok());
        let unknown: Vec<Handle> = handles.iter().copied().filter(|handle| !known.contains_key(handle)).collect();
        let mut new = match parent {
            Some(folder) if unknown.len() >= LIST_BY_PROPERTIES_FROM && self.session().abilities().property_list => {
                self.by_property_lists(folder)?
            }
            _ => BTreeMap::new(),
        };
        let mut found: Vec<(Handle, Found)> = Vec::with_capacity(handles.len());
        for handle in handles {
            if let Some(object) = known.remove(&handle) {
                found.push((handle, Found::Known(object)));
            } else if let Some(facts) = new.remove(&handle) {
                found.push((handle, Found::New(facts)));
            } else if let Some(facts) = self.ask(|turn| facts_in(turn, handle, self.storage.id, parent))? {
                found.push((handle, Found::New(facts)));
            }
        }
        self.look()?;
        if found.is_empty() && names_something(&said, parent) {
            return Err(SourceError::Failed.into());
        }
        Ok(self.tree(|tree| {
            let children = self.named(found, tree);
            tree.fill(parent, at, children.clone());
            children
        }))
    }

    /// Gives everything in a folder its name. In the tree's lock with the `fill` after it: the two panels may list one
    /// folder at once, and a name must mean one object in both.
    fn named(&self, found: Vec<(Handle, Found)>, tree: &Tree) -> Vec<Object> {
        let host = self.source.host();
        let mut objects: Vec<Object> = found
            .into_iter()
            .map(|(handle, found)| match found {
                Found::Known(object) => object,
                Found::New(facts) => facts.object(handle, host),
            })
            .collect();
        let raw: Vec<(Handle, &str, EntryKind)> =
            objects.iter().map(|object| (object.handle, object.raw.as_str(), object.kind)).collect();
        let names = listed_names(&raw, tree);
        for (object, name) in objects.iter_mut().zip(names) {
            object.listed = name;
        }
        objects
    }

    /// What the phone says of everything in `folder` in four answers; nothing when it refuses one of them. The folder's
    /// own entry is among them: the caller looks up its children alone.
    fn by_property_lists(&self, folder: Handle) -> Result<BTreeMap<Handle, Facts>, Halt> {
        let mut lists = PROPERTIES.map(|_| Vec::new());
        for (property, list) in PROPERTIES.into_iter().zip(&mut lists) {
            match self.ask(|turn| property_of_all(turn, folder, property))? {
                Some(entries) => *list = entries,
                None => return Ok(BTreeMap::new()),
            }
        }
        Ok(joined(lists))
    }

    /// The storage's space as it is now, for the list of the zones before this listing returns. The listing stands
    /// whatever comes of it.
    fn read_the_space(&self) {
        let _ = self.session().turn(self.cancel, |turn| {
            let info = turn.storage(self.storage.id)?;
            // Within the turn, so that of two readings the later one is kept.
            self.source.keep_the_space(self.storage, &info);
            Ok(())
        });
    }

    /// One turn, its failure in a panel's words.
    fn ask<T>(&self, work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>) -> Result<T, Halt> {
        self.asked.set(self.asked.get() + 1);
        if self.asked.get() > PUT_OFF {
            self.storage.give_way();
        }
        let asked = self.session().turn(self.cancel, |turn| match work(turn) {
            Err(MtpError::Refused { code: STORE_NOT_AVAILABLE | INVALID_STORAGE }) => {
                let storages = turn.storages()?;
                Ok(Err(if storages.is_empty() {
                    SourceError::Locked
                } else if storages.iter().all(|(id, _)| *id != self.storage.id) {
                    SourceError::NotFound
                } else {
                    SourceError::Failed
                }))
            }
            done => done.map(Ok),
        });
        match asked {
            Ok(Err(error @ (SourceError::Locked | SourceError::NotFound))) => {
                // The tabs are to say it too.
                self.source.refresh_storages(self.session().epoch());
                Err(error.into())
            }
            Ok(done) => Ok(done?),
            Err(MtpError::Link(_)) if matches!(self.session().end(), Some(SessionEnd::Closed | SessionEnd::Stuck)) => {
                Err(Halt::SessionOver)
            }
            Err(error) => Err(self.in_words(error).into()),
        }
    }

    fn in_words(&self, error: MtpError) -> SourceError {
        match error {
            MtpError::Cancelled => SourceError::Cancelled,
            MtpError::Link(UsbError::Gone) => SourceError::Gone,
            // A phone that left may say so as any other failure, and the one who asks next hears of the session's end.
            MtpError::Link(_) if !self.source.stays_there() => SourceError::Gone,
            MtpError::Link(_) | MtpError::Malformed => SourceError::Silent,
            MtpError::Refused { code: INVALID_HANDLE | INVALID_PARENT } => SourceError::NotFound,
            MtpError::Refused { code: ACCESS_DENIED } => SourceError::PermissionDenied,
            MtpError::Refused { .. } | MtpError::SourceEnded => SourceError::Failed,
        }
    }
}

enum Found {
    Known(Object),
    New(Facts),
}

/// The four lists of name, size, format and date by handle; one that misses in any of them, or has a value of another
/// kind there, is left out.
fn joined(lists: [Vec<PropertyEntry>; 4]) -> BTreeMap<Handle, Facts> {
    let [names, mut sizes, mut formats, mut dates] = lists.map(|list| {
        // Of one said twice the first stays.
        list.into_iter().rev().map(|entry| (entry.handle, entry.value)).collect::<BTreeMap<Handle, Value>>()
    });
    let facts = |(handle, name)| match (name, sizes.remove(&handle)?, formats.remove(&handle)?, dates.remove(&handle)?)
    {
        (Value::Text(raw), Value::Number(size), Value::Number(format), Value::Text(modified)) => {
            Some((handle, Facts { raw, format, size: ObjectSize::Known(size), modified }))
        }
        _ => None,
    };
    names.into_iter().filter_map(facts).collect()
}

#[cfg(test)]
mod tests {
    use crate::datasets::Handle;
    use crate::properties::{Property, PropertyEntry, Value};

    fn handle(raw: u32) -> Handle {
        Handle::new(raw).unwrap()
    }

    fn element(raw: u32, property: Property, value: Value) -> PropertyEntry {
        PropertyEntry { handle: handle(raw), property, value }
    }

    /// The four lists of the files `handles`.
    fn lists(handles: &[u32]) -> [Vec<PropertyEntry>; 4] {
        [
            (Property::Name, Value::Text("a.jpg".to_owned())),
            (Property::Size, Value::Number(5)),
            (Property::Format, Value::Number(0x3000)),
            (Property::Modified, Value::Text(String::new())),
        ]
        .map(|(property, value)| handles.iter().map(|raw| element(*raw, property, value.clone())).collect())
    }

    mod negative {
        use super::*;
        use crate::folders::joined;
        use crate::folders::objects::{children, names_something};

        #[test]
        fn a_handle_missing_from_any_list_is_left_to_its_info() {
            for missing in 0..4 {
                let mut lists = lists(&[1, 2, 3]);
                lists[missing].remove(1);

                let found: Vec<u32> = joined(lists).into_keys().map(Handle::get).collect();

                assert_eq!(found, [1, 3], "list {missing}");
            }
        }

        #[test]
        fn a_value_of_another_kind_is_left_to_its_info() {
            for list in 0..4 {
                let mut lists = lists(&[1, 2]);
                lists[list][0].value = Value::Other;

                assert_eq!(joined(lists).into_keys().collect::<Vec<_>>(), [handle(2)], "list {list}");
            }
        }

        #[test]
        fn what_can_be_no_child_is_dropped() {
            let said = [7, 0, 3, u32::MAX, 5, 3, 7];

            assert_eq!(children(&said, Some(handle(5))), [handle(3), handle(7)]);
            assert_eq!(children(&said, None), [handle(3), handle(5), handle(7)]);
            assert_eq!(children(&[0], None), []);
        }

        #[test]
        fn a_number_that_can_be_no_handle_is_something_all_the_same() {
            for said in [&[0][..], &[u32::MAX], &[5, 0], &[7]] {
                assert!(names_something(said, Some(handle(5))), "{said:?}");
            }
            assert!(names_something(&[5], None));
            assert!(!names_something(&[5], Some(handle(5))), "the folder's own number alone is nothing in it");
            assert!(!names_something(&[], None));
        }
    }

    mod positive {
        use std::collections::{BTreeMap, BTreeSet};
        use std::path::{Component, Path};

        use commander_core::EntryKind;
        use proptest::prelude::*;

        use super::*;
        use crate::folders::objects::children;
        use crate::names::distinct_names;

        fn listed_names(raw: &BTreeMap<u32, String>, order: &[u32]) -> BTreeMap<Handle, String> {
            let handles = children(order, None);
            let objects: Vec<_> =
                handles.iter().map(|handle| (*handle, raw[&handle.get()].as_str(), EntryKind::File)).collect();
            let names = distinct_names(&objects, &BTreeMap::new());
            handles.into_iter().zip(names).collect()
        }

        /// Few names, so many are the same; some like the ones we make ourselves.
        fn any_name() -> impl Strategy<Value = String> {
            prop_oneof!["[ab./\0]{0,3}", Just("a (2)".to_owned()), Just("Object 2".to_owned()), any::<String>(),]
        }

        proptest! {
            #[test]
            fn names_are_unique_plain_and_the_same_in_any_order(
                (raw, order) in prop::collection::btree_map(1..40_u32, any_name(), 0..24).prop_flat_map(|raw| {
                    let order: Vec<u32> = raw.keys().copied().collect();
                    (Just(raw), Just(order).prop_shuffle())
                })
            ) {
                let names = listed_names(&raw, &order);

                prop_assert_eq!(names.values().collect::<BTreeSet<_>>().len(), raw.len());
                for name in names.values() {
                    let parts: Vec<Component<'_>> = Path::new(name).components().collect();
                    prop_assert_eq!(parts, [Component::Normal(name.as_ref())]);
                }
                let sorted: Vec<u32> = raw.keys().copied().collect();
                prop_assert_eq!(&names, &listed_names(&raw, &sorted));
            }
        }
    }
}
