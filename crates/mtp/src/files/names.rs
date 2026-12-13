//! The names of a folder of a phone as a run knows them: what says that a name is free, and which entry a name means.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::sync::Arc;

use commander_core::{EntryKind, ZoneError};

use super::{Halt, Held, PhoneFiles, ZoneItem, locked};
use crate::datasets::Handle;
use crate::error::MtpError;
use crate::folders::objects::{Facts, Said, children, listed_names, property_of_all};
use crate::host::HostRules;
use crate::names::{folded, is_plain, shown_name};
use crate::properties::{Property, Value};
use crate::session::Turn;
use crate::tree::{Mark, Object, Tree};

/// One entry of a folder.
#[derive(Clone)]
pub(super) struct Named {
    /// As the phone says it.
    pub(super) raw: String,
    /// As the panel lists it.
    pub(super) listed: String,
    /// `raw` as the phone compares it; `None` for one that is no name and so is one with no other.
    folded: Option<String>,
}

/// Every name of one folder, read from the phone in this run.
#[derive(Clone)]
pub(super) struct Names {
    /// Every number the phone lists there, each once, in order; also of an entry that it says nothing of.
    said: Vec<u32>,
    /// The events up to here are in it.
    at: Mark,
    entries: BTreeMap<Handle, Named>,
    /// The handles, lowest first, by what their raw and their listed name are folded to.
    by_folded: BTreeMap<String, Vec<Handle>>,
}

/// The names, and the objects that were asked by their info while this very question read them.
pub(super) struct Read {
    pub(super) names: Arc<Names>,
    pub(super) asked: BTreeMap<Handle, Object>,
    /// Every event up to here was looked at: the names are good as of then.
    pub(super) until: Mark,
    /// Read of a phone that nobody heard then, so whatever was known before.
    unheard: bool,
    /// An event named a number meanwhile that the folder listed, or that the phone says nothing of: gone, or listed by now
    /// and without a name. Only another list would tell.
    pub(super) has_lost: bool,
}

impl Names {
    fn new(said: Vec<u32>, at: Mark, listed: Vec<(Handle, String, String)>, host: &HostRules) -> Self {
        let mut names = Self { said, at, entries: BTreeMap::new(), by_folded: BTreeMap::new() };
        for (handle, raw, listed) in listed {
            names.enter(handle, raw, listed, host);
        }
        names
    }

    /// Enters `handle`, which has no entry.
    fn enter(&mut self, handle: Handle, raw: String, listed: String, host: &HostRules) {
        let own = is_plain(&raw).then(|| folded(&raw, host));
        let shown = if raw == listed { own.clone() } else { Some(folded(&listed, host)) };
        for name in own.iter().chain(shown.iter().filter(|shown| own.as_ref() != Some(shown))) {
            let handles = self.by_folded.entry(name.clone()).or_default();
            let place = handles.partition_point(|other| *other < handle);
            handles.insert(place, handle);
        }
        self.entries.insert(handle, Named { raw, listed, folded: own });
    }

    /// `handle` is `now` here after an act of ours, or is here no more. The events up to `at` are in it.
    fn follow(&mut self, handle: Handle, now: Option<&Object>, at: Mark, host: &HostRules) {
        self.at = at;
        if let Some(Named { listed, folded: own, .. }) = self.entries.remove(&handle) {
            for name in own.into_iter().chain([folded(&listed, host)]) {
                if let Some(handles) = self.by_folded.get_mut(&name) {
                    handles.retain(|other| *other != handle);
                }
            }
        }
        match (self.said.binary_search(&handle.get()), now) {
            (Ok(place), None) => drop(self.said.remove(place)),
            (Err(place), Some(_)) => self.said.insert(place, handle.get()),
            _ => {}
        }
        if let Some(Object { raw, listed, .. }) = now {
            self.enter(handle, raw.clone(), listed.clone(), host);
        }
    }

    /// Whether the folder `parent` lists something else whose name nobody knows: the phone says nothing of it, names
    /// another folder, or gives it no name. It may be another case of any name.
    pub(super) fn has_nameless(&self, parent: Option<Handle>) -> bool {
        let is_named = |raw: &u32| {
            let entry = Handle::new(*raw).and_then(|handle| self.entries.get(&handle));
            entry.is_some_and(|entry| !entry.raw.is_empty())
        };
        self.said.iter().any(|raw| Some(*raw) != parent.map(Handle::get) && !is_named(raw))
    }

    pub(super) fn said(&self) -> &[u32] {
        &self.said
    }

    pub(super) fn handles(&self) -> impl Iterator<Item = Handle> {
        self.entries.keys().copied()
    }

    pub(super) fn entry(&self, handle: Handle) -> Option<&Named> {
        self.entries.get(&handle)
    }

    /// Every entry that stands in the way of `name` by the phone's rule, under its raw or its listed name; the lowest
    /// handle first.
    pub(super) fn same_as(&self, name: &str, host: &HostRules) -> &[Handle] {
        self.by_folded.get(&folded(name, host)).map_or(&[], Vec::as_slice)
    }

    /// The entries `name` may mean, the likeliest first: the one listed exactly so, then those that are one with it.
    /// The next one counts only when the one before is gone.
    pub(super) fn meant_by(&self, name: &str, host: &HostRules) -> Vec<Handle> {
        let mut same = self.same_as(name, host).to_vec();
        // Stable: the lowest handle stays first among the others.
        same.sort_by_key(|handle| self.entries.get(handle).is_none_or(|entry| entry.listed != name));
        same
    }

    /// The listed names of the others that are one name with `handle`'s written otherwise, and of those with exactly
    /// its own.
    pub(super) fn others_of(&self, handle: Handle) -> (Vec<OsString>, Vec<OsString>) {
        let (mut one_file_with, mut twins) = (Vec::new(), Vec::new());
        let Some(mine) = self.entries.get(&handle) else { return (one_file_with, twins) };
        let others: Box<dyn Iterator<Item = &Named>> = match &mine.folded {
            Some(folded) => {
                let same = self.by_folded.get(folded).into_iter().flatten().filter(|other| **other != handle);
                Box::new(same.filter_map(|other| self.entries.get(other)))
            }
            // An empty name says nothing of who has it.
            None if mine.raw.is_empty() => return (one_file_with, twins),
            None => Box::new(self.entries.iter().filter(|(other, _)| **other != handle).map(|(_, named)| named)),
        };
        for other in others {
            if other.raw == mine.raw {
                twins.push(OsString::from(&other.listed));
            } else if mine.folded.is_some() && other.folded == mine.folded {
                one_file_with.push(OsString::from(&other.listed));
            }
        }
        (one_file_with, twins)
    }

    /// Whether the folder, whose handles are `said` now, still has these names for all we are told.
    fn are_good(&self, said: &[u32], parent: Option<Handle>, tree: &Tree) -> bool {
        let is_ours = |named: &Handle| Some(*named) == parent || self.said.binary_search(&named.get()).is_ok();
        self.said == said && !tree.named_since(self.at).iter().any(is_ours)
    }
}

/// A folder, `None` for the storage's root.
type Place = Option<Handle>;

impl Held {
    /// What an act of ours made of `handle`, as the phone said it after `at`, for the tree and for the names of the
    /// folder it was in and the one it is in now: they need not be read again. Names that an event may have changed
    /// meanwhile are forgotten.
    pub(super) fn follow(
        &self,
        handle: Handle,
        before: Place,
        now: Option<(Place, &Object)>,
        at: Mark,
        host: &HostRules,
    ) {
        let after = now.map(|(folder, _)| folder);
        let folders = [Some(before), after.filter(|folder| *folder != before)].into_iter().flatten();
        let known: Vec<(Place, Arc<Names>)> =
            folders.filter_map(|folder| Some((folder, locked(&self.names).remove(&folder)?))).collect();
        let (good, at) = self.tree(|tree| {
            let is_another = tree.is_named_since(handle, at);
            let is_good = |(folder, names): &(Place, Arc<Names>)| {
                let is_there =
                    |named: &Handle| Some(*named) == *folder || names.said.binary_search(&named.get()).is_ok();
                !tree.named_since(names.at).iter().any(|named| *named != handle && is_there(named))
            };
            let good: Vec<_> = known.into_iter().filter(|known| !is_another && is_good(known)).collect();
            tree.acted_on(handle);
            match now {
                Some((folder, object)) if is_another => tree.give(handle, folder, &object.raw, &object.listed),
                Some((folder, object)) => tree.put(folder, object.clone()),
                None => tree.forget(handle),
            }
            (good, tree.mark())
        });
        for (folder, mut names) in good {
            let here = now.filter(|(after, _)| *after == folder).map(|(_, object)| object);
            Arc::make_mut(&mut names).follow(handle, here, at, host);
            locked(&self.names).insert(folder, names);
        }
        if now.is_none() {
            locked(&self.names).remove(&Some(handle));
        }
    }

    /// Nobody knows what an act of ours did to `handle`: nothing is believed of it nor of the names of `folders`.
    pub(super) fn doubt(&self, handle: Handle, folders: [Place; 2]) {
        for folder in folders {
            locked(&self.names).remove(&folder);
        }
        self.tree(|tree| {
            tree.acted_on(handle);
            tree.forget(handle);
        });
    }
}

/// A reading of `parent` under way.
struct Reading<'a> {
    held: &'a Held,
    parent: Place,
    /// As in `Names`.
    said: Vec<u32>,
    /// Each entry's raw name, and its facts when it was asked by its info.
    entries: BTreeMap<Handle, (String, Option<Facts>)>,
    /// As in `Read`.
    has_lost: bool,
}

impl Reading<'_> {
    /// The names by one list of them, when the phone gives it. At the root it would answer for every storage.
    fn read_the_list(&mut self, turn: &mut Turn<'_>, handles: &[Handle]) -> Result<(), MtpError> {
        let can = !handles.is_empty() && self.held.session().abilities().property_list;
        let Some(folder) = self.parent.filter(|_| can) else { return Ok(()) };
        // Of one said twice the first stays.
        for entry in property_of_all(turn, folder, Property::Name)?.into_iter().flatten().rev() {
            if let Value::Text(raw) = entry.value
                && handles.binary_search(&entry.handle).is_ok()
            {
                self.entries.insert(entry.handle, (raw, None));
            }
        }
        Ok(())
    }

    /// Asks `handle` by its info. One that is not in the folder is left out. `false` when the phone says nothing of it.
    fn ask(&mut self, turn: &mut Turn<'_>, handle: Handle) -> Result<bool, MtpError> {
        let said = Said::if_known(turn, handle)?;
        let is_known = said.is_some();
        match said.filter(|said| said.is_in(self.held.storage.id, self.parent)) {
            Some(said) => self.entries.insert(handle, (said.facts.raw.clone(), Some(said.facts))),
            None => self.entries.remove(&handle),
        };
        Ok(is_known)
    }

    /// What the tree calls otherwise was changed, its event not heard.
    fn ask_the_renamed(&mut self, turn: &mut Turn<'_>, known: &BTreeMap<Handle, Object>) -> Result<(), MtpError> {
        for (handle, object) in known {
            if self.entries.get(handle).is_some_and(|(raw, facts)| facts.is_none() && *raw != object.raw) {
                self.ask(turn, *handle)?;
            }
        }
        Ok(())
    }

    /// Asks once more each of `changed`, which an event named; it may also be new in the folder.
    fn ask_the_named(&mut self, turn: &mut Turn<'_>, changed: Vec<Handle>) -> Result<(), MtpError> {
        for handle in changed {
            let is_known = self.ask(turn, handle)?;
            match (self.said.binary_search(&handle.get()), self.entries.contains_key(&handle)) {
                (Ok(place), false) => {
                    self.said.remove(place);
                    self.has_lost = true;
                }
                (Err(place), true) => self.said.insert(place, handle.get()),
                // It may have come after the list, and be listed without a name. One that is in another folder is not.
                (Err(_), false) => self.has_lost |= !is_known,
                (Ok(_), true) => {}
            }
        }
        Ok(())
    }

    /// Where a number is put in a name depends on its kind, which a list of the names does not say.
    fn ask_the_kind_of_equal_names(
        &mut self,
        turn: &mut Turn<'_>,
        known: &BTreeMap<Handle, Object>,
    ) -> Result<(), MtpError> {
        let mut shown: BTreeMap<String, usize> = BTreeMap::new();
        let mut newcomers = Vec::new();
        self.held.tree(|tree| {
            for (handle, (raw, facts)) in &self.entries {
                let given = tree.given(*handle).filter(|given| given.raw == *raw);
                let listed = given.map_or_else(|| shown_name(raw, *handle), |given| given.listed.clone());
                if given.is_none() && facts.is_none() && !known.contains_key(handle) {
                    newcomers.push((*handle, listed.clone()));
                }
                *shown.entry(listed).or_default() += 1;
            }
        });
        for (handle, listed) in newcomers {
            if shown.get(&listed).is_some_and(|count| *count > 1) {
                self.ask(turn, handle)?;
            }
        }
        Ok(())
    }

    /// Gives every entry its listed name and has the tree remember it, in one hold of its lock: a listing of the other
    /// panel may name the same folder at once.
    fn named(self, at: Mark, known: &BTreeMap<Handle, Object>, host: &HostRules) -> Read {
        let mut asked = BTreeMap::new();
        let mut raws: Vec<(Handle, String, EntryKind)> = Vec::with_capacity(self.entries.len());
        for (handle, (raw, facts)) in self.entries {
            let object = facts.map(|facts| facts.object(handle, host));
            let kind = object.as_ref().or_else(|| known.get(&handle)).map_or(EntryKind::File, |object| object.kind);
            raws.push((handle, raw, kind));
            asked.extend(object.map(|object| (handle, object)));
        }
        let objects: Vec<(Handle, &str, EntryKind)> =
            raws.iter().map(|(handle, raw, kind)| (*handle, raw.as_str(), *kind)).collect();
        let listed = self.held.tree(|tree| {
            let listed = listed_names(&objects, tree);
            for ((handle, raw, _), listed) in objects.iter().zip(&listed) {
                tree.give(*handle, self.parent, raw, listed);
                if let Some(object) = asked.get_mut(handle) {
                    object.listed.clone_from(listed);
                    if !tree.is_named_since(*handle, at) {
                        tree.put(self.parent, object.clone());
                    }
                }
            }
            listed
        });
        let entries = raws.into_iter().zip(listed).map(|((handle, raw, _), listed)| (handle, raw, listed)).collect();
        let names = Arc::new(Names::new(self.said, at, entries, host));
        Read { names, asked, until: at, unheard: false, has_lost: self.has_lost }
    }
}

/// How often one answer is put right for events that came while it was asked for. Each time takes only what came in the
/// time before. Events from anywhere on the phone count, as what is named may be new in the folder; beside a stream of
/// them without an end nothing is acted on.
pub(super) const ROUNDS: usize = 8;

impl PhoneFiles {
    /// The names of the folder `parent`, as the phone has them now; the one function behind every check of a name. It
    /// works in the caller's turn, so that an act can follow with nothing between.
    ///
    /// The handles are asked each time. The names are read anew, every one of them, unless this run read them in this
    /// session, the handles are the same, and no event named the folder or anything in it. Of a phone that does not
    /// tell its changes nothing is believed: there they are read anew each time, as a file may have another name under
    /// the same handle, and a phone replaces another case of a name in silence.
    ///
    /// Every event up to `Read::until` is in the answer; `Changed` when they do not come to an end.
    pub(super) fn names(&self, turn: &mut Turn<'_>, held: &Held, parent: Place) -> Result<Read, Halt> {
        self.names_or_known(turn, held, parent, false, &mut { ROUNDS })
    }

    /// `names` of the folder `parent`, for an act on the objects of `looked_at`, each found still itself after `at`. One
    /// that an event named since is asked again, so an event without a change costs a question and no act. A phone that
    /// nobody hears names none: there the first of them, the item, is asked again each time.
    ///
    /// The act follows this with nothing between: every event heard up to the last answer is in what was found.
    pub(super) fn names_for_an_act(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        parent: Place,
        looked_at: &[(Handle, &ZoneItem)],
        mut at: Mark,
    ) -> Result<Arc<Names>, Halt> {
        let mut rounds = ROUNDS;
        let mut read = self.names_or_known(turn, held, parent, false, &mut rounds)?;
        let mut is_item_last = false;
        loop {
            let mut trees = held.trees();
            let is_unheard = trees.is_unheard();
            let tree = trees.of(held.storage.id);
            let (now, named) = (tree.mark(), tree.named_since(at));
            drop(trees);
            if now != read.until || (is_unheard && !read.unheard) {
                // Heard after the names were good, whatever it was: it may be in the folder by now. Or nothing is heard
                // any more, and what was not may be there.
                rounds = rounds.checked_sub(1).ok_or(ZoneError::Changed)?;
                read = self.names_or_known(turn, held, parent, false, &mut rounds)?;
                is_item_last = false;
                continue;
            }
            let item_is_due = is_unheard && !is_item_last;
            let due = looked_at.iter().enumerate();
            let due: Vec<_> =
                due.filter(|(place, (handle, _))| named.contains(handle) || (item_is_due && *place == 0)).collect();
            if due.is_empty() {
                return Ok(read.names);
            }
            at = now;
            is_item_last = due.iter().any(|(place, _)| *place == 0);
            // The item last of all.
            for (_, (handle, item)) in due.into_iter().rev() {
                self.same_object(turn, held, *handle, item)?;
            }
        }
    }

    /// `names` of a folder that is only gone through, where nothing is written: also of a phone that does not tell its
    /// changes, what this run read of it is good while the handles are the same. Never for an act.
    pub(super) fn names_on_the_way(&self, turn: &mut Turn<'_>, held: &Held, parent: Place) -> Result<Read, Halt> {
        self.names_or_known(turn, held, parent, true, &mut { ROUNDS })
    }

    fn names_or_known(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        parent: Place,
        is_on_the_way: bool,
        rounds: &mut usize,
    ) -> Result<Read, Halt> {
        loop {
            // Before the question: what comes while it is answered may be missing in the answer.
            let (at, unheard) = {
                let mut trees = held.trees();
                (trees.of(held.storage.id).mark(), trees.is_unheard())
            };
            let mut said = turn.handles(held.storage.id, parent)?;
            said.sort_unstable();
            said.dedup();
            let before = locked(&held.names).remove(&parent);
            if let Some(names) = before {
                let mut trees = held.trees();
                let is_told = is_on_the_way || !trees.is_unheard();
                let tree = trees.of(held.storage.id);
                let are_good = is_told && names.are_good(&said, parent, tree);
                drop(trees);
                if are_good {
                    locked(&held.names).insert(parent, Arc::clone(&names));
                    // Up to the question alone: one that came while it was answered is in no list yet, so its event
                    // names nothing that is known here.
                    return Ok(Read { names, asked: BTreeMap::new(), until: at, unheard, has_lost: false });
                }
            }
            if let Some(read) = self.read_names(turn, held, parent, said, at, rounds)? {
                locked(&held.names).insert(parent, Arc::clone(&read.names));
                return Ok(Read { unheard, ..read });
            }
        }
    }

    /// A new reading of every name in `parent`, whose handles `said` were asked after `at`. `None` when an event named
    /// the folder itself meanwhile: it is to be read from its handles on.
    fn read_names(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        parent: Place,
        said: Vec<u32>,
        mut at: Mark,
        rounds: &mut usize,
    ) -> Result<Option<Read>, Halt> {
        let handles = children(&said, parent);
        let known = held.trees().known(held.storage.id, parent);
        let mut reading = Reading { held, parent, said, entries: BTreeMap::new(), has_lost: false };
        reading.read_the_list(turn, &handles)?;
        for handle in handles {
            if !reading.entries.contains_key(&handle) {
                reading.ask(turn, handle)?;
            }
        }
        reading.ask_the_renamed(turn, &known)?;
        loop {
            reading.ask_the_kind_of_equal_names(turn, &known)?;
            // The last question is answered: what came up to here is all there is to put right.
            let (changed, now) = held.tree(|tree| (tree.named_since(at), tree.mark()));
            if changed.is_empty() {
                return Ok(Some(reading.named(at, &known, self.source.host())));
            }
            *rounds = rounds.checked_sub(1).ok_or(ZoneError::Changed)?;
            if parent.is_some_and(|parent| changed.contains(&parent)) {
                return Ok(None);
            }
            reading.ask_the_named(turn, changed)?;
            at = now;
        }
    }

    /// `handle`, one of the names `read`, with its facts: as it was just asked, as the tree knows it while the phone
    /// tells its changes, else asked now. `None` when it is not there any more.
    pub(super) fn known_or_asked(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        parent: Place,
        read: &Read,
        handle: Handle,
    ) -> Result<Option<Object>, Halt> {
        if let Some(object) = read.asked.get(&handle) {
            return Ok(Some(object.clone()));
        }
        let mut trees = held.trees();
        let known = if trees.is_unheard() { None } else { trees.of(held.storage.id).object(parent, handle).cloned() };
        drop(trees);
        let is_so_named = |object: &Object| {
            read.names.entry(handle).is_some_and(|entry| (&entry.raw, &entry.listed) == (&object.raw, &object.listed))
        };
        match known.filter(is_so_named) {
            Some(object) => Ok(Some(object)),
            None => self.asked_anew(turn, held, parent, (handle, &read.names)),
        }
    }

    /// The first entry that `name` may mean and that is still there; `None` when there is none.
    pub(super) fn first_there(
        &self,
        turn: &mut Turn<'_>,
        held: &Held,
        parent: Place,
        read: &Read,
        name: &str,
    ) -> Result<Option<Object>, Halt> {
        for handle in read.names.meant_by(name, self.source.host()) {
            if let Some(object) = self.known_or_asked(turn, held, parent, read, handle)? {
                return Ok(Some(object));
            }
        }
        Ok(None)
    }
}
