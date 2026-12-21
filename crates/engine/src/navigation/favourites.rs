//! The favourites as tabs: the list loaded at the start, its view, the panel's mark, its edits saved one at a time,
//! the name dialog's answer, the opens of a favourite, and a favourite following its folder: the operations' reports,
//! the look at the folders of the disk zones, a phone's open that found nothing.

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

use commander_core::{
    CommandError, Destination, Event, FAVOURITES_BROKEN, FAVOURITES_REMOVED, Favourite, FavouriteEdit, FavouriteId,
    FavouriteItem, FavouriteKind, FavouriteName, FavouritePlace, FavouriteProblem, FavouriteTabView, Favourites,
    FavouritesView, KeptFolder, Location, Operation, OperationKind, OperationOutcome, OperationReport, PICKER_NAME,
    PanelId, PickTarget, QuestionId, Reply, SourceError, StoreError, Text, TextArg, ZoneId, ZoneKey, ZoneKind,
    core_text, favourite_question, name_field, one_line_name,
};

use crate::engine::{Inner, PANELS};
use crate::listing::Arrival;
use crate::navigation::kept::{kept_of, location_of, zone_of};
use crate::navigation::{both, pickers};
use crate::questions::{Asker, Pending};
use crate::state::State;

/// What the name dialog was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FavouriteAsk {
    /// A new favourite of this place.
    Add {
        /// The folder, or both panels' folders.
        place: FavouritePlace,
    },
    /// A new name of the favourite or the group.
    Rename {
        /// Which.
        favourite: FavouriteId,
    },
    /// A new group.
    Group,
}

/// The list the start reads: a newer file or one that could not be read leaves the list empty and read-only (it is
/// never written over); a broken one leaves it empty with its notice waiting for the first `hello`.
pub(crate) fn start(state: &mut State, loaded: Result<Favourites, StoreError>) {
    let navigation = &mut state.navigation;
    match loaded {
        Ok(list) => navigation.favourites = list,
        Err(StoreError::Broken) => navigation.favourites_notice = Some(core_text(FAVOURITES_BROKEN)),
        Err(StoreError::NewerVersion { .. } | StoreError::Io { .. }) => navigation.favourites_read_only = true,
    }
}

/// The tabs as the UI draws them: the top level in order; `available` by `location_of` (both halves for a
/// both-panels one); a group is available.
pub(crate) fn view_of(state: &State) -> FavouritesView {
    let tabs = state.navigation.favourites.items().iter().map(|item| match item {
        FavouriteItem::Folder(favourite) => {
            let kind = match favourite.place {
                FavouritePlace::One(_) => FavouriteKind::Folder,
                FavouritePlace::Both { .. } => FavouriteKind::Both,
            };
            let available = is_available(state, &favourite.place);
            FavouriteTabView { id: favourite.id, name: favourite.name.clone(), kind, available }
        }
        FavouriteItem::Group { id, name, .. } => {
            FavouriteTabView { id: *id, name: name.clone(), kind: FavouriteKind::Group, available: true }
        }
    });
    FavouritesView { tabs: tabs.collect(), read_only: state.navigation.favourites_read_only }
}

/// Whether every folder of `place` is on a zone listed and mounted.
pub(crate) fn is_available(state: &State, place: &FavouritePlace) -> bool {
    place.halves().all(|half| location_of(&state.zones, half).is_some())
}

/// The top-level folder favourite at `panel`'s folder (`is_at`).
pub(crate) fn shown_by(state: &State, panel: PanelId) -> Option<FavouriteId> {
    let here = kept_of(&state.zones, state.panels.get(panel).location())?;
    state.navigation.favourites.items().iter().find_map(|item| match item {
        FavouriteItem::Folder(Favourite { id, place: FavouritePlace::One(folder), .. }) if is_at(folder, &here) => {
            Some(*id)
        }
        _ => None,
    })
}

/// Whether a favourite's `folder` is the folder `here`: on the same volume (`same_volume`), the same `inner_path`.
pub(crate) fn is_at(folder: &KeptFolder, here: &KeptFolder) -> bool {
    folder.same_volume(here) && folder.inner_path() == here.inner_path()
}

/// Under the lock, before a refresh of the zones changed what `before` was taken from: `FavouritesChanged` and both
/// panels when the tabs differ now (a zone came, went, or its UUID came in).
pub(crate) fn zones_changed(state: &mut State, before: &FavouritesView) {
    let favourites = view_of(state);
    if favourites != *before {
        state.queue(Event::FavouritesChanged { favourites, removed: None });
        for panel in PANELS {
            state.queue_panel(panel);
        }
    }
}

/// The first `hello`'s notices, once each: the start's (`core.favourites.broken`), then the favourites removed before
/// it (`core.favourites.removed`).
pub(crate) fn notice(state: &mut State) {
    state.navigation.greeted = true;
    if let Some(broken) = state.navigation.favourites_notice.take() {
        let favourites = view_of(state);
        state.queue(Event::FavouritesChanged { favourites, removed: Some(broken) });
    }
    let waiting = std::mem::take(&mut state.navigation.favourites_removed);
    if !waiting.is_empty() {
        let favourites = view_of(state);
        state.queue(Event::FavouritesChanged { favourites, removed: Some(removed_notice(waiting)) });
    }
}

/// `core.favourites.removed` naming `names`, each a `core.picker.name`.
fn removed_notice(names: Vec<String>) -> Text {
    let labels = names.into_iter().map(|name| core_text(PICKER_NAME).with("name", TextArg::Text(name)));
    core_text(FAVOURITES_REMOVED).with("names", TextArg::List(labels.collect()))
}

/// One change at a time (`Inner.favourites_updates`, then the state's lock): `change` works on a copy of the list;
/// `Ok(None)` changes nothing; the copy is saved with the lock released; once saved, it becomes the list and
/// `FavouritesChanged` and both panels are queued. Read-only → `FavouritesReadOnly`; the save's `NewerVersion` makes the
/// list read-only and is `FavouritesReadOnly`; any other failure `FavouritesUnwritable { detail }`, the list as it was.
pub(crate) fn update(
    inner: &Inner,
    change: impl FnOnce(&Favourites) -> Result<Option<Favourites>, CommandError>,
) -> Result<(), CommandError> {
    save(inner, AtShutdown::Stops, |state| Ok(change(&state.navigation.favourites)?.map(|list| (list, Vec::new()))))
}

/// What a change of the list does once the engine is shut down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AtShutdown {
    /// Nothing is changed.
    Stops,
    /// It is saved, and no one is told: what an operation moved stays moved.
    Saves,
}

/// `update` whose `change` reads the state under its lock and gives the names of the favourites it removed: once saved,
/// `FavouritesChanged` says them (`core.favourites.removed`); before the first `hello` they wait for it.
fn save(
    inner: &Inner,
    at_shutdown: AtShutdown,
    change: impl FnOnce(&State) -> Result<Option<(Favourites, Vec<String>)>, CommandError>,
) -> Result<(), CommandError> {
    let _serial = inner.favourites_updates.lock().unwrap_or_else(PoisonError::into_inner);
    let (changed, names) = {
        let state = inner.state.lock()?;
        if state.shut_down && at_shutdown == AtShutdown::Stops {
            return Ok(());
        }
        if state.navigation.favourites_read_only {
            return Err(CommandError::FavouritesReadOnly);
        }
        match change(&state)? {
            Some(changed) => changed,
            None => return Ok(()),
        }
    };
    let saved = inner.ports.navigation.save_favourites(&changed);
    let mut state = inner.state.lock()?;
    let refused = match saved {
        Ok(()) => {
            state.navigation.favourites = changed;
            None
        }
        Err(StoreError::NewerVersion { .. }) => {
            state.navigation.favourites_read_only = true;
            Some(CommandError::FavouritesReadOnly)
        }
        Err(error) => return Err(CommandError::FavouritesUnwritable { detail: error.to_string() }),
    };
    if state.shut_down {
        return refused.map_or(Ok(()), Err);
    }
    let removed = match refused {
        None if names.is_empty() => None,
        None if state.navigation.greeted => Some(removed_notice(names)),
        None => {
            state.navigation.favourites_removed.extend(names);
            None
        }
        Some(_) => None,
    };
    let favourites = view_of(&state);
    state.queue(Event::FavouritesChanged { favourites, removed });
    for panel in PANELS {
        state.queue_panel(panel);
    }
    pickers::favourites_changed(&mut state);
    drop(state);
    inner.send_events();
    refused.map_or(Ok(()), Err)
}

/// `Engine::edit_favourites`: `Add`, `Rename` and `NewGroup` ask the name; the others change the list at once.
pub(crate) fn edit(inner: &Inner, edit: &FavouriteEdit) -> Result<(), CommandError> {
    match *edit {
        FavouriteEdit::Add { panel, both } => ask(inner, |state| {
            let (place, proposal) = added(state, panel, both)?;
            Ok((FavouriteAsk::Add { place }, favourite_question(FavouriteName::Add, &proposal)))
        }),
        FavouriteEdit::Rename { favourite } => ask(inner, |state| {
            let name = state.navigation.favourites.name_of(favourite);
            let name = name.ok_or(CommandError::UnknownFavourite { favourite })?;
            Ok((FavouriteAsk::Rename { favourite }, favourite_question(FavouriteName::Rename, name)))
        }),
        FavouriteEdit::NewGroup => {
            ask(inner, |_| Ok((FavouriteAsk::Group, favourite_question(FavouriteName::Group, ""))))
        }
        FavouriteEdit::SetLetter { favourite, letter } => {
            update(inner, |list| changed(list, Some(favourite), |copy| copy.set_letter(favourite, letter)))
        }
        FavouriteEdit::Move { favourite, group, index } => {
            update(inner, |list| changed(list, Some(favourite), |copy| copy.move_to(favourite, group, index)))
        }
        FavouriteEdit::Remove { favourite } => {
            update(inner, |list| changed(list, Some(favourite), |copy| copy.remove(favourite)))
        }
    }
}

/// The name dialog's Confirm, under the lock: the field `name` trimmed, its line breaks made spaces, cut to
/// `FAVOURITE_NAME_LIMIT` characters, so nothing is refused once the dialog closed. `None` for Cancel.
pub(crate) fn answered(ask: &FavouriteAsk, reply: &Reply) -> Option<(FavouriteAsk, String)> {
    let text = reply.values.text(name_field().as_str())?;
    Some((ask.clone(), one_line_name(text)))
}

/// The answered name applied, with the lock released: `update` with `add`, `rename` or `group`.
pub(crate) fn apply_name(inner: &Inner, ask: &FavouriteAsk, name: &str) -> Result<(), CommandError> {
    update(inner, |list| match ask {
        FavouriteAsk::Add { place } => changed(list, None, |copy| copy.add(name, place.clone(), None).map(drop)),
        FavouriteAsk::Rename { favourite } => changed(list, Some(*favourite), |copy| copy.rename(*favourite, name)),
        FavouriteAsk::Group => changed(list, None, |copy| copy.group(name).map(drop)),
    })
}

/// What an operation's end changes in the list: each folder moved from → to, each folder gone.
#[derive(Debug, Default)]
pub(crate) struct Followed {
    moved: Vec<(KeptFolder, KeptFolder)>,
    /// The folders a Keep both put beside another, under a name no report gives: what is at or below them stays.
    kept_beside: Vec<KeptFolder>,
    gone: Vec<KeptFolder>,
}

impl Followed {
    /// Whether it changes nothing.
    fn is_empty(&self) -> bool {
        self.moved.is_empty() && self.gone.is_empty()
    }

    /// The list with `moved` then `gone` applied, and the names of the favourites gone; `None` when nothing changed.
    fn applied(&self, list: &Favourites) -> Option<(Favourites, Vec<String>)> {
        let mut copy = list.clone();
        let mut changed = false;
        for (from, to) in &self.moved {
            changed |= copy.moved(from, to, &self.kept_beside);
        }
        let names: Vec<String> = self.gone.iter().flat_map(|gone| copy.gone(gone)).collect();
        (changed || !names.is_empty()).then_some((copy, names))
    }
}

/// Under the state's lock, at an operation's end, before its outcome is queued: what its report says moved or went
/// (kept folders by `kept_of`); empty for a refused run, a dry run, a read-only list, a copy and the others. A rename
/// done follows by its `land_on` (its source is not in `done`); any other move each item of `done` to where its
/// destination puts it (in the folder `written_to` when the user typed another); a move into a new folder each item of
/// `done` into the folder `land_on`; a delete each item of `done` as gone. A move carries no favourite at or below an
/// item of `kept_both` (a Keep both put it beside the one there, under a name no report gives: its destination's path
/// is the other item); the next look removes it once its folder is gone. The folders of `moved_inside`, moved whole
/// inside an item that did not finish, go where that item's destination puts them. A follow that is not empty is
/// counted as waiting (`follows_waiting`) until `follow` saved it.
pub(crate) fn followed(state: &mut State, operation: &Operation, outcome: &OperationOutcome) -> Followed {
    let report = match outcome {
        OperationOutcome::Done { report }
        | OperationOutcome::Cancelled { report }
        | OperationOutcome::Failed { report, .. } => report,
        OperationOutcome::Refused { .. } => return Followed::default(),
    };
    if report.dry_run || state.navigation.favourites_read_only {
        return Followed::default();
    }
    let zones = &state.zones;
    let kept = |zone: ZoneId, path: PathBuf| kept_of(zones, &Location { zone, path });
    let mut followed = Followed::default();
    match operation {
        Operation::Move { items, to, .. } if operation.kind() == OperationKind::Rename => {
            let is_done = matches!(outcome, OperationOutcome::Done { .. });
            if let ([item], Some(name), true) = (items.as_slice(), &report.land_on, is_done) {
                let folder = to.folder();
                let pair = kept(item.zone, item.path.clone()).zip(kept(folder.zone, folder.path.join(name)));
                followed.moved.extend(pair);
            }
        }
        Operation::Move { items, to, .. } => {
            let typed = report
                .written_to
                .as_ref()
                .map(|folder| zones.zone_at(folder).map(|zone| typed_to(to, Location { zone, path: folder.clone() })));
            let Some(to) = typed.unwrap_or_else(|| Some(to.clone())) else { return Followed::default() };
            let from = items.first().map(|item| item.zone);
            for (path, target) in moved_paths(report, items, |top| to.target_of(top)) {
                let source = from.and_then(|zone| kept(zone, path));
                followed.moved.extend(source.zip(kept(to.folder().zone, target)));
            }
            let beside = report.kept_both.iter().filter_map(|path| from.and_then(|zone| kept(zone, path.clone())));
            followed.kept_beside.extend(beside);
        }
        Operation::MoveToNewFolder { items, parent, .. } => {
            let Some(name) = &report.land_on else { return Followed::default() };
            let into = parent.path.join(name);
            for (path, target) in moved_paths(report, items, |top| Some(into.join(top.file_name()?))) {
                followed.moved.extend(kept(parent.zone, path).zip(kept(parent.zone, target)));
            }
        }
        Operation::Delete { items, .. } => {
            let from = items.first().map(|item| item.zone);
            followed.gone.extend(report.done.iter().filter_map(|path| from.and_then(|zone| kept(zone, path.clone()))));
        }
        Operation::Copy { .. }
        | Operation::MakeFolder { .. }
        | Operation::MakeFile { .. }
        | Operation::WriteText { .. } => {}
    }
    if !followed.is_empty() {
        state.navigation.follows_waiting += 1;
    }
    followed
}

/// What a move of `items` moved whole, each path with the one it has now: the items of `done`, where `target_of` puts
/// them, and the folders of `moved_inside`, at the same place inside their item's target.
fn moved_paths(
    report: &OperationReport,
    items: &[Location],
    target_of: impl Fn(&Path) -> Option<PathBuf>,
) -> Vec<(PathBuf, PathBuf)> {
    let own: HashSet<&Path> = items.iter().map(|item| item.path.as_path()).collect();
    let inside = |path: &PathBuf| {
        let item = path.ancestors().find(|at| own.contains(at))?;
        Some((path.clone(), target_of(item)?.join(path.strip_prefix(item).ok()?)))
    };
    let done = report.done.iter().filter_map(|path| Some((path.clone(), target_of(path)?)));
    done.chain(report.moved_inside.iter().filter_map(inside)).collect()
}

/// `to` with its folder the one the user typed, its name kept.
fn typed_to(to: &Destination, folder: Location) -> Destination {
    match to {
        Destination::Into(_) => Destination::Into(folder),
        Destination::As { name, .. } => Destination::As { folder, name: name.clone() },
    }
}

/// With the lock released, after the operation's end was sent: `followed` saved through `save`, `FavouritesChanged`
/// naming the gone ones; after a shutdown it is saved all the same, and no one is told. A failed save is silent: the
/// list stays as it was, and the next look removes what is gone.
pub(crate) fn follow(inner: &Inner, followed: &Followed) {
    if followed.is_empty() {
        return;
    }
    let _waiting = Waiting(inner);
    let _ = save(inner, AtShutdown::Saves, |state| Ok(followed.applied(&state.navigation.favourites)));
}

/// A follow counted in `follows_waiting`, until it is dropped: also when the store panics, or no look would remove
/// anything any more.
struct Waiting<'a>(&'a Inner);

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let mut state = self.0.state.lock_lenient();
        state.navigation.follows_waiting = state.navigation.follows_waiting.saturating_sub(1);
    }
}

/// The look's thread.
const LOOK_THREAD: &str = "commander-favourites";

/// A favourite's folder the look asks of: its half as kept, its zone's id, key and root, its path in this session.
#[derive(Debug)]
struct Looked {
    half: KeptFolder,
    id: ZoneId,
    zone: ZoneKey,
    root: PathBuf,
    path: PathBuf,
}

/// Starts `commander-favourites` for `zones` (all at the start): the favourites it may look at are taken under the
/// lock (`looked_at`), each asked `is_folder` with the lock released, one after the other, and those answered
/// `Err(NotFound)` removed by one `save`. Nothing after shutdown; no thread when nothing is to be looked at.
pub(crate) fn look(inner: &Arc<Inner>, zones: Option<&[ZoneId]>) {
    let looked = {
        let state = inner.state.lock_lenient();
        if state.shut_down {
            return;
        }
        looked_at(&state, zones)
    };
    if looked.is_empty() {
        return;
    }
    let worker = Arc::clone(inner);
    // A thread that cannot start looks at nothing: the next start looks again.
    let _ = inner.workers.spawn(LOOK_THREAD, move || {
        // A source that panics ends the look: nothing is removed.
        let _ = catch_unwind(AssertUnwindSafe(|| look_at(&worker, &looked)));
    });
}

/// Every half of every favourite (both levels) whose zone is one of `zones` (any, `None`), on the disk, ready and
/// surely its volume: the kept UUID is the zone's (found by it), or neither has one (ruling C17). A kept folder without
/// a UUID on a zone that has one, and one with a UUID on a zone whose UUID is not known yet, are not looked at. A
/// phone is never looked at.
fn looked_at(state: &State, zones: Option<&[ZoneId]>) -> Vec<Looked> {
    let table = &state.zones;
    let looked = |half: &KeptFolder| {
        let (zone, info, by_uuid) = zone_of(table, half)?;
        let is_asked = zones.is_none_or(|zones| zones.contains(&zone));
        let has_uuid = info.volume.as_ref().is_some_and(|volume| volume.uuid.is_some());
        let is_surely = by_uuid || (half.volume.is_none() && !has_uuid);
        if !(is_asked && is_surely && info.kind.is_on_disk() && table.is_ready(zone)) {
            return None;
        }
        let path = location_of(table, half)?.path;
        Some(Looked { half: half.clone(), id: zone, zone: info.key.clone(), root: info.root.clone(), path })
    };
    let favourites = state.navigation.favourites.items().iter().flat_map(|item| match item {
        FavouriteItem::Folder(favourite) => std::slice::from_ref(favourite),
        FavouriteItem::Group { items, .. } => items.as_slice(),
    });
    favourites.flat_map(|favourite| favourite.place.halves()).filter_map(looked).collect()
}

/// The look itself: `is_folder` of each folder, as a reader of its zone; only `Err(NotFound)` (nothing at all there) is
/// gone (ruling C18), and only while the zone's root, asked after it, is a folder still: when a volume goes, nothing is
/// at any of its paths, and its favourites stay. A mount point that is an ordinary folder is there without its volume
/// too, so at the save the zone is still to be ready under its id, which another mount (epoch) never gets. While an
/// operation runs or its follow waits, nothing is removed: the folder may be one it moved.
fn look_at(inner: &Inner, looked: &[Looked]) {
    let mut gone = Vec::new();
    for folder in looked {
        if inner.state.lock_lenient().shut_down {
            return;
        }
        let Some(source) = inner.ports.zones.source(&folder.zone) else { continue };
        let reading = inner.readers.enter(&folder.zone);
        let is_gone = matches!(source.is_folder(&folder.path), Err(SourceError::NotFound))
            && source.is_folder(&folder.root) == Ok(true);
        drop(reading);
        if is_gone {
            gone.push(folder);
        }
    }
    if gone.is_empty() {
        return;
    }
    // A failed save is silent: the next look removes them.
    let _ = save(inner, AtShutdown::Stops, |state| {
        let still_there = gone.iter().filter(|folder| state.zones.is_ready(folder.id));
        let gone = still_there.map(|folder| folder.half.clone()).collect();
        Ok(removed_unless_moving(state, &Followed { gone, ..Followed::default() }))
    });
}

/// `gone` applied, unless an operation runs or its follow waits: a folder found gone may be one it moved, and its
/// follow carries the favourite first.
fn removed_unless_moving(state: &State, gone: &Followed) -> Option<(Favourites, Vec<String>)> {
    let is_moving = state.operation.is_some() || state.navigation.follows_waiting > 0;
    if is_moving { None } else { gone.applied(&state.navigation.favourites) }
}

/// An open of `folder` on the zone `zone` found nothing: when the zone is a phone's, a favourite whose half is exactly
/// there is removed (its folders below too, by `gone`), with the same notice as the look's; not while an operation runs
/// or its follow waits, as the look.
pub(crate) fn open_failed(inner: &Inner, zone: &ZoneKey, folder: &Path) {
    let here = {
        let state = inner.state.lock_lenient();
        let Some((id, info)) = state.zones.find(zone) else { return };
        if info.kind != ZoneKind::Phone {
            return;
        }
        kept_of(&state.zones, &Location { zone: id, path: folder.to_path_buf() })
    };
    let Some(here) = here else { return };
    let followed = Followed { gone: vec![here], ..Followed::default() };
    // A failed save is silent: the next open that finds nothing removes it.
    let _ = save(inner, AtShutdown::Stops, |state| Ok(removed_unless_moving(state, &followed)));
}

/// `Engine::open_favourite`: `One` in `panel` (`ThisPanel`) or in `panel.other()` (`OtherPanel`); `Both` its halves
/// in their panels, whatever `target`; `Arrival::Picked`. A favourite not available is refused before anything moves.
pub(crate) fn open(
    inner: &Arc<Inner>,
    panel: PanelId,
    favourite: FavouriteId,
    target: PickTarget,
) -> Result<(), CommandError> {
    both::begin(inner, |state| opens(state, panel, favourite, target))
}

/// What opening `favourite` for `panel` lists, refused before anything moves: `open`'s and the favourites picker's.
pub(crate) fn opens(
    state: &State,
    panel: PanelId,
    favourite: FavouriteId,
    target: PickTarget,
) -> Result<Vec<both::Open>, CommandError> {
    let found = state.navigation.favourites.favourite(favourite).ok_or(CommandError::UnknownFavourite { favourite })?;
    let at = |kept: &KeptFolder| location_of(&state.zones, kept).ok_or_else(|| missing(state, kept));
    Ok(match &found.place {
        FavouritePlace::One(folder) => {
            let to = match target {
                PickTarget::ThisPanel => panel,
                PickTarget::OtherPanel => panel.other(),
            };
            vec![(to, at(folder)?, Arrival::Picked)]
        }
        FavouritePlace::Both { left, right } => {
            vec![(PanelId::Left, at(left)?, Arrival::Picked), (PanelId::Right, at(right)?, Arrival::Picked)]
        }
    })
}

/// Why a kept folder is not found: `NotMounted` when its zone is listed and not mounted, else `Gone`.
fn missing(state: &State, kept: &KeptFolder) -> CommandError {
    let zone = zone_of(&state.zones, kept);
    let not_mounted = zone.is_some_and(|(_, info, _)| info.root.as_os_str().is_empty());
    CommandError::Source(if not_mounted { SourceError::NotMounted } else { SourceError::Gone })
}

/// Asks the name dialog `plan` makes, as the engine's own question; read-only → `FavouritesReadOnly` first. After
/// shutdown asks nothing.
fn ask(
    inner: &Inner,
    plan: impl FnOnce(&State) -> Result<(FavouriteAsk, commander_core::Question), CommandError>,
) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    if state.navigation.favourites_read_only {
        return Err(CommandError::FavouritesReadOnly);
    }
    let (asked_for, question) = plan(&state)?;
    let id = QuestionId::new(state.question_ids.next()?);
    if let Some(asked) = state.questions.push(Pending::own(id, Asker::Favourite(asked_for), question)) {
        state.queue(asked);
    }
    drop(state);
    inner.send_events();
    Ok(())
}

/// What `+` adds for `panel` and the name it proposes: the folder it shows or is going to (`both`: the left and the
/// right panel's, as one); not kept (its zone gone): `Source(Gone)`. The name: the folder's, or its zone's at the
/// zone's root.
fn added(state: &State, panel: PanelId, both: bool) -> Result<(FavouritePlace, String), CommandError> {
    let kept = |panel: PanelId| {
        kept_of(&state.zones, state.panels.get(panel).heading_to()).ok_or(CommandError::Source(SourceError::Gone))
    };
    let place = if both {
        FavouritePlace::Both { left: kept(PanelId::Left)?, right: kept(PanelId::Right)? }
    } else {
        FavouritePlace::One(kept(panel)?)
    };
    let location = state.panels.get(panel).heading_to();
    let info = state.zones.info(location.zone).ok_or(CommandError::Source(SourceError::Gone))?;
    let proposal = match location.path.file_name() {
        Some(name) if location.path != info.root => name.to_string_lossy().into_owned(),
        _ => info.name.clone(),
    };
    Ok((place, proposal))
}

/// `change` on a copy of `list`; its refusal as the engine's (`favourite`: the item the edit names).
fn changed(
    list: &Favourites,
    favourite: Option<FavouriteId>,
    change: impl FnOnce(&mut Favourites) -> Result<(), FavouriteProblem>,
) -> Result<Option<Favourites>, CommandError> {
    let mut copy = list.clone();
    change(&mut copy).map_err(|problem| refusal(problem, favourite))?;
    Ok(Some(copy))
}

/// A list's refusal as the engine's: `Unknown` names `favourite` (none: no id was left); a name's problem cannot come
/// once the answer is made one line and cut, so it is the engine's own fault.
fn refusal(problem: FavouriteProblem, favourite: Option<FavouriteId>) -> CommandError {
    match (problem, favourite) {
        (FavouriteProblem::LetterTaken { letter }, _) => CommandError::FavouriteLetterTaken { letter },
        (FavouriteProblem::GroupInGroup, _) => CommandError::GroupInGroup,
        (FavouriteProblem::InvalidLetter, _) => CommandError::FavouriteLetterInvalid,
        (FavouriteProblem::Unknown, Some(favourite)) => CommandError::UnknownFavourite { favourite },
        (
            FavouriteProblem::Unknown
            | FavouriteProblem::EmptyName
            | FavouriteProblem::NameTooLong
            | FavouriteProblem::LineBreak,
            _,
        ) => CommandError::Internal,
    }
}

#[cfg(test)]
mod tests {
    use commander_core::{
        AnswerKey, CancelToken, Capabilities, FAVOURITE_NAME_LIMIT, FieldAnswer, FieldValue, FolderSource, ListingSink,
        VolumeInfo, VolumeKind, ZoneAct, ZoneInfo, ZoneKey,
    };
    use commander_testing::Node;

    use std::sync::Arc;
    use std::sync::mpsc::Receiver;

    use commander_testing::{FakeFolderSource, FakeZones, startup_disk};

    use super::*;
    use crate::Engine;
    use crate::engine::LIMITS;
    use crate::testing::{Setup, engine_on, engine_over_zones, next_event, root, zone_info};

    /// An engine whose list holds `Gone`, a favourite whose folder is not there, with `follows` follows waiting.
    fn waiting(follows: usize) -> Setup {
        let setup = engine_on(&[Node::Folder("home/docs")], Vec::new());
        let gone = KeptFolder { zone: ZoneKey::new(root().to_string_lossy()), volume: None, path: root().join("gone") };
        let mut state = setup.engine.inner().state.lock_lenient();
        state.navigation.favourites.add("Gone", FavouritePlace::One(gone), None).unwrap();
        state.navigation.follows_waiting = follows;
        drop(state);
        setup
    }

    /// An engine with a phone `phone:1`, listed from the start, whose favourite `Lost` is its folder `lost`, with
    /// `follows` follows waiting.
    fn on_a_phone(follows: usize) -> Engine {
        let source = || Arc::new(FakeFolderSource::new(&root(), &[Node::Folder("home/docs")]).unwrap());
        let zones = FakeZones::new()
            .with(startup_disk(&root(), "Disk"), source())
            .with(zone_info("phone:1", ZoneKind::Phone, root()), source());
        let (engine, _) = engine_over_zones(Arc::new(zones), LIMITS.shutdown);
        let mut state = engine.inner().state.lock_lenient();
        let lost = KeptFolder { zone: ZoneKey::new("phone:1"), volume: None, path: root().join("lost") };
        state.navigation.favourites.add("Lost", FavouritePlace::One(lost), None).unwrap();
        state.navigation.follows_waiting = follows;
        drop(state);
        engine
    }

    /// Looks at every favourite at once, on this thread; the names of the list after it.
    fn looked_now(setup: &Setup) -> Vec<String> {
        let inner = setup.engine.inner();
        let looked = looked_at(&inner.state.lock_lenient(), None);
        look_at(inner, &looked);
        names_of(&setup.engine)
    }

    /// The names of the top level's folders.
    fn names_of(engine: &Engine) -> Vec<String> {
        let state = engine.inner().state.lock_lenient();
        let names = state.navigation.favourites.items().iter().filter_map(|item| match item {
            FavouriteItem::Folder(favourite) => Some(favourite.name.clone()),
            FavouriteItem::Group { .. } => None,
        });
        names.collect()
    }

    /// The name dialog's reply to Confirm with `text` typed.
    fn confirmed(text: &str) -> Reply {
        let typed = vec![FieldAnswer { field: name_field(), value: FieldValue::Text(text.to_owned()) }];
        favourite_question(FavouriteName::Add, "").check(AnswerKey::Confirm, false, typed).unwrap()
    }

    /// A volume taken away once the look asks of it: nothing is at any path, its mount point too when `is_gone`.
    struct Unmounting {
        is_gone: bool,
    }

    impl FolderSource for Unmounting {
        fn capabilities(&self) -> Capabilities {
            Capabilities::none()
        }

        fn list(&self, _: &Path, _: &CancelToken, _: &mut dyn ListingSink) -> Result<(), SourceError> {
            Err(SourceError::NotFound)
        }

        fn is_folder(&self, path: &Path) -> Result<bool, SourceError> {
            if path == Path::new("/Volumes/STICK") && !self.is_gone { Ok(true) } else { Err(SourceError::NotFound) }
        }
    }

    /// The names of the list after a look at `Photos` on a stick read through `source`.
    fn looked_on_a_stick(source: Unmounting) -> Vec<String> {
        looked_meanwhile(source, |_, _, _| {})
    }

    /// `looked_on_a_stick`, `change` done once the look has its folders and before it asks of them.
    fn looked_meanwhile(source: Unmounting, change: impl FnOnce(&Engine, &FakeZones, &Receiver<Event>)) -> Vec<String> {
        let disk = Arc::new(FakeFolderSource::new(&root(), &[Node::Folder("home")]).unwrap());
        let zones = FakeZones::new()
            .with(startup_disk(&root(), "Disk"), disk)
            .with(zone_info("/Volumes/STICK", ZoneKind::Volume, "/Volumes/STICK".into()), Arc::new(source));
        let zones = Arc::new(zones);
        let (engine, events) = engine_over_zones(Arc::clone(&zones) as _, LIMITS.shutdown);
        let path = "/Volumes/STICK/Photos".into();
        let photos = KeptFolder { zone: ZoneKey::new("/Volumes/STICK"), volume: None, path };
        let mut state = engine.inner().state.lock_lenient();
        state.navigation.favourites.add("Photos", FavouritePlace::One(photos), None).unwrap();
        let looked = looked_at(&state, None);
        drop(state);
        change(&engine, &zones, &events);
        look_at(engine.inner(), &looked);
        names_of(&engine)
    }

    mod negative {
        use super::*;

        #[test]
        fn a_look_that_meets_an_unmount_removes_nothing() {
            assert_eq!(looked_on_a_stick(Unmounting { is_gone: true }), ["Photos"], "its volume went, not its folder");
            assert_eq!(looked_on_a_stick(Unmounting { is_gone: false }), Vec::<String>::new());
        }

        #[test]
        fn a_look_over_a_zone_that_went_or_is_leaving_removes_nothing() {
            // The mount point is an ordinary folder: it is there also without its volume.
            let key = || ZoneKey::new("/Volumes/STICK");
            let another = looked_meanwhile(Unmounting { is_gone: false }, |_, zones, events| {
                let volume = VolumeInfo {
                    kind: VolumeKind::Removable,
                    read_only: false,
                    device: "disk5".to_owned(),
                    acts: Vec::new(),
                    uuid: Some("6F9619FF-8B86-D011-B42D-00C04FC964FF".to_owned()),
                };
                let info = zone_info("/Volumes/STICK", ZoneKind::Volume, "/Volumes/STICK".into());
                let info = ZoneInfo { epoch: 1, volume: Some(volume), ..info };
                zones.add(info, Arc::new(Unmounting { is_gone: false }));
                next_event(events, |event| matches!(event, Event::ZonesChanged { .. }));
            });
            let leaving = looked_meanwhile(Unmounting { is_gone: false }, |engine, _, _| {
                let mut state = engine.inner().state.lock_lenient();
                let zone = state.zones.find(&key()).unwrap().0;
                state.zones.begin_act(&[zone], ZoneAct::Unmount);
            });

            assert_eq!(another, ["Photos"], "another mount has its place");
            assert_eq!(leaving, ["Photos"], "the app unmounts it");
        }

        #[test]
        fn a_look_while_a_follow_waits_removes_nothing() {
            let setup = waiting(1);

            assert_eq!(looked_now(&setup), ["Gone"], "the folder may be one the operation moved");
        }

        #[test]
        fn a_follow_whose_store_panics_does_not_wait_for_ever() {
            let setup = waiting(1);

            let panicked = catch_unwind(AssertUnwindSafe(|| {
                let _waiting = Waiting(setup.engine.inner());
                std::panic::resume_unwind(Box::new("the store fails"));
            }));

            assert!(panicked.is_err());
            assert_eq!(looked_now(&setup), Vec::<String>::new(), "a look removes again");
        }

        #[test]
        fn a_phones_open_while_a_follow_waits_removes_nothing() {
            let engine = on_a_phone(1);

            open_failed(engine.inner(), &ZoneKey::new("phone:1"), &root().join("lost"));

            assert_eq!(names_of(&engine), ["Lost"], "the folder may be one the operation moved");
        }

        #[test]
        fn a_cancel_names_nothing() {
            let cancelled = favourite_question(FavouriteName::Group, "").check(AnswerKey::Cancel, false, Vec::new());
            assert_eq!(answered(&FavouriteAsk::Group, &cancelled.unwrap()), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_look_with_no_follow_waiting_removes_the_gone() {
            let setup = waiting(0);

            assert_eq!(looked_now(&setup), Vec::<String>::new());
        }

        #[test]
        fn a_phones_open_with_no_follow_waiting_removes_its_favourite() {
            let engine = on_a_phone(0);

            open_failed(engine.inner(), &ZoneKey::new("phone:1"), &root().join("lost"));

            assert_eq!(names_of(&engine), Vec::<String>::new());
        }

        #[test]
        fn the_answer_is_one_line_trimmed_and_cut_to_the_limit() {
            let (_, name) = answered(&FavouriteAsk::Group, &confirmed("  a\nb\r\nc  ")).unwrap();
            assert_eq!(name, "a b  c");
            let long = format!(" {}", "é".repeat(FAVOURITE_NAME_LIMIT + 9));
            let (_, cut) = answered(&FavouriteAsk::Group, &confirmed(&long)).unwrap();
            assert_eq!(cut.chars().count(), FAVOURITE_NAME_LIMIT);
        }
    }
}
