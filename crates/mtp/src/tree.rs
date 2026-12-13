//! Which objects the paths of a phone mean, as its listings saw them.

use std::collections::{BTreeMap, BTreeSet};

use commander_core::{EntryKind, Timestamp};

use crate::codes::MORE;
use crate::datasets::Handle;
use crate::session::questions::ObjectSize;

/// What a listing learned of one object. A parent is `None` for the storage's root, as in `Turn::handles`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Object {
    pub(crate) handle: Handle,
    /// As the phone says it.
    pub(crate) raw: String,
    /// As the panel lists it, unique in its folder: what a path is made of.
    pub(crate) listed: String,
    pub(crate) kind: EntryKind,
    pub(crate) size: ObjectSize,
    pub(crate) modified: Option<Timestamp>,
}

impl Object {
    /// How many bytes are shown for it: 0 for a folder, 4 GiB − 1 for a file whose size the phone cannot say.
    pub(crate) fn shown_size(&self) -> u64 {
        match self.size {
            _ if self.kind == EntryKind::Folder => 0,
            ObjectSize::Known(size) => size,
            ObjectSize::TooLargeToSay => MORE.into(),
        }
    }
}

/// Where an object was seen last and how it was called there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Given {
    pub(crate) parent: Option<Handle>,
    pub(crate) raw: String,
    pub(crate) listed: String,
}

/// The count of the objects' events when a listing began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mark(u64);

/// The storages' trees of one session, by the storages' ids. They are the session's own and go with it: a handle means
/// nothing in the next one.
#[derive(Debug, Default)]
pub(crate) struct Trees {
    by_storage: BTreeMap<u32, Tree>,
    /// Nobody hears of a change on the phone: it does not tell, or its events failed.
    unheard: bool,
}

impl Trees {
    pub(crate) fn of(&mut self, storage: u32) -> &mut Tree {
        self.by_storage.entry(storage).or_default()
    }

    /// No event tells of a change: a name read a moment ago may be another by now.
    pub(crate) fn is_unheard(&self) -> bool {
        self.unheard
    }

    /// From now on what is known of an object may be old for good: every listing reads it anew.
    pub(crate) fn set_unheard(&mut self) {
        self.unheard = true;
    }

    /// The objects of `parent` a listing need not ask about, by handle.
    pub(crate) fn known(&mut self, storage: u32, parent: Option<Handle>) -> BTreeMap<Handle, Object> {
        if self.unheard { BTreeMap::new() } else { self.of(storage).known(parent) }
    }

    /// Whether `handle` was ever listed, in whatever storage.
    pub(crate) fn has_listed(&self, handle: Handle) -> bool {
        self.by_storage.values().any(|tree| tree.given(handle).is_some())
    }

    /// Whether `handle` was listed in another storage than `storage`, and never in this one.
    pub(crate) fn is_of_another(&self, storage: u32, handle: Handle) -> bool {
        let knows = |tree: &Tree| tree.given(handle).is_some();
        !self.by_storage.get(&storage).is_some_and(knows) && self.by_storage.values().any(knows)
    }

    /// The storage in which `handle` was last listed at the path of these names, `first` before any other: one that an
    /// app moved between two storages may be known in both.
    pub(crate) fn storage_of(&self, handle: Handle, path: &[&str], first: u32) -> Option<u32> {
        let has_it = |storage: &u32| self.by_storage.get(storage).is_some_and(|tree| tree.is_at(handle, path));
        [first].into_iter().chain(self.by_storage.keys().copied()).find(has_it)
    }

    /// An event named `handle`, in whatever storage it is.
    pub(crate) fn forget(&mut self, handle: Handle) {
        self.by_storage.values_mut().for_each(|tree| tree.forget(handle));
    }
}

/// The objects seen in one storage. Never trusted for an act, its names least of all: it is what was true when a folder
/// was listed.
#[derive(Debug, Default)]
pub(crate) struct Tree {
    /// Each known object with its parent.
    objects: BTreeMap<Handle, (Option<Handle>, Object)>,
    /// Each folder's known objects, by listed name.
    folders: BTreeMap<Option<Handle>, BTreeMap<String, Handle>>,
    /// The folder, the raw and the listed name of every object ever listed.
    given: BTreeMap<Handle, Given>,
    /// How many events there were, and which one named an object last.
    events: u64,
    named: BTreeMap<Handle, u64>,
    /// As `named`, by an act of ours: what a listing that began before says of the object is older than what we know.
    acted_on: BTreeMap<Handle, u64>,
    /// Whether the files sent here in this session kept their dates; `None` until one was read back. A card may keep
    /// what the phone's own storage does not.
    keeps_dates: Option<bool>,
}

impl Tree {
    pub(crate) fn keeps_dates(&self) -> Option<bool> {
        self.keeps_dates
    }

    /// Of a file sent with a date it was read back, as sent or not. A phone that gives its own may give the same by
    /// chance, so the first that differs stays.
    pub(crate) fn date_came_back(&mut self, is_kept: bool) {
        self.keeps_dates = Some(is_kept && self.keeps_dates != Some(false));
    }

    pub(crate) fn child(&self, parent: Option<Handle>, listed: &str) -> Option<&Object> {
        let handle = self.folders.get(&parent)?.get(listed)?;
        self.objects.get(handle).map(|(_, object)| object)
    }

    /// What is known of `handle` in `parent`.
    pub(crate) fn object(&self, parent: Option<Handle>, handle: Handle) -> Option<&Object> {
        self.objects.get(&handle).filter(|(known, _)| *known == parent).map(|(_, object)| object)
    }

    /// Whether `handle` was last listed at the path of these names.
    pub(crate) fn is_at(&self, handle: Handle, path: &[&str]) -> bool {
        let mut at = Some(handle);
        for name in path.iter().rev() {
            match at.and_then(|handle| self.given(handle)) {
                Some(given) if given.listed == *name => at = given.parent,
                _ => return false,
            }
        }
        at.is_none()
    }

    /// The known objects of `parent` by handle.
    pub(crate) fn known(&self, parent: Option<Handle>) -> BTreeMap<Handle, Object> {
        let children = self.folders.get(&parent).into_iter().flat_map(BTreeMap::values);
        children.filter_map(|handle| Some((*handle, self.objects.get(handle)?.1.clone()))).collect()
    }

    /// Replaces what `parent` holds; an object an event named since `at` was taken is left out, so it is asked again, and
    /// nothing is kept of a `parent` named since. What is below an object that stays is kept. An object we acted on since
    /// stays as the act left it, there or not.
    pub(crate) fn fill(&mut self, parent: Option<Handle>, at: Mark, mut children: Vec<Object>) {
        children.retain(|child| !self.is_acted_on_since(child.handle, at));
        for child in &children {
            // What was learned of one named since may be newer than this listing.
            if !(self.is_named_since(child.handle, at) && self.given.contains_key(&child.handle)) {
                self.give(child.handle, parent, &child.raw, &child.listed);
            }
        }
        if parent.is_some_and(|parent| self.is_named_since(parent, at)) {
            return;
        }
        let kept: Vec<Object> = children.into_iter().filter(|child| !self.is_named_since(child.handle, at)).collect();
        let stays: BTreeSet<Handle> = kept.iter().map(|child| child.handle).collect();
        let before = self.folders.get(&parent).into_iter().flat_map(BTreeMap::values).copied();
        let gone = |handle: &Handle| !stays.contains(handle) && !self.is_acted_on_since(*handle, at);
        for gone in before.filter(gone).collect::<Vec<_>>() {
            self.drop_with_all_below(gone);
        }
        for child in kept {
            self.hold(parent, child);
        }
    }

    /// One object as the phone has just said it: its new name or its new folder. What is below it is kept.
    pub(crate) fn put(&mut self, parent: Option<Handle>, object: Object) {
        self.give(object.handle, parent, &object.raw, &object.listed);
        self.hold(parent, object);
    }

    fn hold(&mut self, parent: Option<Handle>, object: Object) {
        self.take_out(object.handle);
        self.folders.entry(parent).or_default().insert(object.listed.clone(), object.handle);
        self.objects.insert(object.handle, (parent, object));
    }

    /// Remembers what `handle` is listed as, its other facts not read.
    pub(crate) fn give(&mut self, handle: Handle, parent: Option<Handle>, raw: &str, listed: &str) {
        self.given.insert(handle, Given { parent, raw: raw.to_owned(), listed: listed.to_owned() });
    }

    pub(crate) fn mark(&self) -> Mark {
        Mark(self.events)
    }

    /// An event named it, or the phone does not know it any more: forgotten, with all below it.
    pub(crate) fn forget(&mut self, handle: Handle) {
        self.events += 1;
        self.named.insert(handle, self.events);
        self.drop_with_all_below(handle);
    }

    /// An act of ours reached `handle`: what was read of it before is old, for the listings under way and for every run.
    /// Nothing known is dropped: `put` or `forget` follows.
    pub(crate) fn acted_on(&mut self, handle: Handle) {
        self.events += 1;
        self.named.insert(handle, self.events);
        self.acted_on.insert(handle, self.events);
    }

    /// The folder and the names `handle` was last listed with. Kept for the whole session, through `fill` and
    /// `forget`, until the object is listed with another raw name: an equal name's number stays with its handle.
    pub(crate) fn given(&self, handle: Handle) -> Option<&Given> {
        self.given.get(&handle)
    }

    /// The objects events named since `at` was taken.
    pub(crate) fn named_since(&self, at: Mark) -> Vec<Handle> {
        self.named.iter().filter(|(_, event)| **event > at.0).map(|(handle, _)| *handle).collect()
    }

    pub(crate) fn is_named_since(&self, handle: Handle, at: Mark) -> bool {
        self.named.get(&handle).is_some_and(|event| *event > at.0)
    }

    fn is_acted_on_since(&self, handle: Handle, at: Mark) -> bool {
        self.acted_on.get(&handle).is_some_and(|event| *event > at.0)
    }

    /// Each folder is taken before what is in it, so folders that a phone lists within each other come to an end.
    fn drop_with_all_below(&mut self, handle: Handle) {
        let mut next = vec![handle];
        while let Some(handle) = next.pop() {
            self.take_out(handle);
            next.extend(self.folders.remove(&Some(handle)).unwrap_or_default().into_values());
        }
    }

    /// Takes `handle` alone out of the folder it was seen in.
    fn take_out(&mut self, handle: Handle) {
        let Some((parent, object)) = self.objects.remove(&handle) else { return };
        if let Some(folder) = self.folders.get_mut(&parent)
            && folder.get(&object.listed) == Some(&handle)
        {
            folder.remove(&object.listed);
        }
    }
}

#[cfg(test)]
mod tests {
    use commander_core::EntryKind;

    use super::{Given, Object, Tree};
    use crate::datasets::Handle;
    use crate::session::questions::ObjectSize;

    fn handle(raw: u32) -> Handle {
        Handle::new(raw).unwrap()
    }

    fn object(raw: u32, name: &str, kind: EntryKind) -> Object {
        Object {
            handle: handle(raw),
            raw: name.to_owned(),
            listed: name.to_owned(),
            kind,
            size: ObjectSize::Known(0),
            modified: None,
        }
    }

    fn folder(raw: u32, name: &str) -> Object {
        object(raw, name, EntryKind::Folder)
    }

    fn file(raw: u32, name: &str) -> Object {
        object(raw, name, EntryKind::File)
    }

    fn fill(tree: &mut Tree, parent: Option<u32>, children: Vec<Object>) {
        let at = tree.mark();
        tree.fill(parent.map(handle), at, children);
    }

    /// `DCIM` (1) with `Camera` (2) with `a.jpg` (3); `b.txt` (4).
    fn filled() -> Tree {
        let mut tree = Tree::default();
        fill(&mut tree, None, vec![folder(1, "DCIM"), file(4, "b.txt")]);
        fill(&mut tree, Some(1), vec![folder(2, "Camera")]);
        fill(&mut tree, Some(2), vec![file(3, "a.jpg")]);
        tree
    }

    fn found(tree: &Tree, parent: Option<u32>, name: &str) -> Option<u32> {
        tree.child(parent.map(handle), name).map(|object| object.handle.get())
    }

    fn known(tree: &Tree, parent: Option<u32>) -> Vec<u32> {
        tree.known(parent.map(handle)).into_keys().map(Handle::get).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn an_unknown_path_has_no_node() {
            let tree = filled();

            assert_eq!(found(&tree, None, "dcim"), None);
            assert_eq!(found(&tree, None, "a.jpg"), None);
            assert_eq!(found(&tree, Some(9), "a.jpg"), None);
            assert_eq!(known(&tree, Some(9)), [0; 0]);
        }

        #[test]
        fn a_changed_object_is_forgotten_with_all_below_it() {
            let mut tree = filled();

            tree.forget(handle(1));

            assert_eq!(known(&tree, None), [4]);
            assert_eq!((known(&tree, Some(1)), known(&tree, Some(2))), (vec![], vec![]));
        }

        #[test]
        fn an_object_an_event_named_while_listing_is_not_kept() {
            let mut tree = filled();
            let at = tree.mark();

            tree.forget(handle(6));
            tree.fill(None, at, vec![folder(1, "DCIM"), file(5, "c.txt"), file(6, "d.txt")]);

            assert_eq!(known(&tree, None), [1, 5]);
            fill(&mut tree, None, vec![folder(1, "DCIM"), file(6, "e.txt")]);
            assert_eq!(known(&tree, None), [1, 6], "the next listing keeps it");
        }

        #[test]
        fn a_listing_older_than_an_event_does_not_give_an_old_name_back() {
            let mut tree = filled();
            let at = tree.mark();

            tree.forget(handle(4));
            tree.give(handle(4), None, "new.txt", "new.txt");
            tree.forget(handle(9));
            tree.fill(None, at, vec![file(4, "b.txt"), file(9, "c.txt")]);

            assert_eq!(tree.given(handle(4)).map(|given| given.raw.as_str()), Some("new.txt"));
            assert_eq!(tree.given(handle(9)).map(|given| given.raw.as_str()), Some("c.txt"), "the only one there is");
        }

        #[test]
        fn a_folder_an_event_named_while_listing_keeps_nothing() {
            let mut tree = filled();
            let at = tree.mark();

            tree.forget(handle(2));
            tree.fill(Some(handle(2)), at, vec![file(3, "a.jpg")]);

            assert_eq!(known(&tree, Some(2)), [0; 0]);
        }

        #[test]
        fn a_given_name_outlives_a_forgotten_object() {
            let mut tree = Tree::default();
            let second = Object { listed: "a (2).jpg".to_owned(), ..file(5, "a.jpg") };
            fill(&mut tree, None, vec![file(4, "a.jpg"), second]);

            tree.forget(handle(5));
            fill(&mut tree, None, Vec::new());

            let given =
                |raw: &str, listed: &str| Given { parent: None, raw: raw.to_owned(), listed: listed.to_owned() };
            assert_eq!(tree.given(handle(5)), Some(&given("a.jpg", "a (2).jpg")));
            assert_eq!(tree.given(handle(9)), None);
            fill(&mut tree, None, vec![file(5, "b.jpg")]);
            assert_eq!(
                tree.given(handle(5)),
                Some(&given("b.jpg", "b.jpg")),
                "until it is listed with another raw name"
            );
        }

        #[test]
        fn an_object_put_anew_is_under_its_old_name_no_more() {
            let mut tree = filled();

            tree.put(Some(handle(1)), folder(2, "Film"));
            tree.put(None, file(3, "a.jpg"));

            assert_eq!((found(&tree, Some(1), "Camera"), found(&tree, Some(1), "Film")), (None, Some(2)));
            assert_eq!((known(&tree, Some(2)), found(&tree, None, "a.jpg")), (vec![], Some(3)));
            assert_eq!(tree.given(handle(3)).map(|given| given.parent), Some(None), "in its new folder");
        }

        #[test]
        fn a_listing_older_than_an_act_of_ours_puts_nothing_back() {
            let mut tree = filled();
            let at = tree.mark();

            for (act, raw) in [("renamed", 1), ("deleted", 4), ("moved in", 3)] {
                tree.acted_on(handle(raw));
                match act {
                    "renamed" => tree.put(None, folder(1, "Photos")),
                    "deleted" => tree.forget(handle(4)),
                    _ => tree.put(None, file(3, "a.jpg")),
                }
            }
            tree.fill(None, at, vec![folder(1, "DCIM"), file(4, "b.txt"), file(5, "c.txt")]);
            tree.fill(Some(handle(2)), at, vec![file(3, "old.jpg")]);

            assert_eq!(known(&tree, None), [1, 3, 5]);
            assert_eq!((found(&tree, None, "DCIM"), found(&tree, None, "Photos")), (None, Some(1)));
            assert_eq!((known(&tree, Some(1)), known(&tree, Some(2))), (vec![2], vec![]), "what is below stays");
            assert!(tree.is_at(handle(1), &["Photos"]) && tree.is_at(handle(3), &["a.jpg"]));
            fill(&mut tree, None, vec![folder(1, "DCIM")]);
            assert_eq!(known(&tree, None), [1], "a later listing is believed");
            assert!(tree.is_at(handle(1), &["DCIM"]));
        }

        #[test]
        fn only_what_was_named_after_the_mark_is_named_since() {
            let mut tree = filled();
            tree.forget(handle(1));
            let at = tree.mark();

            tree.forget(handle(4));
            tree.forget(handle(9));

            assert_eq!(tree.named_since(at), [handle(4), handle(9)]);
            assert!(tree.is_named_since(handle(4), at) && !tree.is_named_since(handle(1), at));
        }

        #[test]
        fn folders_within_each_other_come_to_an_end() {
            let mut tree = Tree::default();
            fill(&mut tree, Some(1), vec![folder(2, "x")]);
            fill(&mut tree, Some(2), vec![folder(1, "x")]);

            tree.forget(handle(1));

            assert_eq!((known(&tree, Some(1)), known(&tree, Some(2))), (vec![], vec![]));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_filled_folder_finds_its_children() {
            let tree = filled();

            assert_eq!(found(&tree, None, "DCIM"), Some(1));
            assert_eq!(found(&tree, Some(1), "Camera"), Some(2));
            assert_eq!(found(&tree, Some(2), "a.jpg"), Some(3));
            assert_eq!(known(&tree, None), [1, 4]);
        }

        #[test]
        fn a_refill_drops_what_is_no_longer_there() {
            let mut tree = filled();

            fill(&mut tree, None, vec![file(4, "b.txt"), file(5, "c.txt")]);

            assert_eq!(known(&tree, None), [4, 5]);
            assert_eq!((known(&tree, Some(1)), known(&tree, Some(2))), (vec![], vec![]));
        }

        #[test]
        fn an_object_in_another_folder_now_leaves_the_one_it_was_in() {
            let mut tree = filled();

            fill(&mut tree, None, vec![folder(1, "DCIM"), folder(2, "Camera"), file(4, "b.txt")]);

            assert_eq!((known(&tree, Some(1)), known(&tree, Some(2))), (vec![], vec![3]));
        }

        #[test]
        fn two_names_that_changed_places_are_both_found() {
            let mut tree = filled();

            fill(&mut tree, None, vec![folder(1, "b.txt"), file(4, "DCIM")]);

            assert_eq!((found(&tree, None, "b.txt"), found(&tree, None, "DCIM")), (Some(1), Some(4)));
            assert_eq!(known(&tree, Some(2)), [3], "what is below one that stays is kept");
        }
    }
}
