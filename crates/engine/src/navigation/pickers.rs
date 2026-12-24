//! The pickers: one overlay of a panel that lists its history, the recent folders, the places or the favourites (the
//! top level or a group's), made under the lock without the disk; a pick lists its item (a group's is entered), and a
//! look on a worker marks the folders found gone.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{
    CancelToken, CommandError, Event, Favourite, FavouriteId, FavouriteItem, FavouritePlace, KeptFolder, Location,
    PICKER_FAVOURITES_GROUP, PICKER_ITEMS, PICKER_NAME, PanelId, PickTarget, PickerItemId, PickerItemKind,
    PickerItemView, PickerKind, PickerRequest, PickerView, Place, PlaceState, SourceError, Text, TextArg, ZONE_LETTERS,
    ZoneId, ZoneKey, ZoneState, core_text, field_folder, fold_name, picker_keeps, shipped_locales,
};

use crate::engine::{Inner, dictionary_of, zone_location};
use crate::listing::{Arrival, Prepared, try_prepare, zone_to_open};
use crate::navigation::favourites::{is_at, is_available, opens};
use crate::navigation::kept::{kept_of, location_of};
use crate::navigation::places::place_of;
use crate::state::State;

/// The name of the look's thread.
const THREAD_NAME: &str = "commander-picker";

/// The Mac's folders a places list shows after the zones, in this order.
const MACS_FOLDERS: [Place; 5] = [Place::Home, Place::Desktop, Place::Documents, Place::Downloads, Place::Applications];

/// The picker open now: its panel, list, the favourites' group shown, the typed text, every item before the filter, its
/// number (none is reused) and the token of its look.
#[derive(Debug)]
pub(crate) struct OpenPicker {
    panel: PanelId,
    list: PickerKind,
    group: Option<FavouriteId>,
    typed: String,
    items: Vec<Item>,
    number: u64,
    look: Option<CancelToken>,
}

impl OpenPicker {
    /// The panel it is open on.
    pub(crate) fn panel(&self) -> PanelId {
        self.panel
    }
}

/// One item and where it leads.
#[derive(Debug)]
struct Item {
    id: PickerItemId,
    kind: PickerItemKind,
    label: Text,
    name: String,
    detail: Option<String>,
    letter: Option<char>,
    state: PlaceState,
    to: Leads,
}

/// Where an item leads.
#[derive(Clone, Debug)]
enum Leads {
    Folder(Location),
    Zone(ZoneId),
    /// A folder of the Mac's, picked anew by `place_of`; `at`: where it was when the picker opened, to mark it shown.
    Place {
        place: Place,
        at: Option<Location>,
    },
    /// A favourite, opened by `favourites::opens`; `at`: its folder, to mark it shown (`None` for a both-panels one).
    Favourite {
        id: FavouriteId,
        at: Option<KeptFolder>,
    },
    /// A group of favourites: picked, it is entered.
    Group(FavouriteId),
}

impl Leads {
    /// The favourite or the group it is.
    fn favourite(&self) -> Option<FavouriteId> {
        match self {
            Self::Favourite { id, .. } | Self::Group(id) => Some(*id),
            Self::Folder(_) | Self::Zone(_) | Self::Place { .. } => None,
        }
    }
}

/// What the look of a history or recent list asks: the picker's number, its token, and each folder of a disk zone
/// with the item it is.
#[derive(Debug)]
pub(crate) struct Look {
    number: u64,
    token: CancelToken,
    folders: Vec<(PickerItemId, ZoneKey, PathBuf)>,
}

impl OpenPicker {
    /// The view: the items `picker_keeps` keeps, the first `PICKER_ITEMS`; `current` from the panel's location; the
    /// favourites editable while their file may be written.
    pub(crate) fn view(&self, state: &State) -> PickerView {
        let shown = state.panels.get(self.panel).location();
        let favourites = self.list == PickerKind::Favourites;
        let here = if favourites { kept_of(&state.zones, shown) } else { None };
        let group = self.group.and_then(|group| state.navigation.favourites.name_of(group)).map(str::to_owned);
        let title = group.as_ref().map_or_else(
            || self.list.title(),
            |name| core_text(PICKER_FAVOURITES_GROUP).with("group", TextArg::Text(name.clone())),
        );
        PickerView {
            kind: self.list,
            panel: self.panel,
            title,
            group,
            group_favourite: self.group,
            typed: self.typed.clone(),
            items: self.shown().map(|item| item.view(shown, here.as_ref())).collect(),
            editable: favourites && !state.navigation.favourites_read_only,
        }
    }

    /// Cancels its look.
    pub(crate) fn cancel(&self) {
        if let Some(look) = &self.look {
            look.cancel();
        }
    }

    /// The items the view shows, in order.
    fn shown(&self) -> impl Iterator<Item = &Item> {
        self.items
            .iter()
            .filter(|item| picker_keeps(&self.typed, &item.name, item.detail.as_deref()))
            .take(PICKER_ITEMS)
    }
}

impl Item {
    /// The item as the UI draws it; `here`: the panel's folder as a favourite keeps one.
    fn view(&self, shown: &Location, here: Option<&KeptFolder>) -> PickerItemView {
        let current = match &self.to {
            Leads::Folder(location) => location == shown,
            Leads::Zone(zone) => *zone == shown.zone,
            Leads::Place { at, .. } => at.as_ref() == Some(shown),
            Leads::Favourite { at, .. } => at.as_ref().zip(here).is_some_and(|(at, here)| is_at(at, here)),
            Leads::Group(_) => false,
        };
        PickerItemView {
            id: self.id,
            kind: self.kind,
            label: self.label.clone(),
            detail: self.detail.clone(),
            letter: self.letter,
            state: self.state,
            current,
            favourite: self.to.favourite(),
        }
    }
}

/// An item before its id.
struct Draft {
    kind: PickerItemKind,
    label: Text,
    name: String,
    detail: Option<String>,
    letter: Option<char>,
    state: PlaceState,
    to: Leads,
}

impl Draft {
    fn with_id(self, id: PickerItemId) -> Item {
        let Self { kind, label, name, detail, letter, state, to } = self;
        Item { id, kind, label, name, detail, letter, state, to }
    }
}

/// `Engine::picker` under the lock (`inner`: the home and the Applications folder `place_of` reads); returns the look
/// to start and the listings to spawn after it, in order.
pub(crate) fn request(
    inner: &Inner,
    state: &mut State,
    request: &PickerRequest,
) -> Result<(Option<Look>, Vec<Prepared>), CommandError> {
    match request {
        PickerRequest::Open { panel, list } => open(inner, state, *panel, *list).map(|look| (look, Vec::new())),
        PickerRequest::Typed { text, target } => typed(inner, state, text, *target).map(|prepared| (None, prepared)),
        PickerRequest::Enter { group: None } => {
            let open = state.navigation.picker.as_ref().ok_or(CommandError::NoPicker)?;
            if open.group.is_some() {
                enter(state, None)?;
            }
            Ok((None, Vec::new()))
        }
        PickerRequest::Enter { group: Some(item) } => {
            let open = state.navigation.picker.as_ref().ok_or(CommandError::NoPicker)?;
            let found = open.shown().find(|shown| shown.id == *item);
            let Some(Leads::Group(group)) = found.map(|found| &found.to) else {
                return Err(CommandError::UnknownPickerItem { item: *item });
            };
            enter(state, Some(*group))?;
            Ok((None, Vec::new()))
        }
        PickerRequest::Pick { item, target } => pick(inner, state, *item, *target).map(|prepared| (None, prepared)),
        PickerRequest::Close => {
            close(state);
            Ok((None, Vec::new()))
        }
    }
}

/// After the zones changed: an open places list is made anew (the typed text kept), a history or recent list's
/// `zone-absent` told again; `PickerChanged` when the view differs.
pub(crate) fn zones_changed(state: &mut State) {
    let Some(open) = state.navigation.picker.as_ref() else { return };
    let before = open.view(state);
    let items = match open.list {
        PickerKind::Places => zones_anew(state),
        PickerKind::History | PickerKind::Recent => absent_anew(state),
        PickerKind::Favourites => {
            favourites_changed(state);
            return;
        }
    };
    let Some(open) = state.navigation.picker.as_mut() else { return };
    open.items = items;
    let Some(after) = state.navigation.picker.as_ref().map(|open| open.view(state)) else { return };
    if after != before {
        state.queue(Event::PickerChanged { picker: Some(after) });
    }
}

/// After the favourites or the zones changed: an open favourites picker is made anew at the group it shows while that
/// group is still there (else at the top level, the typed text cleared); an item still listed keeps its id, a new one
/// gets the next. `PickerChanged` when the view differs. When the ids run out the picker is closed, as `open` and
/// `enter` refuse then: it never shows a list with an item left out.
pub(crate) fn favourites_changed(state: &mut State) {
    let Some(open) = state.navigation.picker.as_ref().filter(|open| open.list == PickerKind::Favourites) else {
        return;
    };
    let before = open.view(state);
    let group = open.group.filter(|group| state.navigation.favourites.is_group(*group));
    let left_the_group = group != open.group;
    let drafts = favourite_drafts(state, group);
    let Some(open) = state.navigation.picker.as_mut() else { return };
    let old = std::mem::take(&mut open.items);
    let mut items = Vec::with_capacity(drafts.len());
    for draft in drafts {
        let kept = old.iter().find(|item| item.to.favourite().is_some() && item.to.favourite() == draft.to.favourite());
        let id = match kept {
            Some(item) => Ok(item.id),
            None => state.navigation.picker_items.next().map(PickerItemId::new),
        };
        let Ok(id) = id else {
            close(state);
            return;
        };
        items.push(draft.with_id(id));
    }
    let Some(open) = state.navigation.picker.as_mut() else { return };
    open.items = items;
    open.group = group;
    if left_the_group {
        open.typed.clear();
    }
    let Some(after) = state.navigation.picker.as_ref().map(|open| open.view(state)) else { return };
    if after != before {
        state.queue(Event::PickerChanged { picker: Some(after) });
    }
}

/// Shows `group`'s folders (`None`: the top level) in the open favourites picker, each a new item, the typed text
/// cleared.
fn enter(state: &mut State, group: Option<FavouriteId>) -> Result<(), CommandError> {
    let drafts = favourite_drafts(state, group);
    let mut items = Vec::with_capacity(drafts.len());
    for draft in drafts {
        items.push(draft.with_id(PickerItemId::new(state.navigation.picker_items.next()?)));
    }
    let open = state.navigation.picker.as_mut().ok_or(CommandError::NoPicker)?;
    open.items = items;
    open.group = group;
    open.typed.clear();
    let view = state.navigation.picker.as_ref().map(|open| open.view(state));
    state.queue(Event::PickerChanged { picker: view });
    Ok(())
}

/// Starts the look on its worker; one that cannot start marks nothing.
pub(crate) fn spawn_look(inner: &Arc<Inner>, look: Look) {
    let worker = Arc::clone(inner);
    let _ = inner.workers.spawn(THREAD_NAME, move || {
        // A source that panics marks nothing.
        if let Ok(gone) = catch_unwind(AssertUnwindSafe(|| gone_of(&worker, &look))) {
            mark_missing(&worker, &look, &gone);
        }
    });
}

/// The items whose folder is not there at all (`is_folder` answered `NotFound`), with no lock held; the cancel is
/// looked at between items.
fn gone_of(inner: &Inner, look: &Look) -> Vec<PickerItemId> {
    let mut gone = Vec::new();
    for (item, key, path) in &look.folders {
        if look.token.is_cancelled() {
            break;
        }
        let Some(source) = inner.ports.zones.source(key) else { continue };
        let _reading = inner.readers.enter(key);
        if source.is_folder(path) == Err(SourceError::NotFound) {
            gone.push(*item);
        }
    }
    gone
}

/// Under the lock, once: the items found gone turn `Missing`, and one `PickerChanged` when any did, only while the open
/// picker is the look's.
fn mark_missing(inner: &Inner, look: &Look, gone: &[PickerItemId]) {
    let mut guard = inner.state.lock_lenient();
    let state = &mut *guard;
    if look.token.is_cancelled() {
        return;
    }
    let Some(open) = state.navigation.picker.as_mut().filter(|open| open.number == look.number) else { return };
    let mut changed = false;
    for item in open.items.iter_mut().filter(|item| gone.contains(&item.id) && item.state == PlaceState::Here) {
        item.state = PlaceState::Missing;
        changed = true;
    }
    if !changed {
        return;
    }
    let view = state.navigation.picker.as_ref().map(|open| open.view(state));
    state.queue(Event::PickerChanged { picker: view });
    drop(guard);
    inner.send_events();
}

/// Opens `list` for `panel`: a look or a picker open is cancelled; the new one gets its number and its items, and a
/// history or recent list its look.
fn open(inner: &Inner, state: &mut State, panel: PanelId, list: PickerKind) -> Result<Option<Look>, CommandError> {
    let drafts = match list {
        PickerKind::History => history_drafts(state, panel),
        PickerKind::Recent => state.navigation.recent.iter().map(|location| folder_draft(state, location)).collect(),
        PickerKind::Places => places_drafts(inner, state, panel),
        PickerKind::Favourites => favourite_drafts(state, None),
    };
    let number = u64::from(state.navigation.picker_items.next()?);
    let mut items = Vec::with_capacity(drafts.len());
    for draft in drafts {
        items.push(draft.with_id(PickerItemId::new(state.navigation.picker_items.next()?)));
    }
    close_quietly(state);
    let look = matches!(list, PickerKind::History | PickerKind::Recent)
        .then(|| look_of(state, number, &items))
        .filter(|look| !look.folders.is_empty());
    let token = look.as_ref().map(|look| look.token.clone());
    let open = OpenPicker { panel, list, group: None, typed: String::new(), items, number, look: token };
    state.queue(Event::PickerChanged { picker: Some(open.view(state)) });
    state.navigation.picker = Some(open);
    Ok(look)
}

/// The whole text typed: a letter typed first picks its item; anything else filters.
fn typed(inner: &Inner, state: &mut State, text: &str, target: PickTarget) -> Result<Vec<Prepared>, CommandError> {
    let open = state.navigation.picker.as_mut().ok_or(CommandError::NoPicker)?;
    if open.typed.is_empty()
        && let Some(item) = lettered(&open.items, text)
    {
        return pick(inner, state, item, target);
    }
    text.clone_into(&mut open.typed);
    let view = state.navigation.picker.as_ref().map(|open| open.view(state));
    state.queue(Event::PickerChanged { picker: view });
    Ok(Vec::new())
}

/// The item whose letter `text` is, when `text` is one character (case folded).
fn lettered(items: &[Item], text: &str) -> Option<PickerItemId> {
    let mut chars = text.chars();
    let (Some(only), None) = (chars.next(), chars.next()) else { return None };
    let folded = fold_name(&only.to_string());
    items
        .iter()
        .find(|item| item.letter.is_some_and(|letter| fold_name(&letter.to_string()) == folded))
        .map(|item| item.id)
}

/// Lists the item in the target panel (`ThisPanel`: the picker's, made active; `OtherPanel`: its other) as
/// `Arrival::Picked`, then closes the picker; a favourite opens as `favourites::opens` says (a both-panels one sets
/// both), a group is entered. A listing that cannot be prepared refuses as `open_zone` does and leaves the picker open.
fn pick(
    inner: &Inner,
    state: &mut State,
    item: PickerItemId,
    target: PickTarget,
) -> Result<Vec<Prepared>, CommandError> {
    let open = state.navigation.picker.as_ref().ok_or(CommandError::NoPicker)?;
    let found = open.shown().find(|shown| shown.id == item).ok_or(CommandError::UnknownPickerItem { item })?;
    if found.state != PlaceState::Here {
        return Err(CommandError::PlaceMissing);
    }
    let shown_for = open.panel;
    let panel = match target {
        PickTarget::ThisPanel => shown_for,
        PickTarget::OtherPanel => shown_for.other(),
    };
    let listed = match found.to.clone() {
        Leads::Folder(location) => vec![(panel, location)],
        Leads::Zone(zone) => vec![(panel, zone_location(state, panel, zone)?)],
        Leads::Place { place, .. } => vec![(panel, place_of(inner, state, panel, place)?)],
        Leads::Favourite { id, .. } => {
            let planned = opens(state, shown_for, id, target)?;
            for (_, location, _) in &planned {
                zone_to_open(state, location)?;
            }
            planned.into_iter().map(|(panel, location, _)| (panel, location)).collect()
        }
        Leads::Group(group) => {
            enter(state, Some(group))?;
            return Ok(Vec::new());
        }
    };
    let mut prepared = Vec::with_capacity(listed.len());
    for (panel, location) in listed {
        prepared.push(try_prepare(state, panel, location, Arrival::Picked)?);
    }
    if target == PickTarget::ThisPanel && state.panels.active() != panel {
        state.panels.set_active(panel);
        state.queue(Event::ActivePanelChanged { panel });
    }
    close(state);
    Ok(prepared)
}

/// Under the lock, once the history was cleared: an open list of it closes, or its folders could be read and picked
/// still.
pub(crate) fn history_cleared(state: &mut State) {
    let is_of_it = |open: &OpenPicker| matches!(open.list, PickerKind::History | PickerKind::Recent);
    if state.navigation.picker.as_ref().is_some_and(is_of_it) {
        close(state);
    }
}

/// Closes the picker: its look cancelled, `PickerChanged { None }`; nothing without one.
fn close(state: &mut State) {
    if close_quietly(state) {
        state.queue(Event::PickerChanged { picker: None });
    }
}

/// Takes the open picker away and cancels its look, with no event; whether one was open.
fn close_quietly(state: &mut State) -> bool {
    let Some(open) = state.navigation.picker.take() else { return false };
    open.cancel();
    true
}

/// The look of a history or recent list: each folder `Here` of a disk zone open now.
fn look_of(state: &State, number: u64, items: &[Item]) -> Look {
    let folders = items
        .iter()
        .filter(|item| item.state == PlaceState::Here)
        .filter_map(|item| {
            let Leads::Folder(location) = &item.to else { return None };
            let zone = location.zone;
            if !state.zones.is_on_disk(zone) || state.zones.closed(zone).is_some() {
                return None;
            }
            let key = state.zones.info(zone)?.key.clone();
            Some((item.id, key, location.path.clone()))
        })
        .collect();
    Look { number, token: CancelToken::new(), folders }
}

/// The history of `panel`: forward farthest first, the current folder, then back newest first.
fn history_drafts(state: &State, panel: PanelId) -> Vec<Draft> {
    let [left, right] = &state.navigation.history;
    let history = match panel {
        PanelId::Left => left,
        PanelId::Right => right,
    };
    let current = state.panels.get(panel).location();
    let forward = history.forward_list().iter();
    let back = history.back_list().iter().rev();
    forward.chain(std::iter::once(current)).chain(back).map(|location| folder_draft(state, location)).collect()
}

/// A folder of the history or the recent folders: named by its last segment (a zone's root by the zone's name),
/// `ZoneAbsent` while its zone is not listed or not mounted.
fn folder_draft(state: &State, location: &Location) -> Draft {
    let info = state.zones.info(location.zone);
    let name = match info {
        Some(info) if location.path == info.root => info.name.clone(),
        _ => location.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
    };
    Draft {
        kind: PickerItemKind::Folder,
        label: named(&name),
        name,
        detail: Some(written(state, location)),
        letter: None,
        state: absence(state, location.zone).unwrap_or(PlaceState::Here),
        to: Leads::Folder(location.clone()),
    }
}

/// `ZoneAbsent` while `zone` is not listed or not mounted.
fn absence(state: &State, zone: ZoneId) -> Option<PlaceState> {
    let absent = state.zones.info(zone).is_none_or(|info| info.state == ZoneState::NotMounted);
    absent.then_some(PlaceState::ZoneAbsent)
}

/// The places: the zones in the tabs' order with the letters of `ZONE_LETTERS` in turn, then the Mac's folders, each
/// found by its label in the words of the panels' language (the key itself when the dictionary cannot be read).
fn places_drafts(inner: &Inner, state: &State, panel: PanelId) -> Vec<Draft> {
    let dictionary = dictionary_of(inner, &state.settings.locale(&shipped_locales())).ok();
    let mut drafts = zone_drafts(state);
    for place in MACS_FOLDERS {
        let location = place_of(inner, state, panel, place).ok();
        let label = place.text();
        let name = dictionary.as_ref().map_or_else(|| label.key().as_str().to_owned(), |words| words.words(&label));
        drafts.push(Draft {
            kind: PickerItemKind::Place,
            label,
            name,
            detail: location.as_ref().map(|location| written(state, location)),
            letter: place.letter(),
            state: if location.is_some() { PlaceState::Here } else { PlaceState::ZoneAbsent },
            to: Leads::Place { place, at: location },
        });
    }
    drafts
}

/// The zones' items, in the tabs' order, each with its letter.
fn zone_drafts(state: &State) -> Vec<Draft> {
    let letters = ZONE_LETTERS.chars().map(Some).chain(std::iter::repeat(None));
    state
        .zones
        .views()
        .into_iter()
        .zip(letters)
        .map(|(zone, letter)| Draft {
            kind: PickerItemKind::Zone,
            label: named(&zone.name),
            name: zone.name,
            detail: None,
            letter,
            state: PlaceState::Here,
            to: Leads::Zone(zone.id),
        })
        .collect()
}

/// The open places list's items with its zones made anew: a zone still listed keeps its item's id, a new one gets the
/// next; the Mac's folders stay as they are.
fn zones_anew(state: &mut State) -> Vec<Item> {
    let drafts = zone_drafts(state);
    let Some(open) = state.navigation.picker.as_mut() else { return Vec::new() };
    let mut old = std::mem::take(&mut open.items);
    let mut items = Vec::with_capacity(drafts.len() + MACS_FOLDERS.len());
    for draft in drafts {
        let kept = old.iter().find(|item| matches!((&item.to, &draft.to), (Leads::Zone(a), Leads::Zone(b)) if a == b));
        let id = match kept {
            Some(item) => item.id,
            None => match state.navigation.picker_items.next() {
                Ok(id) => PickerItemId::new(id),
                Err(_) => continue,
            },
        };
        items.push(draft.with_id(id));
    }
    old.retain(|item| matches!(item.to, Leads::Place { .. }));
    items.append(&mut old);
    items
}

/// The open history or recent list's items with `ZoneAbsent` told again; one found `Missing` stays so.
fn absent_anew(state: &mut State) -> Vec<Item> {
    let mut items = state.navigation.picker.as_mut().map(|open| std::mem::take(&mut open.items)).unwrap_or_default();
    for item in &mut items {
        let Leads::Folder(location) = &item.to else { continue };
        if item.state != PlaceState::Missing {
            item.state = absence(state, location.zone).unwrap_or(PlaceState::Here);
        }
    }
    items
}

/// The favourites of `group` (`None`: the top level) in order: a folder or a both-panels one `ZoneAbsent` while a
/// folder of it is on no zone listed and mounted, a group always `Here`.
fn favourite_drafts(state: &State, group: Option<FavouriteId>) -> Vec<Draft> {
    let list = &state.navigation.favourites;
    match group {
        None => list
            .items()
            .iter()
            .map(|item| match item {
                FavouriteItem::Folder(favourite) => favourite_draft(state, favourite),
                FavouriteItem::Group { id, name, letter, .. } => Draft {
                    kind: PickerItemKind::Group,
                    label: named(name),
                    name: name.clone(),
                    detail: None,
                    letter: *letter,
                    state: PlaceState::Here,
                    to: Leads::Group(*id),
                },
            })
            .collect(),
        Some(group) => list
            .group_items(group)
            .unwrap_or_default()
            .iter()
            .map(|favourite| favourite_draft(state, favourite))
            .collect(),
    }
}

/// A favourite folder: its detail the folder as a picker writes it (a both-panels one's two, left first, joined by
/// ` · `).
fn favourite_draft(state: &State, favourite: &Favourite) -> Draft {
    let (kind, at) = match &favourite.place {
        FavouritePlace::One(folder) => (PickerItemKind::Folder, Some(folder.clone())),
        FavouritePlace::Both { .. } => (PickerItemKind::Both, None),
    };
    let detail: Vec<String> = favourite.place.halves().map(|half| written_kept(state, half)).collect();
    Draft {
        kind,
        label: named(&favourite.name),
        name: favourite.name.clone(),
        detail: Some(detail.join(" · ")),
        letter: favourite.letter,
        state: if is_available(state, &favourite.place) { PlaceState::Here } else { PlaceState::ZoneAbsent },
        to: Leads::Favourite { id: favourite.id, at },
    }
}

/// A kept folder as `written` writes it; its whole path while its zone is not here.
fn written_kept(state: &State, kept: &KeptFolder) -> String {
    location_of(&state.zones, kept)
        .map_or_else(|| kept.path.to_string_lossy().into_owned(), |location| written(state, &location))
}

/// A folder as a picker writes it: on the startup disk as Go to folder's field does (`~/…`); on another zone
/// `<zone name>/<path below its root>` (its root alone: the name); a zone not here, its whole path.
fn written(state: &State, location: &Location) -> String {
    if state.zones.startup_disk() == Some(location.zone) {
        return field_folder(&location.path, &state.home, true);
    }
    let info = state.zones.info(location.zone).filter(|info| !info.root.as_os_str().is_empty());
    match info.and_then(|info| location.path.strip_prefix(&info.root).ok().map(|below| (info, below))) {
        Some((info, below)) if below.as_os_str().is_empty() => info.name.clone(),
        Some((info, below)) => format!("{}/{}", info.name, below.to_string_lossy()),
        None => location.path.to_string_lossy().into_owned(),
    }
}

/// `core.picker.name` with `name`.
fn named(name: &str) -> Text {
    core_text(PICKER_NAME).with("name", TextArg::Text(name.to_owned()))
}

#[cfg(test)]
mod tests {
    use commander_core::{Favourites, KeptFolder, ZoneKey};

    use super::*;
    use crate::ids::IdCounter;
    use crate::testing::{listed_state, queued};

    fn one(path: &str) -> FavouritePlace {
        FavouritePlace::One(KeptFolder { zone: ZoneKey::new("/root"), volume: None, path: path.into() })
    }

    /// A state whose favourites picker, open over the left panel, lists `Docs`.
    fn with_the_favourites_open() -> State {
        let mut state = listed_state();
        let mut list = Favourites::default();
        list.add("Docs", one("/root/docs"), None).unwrap();
        state.navigation.favourites = list;
        let items = favourite_drafts(&state, None)
            .into_iter()
            .map(|draft| draft.with_id(PickerItemId::new(state.navigation.picker_items.next().unwrap())))
            .collect();
        let open = OpenPicker {
            panel: PanelId::Left,
            list: PickerKind::Favourites,
            group: None,
            typed: String::new(),
            items,
            number: 1,
            look: None,
        };
        state.navigation.picker = Some(open);
        state
    }

    mod negative {
        use super::*;

        #[test]
        fn a_list_that_cannot_give_its_new_item_an_id_closes_the_picker() {
            let mut state = with_the_favourites_open();
            let mut list = state.navigation.favourites.clone();
            list.add("Pics", one("/root/pics"), None).unwrap();
            state.navigation.favourites = list;
            state.navigation.picker_items = IdCounter::starting_at(u32::MAX);

            favourites_changed(&mut state);

            assert!(state.navigation.picker.is_none(), "no item is left out silently");
            assert_eq!(queued(&mut state), [Event::PickerChanged { picker: None }]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_list_changed_keeps_the_ids_it_still_shows() {
            let mut state = with_the_favourites_open();
            let before = state.navigation.picker.as_ref().map(|open| open.view(&state)).unwrap();
            let mut list = state.navigation.favourites.clone();
            list.add("Pics", one("/root/pics"), None).unwrap();
            state.navigation.favourites = list;

            favourites_changed(&mut state);

            let after = state.navigation.picker.as_ref().map(|open| open.view(&state)).unwrap();
            assert_eq!(after.items.len(), 2);
            assert_eq!(after.items[0].id, before.items[0].id);
            assert_eq!(queued(&mut state), [Event::PickerChanged { picker: Some(after) }]);
        }
    }
}
