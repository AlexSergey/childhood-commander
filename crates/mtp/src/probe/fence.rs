//! What the writing probe may touch: its own folder, and what it made there in this session.
//!
//! Pure, so that every test build holds it to its rules; the probe itself exists in a release build alone.

use std::collections::BTreeSet;

use crate::codes::FORMAT_FOLDER;
use crate::datasets::{Handle, ObjectInfo};

/// The name of the probe's own folder, but its number.
const OWN_NAME: &str = "commander-probe-";

/// Every act of the writing probe is asked here first. It knows the storage, the probe's own folder and what it made.
#[derive(Debug)]
pub(crate) struct Fence {
    storage: u32,
    /// The folder the user made for the probe.
    user_folder: Made,
    own: Option<Made>,
    /// In the order they were made, the own folder left out.
    made: Vec<Made>,
    deleted: BTreeSet<Handle>,
}

/// An object as it was sent: what it is, is never learnt from the phone's latest answer.
#[derive(Clone, Debug)]
struct Made {
    handle: Handle,
    name: String,
    /// `None` is the storage's root.
    parent: Option<Handle>,
    folder: bool,
}

/// What was sent of a new object.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed<'a> {
    pub(crate) name: &'a str,
    pub(crate) parent: Handle,
    pub(crate) folder: bool,
}

/// Why an act is refused before anything is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fenced {
    /// The target is not one the probe made in this session.
    NotMade,
    /// The new place is not its own folder or a folder it made.
    Outside,
    /// The folder is not empty, or was not listed: deleting it would delete what is inside.
    NotEmpty,
    /// The phone puts a new object elsewhere than asked, or gives it a handle it gave before.
    Elsewhere,
    /// It is not what it was made as any more: a folder or a file, a folder's name and its place.
    Changed,
}

impl Fence {
    /// `name`: the user's folder's, at the storage's root.
    pub(crate) fn new(storage: u32, user_folder: Handle, name: &str) -> Self {
        let user_folder = Made { handle: user_folder, name: name.to_owned(), parent: None, folder: true };
        Self { storage, user_folder, own: None, made: Vec::new(), deleted: BTreeSet::new() }
    }

    /// The one thing made outside: its own folder, in the user's, once. Gives the user's folder.
    pub(crate) fn may_start(&self) -> Result<Handle, Fenced> {
        if self.own.is_none() { Ok(self.user_folder.handle) } else { Err(Fenced::Outside) }
    }

    /// As `made`, for the own folder. `inside`: what the phone lists in it; a new folder holds nothing.
    pub(crate) fn started(
        &mut self,
        own: Handle,
        name: &str,
        info: &ObjectInfo,
        before: &[u32],
        inside: &[u32],
    ) -> Result<(), Fenced> {
        let sent = Placed { name, parent: self.may_start()?, folder: true };
        self.is_as_sent(own, sent, info, before)?;
        if !inside.is_empty() {
            return Err(Fenced::NotEmpty);
        }
        self.own = Some(Made { handle: own, name: name.to_owned(), parent: Some(sent.parent), folder: true });
        Ok(())
    }

    pub(crate) fn may_put_into(&self, folder: Handle) -> Result<(), Fenced> {
        if self.own_or_made(folder).is_some_and(|made| made.folder) { Ok(()) } else { Err(Fenced::Outside) }
    }

    /// The handle in the phone's answer to `SendObjectInfo`, when the storage and the folder there are the ones asked for
    /// and the handle is a new one. Before any byte is sent: `SendObject` names no target, it goes where the phone says.
    pub(crate) fn reserved(
        &self,
        parent: Handle,
        [storage, folder, object]: [u32; 3],
        before: &[u32],
    ) -> Result<Handle, Fenced> {
        let is_new = |object: &Handle| self.is_new(*object, before) && *object != parent;
        Handle::new(object)
            .filter(is_new)
            .filter(|_| storage == self.storage && folder == parent.get())
            .ok_or(Fenced::Elsewhere)
    }

    /// Taken as made only when the phone's own answer about `object` has the name, the parent and the kind just sent and it
    /// was not in that folder before; else `NotMade`, and it is never touched again.
    pub(crate) fn made(
        &mut self,
        object: Handle,
        sent: Placed<'_>,
        info: &ObjectInfo,
        before: &[u32],
    ) -> Result<(), Fenced> {
        self.may_put_into(sent.parent)?;
        self.is_as_sent(object, sent, info, before)?;
        self.deleted.remove(&object);
        self.made.retain(|made| made.handle != object);
        let (name, parent) = (sent.name.to_owned(), Some(sent.parent));
        self.made.push(Made { handle: object, name, parent, folder: sent.folder });
        Ok(())
    }

    /// Whether the phone, asked right before an act, still says that `object` lies where the probe works: a handle that
    /// means something else by now is never acted on.
    pub(crate) fn lies_inside(&self, object: Handle, info: &ObjectInfo) -> Result<(), Fenced> {
        let parent = Handle::new(info.parent).filter(|_| info.storage == self.storage).ok_or(Fenced::Outside)?;
        if self.is_own(object) {
            return if parent == self.user_folder.handle { Ok(()) } else { Err(Fenced::Outside) };
        }
        self.may_put_into(parent)
    }

    /// Whether the phone, asked right before something is put into `folder`, still says of it what it was made as: a folder
    /// with that name in that place. The user's folder too.
    pub(crate) fn is_still(&self, folder: Handle, info: &ObjectInfo) -> Result<(), Fenced> {
        let made = if folder == self.user_folder.handle { Some(&self.user_folder) } else { self.own_or_made(folder) };
        let made = made.filter(|made| made.folder).ok_or(Fenced::Outside)?;
        let same = info.storage == self.storage
            && info.format == FORMAT_FOLDER
            && info.name == made.name
            && info.parent == made.parent.map_or(0, Handle::get);
        if same { Ok(()) } else { Err(Fenced::Changed) }
    }

    /// A file it made; a folder is only ever deleted.
    pub(crate) fn may_change(&self, object: Handle) -> Result<(), Fenced> {
        if self.find_made(object).is_some_and(|made| !made.folder) { Ok(()) } else { Err(Fenced::NotMade) }
    }

    /// Whether `object` was sent as a folder.
    pub(crate) fn is_folder(&self, object: Handle) -> bool {
        self.own_or_made(object).is_some_and(|made| made.folder)
    }

    /// `info`: what the phone says of it right before, `children`: what it listed in it right before. What was sent as a
    /// folder must be listed and empty, and still be that folder; what was sent as a file must not be called a folder.
    pub(crate) fn may_delete(&self, object: Handle, info: &ObjectInfo, children: Option<&[u32]>) -> Result<(), Fenced> {
        let made = self.own_or_made(object).ok_or(Fenced::NotMade)?;
        self.lies_inside(object, info)?;
        if made.folder {
            self.is_still(object, info)?;
        } else if info.format == FORMAT_FOLDER {
            return Err(Fenced::Changed);
        }
        match children {
            Some([]) => Ok(()),
            None if !made.folder => Ok(()),
            _ => Err(Fenced::NotEmpty),
        }
    }

    pub(crate) fn deleted(&mut self, object: Handle) {
        self.deleted.insert(object);
    }

    /// Whether the phone lists, under this number, what the probe has deleted.
    pub(crate) fn has_deleted(&self, raw: u32) -> bool {
        Handle::new(raw).is_some_and(|object| self.deleted.contains(&object))
    }

    /// What is left to delete, the latest first, its own folder last.
    pub(crate) fn left(&self) -> Vec<Handle> {
        let all = self.made.iter().rev().chain(&self.own).map(|made| made.handle);
        all.filter(|object| !self.deleted.contains(object)).collect()
    }

    fn is_own(&self, object: Handle) -> bool {
        self.own.as_ref().is_some_and(|own| own.handle == object)
    }

    /// The user's folder is never one the probe made, whatever the phone answers.
    fn find_made(&self, object: Handle) -> Option<&Made> {
        let there = object != self.user_folder.handle && !self.deleted.contains(&object);
        self.made.iter().find(|made| made.handle == object).filter(|_| there)
    }

    fn own_or_made(&self, object: Handle) -> Option<&Made> {
        let own = self.own.as_ref().filter(|own| own.handle == object && !self.deleted.contains(&object));
        own.or_else(|| self.find_made(object))
    }

    /// Never the user's folder, never one listed before, never one the probe has.
    fn is_new(&self, object: Handle, before: &[u32]) -> bool {
        object != self.user_folder.handle
            && !self.is_own(object)
            && self.find_made(object).is_none()
            && !before.contains(&object.get())
    }

    fn is_as_sent(&self, object: Handle, sent: Placed<'_>, info: &ObjectInfo, before: &[u32]) -> Result<(), Fenced> {
        let as_sent = info.storage == self.storage
            && info.name == sent.name
            && info.parent == sent.parent.get()
            && (info.format == FORMAT_FOLDER) == sent.folder;
        if as_sent && self.is_new(object, before) { Ok(()) } else { Err(Fenced::NotMade) }
    }
}

/// The folder the user named, checked: one folder at the storage's root, holding nothing but the probe's own earlier
/// folders (`commander-probe-<n>`).
pub(crate) fn user_folder_is_fit(names: &[String]) -> bool {
    names.iter().all(|name| own_number(name).is_some())
}

/// `commander-probe-<n>`, the first free `n` from 1.
pub(crate) fn own_name(names: &[String]) -> String {
    let taken: BTreeSet<u64> = names.iter().filter_map(|name| own_number(name)).collect();
    let free = (1..).zip(&taken).take_while(|(number, taken)| number == *taken).count() + 1;
    format!("{OWN_NAME}{free}")
}

/// The number of one of the probe's own folders.
pub(crate) fn own_number(name: &str) -> Option<u64> {
    let digits = name.strip_prefix(OWN_NAME)?;
    let number = digits.parse().ok()?;
    (number > 0 && format!("{number}") == digits).then_some(number)
}

/// Whether `name` is one name, not a path that could lead out of its folder.
pub(crate) fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\0'])
}

#[cfg(test)]
mod tests {
    use super::{Fence, Handle, ObjectInfo, Placed};
    use crate::codes::{FORMAT_FOLDER, FORMAT_UNDEFINED};

    const STORAGE: u32 = 0x0001_0001;
    const USERS: u32 = 10;
    const OWN: u32 = 20;
    const OWN_FOLDER: &str = "commander-probe-1";
    const USERS_NAME: &str = "for the probe";
    /// What the phone lists where nothing is.
    const NOTHING: &[u32] = &[];

    fn handle(raw: u32) -> Handle {
        Handle::new(raw).unwrap()
    }

    /// What the phone says of a file.
    fn file(name: &str, parent: u32) -> ObjectInfo {
        let (name, modified) = (name.to_owned(), String::new());
        ObjectInfo { storage: STORAGE, format: FORMAT_UNDEFINED, size: 0, parent, name, modified }
    }

    fn folder(name: &str, parent: u32) -> ObjectInfo {
        ObjectInfo { format: FORMAT_FOLDER, ..file(name, parent) }
    }

    fn a_file(name: &str, parent: u32) -> Placed<'_> {
        Placed { name, parent: handle(parent), folder: false }
    }

    fn a_folder(name: &str, parent: u32) -> Placed<'_> {
        Placed { folder: true, ..a_file(name, parent) }
    }

    /// A fence whose own folder is made.
    fn started() -> Fence {
        let mut fence = Fence::new(STORAGE, handle(USERS), USERS_NAME);
        fence.started(handle(OWN), OWN_FOLDER, &folder(OWN_FOLDER, USERS), &[], &[]).unwrap();
        fence
    }

    /// The same, with `a` made in the own folder as each of `objects`.
    fn with(objects: &[u32]) -> Fence {
        let mut fence = started();
        for object in objects {
            fence.made(handle(*object), a_file("a", OWN), &file("a", OWN), &[]).unwrap();
        }
        fence
    }

    mod negative {
        use super::{
            FORMAT_UNDEFINED, NOTHING, OWN, OWN_FOLDER, STORAGE, USERS, USERS_NAME, a_file, a_folder, file, folder,
            handle, started, with,
        };
        use crate::datasets::ObjectInfo;
        use crate::probe::fence::{Fence, Fenced, is_plain_name, user_folder_is_fit};

        #[test]
        fn nothing_is_made_outside_the_own_folder() {
            let before = Fence::new(STORAGE, handle(USERS), USERS_NAME);
            for place in [USERS, OWN, 1] {
                assert_eq!(before.may_put_into(handle(place)), Err(Fenced::Outside), "{place}");
            }

            let mut fence = with(&[30]);
            fence.deleted(handle(30));
            for place in [USERS, 1, 30, 31] {
                assert_eq!(fence.may_put_into(handle(place)), Err(Fenced::Outside), "{place}");
                let made = fence.made(handle(40), a_file("a", place), &file("a", place), &[]);
                assert_eq!(made, Err(Fenced::Outside), "{place}");
            }
            fence.deleted(handle(OWN));
            assert_eq!(fence.may_put_into(handle(OWN)), Err(Fenced::Outside));
        }

        #[test]
        fn an_object_it_did_not_make_is_never_changed() {
            let mut fence = with(&[30]);
            fence.deleted(handle(30));

            for object in [1, 30, 31] {
                assert_eq!(fence.may_change(handle(object)), Err(Fenced::NotMade), "{object}");
            }
        }

        #[test]
        fn an_object_it_did_not_make_is_never_deleted() {
            let mut fence = with(&[30]);
            fence.deleted(handle(30));

            for object in [1, 30, 31] {
                assert_eq!(fence.may_delete(handle(object), &file("a", OWN), None), Err(Fenced::NotMade), "{object}");
            }
            fence.deleted(handle(OWN));
            assert_eq!(fence.may_delete(handle(OWN), &folder(OWN_FOLDER, USERS), Some(NOTHING)), Err(Fenced::NotMade));
        }

        #[test]
        fn a_folder_that_holds_anything_is_never_deleted() {
            let mut fence = started();
            fence.made(handle(30), a_folder("sub", OWN), &folder("sub", OWN), &[]).unwrap();

            for (object, info) in [(OWN, folder(OWN_FOLDER, USERS)), (30, folder("sub", OWN))] {
                // One of its own inside is no better; nor is a handle that can be none.
                for inside in [31, 99, 0, u32::MAX] {
                    let deleted = fence.may_delete(handle(object), &info, Some(&[inside]));
                    assert_eq!(deleted, Err(Fenced::NotEmpty), "{inside} in {object}");
                }
                assert_eq!(fence.may_delete(handle(object), &info, None), Err(Fenced::NotEmpty), "not listed");
                assert_eq!(fence.may_delete(handle(object), &info, Some(NOTHING)), Ok(()));
            }
        }

        #[test]
        fn what_is_of_another_kind_by_now_is_never_deleted() {
            let mut fence = with(&[31]);
            fence.made(handle(30), a_folder("sub", OWN), &folder("sub", OWN), &[]).unwrap();

            for (object, info) in [(OWN, file(OWN_FOLDER, USERS)), (30, file("sub", OWN)), (31, folder("a", OWN))] {
                for children in [None, Some(NOTHING), Some(&[99][..])] {
                    let deleted = fence.may_delete(handle(object), &info, children);
                    assert_eq!(deleted, Err(Fenced::Changed), "{object}, {children:?}");
                }
            }
        }

        #[test]
        fn a_folder_that_is_another_by_now_takes_nothing() {
            let mut fence = with(&[31]);
            fence.made(handle(30), a_folder("sub", OWN), &folder("sub", OWN), &[]).unwrap();

            for (object, name, parent) in [(USERS, USERS_NAME, 0), (OWN, OWN_FOLDER, USERS), (30, "sub", OWN)] {
                assert_eq!(fence.is_still(handle(object), &folder(name, parent)), Ok(()));
                let elsewhere = ObjectInfo { storage: STORAGE + 1, ..folder(name, parent) };
                for info in [file(name, parent), folder("other", parent), folder(name, 99), elsewhere] {
                    assert_eq!(fence.is_still(handle(object), &info), Err(Fenced::Changed), "{info:?}");
                }
            }
            // A file it made is no place for anything, nor is what it never made.
            assert_eq!(fence.may_put_into(handle(31)), Err(Fenced::Outside));
            assert_eq!(fence.is_still(handle(31), &folder("a", OWN)), Err(Fenced::Outside));
            assert_eq!(fence.is_still(handle(99), &folder("a", OWN)), Err(Fenced::Outside));
        }

        #[test]
        fn another_place_or_a_known_handle_is_not_reserved() {
            let fence = with(&[30]);
            let own = handle(OWN);
            for answer in [
                [0, 0, 0],
                [0, 0, 40],
                [STORAGE + 1, OWN, 40],
                [STORAGE, USERS, 40],
                [STORAGE, 0, 40],
                [STORAGE, u32::MAX, 40],
                [STORAGE, OWN, 0],
                [STORAGE, OWN, u32::MAX],
                [STORAGE, OWN, USERS],
                [STORAGE, OWN, OWN],
                // One it has made, perhaps moved to another folder, and one listed before.
                [STORAGE, OWN, 30],
                [STORAGE, OWN, 39],
            ] {
                assert_eq!(fence.reserved(own, answer, &[39]), Err(Fenced::Elsewhere), "{answer:?}");
            }
            assert_eq!(fence.reserved(own, [STORAGE, OWN, 40], &[39]), Ok(handle(40)));
        }

        #[test]
        fn a_new_own_folder_that_holds_something_is_not_taken() {
            let mut fence = Fence::new(STORAGE, handle(USERS), USERS_NAME);
            let own = fence.started(handle(OWN), OWN_FOLDER, &folder(OWN_FOLDER, USERS), &[], &[50]);

            assert_eq!((own, fence.left()), (Err(Fenced::NotEmpty), Vec::new()));
        }

        #[test]
        fn an_object_of_another_kind_than_sent_is_not_taken_as_made() {
            let mut fence = started();
            let file_for_a_folder = fence.made(handle(30), a_folder("a", OWN), &file("a", OWN), &[]);
            let folder_for_a_file = fence.made(handle(31), a_file("a", OWN), &folder("a", OWN), &[]);

            assert_eq!((file_for_a_folder, folder_for_a_file), (Err(Fenced::NotMade), Err(Fenced::NotMade)));
        }

        #[test]
        fn a_folder_it_made_is_never_renamed_or_moved() {
            let mut fence = started();
            fence.made(handle(30), a_folder("sub", OWN), &folder("sub", OWN), &[]).unwrap();

            assert_eq!(fence.may_change(handle(30)), Err(Fenced::NotMade));
        }

        #[test]
        fn the_users_folder_is_never_changed_or_deleted() {
            let mut fence = started();
            // Even when the phone answers about it as if it had just been made.
            let claimed = fence.made(handle(USERS), a_file("a", OWN), &file("a", OWN), &[]);

            assert_eq!(claimed, Err(Fenced::NotMade));
            assert_eq!(fence.may_change(handle(USERS)), Err(Fenced::NotMade));
            assert_eq!(fence.may_delete(handle(USERS), &folder(USERS_NAME, 0), Some(NOTHING)), Err(Fenced::NotMade));
            assert!(!fence.left().contains(&handle(USERS)));

            let mut fence = Fence::new(STORAGE, handle(USERS), USERS_NAME);
            let claimed = fence.started(handle(USERS), OWN_FOLDER, &folder(OWN_FOLDER, USERS), &[], &[]);
            assert_eq!((claimed, fence.left()), (Err(Fenced::NotMade), Vec::new()));
        }

        #[test]
        fn the_own_folder_is_never_renamed_or_moved() {
            assert_eq!(started().may_change(handle(OWN)), Err(Fenced::NotMade));
        }

        #[test]
        fn a_second_own_folder_is_refused() {
            let mut fence = started();
            let second = fence.started(handle(21), "commander-probe-2", &folder("commander-probe-2", USERS), &[], &[]);
            assert_eq!((fence.may_start(), second), (Err(Fenced::Outside), Err(Fenced::Outside)));

            fence.deleted(handle(OWN));
            assert_eq!(fence.may_start(), Err(Fenced::Outside));
        }

        #[test]
        fn a_handle_whose_name_or_parent_is_another_is_not_taken_as_made() {
            let elsewhere = ObjectInfo { storage: STORAGE + 1, ..file("a", OWN) };
            for info in [file("b", OWN), file("A", OWN), file("a", USERS), file("a", 0), elsewhere] {
                let mut fence = started();

                assert_eq!(fence.made(handle(30), a_file("a", OWN), &info, &[]), Err(Fenced::NotMade), "{info:?}");
                assert_eq!(fence.may_change(handle(30)), Err(Fenced::NotMade));
            }

            let not_a_folder = ObjectInfo { format: FORMAT_UNDEFINED, ..folder(OWN_FOLDER, USERS) };
            for info in [folder("commander-probe-2", USERS), folder(OWN_FOLDER, 0), not_a_folder] {
                let mut fence = Fence::new(STORAGE, handle(USERS), USERS_NAME);
                assert_eq!(fence.started(handle(OWN), OWN_FOLDER, &info, &[], &[]), Err(Fenced::NotMade), "{info:?}");
                assert_eq!(fence.left(), []);
            }
        }

        #[test]
        fn a_handle_that_was_there_before_is_not_taken_as_made() {
            let mut fence = started();
            let made = fence.made(handle(30), a_file("a", OWN), &file("a", OWN), &[29, 30]);
            assert_eq!((made, fence.may_change(handle(30))), (Err(Fenced::NotMade), Err(Fenced::NotMade)));

            let mut fence = Fence::new(STORAGE, handle(USERS), USERS_NAME);
            let own = fence.started(handle(OWN), OWN_FOLDER, &folder(OWN_FOLDER, USERS), &[OWN], &[]);
            assert_eq!((own, fence.left()), (Err(Fenced::NotMade), Vec::new()));
        }

        #[test]
        fn a_handle_that_means_something_elsewhere_by_now_does_not_lie_inside() {
            let fence = with(&[30]);
            let other_storage = ObjectInfo { storage: STORAGE + 1, ..file("a", OWN) };

            for info in [file("a", USERS), file("a", 0), file("a", 99), other_storage] {
                assert_eq!(fence.lies_inside(handle(30), &info), Err(Fenced::Outside), "{info:?}");
            }
            for parent in [0, OWN, 99] {
                let own = folder(OWN_FOLDER, parent);
                assert_eq!(fence.lies_inside(handle(OWN), &own), Err(Fenced::Outside), "{parent}");
            }
        }

        #[test]
        fn a_folder_with_anything_else_in_it_is_not_fit() {
            for name in [
                "",
                "a.jpg",
                "commander-probe",
                "commander-probe-",
                "commander-probe-0",
                "commander-probe-01",
                "commander-probe-+1",
                "commander-probe-1 ",
                "commander-probe-1.txt",
                "Commander-probe-1",
                "commander-probe-99999999999999999999",
            ] {
                let names = ["commander-probe-1", name].map(str::to_owned);
                assert!(!user_folder_is_fit(&names), "{name}");
            }
        }

        #[test]
        fn a_path_is_no_plain_name() {
            for name in ["", ".", "..", "a/b", "/", "../a", "a\0"] {
                assert!(!is_plain_name(name), "{name:?}");
            }
        }
    }

    mod positive {
        use super::{
            NOTHING, OWN, OWN_FOLDER, STORAGE, USERS, USERS_NAME, a_file, a_folder, file, folder, handle, started, with,
        };
        use crate::probe::fence::{Fence, is_plain_name, own_name, own_number, user_folder_is_fit};

        #[test]
        fn what_it_made_is_changed_and_deleted() {
            let mut fence = with(&[30]);
            assert_eq!(fence.may_change(handle(30)), Ok(()));
            // Renamed by now: a file is known by its handle and its place.
            let renamed = file("b", OWN);
            assert_eq!(fence.lies_inside(handle(30), &renamed), Ok(()));
            assert_eq!(fence.may_delete(handle(30), &renamed, None), Ok(()));

            // Inside a folder it made.
            fence.made(handle(31), a_folder("sub", OWN), &folder("sub", OWN), &[]).unwrap();
            assert!(fence.is_folder(handle(31)) && fence.is_folder(handle(OWN)) && !fence.is_folder(handle(30)));
            assert_eq!(fence.may_put_into(handle(31)), Ok(()));
            fence.made(handle(32), a_file("b", 31), &file("b", 31), &[]).unwrap();
            assert_eq!(fence.lies_inside(handle(32), &file("b", 31)), Ok(()));
        }

        #[test]
        fn its_own_folder_is_made_in_the_users_and_deleted() {
            assert_eq!(Fence::new(STORAGE, handle(USERS), USERS_NAME).may_start(), Ok(handle(USERS)));

            let fence = started();
            assert_eq!(fence.lies_inside(handle(OWN), &folder(OWN_FOLDER, USERS)), Ok(()));
            let deleted = fence.may_delete(handle(OWN), &folder(OWN_FOLDER, USERS), Some(NOTHING));
            assert_eq!((fence.may_put_into(handle(OWN)), deleted), (Ok(()), Ok(())));
        }

        #[test]
        fn what_is_left_is_the_latest_first_and_the_own_folder_last() {
            // Not by their numbers: the phone gives them as it likes.
            let mut fence = with(&[31, 12, 40]);
            assert_eq!(fence.left(), [40, 12, 31, OWN].map(handle));

            fence.deleted(handle(12));
            assert_eq!(fence.left(), [40, 31, OWN].map(handle));
            assert_eq!([12, 40, 0].map(|raw| fence.has_deleted(raw)), [true, false, false]);
            fence.deleted(handle(OWN));
            assert_eq!(fence.left(), [40, 31].map(handle));
        }

        #[test]
        fn its_own_earlier_folders_do_not_stand_in_the_way() {
            assert!(user_folder_is_fit(&[]));
            assert!(user_folder_is_fit(&["commander-probe-1", "commander-probe-12"].map(str::to_owned)));
            assert_eq!(own_number("commander-probe-12"), Some(12));
        }

        #[test]
        fn the_own_name_is_the_first_free_one() {
            for (taken, name) in
                [(&[][..], 1), (&[1], 2), (&[2], 1), (&[3, 1], 2), (&[3, 2, 1], 4), (&[1, 2, 10, 11], 3)]
            {
                let names: Vec<String> = taken.iter().map(|number| format!("commander-probe-{number}")).collect();
                assert_eq!(own_name(&names), format!("commander-probe-{name}"), "{taken:?}");
            }
        }

        #[test]
        fn one_name_is_plain() {
            for name in ["a", "my probe", ".hidden", "a..b"] {
                assert!(is_plain_name(name), "{name}");
            }
        }
    }
}
