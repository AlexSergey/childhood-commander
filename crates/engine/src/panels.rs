//! The two panels as plain data: folder, listing, cursor and selection.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    Availability, ByteSize, CommandError, ContextPlace, CursorAt, CursorMove, Entry, EntryId, EntryKind, EntryRef,
    EntryView, ListingState, Location, MaskMode, NamePattern, Order, PANEL_LIST_READING, PANEL_LOADING,
    PANEL_MASK_MATCHED, PANEL_MASK_NONE, PANEL_SUMMARY, PANEL_SUMMARY_AT_LEAST, PANEL_SUMMARY_AT_LEAST_FILTERED,
    PANEL_SUMMARY_FILTERED, PANEL_SUMMARY_SIZED, PANEL_SUMMARY_SIZED_FILTERED, PANEL_ZONE_GONE, PanelFilter, PanelId,
    PanelView, PathStart, PathView, RowKeys, RowWindow, SelectRequest, SizeScope, SizeView, SortKey, SourceError,
    Space, Target, Text, TextArg, ZoneId, arranged, core_text, extension_of, fold_name,
};

use crate::engine::MAX_WINDOW;
use crate::ids::IdCounter;
use crate::listing::{Arrival, Keep, Refresh};

mod shown;

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

fn row_index(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// The names of the folders from `root` down to `path`; none when `path` is not below `root`.
fn names_below<'a>(root: &Path, path: &'a Path) -> Vec<&'a OsStr> {
    path.strip_prefix(root)
        .unwrap_or(Path::new(""))
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect()
}

/// The first `depth` segments of `location` below `root` as a location, with the name of the segment after them (the
/// folder left when going up to it); none when `depth` reaches the folder itself or beyond.
fn ancestor_of(location: &Location, root: &Path, depth: usize) -> Option<(Location, OsString)> {
    let names = names_below(root, &location.path);
    let left = (*names.get(depth)?).to_os_string();
    let path = names.iter().take(depth).fold(root.to_path_buf(), |path, name| path.join(name));
    Some((Location { zone: location.zone, path }, left))
}

/// The rows of the listing a panel sends: `first..first + count`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Window {
    pub(crate) first: u32,
    pub(crate) count: u32,
}

impl Default for Window {
    fn default() -> Self {
        Self { first: 0, count: 64 }
    }
}

/// An open that waits for its listing while the panel keeps showing the old one.
#[derive(Debug)]
pub(crate) struct Pending {
    pub(crate) location: Location,
    pub(crate) root: PathBuf,
    pub(crate) arrival: Arrival,
}

/// What a pending open that arrived moved the panel from, and how it came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Arrived {
    /// The folder the panel showed until then.
    pub(crate) left: Location,
    /// The arrival the panel came by.
    pub(crate) arrival: Arrival,
}

/// Who asked for the listing of a panel without rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asker {
    User,
    /// The zone's answer or a run's end: the folder is listed again.
    Itself,
}

/// The folder the user asked for last while the panel shows its zone's last listing, often of another folder.
#[derive(Debug)]
struct AskedFor {
    location: Location,
    /// The name the cursor was to land on there.
    land_on: Option<OsString>,
}

impl AskedFor {
    /// What the open `pending` asks for.
    fn by(Pending { location, arrival, .. }: &Pending) -> Self {
        let land_on = match arrival {
            Arrival::Up { left } => Some(left.clone()),
            Arrival::Back { land_on } | Arrival::Forward { land_on } => land_on.clone(),
            _ => None,
        };
        Self { location: location.clone(), land_on }
    }
}

/// The zone a panel shows did not answer: its rows may be out of date, and its folder is to be listed again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Missed {
    /// Listed again when the zone answers.
    Waits,
    /// Listed again already, and that failed too: the next listing is the user's.
    GaveUp,
}

/// A listing sorted before the lock is taken.
#[derive(Debug)]
pub(crate) struct SortedListing {
    entries: Vec<Entry>,
    keys: RowKeys,
    order: Order,
    /// The sizes known of its folders, by name.
    sizes: BTreeMap<OsString, SizeView>,
}

impl SortedListing {
    /// `entries` put in `order`; no folder is sized yet.
    #[cfg(test)]
    pub(crate) fn new(entries: Vec<Entry>, order: Order) -> Self {
        Self::with_sizes(entries, order, BTreeMap::new())
    }

    /// `entries` put in `order`, the folders named in `sizes` by those.
    pub(crate) fn with_sizes(entries: Vec<Entry>, order: Order, sizes: BTreeMap<OsString, SizeView>) -> Self {
        let keys = RowKeys::of(&entries);
        Self { entries, keys, order, sizes }.reordered(order)
    }

    /// The same listing in another order, its keys kept.
    pub(crate) fn reordered(self, order: Order) -> Self {
        let counted: Vec<_> = (0..)
            .zip(&self.entries)
            .filter_map(|(place, entry)| Some((place, self.size_of(entry)?.sort_bytes()?)))
            .collect();
        let places = self.keys.order(order, &counted);
        let entries = arranged((0..).zip(self.entries), &places);
        Self { entries, keys: self.keys.arranged(&places), order, sizes: self.sizes }
    }

    /// The size known of the folder `entry`.
    fn size_of(&self, entry: &Entry) -> Option<SizeView> {
        self.sizes.get(entry.os_name()).copied().filter(|_| entry.kind == EntryKind::Folder)
    }

    /// The order the listing is in.
    pub(crate) fn order(&self) -> Order {
        self.order
    }
}

/// One panel: the folder it shows (under its zone's root), what was listed there, the cursor and the selection.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a separate fact about the panel's last listing, set and cleared at different moments"
)]
pub(crate) struct Panel {
    location: Location,
    root: PathBuf,
    /// Every row of the listing, the parent row first, in the order shown.
    all: Vec<(EntryView, PathBuf)>,
    /// The rows of `all` that `filter` keeps, in the same order: what the cursor, the selection, the counts and every
    /// target read.
    entries: Vec<(EntryView, PathBuf)>,
    /// What the panel leaves out of `all`.
    filter: PanelFilter,
    cursor: Option<EntryId>,
    selected: BTreeSet<EntryId>,
    window: Window,
    listing: ListingState,
    status: Text,
    /// The panel was moved here because its zone is gone: once listed, the status says so until the next command.
    zone_gone: bool,
    /// A list is read for this folder from a place that may take its time: the status says so in the summary's place.
    reading_list: bool,
    /// The name of the entry the cursor lands on when the listing arrives; none: the first row.
    land_on: Option<OsString>,
    /// The names of the entries selected again when the listing arrives (a folder listed again after an operation).
    reselect: Vec<OsString>,
    /// The open waiting for its listing; the panel shows `Loading` over its old rows.
    pending: Option<Pending>,
    /// A run ended that changed this folder while the user was opening another: it is listed again if that fails.
    put_off: Option<Refresh>,
    /// Set from the zone's silence until the folder shown is listed.
    missed: Option<Missed>,
    /// Set as long as the rows are the zone's last listing: the one listing by itself is of this folder, always one of
    /// the zone shown. To forget it is to ask for the folder shown (`ask_for_the_shown`).
    asked_for: Option<AskedFor>,
    /// Who asked for the listing while the panel has no rows.
    asker: Asker,
    /// The listing that arrives is of the folder shown: the rows the panel sends stay where the user scrolled to.
    in_place: bool,
    /// The order of the rows shown.
    order: Order,
    /// The order last asked for; the rows follow it once a worker has sorted them.
    asked: Order,
    /// The keys of the listed entries, by their place when they were listed.
    keys: Arc<RowKeys>,
    /// The id of the entry at place 0; the listing's ids are consecutive.
    first_entry: Option<EntryId>,
    /// The number of the newest sort of these rows; `None` when none runs.
    sorting: Option<u64>,
    /// Listed by `Arrival::Restored` and not listed yet: a failure walks up. `listed` clears it.
    restoring: bool,
}

impl Panel {
    /// A panel whose folder is being read; `root` is the zone's root.
    pub(crate) fn loading(location: Location, root: PathBuf) -> Self {
        Self {
            location,
            root,
            all: Vec::new(),
            entries: Vec::new(),
            filter: PanelFilter::default(),
            cursor: None,
            selected: BTreeSet::new(),
            window: Window::default(),
            listing: ListingState::Loading,
            status: core_text(PANEL_LOADING),
            zone_gone: false,
            reading_list: false,
            land_on: None,
            reselect: Vec::new(),
            pending: None,
            put_off: None,
            missed: None,
            asked_for: None,
            asker: Asker::User,
            in_place: false,
            order: Order::default(),
            asked: Order::default(),
            keys: Arc::default(),
            first_entry: None,
            sorting: None,
            restoring: false,
        }
    }

    /// The same panel listing a folder kept between launches (`Arrival::Restored`): a failure walks up.
    pub(crate) fn restoring(self) -> Self {
        Self { restoring: true, ..self }
    }

    /// Whether the panel lists a folder kept between launches and has not listed it yet.
    pub(crate) fn is_restoring(&self) -> bool {
        self.restoring
    }

    /// The same panel with `order` as the order shown and asked.
    pub(crate) fn with_order(self, order: Order) -> Self {
        Self { order, asked: order, ..self }
    }

    /// The order last asked for.
    pub(crate) fn asked(&self) -> Order {
        self.asked
    }

    /// Asks for the sort after `key` is pressed, counted from the one last asked for; the rows stay as they are.
    pub(crate) fn ask_sort(&mut self, key: SortKey) {
        self.asked.sort = self.asked.sort.pressed(key);
    }

    /// Asks for folders before files, or both together; the rows stay as they are.
    pub(crate) fn ask_folders_first(&mut self, folders_first: bool) {
        self.asked.folders_first = folders_first;
    }

    /// A panel moved to `location` because the zone it showed is gone; once listed, its status says so.
    pub(crate) fn moved_home(location: Location, root: PathBuf) -> Self {
        Self { zone_gone: true, ..Self::loading(location, root) }
    }

    /// Whether the panel shows a listing that is in, so a failed open can leave it as it is.
    pub(crate) fn is_ready(&self) -> bool {
        self.listing == ListingState::Ready
    }

    /// On a `Ready` panel: keeps folder, rows, cursor, selection and window; the view says `Loading`.
    /// A pending open it already had is dropped, and an open of another zone forgets the folder asked for. The refresh
    /// after a run that another open takes the place of is put off: until a listing is in the rows are older than the
    /// run.
    pub(crate) fn begin(&mut self, pending: Pending) {
        if pending.location.zone != self.location.zone {
            self.ask_for_the_shown();
        }
        let is_refresh = matches!(pending.arrival, Arrival::Refreshed { .. });
        if let Some(Pending { arrival: Arrival::Refreshed { keep }, .. }) = self.pending.replace(pending)
            && !is_refresh
        {
            // The name it was to land on stays the panel's, unless the user moves the cursor meanwhile.
            self.put_off(Refresh { keep, land_on: None });
        }
    }

    /// Over the zone's last listing: the folder shown is the one asked for from now on.
    fn ask_for_the_shown(&mut self) {
        if let Some(asked) = &mut self.asked_for {
            *asked = AskedFor { location: self.location.clone(), land_on: None };
        }
    }

    /// The read failed: the panel is as it was before `begin`, `Ready` with its summary.
    /// Returns the open that was pending.
    pub(crate) fn abandon(&mut self) -> Option<Pending> {
        self.pending.take()
    }

    /// Whether an open waits for its listing: its rows will replace these, so nothing is sized or counted meanwhile.
    pub(crate) fn is_opening(&self) -> bool {
        self.pending.is_some()
    }

    /// The folder a command of the user's is opening, or opened in vain and is opened for it now, and how the panel
    /// comes to it; `None` when the folder shown is listed again.
    pub(crate) fn user_open(&self) -> Option<(Location, Arrival)> {
        let Pending { location, arrival, .. } = self.pending.as_ref()?;
        matches!(
            arrival,
            Arrival::Opened
                | Arrival::Linked
                | Arrival::Picked
                | Arrival::GoneTo { .. }
                | Arrival::Up { .. }
                | Arrival::Back { .. }
                | Arrival::Forward { .. }
                | Arrival::AnswersAsked { .. }
        )
        .then(|| (location.clone(), arrival.clone()))
    }

    /// The folder shown is to be listed again as `refresh` says, if the pending open fails.
    pub(crate) fn put_off(&mut self, refresh: Refresh) {
        self.put_off = Some(match self.put_off.take() {
            Some(earlier) => earlier.and(refresh),
            None => refresh,
        });
    }

    /// A run ended that changed the folder shown: what it is to be listed again by now, with what was put off before;
    /// none while the rows stand in for another folder. A listing of the folder shown that the user began is the newest
    /// open, so that folder is the one asked for, whoever lists it.
    pub(crate) fn refreshed_by(&mut self, refresh: Refresh) -> Option<Refresh> {
        if self.pending.as_ref().is_some_and(|open| open.location == self.location && open.arrival.is_users()) {
            self.ask_for_the_shown();
        }
        self.put_off(refresh);
        self.take_put_off()
    }

    /// Takes the refresh that was put off, once; it stays put off while the rows stand in for another folder.
    pub(crate) fn take_put_off(&mut self) -> Option<Refresh> {
        if self.stands_in() { None } else { self.put_off.take() }
    }

    /// The zone shown does not answer: the folder is to be listed again once it does, unless that was tried already.
    pub(crate) fn fell_silent(&mut self) {
        self.missed.get_or_insert(Missed::Waits);
    }

    /// Whether the folder shown waits for its zone to answer.
    pub(crate) fn waits_for_its_zone(&self) -> bool {
        self.missed == Some(Missed::Waits)
    }

    /// Whether the rows stand in for another folder, which the zone's answer lists.
    pub(crate) fn stands_in(&self) -> bool {
        self.waits_for_its_zone() && self.asked_for.as_ref().is_some_and(|asked| asked.location != self.location)
    }

    /// What the zone's answer lists, and how the panel comes to it: the folder asked for that the rows stand in for,
    /// else the folder shown.
    pub(crate) fn awaited(&self) -> (Location, Arrival) {
        match &self.asked_for {
            Some(AskedFor { location, land_on }) if *location != self.location => {
                (location.clone(), Arrival::AnswersAsked { land_on: land_on.clone() })
            }
            _ => (self.location.clone(), Arrival::AnswersAgain),
        }
    }

    /// The same panel, without rows, whose listing `asker` asked for.
    pub(crate) fn listed_for(self, asker: Asker) -> Self {
        Self { asker, ..self }
    }

    /// Who asks for the listing that `arrival` begins; one of the user's that a run's end begins anew stays the user's.
    pub(crate) fn asker_of(&self, arrival: &Arrival) -> Asker {
        match arrival {
            Arrival::Opened
            | Arrival::Linked
            | Arrival::Picked
            | Arrival::GoneTo { .. }
            | Arrival::Up { .. }
            | Arrival::Back { .. }
            | Arrival::Forward { .. } => Asker::User,
            _ if self.listing == ListingState::Loading => self.asker,
            _ => Asker::Itself,
        }
    }

    /// The one listing that the zone's answer begins is under way: whatever comes of it, no other follows by itself.
    pub(crate) fn give_up(&mut self) {
        self.missed = Some(Missed::GaveUp);
    }

    /// The panel's listing is about to fail with `error`. One that the zone's answer began was the only try; any other
    /// is owed to the user, so it gives the panel a new one, but for the folder the user lists again in place, which
    /// changes nothing. An open of another zone says nothing of the one shown. Over the zone's last listing, an open of
    /// the user's that is not answered is the newest one asked for.
    pub(crate) fn miss(&mut self, error: SourceError) {
        let is_silent = error == SourceError::NotAnswering;
        if let Some(pending) = self.pending.as_ref().filter(|_| is_silent && self.asked_for.is_some())
            && pending.location.zone == self.location.zone
            && pending.arrival.is_users()
        {
            self.asked_for = Some(AskedFor::by(pending));
        }
        match &self.pending {
            Some(pending) if pending.location.zone != self.location.zone => {}
            Some(Pending { arrival: Arrival::AnswersAgain | Arrival::AnswersAsked { .. }, .. }) => self.give_up(),
            Some(Pending { arrival: Arrival::AskedAgain, .. }) => {}
            Some(_) if is_silent || self.missed.is_some() => self.missed = Some(Missed::Waits),
            None if is_silent => self.fell_silent(),
            _ => {}
        }
    }

    /// Whether the rows shown may be out of date.
    pub(crate) fn is_stale(&self) -> bool {
        self.is_ready() && self.missed.is_some()
    }

    /// The zone of the open that waits for its listing, if one does.
    pub(crate) fn pending_zone(&self) -> Option<ZoneId> {
        self.pending.as_ref().map(|pending| pending.location.zone)
    }

    /// Whether the folder that is being listed may give way to another one of its zone: the user asked for it, and the
    /// panel has no listing in or shows another zone. An empty folder is a listing as any other.
    pub(crate) fn opens_anew(&self) -> bool {
        self.pending_zone().map_or(self.asker == Asker::User, |zone| zone != self.location.zone)
    }

    /// The pending open's listing is in: the panel moves to its folder; the rows are replaced by `listed`. A folder
    /// listed again keeps the cursor on its entry's name (a name to land on already asked for wins) and, when asked,
    /// the selected entries' names but the finished ones. `Some` when a pending open arrived, with the folder shown
    /// until then; `None` when nothing was pending.
    pub(crate) fn arrive(&mut self) -> Option<Arrived> {
        self.pending.take().map(|Pending { location, root, arrival }| {
            self.put_off = None;
            let is_another = self.location != location;
            self.reading_list &= !is_another;
            let before = std::mem::replace(&mut self.location, location);
            self.root = root;
            self.zone_gone = false;
            self.in_place = arrival.is_in_place();
            let came = arrival.clone();
            match arrival {
                Arrival::Up { left } => self.land_on = Some(left),
                Arrival::Back { land_on: Some(name) } | Arrival::Forward { land_on: Some(name) } => {
                    self.land_on = Some(name);
                }
                Arrival::AnswersAsked { land_on } => self.land_on = land_on,
                Arrival::Refreshed { keep } => self.keep_names(&keep),
                Arrival::AnswersAgain | Arrival::AskedAgain => self.keep_names(&Keep::AllBut(Vec::new())),
                // A name to land on that is left is of the folder shown until now.
                Arrival::Opened
                | Arrival::Linked
                | Arrival::Picked
                | Arrival::GoneTo { .. }
                | Arrival::Back { .. }
                | Arrival::Forward { .. }
                | Arrival::Restored
                    if is_another =>
                {
                    self.land_on = None;
                }
                Arrival::Opened
                | Arrival::Linked
                | Arrival::Picked
                | Arrival::GoneTo { .. }
                | Arrival::Back { .. }
                | Arrival::Forward { .. }
                | Arrival::Restored
                | Arrival::ZoneGone => {}
            }
            Arrived { left: before, arrival: came }
        })
    }

    /// The folder's new rows take over the cursor's name, unless one to land on is asked for, and what `keep` says of
    /// the selected ones.
    fn keep_names(&mut self, keep: &Keep) {
        if self.land_on.is_none() {
            self.land_on = self.names_of(|id| self.cursor == Some(id)).pop();
        }
        if let Keep::AllBut(finished) = keep {
            let mut names = self.selected_names();
            names.retain(|name| !finished.contains(name));
            self.reselect = names;
        }
    }

    /// The names of the listed entries (never the parent row) whose id `pick` takes.
    fn names_of(&self, pick: impl Fn(EntryId) -> bool) -> Vec<OsString> {
        self.entries
            .iter()
            .filter(|(view, _)| view.kind != EntryKind::Parent && pick(view.id))
            .filter_map(|(_, path)| path.file_name().map(OsStr::to_os_string))
            .collect()
    }

    /// The counted sizes that the folder's new rows take over, by name: those of a folder that is listed again because
    /// its zone was silent. A run may have changed what is in the folders, so after one they are not known any more.
    pub(crate) fn kept_sizes(&self) -> BTreeMap<OsString, SizeView> {
        let keeps = self
            .pending
            .as_ref()
            .is_some_and(|pending| matches!(pending.arrival, Arrival::AnswersAgain | Arrival::AskedAgain));
        self.all
            .iter()
            .filter(|(view, _)| {
                keeps && view.kind == EntryKind::Folder && matches!(view.size, SizeView::Counted { .. })
            })
            .filter_map(|(view, path)| Some((path.file_name()?.to_os_string(), view.size)))
            .collect()
    }

    /// Asks the cursor to land on the entry `name` when the listing arrives.
    pub(crate) fn land_on(&mut self, name: OsString) {
        self.land_on = Some(name);
    }

    /// Takes the name the cursor is to land on, once.
    pub(crate) fn take_land_on(&mut self) -> Option<OsString> {
        self.land_on.take()
    }

    /// The rows the panel sends.
    pub(crate) fn window(&self) -> Window {
        self.window
    }

    /// Shows `count` rows from `first`: `count` is clamped to `1..=MAX_WINDOW`, `first` to the listing (0 when empty).
    /// The cursor stays where it is.
    pub(crate) fn show_rows(&mut self, first: u32, count: u32) {
        self.window.count = count.clamp(1, MAX_WINDOW);
        self.window.first = first.min(row_index(self.entries.len().saturating_sub(1)));
    }

    /// The folder the panel shows.
    pub(crate) fn location(&self) -> &Location {
        &self.location
    }

    /// Takes a sorted listing: gives ids in its order, adds the parent row first when the folder is below the zone's
    /// root, puts the cursor on the entry named `land_on` (else on the first row), selects again the entries named in
    /// `reselect` (none unless the folder is listed again after an operation that did not complete). A sort of the rows
    /// replaced is overtaken. On an error the panel stays as it was.
    pub(crate) fn listed(
        &mut self,
        listing: SortedListing,
        ids: &mut IdCounter,
        land_on: Option<&OsStr>,
    ) -> Result<(), CommandError> {
        let sizes: Vec<_> = listing.entries.iter().map(|entry| listing.size_of(entry)).collect();
        let SortedListing { entries, keys, order, .. } = listing;
        let mut rows = Vec::with_capacity(entries.len() + 1);
        if let Some(above) = self.location.path.parent().filter(|_| self.depth() > 0) {
            let view = EntryView {
                id: EntryId::new(ids.next()?),
                name: "..".to_owned(),
                kind: EntryKind::Parent,
                size: SizeView::Unknown,
                extension: None,
                modified: None,
                hidden: false,
                selected: false,
            };
            rows.push((view, above.to_path_buf()));
        }
        let parents = rows.len();
        for (entry, size) in entries.into_iter().zip(sizes) {
            let path = self.location.path.join(entry.os_name());
            let view = EntryView {
                id: EntryId::new(ids.next()?),
                kind: entry.kind,
                size: if entry.kind == EntryKind::Folder {
                    size.unwrap_or(SizeView::Unknown)
                } else {
                    SizeView::Bytes { bytes: ByteSize::new(entry.size) }
                },
                extension: extension_of(&entry.name, entry.kind).map(str::to_owned),
                modified: entry.modified,
                hidden: entry.hidden,
                selected: false,
                name: entry.name,
            };
            rows.push((view, path));
        }
        let was_cursor_shown = self.cursor_position().is_some_and(|at| self.is_in_window(at));
        let was_on = self.names_of(|id| self.cursor == Some(id)).pop();
        self.first_entry = rows.get(parents).map(|(view, _)| view.id);
        self.all = rows;
        self.reshow_rows();
        self.keys = Arc::new(keys);
        self.order = order;
        self.sorting = None;
        self.missed = None;
        self.asked_for = None;
        self.restoring = false;
        let landed = land_on.and_then(|name| {
            self.entries.iter().find(|(view, path)| view.kind != EntryKind::Parent && path.file_name() == Some(name))
        });
        let lands_elsewhere = landed.is_some() && land_on != was_on.as_deref();
        self.cursor = landed.or_else(|| self.entries.first()).map(|(view, _)| view.id);
        let reselect = std::mem::take(&mut self.reselect);
        self.selected = self
            .entries
            .iter()
            .filter(|(view, path)| {
                view.kind != EntryKind::Parent
                    && path.file_name().is_some_and(|name| reselect.iter().any(|r| r == name))
            })
            .map(|(view, _)| view.id)
            .collect();
        let in_place = std::mem::take(&mut self.in_place);
        let last_page = row_index(self.entries.len()).saturating_sub(self.window.count);
        self.window.first = if in_place { self.window.first.min(last_page) } else { 0 };
        // A cursor the user scrolled away from does not take the rows shown with it; an item a run lands on does.
        if let Some(at) = self.cursor_position().filter(|_| was_cursor_shown || lands_elsewhere || !in_place) {
            self.keep_cursor_in_window(at);
        }
        self.listing = ListingState::Ready;
        if self.zone_gone {
            self.status = core_text(PANEL_ZONE_GONE);
        } else {
            self.refresh_status();
        }
        Ok(())
    }

    /// Shows `listing` of `location` as one the zone did not confirm: `Missed::Waits`, the cursor on the first row,
    /// nothing selected. The folder the user asked for is remembered, for the zone's answer.
    pub(crate) fn listed_from_last(
        &mut self,
        location: Location,
        root: PathBuf,
        listing: SortedListing,
        ids: &mut IdCounter,
    ) -> Result<(), CommandError> {
        let asked_for = match self.pending.take() {
            Some(pending) => AskedFor::by(&pending),
            None => AskedFor { location: self.location.clone(), land_on: self.land_on.take() },
        };
        self.begin(Pending { location, root, arrival: Arrival::Opened });
        if let Some(arrived) = self.arrive() {
            crate::navigation::filters::arrived(self, &arrived);
        }
        // What the open was to land on, or to select, is of the folder asked for.
        self.land_on = None;
        self.reselect.clear();
        self.listed(listing, ids, None)?;
        self.missed = Some(Missed::Waits);
        self.asked_for = Some(asked_for);
        Ok(())
    }

    /// Registers `number` as the newest sort of the rows (an earlier one is overtaken) and gives what it reads: the
    /// keys and, for a sort by size, the folders whose size is known, by place.
    pub(crate) fn start_sort(&mut self, number: u64) -> (Arc<RowKeys>, Vec<(u32, ByteSize)>) {
        self.sorting = Some(number);
        let counted = if self.asked.sort.key == SortKey::Size { self.counted_folders() } else { Vec::new() };
        (Arc::clone(&self.keys), counted)
    }

    /// The folders whose size is known, whole or partial, by place.
    fn counted_folders(&self) -> Vec<(u32, ByteSize)> {
        self.all
            .iter()
            .filter(|(view, _)| view.kind == EntryKind::Folder)
            .filter_map(|(view, _)| Some((self.place_of(view.id)?, view.size.sort_bytes()?)))
            .collect()
    }

    /// The place `entry` had when the rows were listed, where its key is; `None` for the parent row.
    fn place_of(&self, entry: EntryId) -> Option<u32> {
        entry.get().checked_sub(self.first_entry?.get())
    }

    /// Whether the sort `number` is the newest of these rows and not ended.
    pub(crate) fn is_sorting(&self, number: u64) -> bool {
        self.sorting == Some(number)
    }

    /// Ends the sort `number`: whether it is the newest of these rows; an overtaken one changes nothing.
    pub(crate) fn end_sort(&mut self, number: u64) -> bool {
        let newest = self.is_sorting(number);
        if newest {
            self.sorting = None;
        }
        newest
    }

    /// Re-arranges the rows: `..` first, then `places`; the rows shown follow. The cursor, the selection and the
    /// status stay.
    pub(crate) fn arrange(&mut self, order: Order, places: &[u32]) {
        let before = self.cursor_position();
        let parents = usize::from(self.all.first().is_some_and(|(view, _)| view.kind == EntryKind::Parent));
        let mut rows = std::mem::take(&mut self.all);
        let listed = rows.split_off(parents);
        let with_places = listed.into_iter().filter_map(|row| Some((self.place_of(row.0.id)?, row)));
        rows.extend(arranged(with_places, places));
        self.all = rows;
        self.order = order;
        self.reshow_rows();
        if let Some(at) = self.cursor_position().filter(|at| Some(*at) != before) {
            self.keep_cursor_in_window(at);
        }
    }

    /// The folder could not be read: no entries, and the status says why. A panel moved home because its zone is
    /// gone keeps saying so: that is why it is here at all, and the `Failed` listing shows the home was not read.
    /// With no rows to sort, the order asked is the order shown.
    pub(crate) fn failed(&mut self, error: SourceError) {
        self.all.clear();
        self.entries.clear();
        self.cursor = None;
        self.selected.clear();
        self.window.first = 0;
        self.pending = None;
        self.put_off = None;
        self.keys = Arc::default();
        self.first_entry = None;
        self.sorting = None;
        self.order = self.asked;
        self.reading_list = false;
        self.restoring = false;
        self.listing = ListingState::Failed;
        self.status = if self.zone_gone { core_text(PANEL_ZONE_GONE) } else { Text::new(error.text()) };
    }

    /// Moves the cursor and shifts the window to keep it in view; a move past the last or before the first entry
    /// stays where it is. A page is the window's count less one row, at least one. A name that a failed listing was to
    /// land on is forgotten, as the cursor is where the user put it; what a run's refresh under way lands on is not.
    pub(crate) fn move_cursor(&mut self, to: &CursorMove) -> Result<(), CommandError> {
        let last = self.entries.len().checked_sub(1);
        let page = usize::try_from(self.window.count.saturating_sub(1).max(1)).unwrap_or(1);
        let target = match to {
            CursorMove::To { entry } => Some(self.position(*entry)?),
            CursorMove::First => last.map(|_| 0),
            CursorMove::Last => last,
            CursorMove::Next => self.cursor_position().zip(last).map(|(at, last)| (at + 1).min(last)),
            CursorMove::Previous => self.cursor_position().map(|at| at.saturating_sub(1)),
            CursorMove::PageDown => {
                self.cursor_position().zip(last).map(|(at, last)| at.saturating_add(page).min(last))
            }
            CursorMove::PageUp => self.cursor_position().map(|at| at.saturating_sub(page)),
        };
        if let Some(at) = target {
            let refreshes = |pending: &Pending| matches!(pending.arrival, Arrival::Refreshed { .. });
            if !self.pending.as_ref().is_some_and(refreshes) {
                self.land_on = None;
            }
            self.cursor = self.entries.get(at).map(|(view, _)| view.id);
            self.keep_cursor_in_window(at);
        }
        if self.listing == ListingState::Ready {
            self.refresh_status();
        }
        Ok(())
    }

    fn is_in_window(&self, at: usize) -> bool {
        row_index(at).checked_sub(self.window.first).is_some_and(|offset| offset < self.window.count)
    }

    fn keep_cursor_in_window(&mut self, at: usize) {
        let at = row_index(at);
        if at < self.window.first {
            self.window.first = at;
        } else if at >= self.window.first.saturating_add(self.window.count) {
            self.window.first = at + 1 - self.window.count;
        }
    }

    /// Selects `entry`, or unselects it when it is selected.
    /// The parent row cannot be selected: toggling it changes nothing.
    pub(crate) fn toggle_select(&mut self, entry: EntryId) -> Result<(), CommandError> {
        if self.row(entry)?.0.kind == EntryKind::Parent {
            return Ok(());
        }
        if !self.selected.remove(&entry) {
            self.selected.insert(entry);
        }
        self.refresh_status();
        Ok(())
    }

    /// Applies `request` to the selection (the parent row never selected), then refreshes the status. `ToggleByKey`
    /// toggles as `Toggle` does (the engine moves the cursor); `Restore` adds the listed entries named in `kept`.
    pub(crate) fn select(&mut self, request: &SelectRequest, kept: &[OsString]) -> Result<(), CommandError> {
        match request {
            SelectRequest::Toggle { entry } | SelectRequest::ToggleByKey { entry } => {
                return self.toggle_select(*entry);
            }
            SelectRequest::Sweep { to } => self.sweep(to)?,
            SelectRequest::All => self.select_rows(|_| true),
            SelectRequest::None => self.selected.clear(),
            SelectRequest::Invert => {
                let flipped = self.rows_where(|view| !self.selected.contains(&view.id));
                self.selected = flipped;
            }
            SelectRequest::SameExtension => {
                let wanted = self
                    .cursor_entry()
                    .filter(|view| view.kind == EntryKind::File)
                    .and_then(|view| view.extension.as_deref())
                    .map(fold_name);
                if let Some(wanted) = wanted {
                    self.select_rows(|(view, _)| {
                        view.kind == EntryKind::File
                            && view.extension.as_deref().map(fold_name).as_deref() == Some(wanted.as_str())
                    });
                }
            }
            SelectRequest::Restore => {
                self.select_rows(|(_, path)| path.file_name().is_some_and(|name| kept.iter().any(|kept| kept == name)));
            }
        }
        self.refresh_status();
        Ok(())
    }

    /// The names of the selected entries, in the order shown.
    pub(crate) fn selected_names(&self) -> Vec<OsString> {
        self.names_of(|id| self.selected.contains(&id))
    }

    /// Adds every row but the parent row that `pick` takes.
    fn select_rows(&mut self, pick: impl Fn(&(EntryView, PathBuf)) -> bool) {
        let picked: Vec<EntryId> = self
            .entries
            .iter()
            .filter(|row| row.0.kind != EntryKind::Parent && pick(row))
            .map(|(view, _)| view.id)
            .collect();
        self.selected.extend(picked);
    }

    /// The ids of the rows but the parent row whose view `pick` takes.
    fn rows_where(&self, pick: impl Fn(&EntryView) -> bool) -> BTreeSet<EntryId> {
        self.entries
            .iter()
            .map(|(view, _)| view)
            .filter(|view| view.kind != EntryKind::Parent && pick(view))
            .map(|view| view.id)
            .collect()
    }

    /// Moves the cursor as `to` says; the rows it leaves take the state the first of them did not have.
    fn sweep(&mut self, to: &CursorMove) -> Result<(), CommandError> {
        let Some(from) = self.cursor_position() else {
            return Ok(());
        };
        self.move_cursor(to)?;
        let landed = self.cursor_position().unwrap_or(from);
        let rows = match landed.cmp(&from) {
            std::cmp::Ordering::Greater => from..landed,
            std::cmp::Ordering::Less => landed + 1..from + 1,
            std::cmp::Ordering::Equal => from..from + 1,
        };
        let select = !self.selected.contains(&self.entries[from].0.id);
        for (view, _) in &self.entries[rows] {
            if view.kind == EntryKind::Parent {
                continue;
            }
            if select {
                self.selected.insert(view.id);
            } else {
                self.selected.remove(&view.id);
            }
        }
        Ok(())
    }

    /// Selects (`Add`) or unselects (`Remove`) every row `pattern` selects (folders too with `folders`); the status
    /// says how many matched `mask` and how many are selected now. The cursor and the window do not move.
    pub(crate) fn select_by_mask(&mut self, pattern: &NamePattern, mode: MaskMode, mask: &str, folders: bool) {
        let matches: Vec<EntryId> = self
            .entries
            .iter()
            .filter(|(view, _)| pattern.selects_with(&view.name, view.kind, folders))
            .map(|(view, _)| view.id)
            .collect();
        for id in &matches {
            match mode {
                MaskMode::Add => self.selected.insert(*id),
                MaskMode::Remove => self.selected.remove(id),
            };
        }
        self.zone_gone = false;
        let mask = TextArg::Text(mask.to_owned());
        let selected = TextArg::Count(count(self.selected.len()));
        self.status = if matches.is_empty() {
            core_text(PANEL_MASK_NONE).with("mask", mask).with("selected", selected)
        } else {
            core_text(PANEL_MASK_MATCHED)
                .with("count", TextArg::Count(count(matches.len())))
                .with("mask", mask)
                .with("selected", selected)
        };
    }

    /// The rows in the order shown, the parent row included, each with its path.
    pub(crate) fn listed_rows(&self) -> &[(EntryView, PathBuf)] {
        &self.entries
    }

    /// Every row of the listing, those the filter leaves out too, in the order shown.
    pub(crate) fn all_rows(&self) -> &[(EntryView, PathBuf)] {
        &self.all
    }

    /// Replaces the selection with the rows of `ids` (an id not listed, and the parent row, left out) and sets
    /// `status`; the cursor and the window do not move; clears `zone_gone`.
    pub(crate) fn select_only(&mut self, ids: &[EntryId], status: Text) {
        let ids: BTreeSet<EntryId> = ids.iter().copied().collect();
        self.selected = self
            .entries
            .iter()
            .filter(|(view, _)| view.kind != EntryKind::Parent && ids.contains(&view.id))
            .map(|(view, _)| view.id)
            .collect();
        self.zone_gone = false;
        self.status = status;
    }

    /// Sets the size of the folder `entry`; `false` (nothing changed) for an id the panel does not list or a row that
    /// is not a folder. Refreshes the status line when `entry` is selected.
    pub(crate) fn set_size(&mut self, entry: EntryId, size: SizeView) -> bool {
        let Some((view, _)) = self.all.iter_mut().find(|(view, _)| view.id == entry && view.kind == EntryKind::Folder)
        else {
            return false;
        };
        view.size = size;
        if let Some((view, _)) = self.entries.iter_mut().find(|(view, _)| view.id == entry) {
            view.size = size;
        }
        if self.selected.contains(&entry) {
            self.refresh_status();
        }
        true
    }

    /// Whether `entry` is selected.
    pub(crate) fn is_selected(&self, entry: EntryId) -> bool {
        self.selected.contains(&entry)
    }

    /// The folder `entry` with its path when its size is `Unknown`; `None` for anything else, and while an open is
    /// pending (its listing replaces the rows, so a sizing of them would go on unseen).
    pub(crate) fn folder_to_size(&self, entry: EntryId) -> Option<(EntryId, PathBuf)> {
        if self.is_opening() {
            return None;
        }
        self.row(entry).ok().filter(|row| Self::to_size(row)).map(|(view, path)| (view.id, path.clone()))
    }

    /// The folders `which` names whose size is `Unknown`, in the order shown: `Selection` the selected folders, or the
    /// cursor's folder when nothing is selected; `All` every folder. Never the parent row; none while an open is
    /// pending.
    pub(crate) fn folders_to_size(&self, which: SizeScope) -> Vec<(EntryId, PathBuf)> {
        if self.is_opening() {
            return Vec::new();
        }
        let named = |id: EntryId| match which {
            SizeScope::All => true,
            SizeScope::Selection if self.selected.is_empty() => self.cursor == Some(id),
            SizeScope::Selection => self.selected.contains(&id),
        };
        self.entries
            .iter()
            .filter(|row| named(row.0.id) && Self::to_size(row))
            .map(|(view, path)| (view.id, path.clone()))
            .collect()
    }

    /// Sets every `Counting` row `Unknown`; whether one changed.
    pub(crate) fn forget_counting(&mut self) -> bool {
        let mut changed = false;
        for (view, _) in self.all.iter_mut().chain(&mut self.entries) {
            if view.size == SizeView::Counting {
                view.size = SizeView::Unknown;
                changed = true;
            }
        }
        changed
    }

    /// A folder whose size is not known yet: one a sizing may take.
    fn to_size((view, _): &(EntryView, PathBuf)) -> bool {
        view.kind == EntryKind::Folder && view.size == SizeView::Unknown
    }

    /// The row under the cursor, if any.
    pub(crate) fn cursor_entry(&self) -> Option<&EntryView> {
        self.cursor.and_then(|id| self.row(id).ok()).map(|(view, _)| view)
    }

    /// The entry under the cursor and its path; none on no row and on the parent row.
    pub(crate) fn cursor_row(&self) -> Option<(&EntryView, &Path)> {
        let (view, path) = self.cursor.and_then(|id| self.row(id).ok())?;
        (view.kind != EntryKind::Parent).then_some((view, path.as_path()))
    }

    /// The entry under the cursor with its place in the folder shown; none on no row and on the parent row.
    pub(crate) fn cursor_ref(&self) -> Option<EntryRef> {
        self.cursor.and_then(|id| self.entry_ref(id))
    }

    /// Where a right-click on `entry` lands: `Background` for `None` and for the parent row, `Selection` whenever
    /// something is selected (the actions act on the whole selection), else `Entry`; `UnknownEntry` for an id the
    /// panel does not list.
    pub(crate) fn context_place(&self, entry: Option<EntryId>) -> Result<ContextPlace, CommandError> {
        let Some(entry) = entry else {
            return Ok(ContextPlace::Background);
        };
        let (view, _) = self.row(entry)?;
        Ok(if view.kind == EntryKind::Parent {
            ContextPlace::Background
        } else if !self.selected.is_empty() {
            ContextPlace::Selection
        } else {
            ContextPlace::Entry
        })
    }

    /// The folder to open for `entry`: `NotAFolder` for a file or a link, `UnknownEntry` for a stale id.
    pub(crate) fn folder_of(&self, entry: EntryId) -> Result<Location, CommandError> {
        let (view, path) = self.row(entry)?;
        match view.kind {
            EntryKind::Folder => Ok(Location { zone: self.location.zone, path: path.clone() }),
            EntryKind::File | EntryKind::Link | EntryKind::Parent => Err(CommandError::NotAFolder),
        }
    }

    /// The folder of a pending open that is neither a Back nor a Forward, when it is not the folder shown: the rows of
    /// the panel are not of it.
    pub(crate) fn heading_elsewhere(&self) -> Option<&Location> {
        match &self.pending {
            Some(Pending { arrival: Arrival::Back { .. } | Arrival::Forward { .. }, .. }) | None => None,
            Some(Pending { location, .. }) => Some(location).filter(|location| **location != self.location),
        }
    }

    /// The folder `name` among every listed row (`all`, the parent row never), in this panel's zone.
    pub(crate) fn folder_named(&self, name: &OsStr) -> Option<Location> {
        self.all
            .iter()
            .find(|(view, path)| view.kind == EntryKind::Folder && path.file_name() == Some(name))
            .map(|(_, path)| Location { zone: self.location.zone, path: path.clone() })
    }

    /// Whether `entry` is the parent row.
    pub(crate) fn is_parent(&self, entry: EntryId) -> bool {
        self.row(entry).is_ok_and(|(view, _)| view.kind == EntryKind::Parent)
    }

    /// The first `depth` segments of the folder below the zone's root as a location, with the name of the segment
    /// after them (the folder left when going up to it); none when `depth` reaches the folder itself or beyond.
    pub(crate) fn ancestor(&self, depth: u32) -> Option<(Location, OsString)> {
        ancestor_of(&self.location, &self.root, usize::try_from(depth).ok()?)
    }

    /// The folder one level above the one the panel is heading to (`heading_to`, counted by its own zone's root),
    /// with the name of the folder left; none at that root.
    pub(crate) fn parent_of_heading(&self) -> Option<(Location, OsString)> {
        let (location, root) = self.heading();
        let above = names_below(root, &location.path).len().checked_sub(1)?;
        ancestor_of(location, root, above)
    }

    /// How many folders the panel is below its zone's root.
    pub(crate) fn depth(&self) -> usize {
        names_below(&self.root, &self.location.path).len()
    }

    /// The folder the panel shows, or the one it is going to while an open waits for its listing.
    pub(crate) fn heading_to(&self) -> &Location {
        self.heading().0
    }

    /// The folder the history counts from: the one a pending Back or Forward goes to, else the one shown.
    pub(crate) fn history_place(&self) -> &Location {
        match &self.pending {
            Some(Pending { location, arrival: Arrival::Back { .. } | Arrival::Forward { .. }, .. }) => location,
            _ => &self.location,
        }
    }

    /// `heading_to` with the root of its zone.
    fn heading(&self) -> (&Location, &Path) {
        self.pending.as_ref().map_or((&self.location, &self.root), |pending| (&pending.location, &pending.root))
    }

    /// What an action started in this panel acts on; the selection in the order shown.
    pub(crate) fn target(&self, panel: PanelId, other_folder: &Location) -> Target {
        Target {
            panel,
            folder: self.location.clone(),
            other_folder: other_folder.clone(),
            cursor: self.cursor_ref(),
            selected: self
                .entries
                .iter()
                .filter(|(view, _)| self.selected.contains(&view.id))
                .filter_map(|row| self.ref_to(row))
                .collect(),
        }
    }

    /// What the menus allow here: the same rule as `target(..).applies(..)`, through the same `entry_ref`.
    pub(crate) fn availability(&self) -> Availability {
        let is_entry = |id: &EntryId| self.entry_ref(*id).is_some();
        Availability {
            cursor: self.cursor.as_ref().is_some_and(is_entry),
            selection: self.selected.iter().any(is_entry),
        }
    }

    /// What the UI draws; `space` is the zone's and `home` the home folder on the startup disk, which the state knows
    /// and the panel does not. No favourite: the state marks it (`State::panel_view`).
    pub(crate) fn view(&self, space: Option<Space>, home: Option<&Location>) -> PanelView {
        PanelView {
            zone: self.location.zone,
            space,
            folder: self.path_view(home),
            total: row_index(self.entries.len()),
            rows: self.rows(),
            cursor: self.cursor.zip(self.cursor_position()).map(|(entry, at)| CursorAt { entry, index: row_index(at) }),
            selected: row_index(self.selected.len()),
            sort: self.order.sort,
            listing: if self.pending.is_some() { ListingState::Loading } else { self.listing },
            status: if self.pending.is_some() { core_text(PANEL_LOADING) } else { self.status.clone() },
            stale: self.is_stale(),
            filter: self.filter.view(self.left_out()),
            favourite: None,
        }
    }

    fn rows(&self) -> RowWindow {
        self.rows_from(self.window.first, self.window.count)
    }

    /// The rows from `first`, `count` clamped to `1..=MAX_WINDOW`; none past the listing. The window stays.
    pub(crate) fn rows_from(&self, first: u32, count: u32) -> RowWindow {
        let skipped = usize::try_from(first).unwrap_or(usize::MAX);
        let wanted = usize::try_from(count.clamp(1, MAX_WINDOW)).unwrap_or(usize::MAX);
        let entries = self
            .entries
            .iter()
            .skip(skipped)
            .take(wanted)
            .map(|(view, _)| EntryView { selected: self.selected.contains(&view.id), ..view.clone() })
            .collect();
        RowWindow { first, entries }
    }

    fn position(&self, entry: EntryId) -> Result<usize, CommandError> {
        self.entries.iter().position(|(view, _)| view.id == entry).ok_or(CommandError::UnknownEntry { entry })
    }

    fn row(&self, entry: EntryId) -> Result<&(EntryView, PathBuf), CommandError> {
        self.entries.get(self.position(entry)?).ok_or(CommandError::UnknownEntry { entry })
    }

    fn cursor_position(&self) -> Option<usize> {
        self.cursor.and_then(|id| self.position(id).ok())
    }

    fn entry_ref(&self, id: EntryId) -> Option<EntryRef> {
        self.ref_to(self.row(id).ok()?)
    }

    fn ref_to(&self, (view, path): &(EntryView, PathBuf)) -> Option<EntryRef> {
        if view.kind == EntryKind::Parent {
            return None;
        }
        Some(EntryRef {
            id: view.id,
            location: Location { zone: self.location.zone, path: path.clone() },
            name: view.name.clone(),
            kind: view.kind,
            size: view.size.known(),
        })
    }

    /// The folder's names below the zone's root; the path starts at `home` when the folder is in home's zone and is
    /// home or below it, home being below the zone's root.
    fn path_view(&self, home: Option<&Location>) -> PathView {
        let segments = names_below(&self.root, &self.location.path)
            .iter()
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        let start = home
            .filter(|home| home.zone == self.location.zone && self.location.path.starts_with(&home.path))
            .filter(|home| home.path.starts_with(&self.root))
            .and_then(|home| u32::try_from(names_below(&self.root, &home.path).len()).ok())
            .filter(|depth| *depth > 0)
            .map_or(PathStart::ZoneRoot, |depth| PathStart::Home { depth });
        PathView { segments, start }
    }

    fn parent_rows(&self) -> usize {
        usize::from(self.entries.first().is_some_and(|(view, _)| view.kind == EntryKind::Parent))
    }

    /// What a command on the selection acts on, with paths, in the order shown: the selected rows, or the cursor's row
    /// when nothing is selected; never the parent row.
    pub(crate) fn acted_on(&self) -> Vec<(EntryView, PathBuf)> {
        let acted = |view: &EntryView| {
            if self.selected.is_empty() { self.cursor == Some(view.id) } else { self.selected.contains(&view.id) }
        };
        self.entries.iter().filter(|(view, _)| view.kind != EntryKind::Parent && acted(view)).cloned().collect()
    }

    /// Shows `text` in the status line until the next command refreshes it (the zone-gone notice ends too).
    pub(crate) fn say(&mut self, text: Text) {
        self.zone_gone = false;
        self.status = text;
    }

    /// A list is read for this folder from now on, or no more; the status follows.
    pub(crate) fn set_reading(&mut self, reading: bool) {
        self.reading_list = reading;
        self.refresh_status();
    }

    /// The summary: the items and, with a selection, its size ("at least" while a selected folder's size is not
    /// whole); while a list is read, that.
    pub(crate) fn refresh_status(&mut self) {
        self.zone_gone = false;
        if self.reading_list {
            self.status = core_text(PANEL_LIST_READING);
            return;
        }
        let items = TextArg::Count(count(self.entries.len().saturating_sub(self.parent_rows())));
        let selected = TextArg::Count(count(self.selected.len()));
        let left_out = self.left_out();
        let filtered = |plain, twin| if left_out > 0 { twin } else { plain };
        let with_left_out =
            |text: Text| if left_out > 0 { text.with("left_out", TextArg::Count(u64::from(left_out))) } else { text };
        if self.selected.is_empty() {
            let key = filtered(PANEL_SUMMARY, PANEL_SUMMARY_FILTERED);
            self.status = with_left_out(core_text(key).with("count", items).with("selected", selected));
            return;
        }
        let (mut bytes, mut whole) = (0_u64, true);
        for (view, _) in self.entries.iter().filter(|(view, _)| self.selected.contains(&view.id)) {
            match view.size.known() {
                Some(size) => bytes = bytes.saturating_add(size.get()),
                None => whole = false,
            }
        }
        let key = if whole {
            filtered(PANEL_SUMMARY_SIZED, PANEL_SUMMARY_SIZED_FILTERED)
        } else {
            filtered(PANEL_SUMMARY_AT_LEAST, PANEL_SUMMARY_AT_LEAST_FILTERED)
        };
        self.status = with_left_out(
            core_text(key)
                .with("count", items)
                .with("selected", selected)
                .with("size", TextArg::Size(ByteSize::new(bytes))),
        );
    }
}

/// The two panels and which one has the focus.
#[derive(Debug)]
pub(crate) struct Panels {
    left: Panel,
    right: Panel,
    active: PanelId,
}

impl Panels {
    /// Two panels; the left one is active.
    pub(crate) fn new(left: Panel, right: Panel) -> Self {
        Self { left, right, active: PanelId::Left }
    }

    /// The panel with this id.
    pub(crate) fn get(&self, id: PanelId) -> &Panel {
        match id {
            PanelId::Left => &self.left,
            PanelId::Right => &self.right,
        }
    }

    /// The panel with this id, to change it.
    pub(crate) fn get_mut(&mut self, id: PanelId) -> &mut Panel {
        match id {
            PanelId::Left => &mut self.left,
            PanelId::Right => &mut self.right,
        }
    }

    /// The panel that has the focus.
    pub(crate) fn active(&self) -> PanelId {
        self.active
    }

    /// Gives the focus to `id`.
    pub(crate) fn set_active(&mut self, id: PanelId) {
        self.active = id;
    }
}

#[cfg(test)]
mod shown_tests;
#[cfg(test)]
mod sort_tests;

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    use super::*;
    use commander_core::{
        ContextPlace, MaskMode, NamePattern, PANEL_COMPARED_NONE, PANEL_MASK_MATCHED, PANEL_MASK_NONE, ZoneId,
    };

    fn zone() -> ZoneId {
        ZoneId::new(1)
    }

    fn panel_at(path: &str) -> Panel {
        Panel::loading(Location { zone: zone(), path: path.into() }, "/root".into())
    }

    fn listed(entries: Vec<Entry>) -> Panel {
        let mut panel = panel_at("/root");
        panel.listed(SortedListing::new(entries, Order::default()), &mut IdCounter::new(), None).unwrap();
        panel
    }

    fn sample() -> Panel {
        listed(vec![
            Entry::new("b.txt", EntryKind::File, 7),
            Entry::new("docs", EntryKind::Folder, 0),
            Entry::new("a.link", EntryKind::Link, 1),
        ])
    }

    fn below_the_root() -> Panel {
        let mut panel = panel_at("/root/a");
        panel
            .listed(
                SortedListing::new(
                    vec![Entry::new("f.txt", EntryKind::File, 1), Entry::new("docs", EntryKind::Folder, 0)],
                    Order::default(),
                ),
                &mut IdCounter::new(),
                None,
            )
            .unwrap();
        panel
    }

    /// Below the root: `..`, the folder `old.txt`, `a.jpg`, `b.jpg` and `c.txt`.
    fn pictures() -> Panel {
        let mut panel = panel_at("/root/a");
        let entries = vec![
            Entry::new("a.jpg", EntryKind::File, 1),
            Entry::new("b.jpg", EntryKind::File, 2),
            Entry::new("c.txt", EntryKind::File, 3),
            Entry::new("old.txt", EntryKind::Folder, 0),
        ];
        panel.listed(SortedListing::new(entries, Order::default()), &mut IdCounter::new(), None).unwrap();
        panel
    }

    /// Below the root, as listed: `..`, the folder `c.jpg`, `a.jpg`, `B.JPG`, `README`.
    fn extensions() -> Panel {
        let mut panel = panel_at("/root/a");
        let entries = vec![
            Entry::new("a.jpg", EntryKind::File, 1),
            Entry::new("B.JPG", EntryKind::File, 1),
            Entry::new("c.jpg", EntryKind::Folder, 0),
            Entry::new("README", EntryKind::File, 1),
        ];
        panel.listed(SortedListing::new(entries, Order::default()), &mut IdCounter::new(), None).unwrap();
        panel
    }

    fn request(panel: &mut Panel, request: &SelectRequest) {
        panel.select(request, &[]).unwrap();
    }

    fn cursor_at(panel: &mut Panel, at: usize) {
        let entry = id_of_at(panel, at);
        panel.move_cursor(&CursorMove::To { entry }).unwrap();
    }

    fn summary(count: u64, selected: u64) -> Text {
        core_text(PANEL_SUMMARY).with("count", TextArg::Count(count)).with("selected", TextArg::Count(selected))
    }

    fn sized(count: u64, selected: u64, bytes: u64) -> Text {
        core_text(PANEL_SUMMARY_SIZED)
            .with("count", TextArg::Count(count))
            .with("selected", TextArg::Count(selected))
            .with("size", TextArg::Size(ByteSize::new(bytes)))
    }

    fn at_least(count: u64, selected: u64, bytes: u64) -> Text {
        core_text(PANEL_SUMMARY_AT_LEAST)
            .with("count", TextArg::Count(count))
            .with("selected", TextArg::Count(selected))
            .with("size", TextArg::Size(ByteSize::new(bytes)))
    }

    /// Below the root: `..` and the folders `c`, `d` and `e`, none sized.
    fn three_folders() -> Panel {
        let mut panel = panel_at("/root/a");
        let entries = ["c", "d", "e"].map(|name| Entry::new(name, EntryKind::Folder, 0)).to_vec();
        panel.listed(SortedListing::new(entries, Order::default()), &mut IdCounter::new(), None).unwrap();
        panel
    }

    fn size_of(panel: &Panel, name: &str) -> SizeView {
        panel.view(None, None).rows.entries.into_iter().find(|entry| entry.name == name).unwrap().size
    }

    fn to_size_names(panel: &Panel, which: SizeScope) -> Vec<String> {
        let paths = panel.folders_to_size(which).into_iter().map(|(_, path)| path);
        paths.map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    fn by_mask(panel: &mut Panel, mode: MaskMode, mask: &str) {
        panel.select_by_mask(&NamePattern::parse(mask).unwrap(), mode, mask, false);
    }

    fn selected_names(panel: &Panel) -> Vec<String> {
        panel.view(None, None).rows.entries.into_iter().filter(|entry| entry.selected).map(|entry| entry.name).collect()
    }

    fn matched(count: u64, mask: &str, selected: u64) -> Text {
        core_text(PANEL_MASK_MATCHED)
            .with("count", TextArg::Count(count))
            .with("mask", TextArg::Text(mask.to_owned()))
            .with("selected", TextArg::Count(selected))
    }

    fn numbered(total: usize) -> Panel {
        listed((0..total).map(|at| Entry::new(format!("f{at:05}"), EntryKind::File, 1)).collect())
    }

    fn id_of_at(panel: &Panel, at: usize) -> EntryId {
        panel.entries[at].0.id
    }

    fn cursor_index(panel: &Panel) -> Option<u32> {
        panel.view(None, None).cursor.map(|at| at.index)
    }

    fn names(panel: &Panel) -> Vec<String> {
        panel.view(None, None).rows.entries.into_iter().map(|entry| entry.name).collect()
    }

    fn id_of(panel: &Panel, name: &str) -> EntryId {
        panel.view(None, None).rows.entries.into_iter().find(|entry| entry.name == name).map(|entry| entry.id).unwrap()
    }

    fn cursor_name(panel: &Panel) -> Option<String> {
        let view = panel.view(None, None);
        let at = view.cursor?.entry;
        view.rows.entries.into_iter().find(|entry| entry.id == at).map(|entry| entry.name)
    }

    fn pending_at(path: &str, arrival: Arrival) -> Pending {
        Pending { location: Location { zone: zone(), path: path.into() }, root: "/root".into(), arrival }
    }

    /// The home folder: two folders below the root of the panels' zone.
    fn home() -> Location {
        Location { zone: zone(), path: "/root/Users/me".into() }
    }

    fn home_start() -> PathStart {
        PathStart::Home { depth: 2 }
    }

    fn start_at(panel: &Panel, home: &Location) -> PathStart {
        panel.view(None, Some(home)).folder.start
    }

    mod negative {
        use super::*;

        #[test]
        fn select_only_leaves_out_the_parent_row_and_ids_not_listed() {
            let mut panel = pictures();
            let parent = id_of(&panel, "..");
            let a = id_of(&panel, "a.jpg");
            panel.select_only(&[parent, EntryId::new(9_999), a], core_text(PANEL_COMPARED_NONE));
            assert_eq!(panel.selected, BTreeSet::from([a]));
        }

        #[test]
        fn set_size_refuses_a_file_and_an_unknown_id() {
            let mut panel = sample();
            let counted = SizeView::Counted { bytes: ByteSize::new(1), partial: false };
            assert!(!panel.set_size(id_of(&panel, "b.txt"), counted));
            assert!(!panel.set_size(id_of(&panel, "a.link"), counted));
            assert!(!panel.set_size(EntryId::new(9999), counted));
            assert_eq!(size_of(&panel, "b.txt"), SizeView::Bytes { bytes: ByteSize::new(7) });
        }

        #[test]
        fn folders_to_size_never_takes_the_parent_row_or_a_sized_folder() {
            let mut panel = three_folders();
            panel.set_size(id_of(&panel, "d"), SizeView::Counted { bytes: ByteSize::new(5), partial: false });
            panel.set_size(id_of(&panel, "e"), SizeView::Counting);
            assert_eq!(to_size_names(&panel, SizeScope::All), ["c"]);
            assert_eq!(cursor_name(&panel).as_deref(), Some(".."));
            assert_eq!(to_size_names(&panel, SizeScope::Selection), Vec::<String>::new());
            assert_eq!(panel.folder_to_size(id_of(&panel, "..")), None);
            assert_eq!(panel.folder_to_size(id_of(&panel, "d")), None);
        }

        #[test]
        fn with_a_selected_folder_of_unknown_size_the_status_says_at_least() {
            let mut panel = sample();
            panel.toggle_select(id_of(&panel, "b.txt")).unwrap();
            panel.toggle_select(id_of(&panel, "docs")).unwrap();
            assert_eq!(panel.view(None, None).status, at_least(3, 2, 7));
        }

        #[test]
        fn forget_counting_leaves_counted_rows() {
            let mut panel = three_folders();
            let counted = SizeView::Counted { bytes: ByteSize::new(5), partial: true };
            panel.set_size(id_of(&panel, "d"), counted);
            panel.set_size(id_of(&panel, "e"), SizeView::Counting);
            assert!(panel.forget_counting());
            assert_eq!(
                (size_of(&panel, "c"), size_of(&panel, "d"), size_of(&panel, "e")),
                (SizeView::Unknown, counted, SizeView::Unknown)
            );
            assert!(!panel.forget_counting());
        }

        #[test]
        fn nothing_is_sized_while_an_open_is_pending() {
            let mut panel = three_folders();
            let c = id_of(&panel, "c");
            panel.begin(pending_at("/root/a/c", Arrival::Opened));
            assert_eq!(to_size_names(&panel, SizeScope::All), Vec::<String>::new());
            assert_eq!(panel.folder_to_size(c), None);
        }

        #[test]
        fn a_folder_lists_with_an_unknown_size_and_no_known_size_in_the_target() {
            let panel = sample();
            let docs = panel.view(None, None).rows.entries.into_iter().find(|row| row.name == "docs").unwrap();
            assert_eq!(docs.size, SizeView::Unknown);
            let target = panel.target(PanelId::Right, &panel.location().clone());
            assert_eq!(target.cursor.unwrap().size, None);
        }

        #[test]
        fn a_clean_refresh_selects_nothing() {
            let mut panel = pictures();
            request(&mut panel, &SelectRequest::All);
            panel.begin(pending_at("/root/a", Arrival::Refreshed { keep: Keep::None }));
            assert!(panel.arrive().is_some());
            assert_eq!(panel.reselect, Vec::<OsString>::new());
        }

        #[test]
        fn a_name_a_failed_listing_was_to_land_on_is_forgotten_when_the_cursor_moves() {
            let mut panel = pictures();
            panel.begin(pending_at("/root/a", Arrival::Refreshed { keep: Keep::None }));
            panel.land_on("a.jpg".into());
            assert!(panel.abandon().is_some());
            cursor_at(&mut panel, 1);
            let under = cursor_name(&panel).unwrap();
            assert_ne!(under, "a.jpg");

            panel.begin(pending_at("/root/a", Arrival::AnswersAgain));
            assert!(panel.arrive().is_some());

            assert_eq!(panel.take_land_on(), Some(OsString::from(under)));
        }

        #[test]
        fn a_stale_entry_has_no_context_place() {
            let panel = below_the_root();
            let stale = EntryId::new(999);
            assert_eq!(panel.context_place(Some(stale)), Err(CommandError::UnknownEntry { entry: stale }));
        }

        #[test]
        fn the_parent_row_is_the_background() {
            let panel = below_the_root();
            let parent = panel.view(None, None).rows.entries[0].id;
            assert_eq!(panel.context_place(Some(parent)), Ok(ContextPlace::Background));
        }

        #[test]
        fn a_mask_matching_nothing_selects_nothing_and_says_so() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Add, "*.png");
            let view = panel.view(None, None);
            assert_eq!(view.selected, 0);
            assert_eq!(
                view.status,
                core_text(PANEL_MASK_NONE)
                    .with("mask", TextArg::Text("*.png".to_owned()))
                    .with("selected", TextArg::Count(0))
            );
        }

        #[test]
        fn without_folders_a_file_mask_takes_no_folder() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Add, "*.txt");
            assert_eq!(selected_names(&panel), ["c.txt"]);
            assert_eq!(panel.view(None, None).status, matched(1, "*.txt", 1));
        }

        #[test]
        fn unselecting_from_an_empty_selection_changes_nothing() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Remove, "*.jpg");
            assert_eq!(panel.view(None, None).selected, 0);
            assert_eq!(panel.view(None, None).status, matched(2, "*.jpg", 0));
        }

        #[test]
        fn a_path_above_home_starts_at_the_zone_root() {
            assert_eq!(start_at(&panel_at("/root/Users"), &home()), PathStart::ZoneRoot);
            assert_eq!(start_at(&panel_at("/root"), &home()), PathStart::ZoneRoot);
        }

        #[test]
        fn a_path_beside_home_starts_at_the_zone_root() {
            assert_eq!(start_at(&panel_at("/root/Users/me2"), &home()), PathStart::ZoneRoot);
            assert_eq!(start_at(&panel_at("/root/Users/other/me"), &home()), PathStart::ZoneRoot);
        }

        #[test]
        fn a_path_on_another_zone_starts_at_its_root_even_below_the_home_path() {
            let elsewhere = Location { zone: ZoneId::new(2), path: "/root/Users/me".into() };
            assert_eq!(start_at(&panel_at("/root/Users/me/docs"), &elsewhere), PathStart::ZoneRoot);
        }

        #[test]
        fn a_home_at_the_zone_root_or_outside_it_starts_the_path_at_the_root() {
            let at_root = Location { zone: zone(), path: "/root".into() };
            assert_eq!(start_at(&panel_at("/root/docs"), &at_root), PathStart::ZoneRoot);
            let outside = Location { zone: zone(), path: "/".into() };
            assert_eq!(start_at(&panel_at("/root/docs"), &outside), PathStart::ZoneRoot);
        }

        #[test]
        fn without_a_home_the_path_starts_at_the_zone_root() {
            assert_eq!(panel_at("/root/Users/me").view(None, None).folder.start, PathStart::ZoneRoot);
        }

        fn lossy_pair() -> Panel {
            listed(vec![
                Entry::from_os(OsStr::from_bytes(b"a\xff"), EntryKind::File, 1),
                Entry::from_os(OsStr::from_bytes(b"a\xfe"), EntryKind::File, 2),
            ])
        }

        #[test]
        fn two_lossy_names_never_share_a_path() {
            let mut panel = lossy_pair();
            let first = panel.target(PanelId::Left, &panel.location().clone()).cursor.unwrap();
            panel.move_cursor(&CursorMove::Next).unwrap();
            let second = panel.target(PanelId::Left, &panel.location().clone()).cursor.unwrap();
            assert_eq!((first.name.as_str(), second.name.as_str()), ("a\u{FFFD}", "a\u{FFFD}"));
            assert_ne!(first.location.path, second.location.path);
        }

        #[test]
        fn a_lossy_name_keeps_its_exact_path() {
            let panel = listed(vec![Entry::from_os(OsStr::from_bytes(b"a\xff"), EntryKind::File, 1)]);
            let at = panel.target(PanelId::Left, &panel.location().clone()).cursor.unwrap();
            assert_eq!(at.location.path, PathBuf::from("/root").join(OsString::from_vec(b"a\xff".to_vec())));
        }

        #[test]
        fn abandoning_without_a_pending_open_changes_nothing() {
            let mut panel = sample();
            let before = panel.view(None, None);
            assert!(panel.abandon().is_none());
            assert_eq!(panel.view(None, None), before);
        }

        #[test]
        fn an_abandoned_open_leaves_the_panel_as_it_was() {
            let mut panel = sample();
            let before = panel.view(None, None);
            panel.begin(pending_at("/root/docs", Arrival::Opened));
            assert!(panel.abandon().is_some());
            assert_eq!(panel.view(None, None), before);
        }

        #[test]
        fn a_failed_panel_drops_its_pending_open() {
            let mut panel = sample();
            panel.begin(pending_at("/root/docs", Arrival::Opened));
            panel.failed(SourceError::Gone);
            assert!(panel.abandon().is_none());
            assert_eq!(panel.view(None, None).listing, ListingState::Failed);
        }

        #[test]
        fn acted_on_is_empty_on_the_parent_row_with_nothing_selected() {
            let mut panel = below_the_root();
            cursor_at(&mut panel, 0);
            assert_eq!(cursor_name(&panel).as_deref(), Some(".."));
            assert_eq!(panel.acted_on(), []);
        }

        #[test]
        fn the_root_lists_no_parent_row() {
            let panel = sample();
            assert!(names(&panel).iter().all(|name| name != ".."));
            assert_eq!(panel.view(None, None).total, 3);
        }

        #[test]
        fn toggling_the_parent_row_changes_nothing() {
            let mut panel = below_the_root();
            let parent = id_of(&panel, "..");
            panel.toggle_select(parent).unwrap();
            let view = panel.view(None, None);
            assert_eq!(view.selected, 0);
            assert!(view.rows.entries.iter().all(|row| !row.selected));
        }

        #[test]
        fn the_parent_row_is_never_in_the_target() {
            let panel = below_the_root();
            assert_eq!(cursor_name(&panel).as_deref(), Some(".."));
            let target = panel.target(PanelId::Left, &panel.location().clone());
            assert_eq!(target.cursor, None);
            assert_eq!(target.selected, []);
        }

        #[test]
        fn the_status_count_leaves_the_parent_row_out() {
            let panel = below_the_root();
            assert_eq!(panel.view(None, None).total, 3);
            assert_eq!(
                panel.view(None, None).status,
                core_text(PANEL_SUMMARY).with("count", TextArg::Count(2)).with("selected", TextArg::Count(0))
            );
        }

        #[test]
        fn the_parent_row_is_not_a_folder_to_open_here() {
            let panel = below_the_root();
            assert_eq!(panel.folder_of(id_of(&panel, "..")), Err(CommandError::NotAFolder));
        }

        #[test]
        fn a_left_folder_gone_meanwhile_lands_on_the_first_row() {
            let mut panel = panel_at("/root/a");
            panel
                .listed(
                    SortedListing::new(vec![Entry::new("other", EntryKind::Folder, 0)], Order::default()),
                    &mut IdCounter::new(),
                    Some(OsStr::new("gone")),
                )
                .unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some(".."));
        }

        #[test]
        fn no_ancestor_at_or_below_the_current_depth() {
            let panel = panel_at("/root/a/b");
            assert_eq!(panel.depth(), 2);
            assert_eq!(panel.ancestor(2), None);
            assert_eq!(panel.ancestor(9), None);
            assert_eq!(panel_at("/root").ancestor(0), None);
        }

        #[test]
        fn no_parent_of_heading_at_the_root_of_the_zone_heading_to() {
            assert_eq!(panel_at("/root").parent_of_heading(), None);
            let mut going_to_the_root = panel_at("/root/a");
            going_to_the_root.begin(pending_at("/root", Arrival::Up { left: "a".into() }));
            assert_eq!(going_to_the_root.parent_of_heading(), None);
            let mut going_to_another_root = panel_at("/root/a/b");
            let other = Location { zone: ZoneId::new(2), path: "/vol".into() };
            going_to_another_root.begin(Pending { location: other, root: "/vol".into(), arrival: Arrival::Opened });
            assert_eq!(going_to_another_root.parent_of_heading(), None);
        }

        #[test]
        fn page_down_on_the_last_row_stays() {
            let mut panel = numbered(100);
            panel.move_cursor(&CursorMove::Last).unwrap();
            panel.move_cursor(&CursorMove::PageDown).unwrap();
            assert_eq!(cursor_index(&panel), Some(99));
        }

        #[test]
        fn page_up_on_the_first_row_stays() {
            let mut panel = numbered(100);
            panel.move_cursor(&CursorMove::PageUp).unwrap();
            assert_eq!(cursor_index(&panel), Some(0));
            assert_eq!(panel.view(None, None).rows.first, 0);
        }

        #[test]
        fn show_rows_beyond_the_total_clamps_to_the_last_row() {
            let mut panel = numbered(10);
            panel.show_rows(500, 4);
            let view = panel.view(None, None);
            assert_eq!((view.rows.first, view.rows.entries.len()), (9, 1));
        }

        #[test]
        fn show_rows_clamps_the_count_to_max_window() {
            let mut panel = numbered(1_000);
            panel.show_rows(0, 10_000);
            assert_eq!(panel.window().count, MAX_WINDOW);
            assert_eq!(panel.view(None, None).rows.entries.len(), 256);
        }

        #[test]
        fn show_rows_with_count_zero_shows_one_row() {
            let mut panel = numbered(10);
            panel.show_rows(3, 0);
            let view = panel.view(None, None);
            assert_eq!((view.rows.first, view.rows.entries.len()), (3, 1));
        }

        #[test]
        fn an_empty_panel_has_no_cursor_and_no_rows() {
            let mut panel = listed(vec![]);
            panel.show_rows(5, 10);
            let view = panel.view(None, None);
            assert_eq!((view.total, view.rows.first, view.cursor), (0, 0, None));
            assert_eq!(view.rows.entries, []);
            panel.move_cursor(&CursorMove::PageDown).unwrap();
            assert_eq!(panel.view(None, None).cursor, None);
        }

        #[test]
        fn a_stale_entry_id_is_unknown() {
            let mut panel = sample();
            let stale = EntryId::new(999);
            let unknown = Err(CommandError::UnknownEntry { entry: stale });
            assert_eq!(panel.move_cursor(&CursorMove::To { entry: stale }), unknown);
            assert_eq!(panel.toggle_select(stale), unknown);
            assert_eq!(panel.folder_of(stale), Err(CommandError::UnknownEntry { entry: stale }));
        }

        #[test]
        fn opening_a_file_is_not_a_folder() {
            let panel = sample();
            assert_eq!(panel.folder_of(id_of(&panel, "b.txt")), Err(CommandError::NotAFolder));
        }

        #[test]
        fn opening_a_link_is_not_a_folder() {
            let panel = sample();
            assert_eq!(panel.folder_of(id_of(&panel, "a.link")), Err(CommandError::NotAFolder));
        }

        #[test]
        fn next_on_the_last_entry_stays() {
            let mut panel = sample();
            panel.move_cursor(&CursorMove::Last).unwrap();
            let last = panel.view(None, None).cursor;
            panel.move_cursor(&CursorMove::Next).unwrap();
            assert_eq!(panel.view(None, None).cursor, last);
            panel.move_cursor(&CursorMove::First).unwrap();
            let first = panel.view(None, None).cursor;
            panel.move_cursor(&CursorMove::Previous).unwrap();
            assert_eq!(panel.view(None, None).cursor, first);
        }

        #[test]
        fn an_empty_listing_has_no_cursor() {
            let mut panel = listed(vec![]);
            assert_eq!(panel.view(None, None).cursor, None);
            for go in [CursorMove::Next, CursorMove::Previous, CursorMove::First, CursorMove::Last] {
                panel.move_cursor(&go).unwrap();
                assert_eq!(panel.view(None, None).cursor, None);
            }
            assert_eq!(panel.target(PanelId::Left, &panel.location().clone()).cursor, None);
        }

        #[test]
        fn a_failed_listing_keeps_no_entries_and_says_why() {
            let mut panel = sample();
            panel.toggle_select(id_of(&panel, "docs")).unwrap();
            panel.failed(SourceError::PermissionDenied);
            let view = panel.view(None, None);
            assert_eq!(view.listing, ListingState::Failed);
            assert!(view.rows.entries.is_empty() && view.selected == 0 && view.cursor.is_none());
            assert_eq!(view.status, Text::new(SourceError::PermissionDenied.text()));
        }

        #[test]
        fn moving_on_a_failed_panel_keeps_the_text_saying_why() {
            let mut panel = panel_at("/root");
            panel.failed(SourceError::NotFound);
            panel.move_cursor(&CursorMove::First).unwrap();
            assert_eq!(panel.view(None, None).status, Text::new(SourceError::NotFound.text()));
        }

        #[test]
        fn a_panel_moved_home_that_cannot_list_it_still_says_its_zone_is_gone() {
            let mut panel = Panel::moved_home(Location { zone: zone(), path: "/root".into() }, "/root".into());
            panel.failed(SourceError::NotFound);
            panel.move_cursor(&CursorMove::First).unwrap();
            let view = panel.view(None, None);
            assert_eq!((view.listing, view.status), (ListingState::Failed, core_text(PANEL_ZONE_GONE)));
        }

        #[test]
        fn a_listing_that_runs_out_of_ids_leaves_the_panel_as_it_was() {
            let mut panel = sample();
            let before = names(&panel);
            let mut spent = IdCounter::starting_at(u32::MAX);
            assert_eq!(
                panel.listed(
                    SortedListing::new(vec![Entry::new("x", EntryKind::File, 1)], Order::default()),
                    &mut spent,
                    None
                ),
                Err(CommandError::Internal)
            );
            assert_eq!(names(&panel), before);
        }

        #[test]
        fn select_all_and_invert_never_take_the_parent_row() {
            let mut panel = pictures();
            request(&mut panel, &SelectRequest::All);
            assert!(!selected_names(&panel).contains(&"..".to_owned()));
            request(&mut panel, &SelectRequest::None);
            request(&mut panel, &SelectRequest::Invert);
            assert!(!selected_names(&panel).contains(&"..".to_owned()));
        }

        #[test]
        fn a_stale_toggle_is_refused() {
            let mut panel = pictures();
            let stale = EntryId::new(9999);
            assert_eq!(
                panel.select(&SelectRequest::Toggle { entry: stale }, &[]),
                Err(CommandError::UnknownEntry { entry: stale })
            );
            assert_eq!(panel.view(None, None).selected, 0);
        }

        #[test]
        fn same_extension_on_a_folder_selects_nothing() {
            let mut panel = extensions();
            cursor_at(&mut panel, 1);
            request(&mut panel, &SelectRequest::SameExtension);
            assert_eq!(panel.view(None, None).selected, 0);
        }

        #[test]
        fn same_extension_of_a_file_without_one_selects_nothing() {
            let mut panel = extensions();
            cursor_at(&mut panel, 4);
            request(&mut panel, &SelectRequest::SameExtension);
            assert_eq!(panel.view(None, None).selected, 0);
        }

        #[test]
        fn a_sweep_without_a_cursor_selects_nothing() {
            let mut panel = panel_at("/root/a");
            panel.select(&SelectRequest::Sweep { to: CursorMove::Next }, &[]).unwrap();
            assert_eq!(panel.view(None, None).selected, 0);
        }
    }

    mod positive {
        use super::*;
        use commander_core::Timestamp;

        #[test]
        fn select_only_replaces_the_selection_and_sets_the_status() {
            let mut panel = pictures();
            let b = id_of(&panel, "b.jpg");
            let c = id_of(&panel, "c.txt");
            panel.toggle_select(b).unwrap();
            cursor_at(&mut panel, 2);
            let cursor = panel.cursor;
            panel.select_only(&[c], core_text(PANEL_COMPARED_NONE));
            assert_eq!(panel.selected, BTreeSet::from([c]));
            assert_eq!(panel.status, core_text(PANEL_COMPARED_NONE));
            assert_eq!(panel.cursor, cursor);
            assert_eq!(panel.listed_rows().len(), 5);
        }

        #[test]
        fn select_only_clears_the_zone_gone_note() {
            let mut panel = Panel::moved_home(Location { zone: zone(), path: "/root".into() }, "/root".into());
            panel.select_only(&[], core_text(PANEL_COMPARED_NONE));
            assert!(!panel.zone_gone);
        }
        #[test]
        fn with_nothing_selected_the_status_is_the_plain_summary() {
            let mut panel = sample();
            panel.set_size(id_of(&panel, "docs"), SizeView::Counted { bytes: ByteSize::new(600), partial: false });
            panel.move_cursor(&CursorMove::Next).unwrap();
            assert_eq!(panel.view(None, None).status, summary(3, 0));
        }

        #[test]
        fn the_status_says_the_selected_files_and_sized_folders() {
            let mut panel = sample();
            let docs = id_of(&panel, "docs");
            panel.toggle_select(id_of(&panel, "b.txt")).unwrap();
            panel.toggle_select(docs).unwrap();
            assert!(panel.set_size(docs, SizeView::Counted { bytes: ByteSize::new(600), partial: false }));
            assert_eq!(panel.view(None, None).status, sized(3, 2, 607));
        }

        #[test]
        fn acted_on_is_the_selection_or_else_the_cursor() {
            let mut panel = sample();
            cursor_at(&mut panel, 0);
            let cursor_row = panel.acted_on();
            assert_eq!(cursor_row.len(), 1);
            assert_eq!(cursor_row[0].0.name, "docs");
            assert_eq!(cursor_row[0].1, Path::new("/root/docs"));

            panel.toggle_select(id_of(&panel, "docs")).unwrap();
            panel.toggle_select(id_of(&panel, "b.txt")).unwrap();
            let rows: Vec<(String, PathBuf)> =
                panel.acted_on().into_iter().map(|(view, path)| (view.name, path)).collect();
            assert_eq!(
                rows,
                [("docs".to_owned(), PathBuf::from("/root/docs")), ("b.txt".to_owned(), PathBuf::from("/root/b.txt"))]
            );
        }

        #[test]
        fn say_shows_a_text_until_the_next_command() {
            let mut panel = sample();
            panel.say(core_text(PANEL_LOADING));
            assert_eq!(panel.view(None, None).status, core_text(PANEL_LOADING));
            panel.move_cursor(&CursorMove::Next).unwrap();
            assert_eq!(panel.view(None, None).status, summary(3, 0));
        }

        #[test]
        fn folders_to_size_takes_the_selection_or_the_cursor() {
            let mut panel = sample();
            cursor_at(&mut panel, 0);
            assert_eq!(cursor_name(&panel).as_deref(), Some("docs"));
            assert_eq!(to_size_names(&panel, SizeScope::Selection), ["docs"]);
            assert_eq!(panel.folder_to_size(id_of(&panel, "docs")).map(|(id, _)| id), Some(id_of(&panel, "docs")));
            panel.toggle_select(id_of(&panel, "b.txt")).unwrap();
            assert_eq!(to_size_names(&panel, SizeScope::Selection), Vec::<String>::new());
            assert_eq!(to_size_names(&three_folders(), SizeScope::All), ["c", "d", "e"]);
        }

        #[test]
        fn no_entry_is_the_background() {
            assert_eq!(below_the_root().context_place(None), Ok(ContextPlace::Background));
        }

        #[test]
        fn an_entry_not_selected_is_an_entry() {
            let panel = below_the_root();
            assert_eq!(panel.context_place(Some(id_of(&panel, "f.txt"))), Ok(ContextPlace::Entry));
        }

        #[test]
        fn an_unselected_entry_beside_a_selection_is_the_selection() {
            let mut panel = below_the_root();
            panel.toggle_select(id_of(&panel, "f.txt")).unwrap();
            assert_eq!(panel.context_place(Some(id_of(&panel, "docs"))), Ok(ContextPlace::Selection));
            assert_eq!(selected_names(&panel), ["f.txt"]);
        }

        #[test]
        fn a_selected_entry_is_the_selection() {
            let mut panel = below_the_root();
            let id = id_of(&panel, "f.txt");
            panel.toggle_select(id).unwrap();
            assert_eq!(panel.context_place(Some(id)), Ok(ContextPlace::Selection));
        }

        #[test]
        fn with_folders_a_file_mask_takes_the_folder_too() {
            let mut panel = pictures();
            panel.select_by_mask(&NamePattern::parse("*.txt").unwrap(), MaskMode::Add, "*.txt", true);
            assert_eq!(selected_names(&panel), ["old.txt", "c.txt"]);
            assert_eq!(panel.view(None, None).status, matched(2, "*.txt", 2));
        }

        #[test]
        fn a_mask_adds_its_matches_to_the_selection() {
            let mut panel = pictures();
            let text = id_of(&panel, "c.txt");
            panel.toggle_select(text).unwrap();
            let (cursor, window) = (panel.view(None, None).cursor, panel.window());
            by_mask(&mut panel, MaskMode::Add, "*.jpg");
            assert_eq!(selected_names(&panel), ["a.jpg", "b.jpg", "c.txt"]);
            assert_eq!(panel.view(None, None).status, matched(2, "*.jpg", 3));
            assert_eq!((panel.view(None, None).cursor, panel.window()), (cursor, window));
        }

        #[test]
        fn a_mask_removes_its_matches_from_the_selection() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Add, "*");
            assert_eq!(selected_names(&panel), ["a.jpg", "b.jpg", "c.txt"]);
            by_mask(&mut panel, MaskMode::Remove, "*.jpg");
            assert_eq!(selected_names(&panel), ["c.txt"]);
            assert_eq!(panel.view(None, None).status, matched(2, "*.jpg", 1));
        }

        #[test]
        fn the_next_cursor_move_brings_the_summary_back() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Add, "*.jpg");
            panel.move_cursor(&CursorMove::Next).unwrap();
            assert_eq!(panel.view(None, None).status, sized(4, 2, 3));
        }

        #[test]
        fn the_cursor_entry_is_the_row_under_the_cursor() {
            let mut panel = pictures();
            assert_eq!(panel.cursor_entry().map(|entry| entry.name.as_str()), Some(".."));
            panel.move_cursor(&CursorMove::Last).unwrap();
            assert_eq!(panel.cursor_entry().map(|entry| entry.name.as_str()), Some("c.txt"));
        }

        #[test]
        fn a_listed_row_carries_extension_date_and_hidden() {
            let panel = listed(vec![
                Entry::new("a.tar.gz", EntryKind::File, 1).with_modified(Timestamp::from_secs(9)),
                Entry::new(".env", EntryKind::File, 1),
                Entry::new("docs.d", EntryKind::Folder, 0),
            ]);
            let rows = panel.view(None, None).rows.entries;
            let row = |name: &str| rows.iter().find(|row| row.name == name).unwrap();
            assert_eq!(row("a.tar.gz").extension.as_deref(), Some("gz"));
            assert_eq!(row("a.tar.gz").modified, Some(Timestamp::from_secs(9)));
            assert!(!row("a.tar.gz").hidden);
            assert_eq!((row(".env").extension.clone(), row(".env").hidden, row(".env").modified), (None, true, None));
            assert_eq!(row("docs.d").extension, None);
        }

        #[test]
        fn a_selected_row_says_so() {
            let mut panel = sample();
            let file = id_of(&panel, "b.txt");
            panel.toggle_select(file).unwrap();
            let selected: Vec<(String, bool)> =
                panel.view(None, None).rows.entries.into_iter().map(|row| (row.name, row.selected)).collect();
            assert_eq!(
                selected,
                [("docs".to_owned(), false), ("a.link".to_owned(), false), ("b.txt".to_owned(), true)]
            );
        }

        #[test]
        fn a_folder_below_the_root_lists_the_parent_row_first() {
            let panel = below_the_root();
            let rows = panel.view(None, None).rows.entries;
            let parent = &rows[0];
            assert_eq!((parent.name.as_str(), parent.kind), ("..", EntryKind::Parent));
            assert_eq!((parent.size, parent.extension.clone(), parent.modified), (SizeView::Unknown, None, None));
            assert!(!parent.hidden && !parent.selected);
            assert!(panel.is_parent(parent.id));
            assert_eq!(names(&panel), ["..", "docs", "f.txt"]);
        }

        #[test]
        fn the_parent_row_stands_for_the_folder_above() {
            let panel = below_the_root();
            assert_eq!(panel.entries[0].1, PathBuf::from("/root"));
        }

        #[test]
        fn landing_on_a_folder_puts_the_cursor_and_the_window_on_it() {
            let mut panel = panel_at("/root/a");
            let entries = (0..200).map(|at| Entry::new(format!("d{at:03}"), EntryKind::Folder, 0)).collect();
            panel
                .listed(SortedListing::new(entries, Order::default()), &mut IdCounter::new(), Some(OsStr::new("d150")))
                .unwrap();
            let view = panel.view(None, None);
            let at = view.cursor.unwrap();
            assert_eq!(at.index, 151);
            assert!(
                view.rows.first <= at.index
                    && at.index < view.rows.first + view.rows.entries.len().try_into().unwrap_or(0)
            );
            assert!(view.rows.entries.iter().any(|row| row.id == at.entry));
        }

        #[test]
        fn an_ancestor_is_the_root_and_the_first_segments() {
            let panel = panel_at("/root/a/b");
            let (location, left) = panel.ancestor(0).unwrap();
            assert_eq!((location.path, left), (PathBuf::from("/root"), OsString::from("a")));
            let (location, left) = panel.ancestor(1).unwrap();
            assert_eq!((location.path, left), (PathBuf::from("/root/a"), OsString::from("b")));
        }

        #[test]
        fn lands_on_an_exact_name() {
            let mut panel = panel_at("/root");
            let exact = OsStr::from_bytes(b"a\xff");
            let entries =
                vec![Entry::from_os(OsStr::new("b"), EntryKind::File, 1), Entry::from_os(exact, EntryKind::File, 1)];
            panel.listed(SortedListing::new(entries, Order::default()), &mut IdCounter::new(), Some(exact)).unwrap();
            let view = panel.view(None, None);
            let cursor = view.cursor.unwrap();
            assert_eq!(view.rows.entries[cursor.index as usize].name, "a\u{FFFD}");
        }

        #[test]
        fn going_up_from_a_lossy_folder_lands_on_it() {
            let exact = OsString::from_vec(b"a\xff".to_vec());
            let mut panel = panel_at("/root");
            panel.location.path = PathBuf::from("/root").join(&exact).join("b");
            let (location, left) = panel.ancestor(1).unwrap();
            assert_eq!(location.path, PathBuf::from("/root").join(&exact));
            assert_eq!(left, OsString::from("b"));
            let (location, left) = panel.ancestor(0).unwrap();
            assert_eq!((location.path, left.as_os_str()), (PathBuf::from("/root"), exact.as_os_str()));
            let mut above = panel_at("/root");
            let entries = vec![
                Entry::from_os(OsStr::new("z"), EntryKind::Folder, 0),
                Entry::from_os(&exact, EntryKind::Folder, 0),
            ];
            above.listed(SortedListing::new(entries, Order::default()), &mut IdCounter::new(), Some(&left)).unwrap();
            let view = above.view(None, None);
            assert_eq!(view.rows.entries[view.cursor.unwrap().index as usize].name, "a\u{FFFD}");
        }

        #[test]
        fn the_left_folder_is_asked_for_once() {
            let mut panel = panel_at("/root/a");
            panel.land_on(OsString::from("x"));
            assert_eq!(panel.take_land_on(), Some(OsString::from("x")));
            assert_eq!(panel.take_land_on(), None);
        }

        #[test]
        fn holding_next_past_the_window_shifts_it() {
            let mut panel = numbered(200);
            for _ in 0..64 {
                panel.move_cursor(&CursorMove::Next).unwrap();
            }
            let view = panel.view(None, None);
            assert_eq!((view.rows.first, view.rows.entries.len()), (1, 64));
            assert_eq!(view.cursor.map(|at| at.index), Some(64));
            assert!(view.rows.entries.iter().any(|row| Some(row.id) == view.cursor.map(|at| at.entry)));
        }

        #[test]
        fn page_down_moves_by_the_window_less_one() {
            let mut panel = numbered(200);
            panel.move_cursor(&CursorMove::PageDown).unwrap();
            assert_eq!(cursor_index(&panel), Some(63));
            panel.move_cursor(&CursorMove::PageDown).unwrap();
            assert_eq!(cursor_index(&panel), Some(126));
            assert_eq!(panel.view(None, None).rows.first, 63);
            panel.move_cursor(&CursorMove::PageUp).unwrap();
            assert_eq!(cursor_index(&panel), Some(63));
            assert_eq!(panel.view(None, None).rows.first, 63);
        }

        #[test]
        fn a_window_of_one_row_pages_by_one() {
            let mut panel = numbered(5);
            panel.show_rows(0, 1);
            panel.move_cursor(&CursorMove::PageDown).unwrap();
            assert_eq!(cursor_index(&panel), Some(1));
        }

        #[test]
        fn show_rows_sets_the_window_and_leaves_the_cursor() {
            let mut panel = numbered(100);
            panel.show_rows(50, 10);
            let view = panel.view(None, None);
            assert_eq!((view.rows.first, view.rows.entries.len(), view.total), (50, 10, 100));
            assert_eq!(view.rows.entries[0].name, "f00050");
            assert_eq!(view.cursor.map(|at| at.index), Some(0));
        }

        #[test]
        fn the_cursor_index_matches_its_row() {
            let mut panel = sample();
            panel.move_cursor(&CursorMove::Last).unwrap();
            let view = panel.view(None, None);
            let at = view.cursor.unwrap();
            assert_eq!(at.index, 2);
            assert_eq!(view.rows.entries[2].id, at.entry);
        }

        #[test]
        fn selected_counts_the_selection() {
            let mut panel = numbered(100);
            panel.show_rows(90, 5);
            let (far, near) = (id_of_at(&panel, 0), id_of_at(&panel, 91));
            panel.toggle_select(far).unwrap();
            panel.toggle_select(near).unwrap();
            let view = panel.view(None, None);
            assert_eq!(view.selected, 2);
            assert_eq!(view.rows.entries.iter().filter(|row| row.selected).count(), 1);
        }

        #[test]
        fn a_new_listing_puts_the_window_on_the_cursor_and_keeps_its_size() {
            let mut panel = numbered(300);
            panel.show_rows(100, 32);
            panel
                .listed(
                    SortedListing::new(vec![Entry::new("x", EntryKind::File, 1)], Order::default()),
                    &mut IdCounter::starting_at(10_000),
                    None,
                )
                .unwrap();
            assert_eq!((panel.window().first, panel.window().count), (0, 32));
        }

        #[test]
        fn a_new_panel_is_loading() {
            let view = panel_at("/root").view(None, None);
            assert_eq!(view.listing, ListingState::Loading);
            assert_eq!(view.status, core_text(PANEL_LOADING));
        }

        #[test]
        fn lists_folders_first_and_gives_fresh_ids() {
            let mut ids = IdCounter::new();
            let mut panel = panel_at("/root");
            panel
                .listed(
                    SortedListing::new(
                        vec![Entry::new("b", EntryKind::File, 7), Entry::new("a", EntryKind::Folder, 0)],
                        Order::default(),
                    ),
                    &mut ids,
                    None,
                )
                .unwrap();
            let view = panel.view(None, None);
            assert_eq!(view.listing, ListingState::Ready);
            let found: Vec<_> = view.rows.entries.iter().map(|e| (e.name.as_str(), e.size)).collect();
            assert_eq!(found, [("a", SizeView::Unknown), ("b", SizeView::Bytes { bytes: ByteSize::new(7) })]);
            assert_eq!(view.cursor, Some(CursorAt { entry: view.rows.entries[0].id, index: 0 }));

            panel
                .listed(SortedListing::new(vec![Entry::new("c", EntryKind::File, 1)], Order::default()), &mut ids, None)
                .unwrap();
            let again = panel.view(None, None);
            assert!(again.rows.entries[0].id > view.rows.entries[1].id);
            assert_eq!(again.selected, 0);
            assert_eq!(
                again.status,
                core_text(PANEL_SUMMARY).with("count", TextArg::Count(1)).with("selected", TextArg::Count(0))
            );
        }

        #[test]
        fn moves_the_cursor_to_an_entry_and_by_steps() {
            let mut panel = sample();
            assert_eq!(cursor_name(&panel).as_deref(), Some("docs"));
            panel.move_cursor(&CursorMove::Next).unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some("a.link"));
            panel.move_cursor(&CursorMove::Last).unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some("b.txt"));
            panel.move_cursor(&CursorMove::Previous).unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some("a.link"));
            panel.move_cursor(&CursorMove::First).unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some("docs"));
            let to = CursorMove::To { entry: id_of(&panel, "b.txt") };
            panel.move_cursor(&to).unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some("b.txt"));
        }

        #[test]
        fn toggles_the_selection_and_keeps_it_in_listing_order() {
            let mut panel = sample();
            let (docs, file) = (id_of(&panel, "docs"), id_of(&panel, "b.txt"));
            panel.toggle_select(file).unwrap();
            panel.toggle_select(docs).unwrap();
            assert_eq!(panel.view(None, None).selected, 2);
            assert_eq!(panel.view(None, None).status, at_least(3, 2, 7));
            panel.toggle_select(docs).unwrap();
            assert_eq!(panel.view(None, None).selected, 1);
        }

        #[test]
        fn the_target_holds_the_cursor_and_the_selection() {
            let mut panel = sample();
            panel.toggle_select(id_of(&panel, "b.txt")).unwrap();
            let target = panel.target(PanelId::Right, &panel.location().clone());
            assert_eq!(target.panel, PanelId::Right);
            assert_eq!(target.folder, Location { zone: zone(), path: "/root".into() });
            let cursor = target.cursor.unwrap();
            assert_eq!((cursor.name.as_str(), cursor.kind, cursor.size), ("docs", EntryKind::Folder, None));
            assert_eq!(cursor.location.path, PathBuf::from("/root/docs"));
            let selected = &target.selected;
            assert_eq!(selected.len(), 1);
            assert_eq!((selected[0].name.as_str(), selected[0].size), ("b.txt", Some(ByteSize::new(7))));
            assert_eq!(selected[0].location.path, PathBuf::from("/root/b.txt"));
        }

        #[test]
        fn opening_a_folder_gives_its_location() {
            let panel = sample();
            let folder = panel.folder_of(id_of(&panel, "docs")).unwrap();
            assert_eq!(folder, Location { zone: zone(), path: "/root/docs".into() });
        }

        #[test]
        fn path_view_names_the_folders_from_the_root() {
            assert_eq!(panel_at("/root").view(None, None).folder.segments, Vec::<String>::new());
            assert_eq!(panel_at("/root/a/b").view(None, None).folder.segments, ["a", "b"]);
        }

        #[test]
        fn the_path_of_the_home_folder_starts_at_home() {
            let folder = panel_at("/root/Users/me").view(None, Some(&home())).folder;
            assert_eq!(folder, PathView { segments: vec!["Users".into(), "me".into()], start: home_start() });
        }

        #[test]
        fn the_path_below_home_starts_at_home_and_keeps_its_depth_from_the_root() {
            let panel = panel_at("/root/Users/me/docs/old");
            let folder = panel.view(None, Some(&home())).folder;
            assert_eq!(folder.segments, ["Users", "me", "docs", "old"]);
            assert_eq!(folder.start, home_start());
            assert_eq!(panel.depth(), 4);
            assert_eq!(panel.ancestor(1).unwrap().0.path, PathBuf::from("/root/Users"));
        }

        #[test]
        fn the_parent_of_heading_is_above_the_folder_shown_when_nothing_is_pending() {
            let (location, left) = panel_at("/root/a/b").parent_of_heading().unwrap();
            assert_eq!((location.path, left), (PathBuf::from("/root/a"), OsString::from("b")));
        }

        #[test]
        fn the_parent_of_heading_is_above_the_pending_folder() {
            let mut panel = panel_at("/root/a/b");
            panel.begin(pending_at("/root/a", Arrival::Up { left: "b".into() }));
            let (location, left) = panel.parent_of_heading().unwrap();
            assert_eq!((location.zone, location.path, left), (zone(), PathBuf::from("/root"), OsString::from("a")));
            assert_eq!(panel.ancestor(1).unwrap().0.path, PathBuf::from("/root/a"));
        }

        #[test]
        fn the_parent_of_heading_counts_a_pending_folder_by_its_own_zone() {
            let mut panel = panel_at("/root/a/b");
            let other = Location { zone: ZoneId::new(2), path: "/vol/x/y".into() };
            panel.begin(Pending { location: other, root: "/vol".into(), arrival: Arrival::Opened });
            let (location, left) = panel.parent_of_heading().unwrap();
            assert_eq!(
                (location.zone, location.path, left),
                (ZoneId::new(2), PathBuf::from("/vol/x"), OsString::from("y"))
            );
        }

        #[test]
        fn the_parent_of_heading_is_above_the_folder_shown_while_it_is_listed_again() {
            let mut panel = panel_at("/root/a/b");
            panel.begin(pending_at("/root/a/b", Arrival::AskedAgain));
            let (location, left) = panel.parent_of_heading().unwrap();
            assert_eq!((location.path, left), (PathBuf::from("/root/a"), OsString::from("b")));
        }

        #[test]
        fn a_panel_heads_to_its_pending_folder_else_to_its_own() {
            let mut panel = listed(vec![Entry::new("docs", EntryKind::Folder, 0)]);
            assert_eq!(panel.heading_to().path, PathBuf::from("/root"));
            panel.begin(pending_at("/root/docs", Arrival::Opened));
            assert_eq!(panel.heading_to().path, PathBuf::from("/root/docs"));
        }

        #[test]
        fn the_view_carries_the_zone_and_its_space() {
            let space = Space { free: ByteSize::new(1), total: ByteSize::new(2) };
            let view = panel_at("/root").view(Some(space), None);
            assert_eq!((view.zone, view.space), (zone(), Some(space)));
        }

        #[test]
        fn a_panel_moved_home_says_why_until_the_next_command() {
            let mut panel = Panel::moved_home(Location { zone: zone(), path: "/root".into() }, "/root".into());
            assert_eq!(panel.view(None, None).status, core_text(PANEL_LOADING));
            panel
                .listed(
                    SortedListing::new(vec![Entry::new("a", EntryKind::File, 1)], Order::default()),
                    &mut IdCounter::new(),
                    None,
                )
                .unwrap();
            assert_eq!(panel.view(None, None).status, core_text(PANEL_ZONE_GONE));
            panel.move_cursor(&CursorMove::First).unwrap();
            assert_eq!(
                panel.view(None, None).status,
                core_text(PANEL_SUMMARY).with("count", TextArg::Count(1)).with("selected", TextArg::Count(0))
            );
        }

        #[test]
        fn the_panels_hold_two_panels_and_the_focus() {
            let mut panels = Panels::new(panel_at("/root/l"), panel_at("/root/r"));
            assert_eq!(panels.active(), PanelId::Left);
            panels.set_active(PanelId::Right);
            assert_eq!(panels.active(), PanelId::Right);
            assert_eq!(panels.get(PanelId::Left).view(None, None).folder.segments, ["l"]);
            panels.get_mut(PanelId::Right).failed(SourceError::Gone);
            assert_eq!(panels.get(PanelId::Right).view(None, None).listing, ListingState::Failed);
            assert_eq!(panels.get(PanelId::Left).view(None, None).listing, ListingState::Loading);
        }

        #[test]
        fn select_all_takes_every_row_but_the_parent() {
            let mut panel = pictures();
            request(&mut panel, &SelectRequest::All);
            assert_eq!(selected_names(&panel), ["old.txt", "a.jpg", "b.jpg", "c.txt"]);
        }

        #[test]
        fn none_clears_the_selection() {
            let mut panel = pictures();
            request(&mut panel, &SelectRequest::All);
            request(&mut panel, &SelectRequest::None);
            assert_eq!(panel.view(None, None).selected, 0);
        }

        #[test]
        fn invert_flips_files_and_folders() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Add, "*.jpg");
            request(&mut panel, &SelectRequest::Invert);
            assert_eq!(selected_names(&panel), ["old.txt", "c.txt"]);
        }

        #[test]
        fn same_extension_adds_the_files_of_the_cursors_extension_case_ignored() {
            let mut panel = extensions();
            cursor_at(&mut panel, 2);
            request(&mut panel, &SelectRequest::SameExtension);
            assert_eq!(selected_names(&panel), ["a.jpg", "B.JPG"]);
        }

        #[test]
        fn a_sweep_down_marks_the_row_it_leaves() {
            let mut panel = pictures();
            cursor_at(&mut panel, 2);
            request(&mut panel, &SelectRequest::Sweep { to: CursorMove::Next });
            assert_eq!(selected_names(&panel), ["a.jpg"]);
            assert_eq!(panel.cursor_entry().map(|view| view.name.as_str()), Some("b.jpg"));
        }

        #[test]
        fn a_sweep_up_marks_the_row_it_leaves() {
            let mut panel = pictures();
            cursor_at(&mut panel, 3);
            request(&mut panel, &SelectRequest::Sweep { to: CursorMove::Previous });
            assert_eq!(selected_names(&panel), ["b.jpg"]);
            assert_eq!(panel.cursor_entry().map(|view| view.name.as_str()), Some("a.jpg"));
        }

        #[test]
        fn a_page_sweep_gives_every_row_it_leaves_the_first_rows_opposite_state() {
            let mut panel = pictures();
            panel.show_rows(0, 3);
            cursor_at(&mut panel, 1);
            request(&mut panel, &SelectRequest::Sweep { to: CursorMove::PageDown });
            assert_eq!(selected_names(&panel), ["old.txt", "a.jpg"]);
        }

        #[test]
        fn a_sweep_on_the_last_row_toggles_it() {
            let mut panel = pictures();
            cursor_at(&mut panel, 4);
            request(&mut panel, &SelectRequest::Sweep { to: CursorMove::Next });
            assert_eq!(selected_names(&panel), ["c.txt"]);
            request(&mut panel, &SelectRequest::Sweep { to: CursorMove::Next });
            assert_eq!(panel.view(None, None).selected, 0);
        }

        #[test]
        fn a_refresh_keeps_the_selected_names_but_the_finished() {
            let mut panel = pictures();
            cursor_at(&mut panel, 1);
            let (a, b) = (id_of(&panel, "a.jpg"), id_of(&panel, "b.jpg"));
            request(&mut panel, &SelectRequest::Toggle { entry: a });
            request(&mut panel, &SelectRequest::Toggle { entry: b });
            let finished = Keep::AllBut(vec![OsString::from("a.jpg")]);
            panel.begin(pending_at("/root/a", Arrival::Refreshed { keep: finished }));
            assert!(panel.arrive().is_some());
            assert_eq!(panel.reselect, [OsString::from("b.jpg")]);
        }

        /// `pictures()` with the cursor on the row `cursor` and two rows shown from `first`, listed again as `arrival` with
        /// the files `names`.
        fn listed_again(cursor: usize, first: u32, arrival: Arrival, names: &[&str]) -> Panel {
            let mut panel = pictures();
            cursor_at(&mut panel, cursor);
            panel.show_rows(first, 2);
            panel.begin(pending_at("/root/a", arrival));
            assert!(panel.arrive().is_some());
            let entries = names.iter().map(|name| Entry::new(*name, EntryKind::File, 1)).collect();
            let land_on = panel.take_land_on();
            let listing = SortedListing::new(entries, Order::default());
            panel.listed(listing, &mut IdCounter::starting_at(100), land_on.as_deref()).unwrap();
            panel
        }

        #[test]
        fn a_folder_listed_again_keeps_the_rows_shown() {
            let all = ["a.jpg", "b.jpg", "c.txt", "old.txt"];
            let arrivals = || [Arrival::AnswersAgain, Arrival::AskedAgain, Arrival::Refreshed { keep: Keep::None }];
            // The rows: the parent's, then four. The cursor, the window's first row, the new names and the first row then.
            let rows: [(usize, u32, &[&str], u32); 5] = [
                (0, 3, &all, 3),
                (4, 3, &all, 3),
                // Fewer rows than the window ended at: the last full page.
                (0, 3, &["a.jpg", "b.jpg"], 1),
                (0, 4, &["a.jpg"], 0),
                // The cursor was shown, and the new rows before it would move it out.
                (2, 1, &["0.txt", "1.txt", "2.txt", "a.jpg"], 3),
            ];
            for (cursor, first, names, expected) in rows {
                for arrival in arrivals() {
                    let panel = listed_again(cursor, first, arrival, names);
                    assert_eq!(panel.window(), Window { first: expected, count: 2 }, "{cursor} {first} {names:?}");
                }
            }
        }

        #[test]
        fn the_rows_shown_follow_the_item_a_run_lands_on() {
            // The cursor is on the first row, scrolled out of sight. The name asked for and the window's first row then.
            let rows = [("a.jpg", 1), ("d.txt", 4), ("gone.txt", 2)];
            for (name, expected) in rows {
                let mut panel = pictures();
                panel.show_rows(2, 2);
                panel.begin(pending_at("/root/a", Arrival::Refreshed { keep: Keep::None }));
                panel.land_on(name.into());
                assert!(panel.arrive().is_some());
                let names = ["a.jpg", "b.jpg", "c.txt", "c2.txt", "d.txt"];
                let entries = names.map(|name| Entry::new(name, EntryKind::File, 1)).to_vec();
                let land_on = panel.take_land_on();
                let listing = SortedListing::new(entries, Order::default());
                panel.listed(listing, &mut IdCounter::starting_at(100), land_on.as_deref()).unwrap();
                assert_eq!(panel.window(), Window { first: expected, count: 2 }, "{name}");
            }
        }

        #[test]
        fn a_cursor_moved_while_a_panel_is_listed_again_stays_where_it_was_put() {
            let mut panel = pictures();
            panel.land_on("a.jpg".into());
            panel.begin(pending_at("/root/a", Arrival::AnswersAgain));
            cursor_at(&mut panel, 3);
            let under = cursor_name(&panel).map(OsString::from);
            assert!(panel.arrive().is_some());
            assert_eq!(panel.take_land_on(), under);
        }

        #[test]
        fn a_panel_listed_again_by_size_has_its_counted_folders_in_their_places() {
            let mut panel = three_folders();
            for (name, bytes) in [("c", 1), ("d", 9)] {
                let size = SizeView::Counted { bytes: ByteSize::new(bytes), partial: false };
                panel.set_size(id_of(&panel, name), size);
            }
            let folders = || ["c", "d", "e"].map(|name| Entry::new(name, EntryKind::Folder, 0)).to_vec();
            let by_size = Order {
                sort: commander_core::Sort { key: SortKey::Size, direction: commander_core::SortDirection::Descending },
                ..Order::default()
            };
            let names = |panel: &Panel| -> Vec<String> {
                panel.view(None, None).rows.entries.into_iter().skip(1).map(|entry| entry.name).collect()
            };

            // A run may have changed what is in them: nothing is kept.
            panel.begin(pending_at("/root/a", Arrival::Refreshed { keep: Keep::None }));
            assert_eq!(panel.kept_sizes(), BTreeMap::new());

            for arrival in [Arrival::AnswersAgain, Arrival::AskedAgain] {
                panel.begin(pending_at("/root/a", arrival));
                // Asked by name first, and by size while it is listed.
                let listing = SortedListing::with_sizes(folders(), Order::default(), panel.kept_sizes());
                assert!(panel.arrive().is_some());
                panel.listed(listing.reordered(by_size), &mut IdCounter::new(), None).unwrap();

                assert_eq!(names(&panel), ["d", "c", "e"]);
                assert_eq!(size_of(&panel, "d"), SizeView::Counted { bytes: ByteSize::new(9), partial: false });
            }
        }

        #[test]
        fn an_empty_folder_is_stale_too_once_its_zone_is_silent() {
            let mut panel = listed(Vec::new());
            assert!(!panel.view(None, None).stale);
            panel.fell_silent();
            assert!(panel.view(None, None).stale);
        }

        #[test]
        fn a_failed_open_of_the_users_gives_a_panel_that_gave_up_a_new_try() {
            for error in [SourceError::NotAnswering, SourceError::NotFound] {
                let mut panel = pictures();
                panel.give_up();
                panel.begin(pending_at("/root/a/old", Arrival::Opened));

                panel.miss(error);

                assert!(panel.abandon().is_some() && panel.is_stale() && panel.waits_for_its_zone(), "{error:?}");
            }
        }

        #[test]
        fn a_folder_whose_zone_answers_again_keeps_the_cursor_and_all_that_is_selected() {
            let mut panel = pictures();
            request(&mut panel, &SelectRequest::All);
            let selected: Vec<_> = selected_names(&panel).into_iter().map(OsString::from).collect();
            cursor_at(&mut panel, 1);
            let under = cursor_name(&panel).map(OsString::from);

            panel.begin(pending_at("/root/a", Arrival::AnswersAgain));
            assert!(panel.arrive().is_some());

            assert_eq!(panel.reselect, selected);
            assert_eq!(panel.take_land_on(), under);
        }

        #[test]
        fn restore_adds_the_kept_names_still_listed() {
            let mut panel = pictures();
            let kept = [OsString::from("a.jpg"), OsString::from("gone.txt"), OsString::from("c.txt")];
            panel.select(&SelectRequest::Restore, &kept).unwrap();
            assert_eq!(selected_names(&panel), ["a.jpg", "c.txt"]);
        }

        #[test]
        fn every_request_refreshes_the_summary() {
            let mut panel = pictures();
            request(&mut panel, &SelectRequest::All);
            assert_eq!(panel.view(None, None).status, at_least(4, 4, 6));
            request(&mut panel, &SelectRequest::None);
            assert_eq!(panel.view(None, None).status, summary(4, 0));
        }
    }
}
