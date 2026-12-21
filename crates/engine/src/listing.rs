//! A panel's listing: one thread per listing, a new one cancels the old.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    CancelToken, CommandError, Event, HISTORY_GONE, Location, Order, PanelId, SortKey, SourceError, Text, ZoneKey,
    ZoneState, core_text,
};

use crate::engine::Inner;
use crate::last_listing::LastListing;
use crate::lists::apply_waiting;
use crate::navigation;
use crate::navigation::go_to::{GoneToFailure, Typed};
use crate::navigation::history::Missed;
use crate::panels::{Panel, Pending, SortedListing};
use crate::sizes::cancel_sizings;
use crate::sorting::{SortJob, finish_sort, prepare_sort};
use crate::state::State;
use crate::zones::ZoneTable;

/// The name of every listing thread.
const THREAD_NAME: &str = "commander-listing";

/// Why a panel comes to a folder: the user asked, or its zone is gone or answers again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Arrival {
    /// A command opened the folder.
    Opened,
    /// A command went up from the folder `left`: the cursor lands on it.
    Up {
        /// The name of the folder that was left.
        left: OsString,
    },
    /// Back along the panel's history; the cursor lands on `land_on` (the folder left, when it is in this one).
    Back {
        /// The name the cursor lands on; none: as `Opened`.
        land_on: Option<OsString>,
    },
    /// Forward along the panel's history; as `Back`.
    Forward {
        /// The name the cursor lands on; none: as `Opened`.
        land_on: Option<OsString>,
    },
    /// The other panel follows a linked open: as `Opened` everywhere (history, the user's asker).
    Linked,
    /// A picker's item is opened: as `Opened` everywhere (history, the recent folders, the user's asker).
    Picked,
    /// Go to folder lists the path typed as `text`: as `Opened` everywhere; a failure may list the parent or ask again
    /// (`navigation::go_to::gone_to_failed`).
    GoneTo {
        /// What was typed, shown again when the dialog is asked again.
        text: String,
    },
    /// The panel's zone is gone and the panel is moved home.
    ZoneGone,
    /// An operation's or a program's end lists the folder again: the cursor stays on its entry's name (unless the
    /// operation names one to land on); the selection as `keep` says.
    Refreshed {
        /// What stays selected.
        keep: Keep,
    },
    /// The zone answers again: as `Refreshed`, all that is selected kept.
    AnswersAgain,
    /// The zone answers again, and the panel shows its last listing in place of the folder the user asked for: that
    /// one is opened now, as the one try by itself.
    AnswersAsked {
        /// The name the cursor lands on; none: the first row.
        land_on: Option<OsString>,
    },
    /// The user lists the stale folder again: as `AnswersAgain`, but the one try by itself is neither used nor given.
    AskedAgain,
    /// The start lists a panel's kept folder: a folder that is not there (`NotFound`, `NotAFolder`) tries its parent,
    /// up to the zone's root, then the home folder. Not the user's: no history.
    Restored,
}

impl Arrival {
    /// Whether a command of the user's began it.
    pub(crate) fn is_users(&self) -> bool {
        matches!(
            self,
            Self::Opened
                | Self::Linked
                | Self::Picked
                | Self::GoneTo { .. }
                | Self::Up { .. }
                | Self::Back { .. }
                | Self::Forward { .. }
                | Self::AskedAgain
        )
    }

    /// Whether it lists the folder that the panel shows already.
    pub(crate) fn is_in_place(&self) -> bool {
        matches!(self, Self::Refreshed { .. } | Self::AnswersAgain | Self::AskedAgain)
    }
}

/// What a folder listed again after a run keeps selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Keep {
    /// Nothing: the run completed cleanly.
    None,
    /// Every selected name still listed but these (the items the run finished).
    AllBut(Vec<OsString>),
}

impl Keep {
    /// What stays after both of two runs.
    fn and(self, later: Keep) -> Keep {
        match (self, later) {
            (Keep::AllBut(mut one), Keep::AllBut(other)) => {
                one.extend(other);
                Keep::AllBut(one)
            }
            _ => Keep::None,
        }
    }
}

/// How the folder a panel shows is listed again after a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refresh {
    /// What stays selected.
    pub(crate) keep: Keep,
    /// The name the cursor lands on; none: it stays on its entry's.
    pub(crate) land_on: Option<OsString>,
}

impl Refresh {
    /// The refresh of two runs that ended one after the other.
    pub(crate) fn and(self, later: Refresh) -> Refresh {
        Refresh { keep: self.keep.and(later.keep), land_on: later.land_on.or(self.land_on) }
    }
}

/// A listing that is prepared (`prepare_listing`), for `spawn_prepared` once the lock is released.
#[derive(Debug)]
pub(crate) struct Prepared {
    panel: PanelId,
    folder: PathBuf,
    key: ZoneKey,
    cancel: CancelToken,
    /// The text of a path that the user typed: the disk is asked what the folder really is before it is listed.
    typed: Option<String>,
}

impl Prepared {
    /// Of a path that is the real one: the disk was asked already.
    pub(crate) fn resolved(self) -> Self {
        Self { typed: None, ..self }
    }
}

/// `prepare_listing` with what `spawn_prepared` needs; `None` when the zone is gone.
pub(crate) fn prepare(state: &mut State, panel: PanelId, location: Location, arrival: Arrival) -> Option<Prepared> {
    try_prepare(state, panel, location, arrival).ok()
}

/// `prepare`, with `prepare_listing`'s refusal.
pub(crate) fn try_prepare(
    state: &mut State,
    panel: PanelId,
    location: Location,
    arrival: Arrival,
) -> Result<Prepared, CommandError> {
    let typed = if let Arrival::GoneTo { text } = &arrival { Some(text.clone()) } else { None };
    let (key, cancel) = prepare_listing(state, panel, &location, arrival)?;
    Ok(Prepared { panel, folder: location.path, key, cancel, typed })
}

/// Starts a prepared listing, of a typed path once the disk said its real one (`navigation::go_to::spawn_typed`). One
/// that cannot start shows its panel failed.
pub(crate) fn spawn_prepared(inner: &Arc<Inner>, prepared: Prepared) {
    let Prepared { panel, folder, key, cancel, typed } = prepared;
    match typed {
        Some(text) => navigation::go_to::spawn_typed(inner, Typed { panel, folder, key, cancel, text }),
        None => drop(spawn_listing(inner, panel, folder, &key, &cancel)),
    }
}

/// Under the state lock, at the end of a run that may have changed the folders `is_changed` says: `panel` lists its
/// folder again as `refresh` says. One that the user is opening another folder in goes on opening it: that listing
/// begins again when its own folder is a changed one, and the folder shown is listed again only if the open fails. So
/// does one whose rows stand in for a folder that its zone's answer will list. The user's own listing of the folder
/// shown begins anew, as it may have read the folder before the change.
pub(crate) fn prepare_refresh(
    state: &mut State,
    panel: PanelId,
    refresh: Refresh,
    is_changed: &dyn Fn(&ZoneTable, &Location) -> bool,
) -> Option<Prepared> {
    let shown = state.panels.get(panel);
    let folder = shown.location().clone();
    let opening = shown.user_open().filter(|(location, _)| *location != folder);
    if let Some((location, arrival)) = opening {
        if is_changed(&state.zones, &folder) {
            state.panels.get_mut(panel).put_off(refresh);
        }
        if !is_changed(&state.zones, &location) {
            return None;
        }
        return prepare(state, panel, location, arrival);
    }
    if !is_changed(&state.zones, &folder) {
        return None;
    }
    let refresh = state.panels.get_mut(panel).refreshed_by(refresh)?;
    list_again(state, panel, folder, refresh)
}

/// Under the state lock: the folder a panel shows is to be listed again. `None` when its zone is gone: the panel was
/// moved home already, and there is nothing to list again.
fn list_again(state: &mut State, panel: PanelId, folder: Location, refresh: Refresh) -> Option<Prepared> {
    let arrival = Arrival::Refreshed { keep: refresh.keep };
    let prepared = prepare(state, panel, folder, arrival)?;
    // After the listing is prepared, which may make the panel anew.
    if let Some(name) = refresh.land_on {
        state.panels.get_mut(panel).land_on(name);
    }
    Some(prepared)
}

/// Under the state lock, at a look at the zones that found the panel's zone there: a panel whose zone does not answer
/// is not current from now on, and one that waited for its zone lists its folder again now that it answers, or the
/// one the user asked for when its rows only stand in for that (`Panel::awaited`). It is asked of the state, not of a
/// change seen, as the zone may answer before the listing it refused has reached its panel. A listing under way goes
/// on, also the user's of another folder: its end asks for the next look.
pub(crate) fn prepare_answered(state: &mut State, panel: PanelId) -> Option<Prepared> {
    let shown = state.panels.get_mut(panel);
    let folder = shown.location().clone();
    match state.zones.info(folder.zone)?.state {
        ZoneState::NotAnswering => shown.fell_silent(),
        ZoneState::Ready if shown.waits_for_its_zone() && !state.listings.contains_key(&panel) => {
            let (awaited, arrival) = shown.awaited();
            return prepare(state, panel, awaited, arrival);
        }
        _ => {}
    }
    None
}

/// Lists the folder `panel` shows again when its rows are not current and `depth` is the folder's own in its path; nothing
/// otherwise, and nothing while a listing of the panel runs.
pub(crate) fn list_stale_again(inner: &Arc<Inner>, panel: PanelId, depth: u32) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    let shown = state.panels.get(panel);
    let is_asked = shown.is_stale() && usize::try_from(depth) == Ok(shown.depth());
    if state.shut_down || !is_asked || state.listings.contains_key(&panel) {
        return Ok(());
    }
    let folder = shown.location().clone();
    let prepared = prepare(&mut state, panel, folder, Arrival::AskedAgain);
    drop(state);
    inner.send_events();
    if let Some(prepared) = prepared {
        spawn_prepared(inner, prepared);
    }
    Ok(())
}

/// Cancels the panel's running listing, shows the panel `Loading` and lists `location` on a thread; the result is
/// stored and published unless the listing was cancelled meanwhile. After shutdown nothing starts.
pub(crate) fn start_listing(
    inner: &Arc<Inner>,
    panel: PanelId,
    location: Location,
    arrival: Arrival,
) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let (key, cancel) = prepare_listing(&mut state, panel, &location, arrival)?;
    drop(state);
    inner.send_events();
    spawn_listing(inner, panel, location.path, &key, &cancel).map_err(|_| CommandError::Internal)
}

/// The key and the root of the zone `location` is in, when an open may start there: `UnknownZone` for a zone that is
/// gone, `Source(Leaving)` and the like for one that is closed.
pub(crate) fn zone_to_open(state: &State, location: &Location) -> Result<(ZoneKey, PathBuf), CommandError> {
    let info = state.zones.info(location.zone).ok_or(CommandError::UnknownZone { zone: location.zone })?;
    if let Some(error) = state.zones.closed(location.zone) {
        return Err(CommandError::Source(error));
    }
    Ok((info.key.clone(), info.root.clone()))
}

/// Under the state lock: once the zone is known (`UnknownZone` changes nothing) and not leaving (`Source(Leaving)`
/// changes nothing either), cancels the panel's sizings (their sizes go with the rows) and its running listing,
/// registers a new one and shows the panel `Loading` (`PanelChanged` queued): over its old listing when it has one and
/// the open is the user's, else at `location`.
/// The panel keeps the order asked. Returns the zone's key and the new listing's token, for `spawn_listing`.
pub(crate) fn prepare_listing(
    state: &mut State,
    panel: PanelId,
    location: &Location,
    arrival: Arrival,
) -> Result<(ZoneKey, CancelToken), CommandError> {
    let (key, root) = zone_to_open(state, location)?;
    cancel_sizings(state, panel);
    let cancel = CancelToken::new();
    if let Some(running) = state.listings.insert(panel, cancel.clone()) {
        running.cancel();
    }
    navigation::history::replaced(state, panel, &arrival);
    let shown = state.panels.get_mut(panel);
    if shown.is_ready() && arrival != Arrival::ZoneGone {
        shown.begin(Pending { location: location.clone(), root, arrival });
    } else {
        let (kept, asked, by) = (shown.window().count, shown.asked(), shown.asker_of(&arrival));
        let replaced = match arrival {
            Arrival::Opened
            | Arrival::Linked
            | Arrival::Picked
            | Arrival::GoneTo { .. }
            | Arrival::Refreshed { .. }
            | Arrival::AskedAgain
            | Arrival::Back { land_on: None }
            | Arrival::Forward { land_on: None } => Panel::loading(location.clone(), root),
            Arrival::AnswersAgain | Arrival::AnswersAsked { .. } => {
                // The panel is made anew, with no open pending to tell why when this fails.
                let mut loading = Panel::loading(location.clone(), root);
                loading.give_up();
                loading
            }
            Arrival::Up { left: land_on }
            | Arrival::Back { land_on: Some(land_on) }
            | Arrival::Forward { land_on: Some(land_on) } => {
                let mut loading = Panel::loading(location.clone(), root);
                loading.land_on(land_on);
                loading
            }
            Arrival::ZoneGone => Panel::moved_home(location.clone(), root),
            Arrival::Restored => Panel::loading(location.clone(), root).restoring(),
        };
        *shown = replaced.with_order(asked).with_filter(shown.filter_for(location)).listed_for(by);
        shown.show_rows(0, kept);
    }
    state.queue_panel(panel);
    Ok((key, cancel))
}

/// Lists `folder` of the zone `key` and sorts it by the order asked, on a thread, for a panel already shown `Loading`
/// with `cancel` registered; of a network zone it copies the entries, as its last listing. When the thread cannot
/// start, the panel shows the listing failed.
pub(crate) fn spawn_listing(
    inner: &Arc<Inner>,
    panel: PanelId,
    folder: PathBuf,
    key: &ZoneKey,
    cancel: &CancelToken,
) -> io::Result<()> {
    let source = inner.ports.zones.source(key);
    let worker = Arc::clone(inner);
    let (zone, token, opened) = (key.clone(), cancel.clone(), folder.clone());
    let spawned = inner.workers.spawn(THREAD_NAME, move || {
        let listed = match source {
            Some(source) => {
                // A source that panics ends its listing as failed, so the panel never stays `Loading`.
                catch_unwind(AssertUnwindSafe(|| {
                    let mut entries = Vec::new();
                    let reading = worker.readers.enter(&zone);
                    if token.is_cancelled() {
                        return Err(SourceError::Cancelled);
                    }
                    source.list(&folder, &token, &mut entries)?;
                    drop(reading);
                    let (asked, sizes, is_network) = {
                        let state = worker.state.lock_lenient();
                        let shown = state.panels.get(panel);
                        (shown.asked(), shown.kept_sizes(), state.zones.is_network(shown.heading_to().zone))
                    };
                    let last =
                        is_network.then(|| Arc::new(LastListing { folder: folder.clone(), entries: entries.clone() }));
                    Ok((SortedListing::with_sizes(entries, asked, sizes), last))
                }))
                .unwrap_or(Err(SourceError::Failed))
            }
            None => Err(SourceError::Gone),
        };
        let (listed, last) = match listed {
            Ok((listing, last)) => (Ok(listing), last),
            Err(error) => (Err(error), None),
        };
        finish(&worker, panel, &folder, &zone, &token, listed, last.as_ref());
    });
    if spawned.is_err() {
        finish(inner, panel, &opened, key, cancel, Err(SourceError::Failed), None);
    }
    spawned
}

/// What `end_listing` did, or what it needs compared before it can end the listing.
#[derive(Debug)]
enum Step {
    /// The result is stored, its events queued; the open that failed leaves a folder to be listed again.
    Ended(Option<Prepared>),
    /// The listing was cancelled: nothing changed.
    Cancelled,
    /// The order asked changed: the listing is to be sorted by this one.
    Reorder(SortedListing, Order),
    /// The open failed over rows asked by size: the job gives their places.
    Sort(SourceError, SortJob),
    /// The zone opened anew does not answer: its last listing is to be put in the order asked, with the lock released.
    ShowLast(Arc<LastListing>, Order),
}

/// What was compared with the lock released since the last look at a listing that failed.
#[derive(Debug)]
enum Compared {
    Nothing,
    /// The places of the rows that stay.
    Rows(SortJob, Vec<u32>),
    /// The last listing of the zone, in an order that was asked.
    Last(Arc<LastListing>, SortedListing),
}

/// Stores the result of a listing of `folder` of `zone` in its panel, unless the listing was cancelled, and sends it;
/// then asks for a look at the zones and for the zone's space, neither of which the panel waits for. Every order is
/// compared with the lock released, before the result is stored. `last` is the same listing as its zone is to keep it.
/// A phone's folder that is not there (`NotFound`) takes its favourites with it, once the listing settled.
pub(crate) fn finish(
    inner: &Arc<Inner>,
    panel: PanelId,
    folder: &Path,
    zone: &ZoneKey,
    cancel: &CancelToken,
    listed: Result<SortedListing, SourceError>,
    last: Option<&Arc<LastListing>>,
) {
    let found_nothing = matches!(listed, Err(SourceError::NotFound));
    let Settled::Ended(again) = settle(inner, panel, cancel, listed, last) else {
        return;
    };
    if found_nothing {
        navigation::favourites::open_failed(inner, zone, folder);
    }
    navigation::kept::remember(inner);
    inner.zone_wakes.wake();
    inner.ports.zones.look_again(zone);
    if let Some(again) = again {
        spawn_prepared(inner, again);
    }
}

/// Under the state lock, as its zone is leaving: the listing of `panel`, whose token was replaced by `cancel`, ends as
/// one its zone refused, so the panel that was opening a folder there shows its old one and says why. Once the lock is
/// released; nothing of the zone is asked for. A listing begun meanwhile cancelled `cancel`, and wins.
pub(crate) fn end_as_leaving(inner: &Arc<Inner>, panel: PanelId, cancel: &CancelToken) {
    if let Settled::Ended(Some(again)) = settle(inner, panel, cancel, Err(SourceError::Leaving), None) {
        spawn_prepared(inner, again);
    }
}

/// How a listing was settled in its panel.
enum Settled {
    /// It was cancelled: nothing changed.
    Cancelled,
    /// It is stored; the listing to begin after it, if any.
    Ended(Option<Prepared>),
}

/// Ends the listing in its panel as `end_listing` says, the orders compared with the lock released, and sends the
/// events.
fn settle(
    inner: &Arc<Inner>,
    panel: PanelId,
    cancel: &CancelToken,
    mut listed: Result<SortedListing, SourceError>,
    last: Option<&Arc<LastListing>>,
) -> Settled {
    let mut compared = Compared::Nothing;
    let again = loop {
        let mut state = inner.state.lock_lenient();
        let was_linked = state.navigation.linked;
        let step = end_listing(&mut state, panel, cancel, listed, compared, last);
        navigation::both::menu_after(inner, &mut state, was_linked);
        drop(state);
        (listed, compared) = match step {
            Step::Ended(again) => break again,
            Step::Cancelled => return Settled::Cancelled,
            Step::Reorder(listing, order) => (Ok(listing.reordered(order)), Compared::Nothing),
            Step::Sort(error, job) => {
                let places = job.places();
                (Err(error), Compared::Rows(job, places))
            }
            Step::ShowLast(last, order) => {
                let listing = SortedListing::with_sizes(last.entries.clone(), order, BTreeMap::new());
                (Err(SourceError::NotAnswering), Compared::Last(last, listing))
            }
        };
    };
    inner.send_events();
    Settled::Ended(again)
}

/// Under the state lock: stores `listed` in its panel and queues the events, once it is in the order asked. An open
/// that failed keeps the rows it was to replace: by size they need a sort, as the sizing it cancelled did not put its
/// folders in their places, so the open stays pending until `compared` holds the newest one; then the panel and the
/// reason are queued together. An open of another zone that is not answered, or the user's in a panel without a
/// listing, shows the zone's last listing, if it has one. A listing that succeeds is kept as `last` from the moment
/// its panel shows it.
fn end_listing(
    state: &mut State,
    panel: PanelId,
    cancel: &CancelToken,
    listed: Result<SortedListing, SourceError>,
    compared: Compared,
    last: Option<&Arc<LastListing>>,
) -> Step {
    if cancel.is_cancelled() {
        return Step::Cancelled;
    }
    let shown = state.panels.get(panel);
    // A zone that went away meanwhile has no place in the table: what it listed cannot be shown.
    let is_gone = shown.pending_zone().is_some_and(|zone| state.zones.info(zone).is_none());
    let listed = match listed {
        Ok(_) | Err(SourceError::NotAnswering) if is_gone => Err(SourceError::Gone),
        settled => settled,
    };
    let asked = shown.asked();
    if matches!(listed, Err(SourceError::NotAnswering))
        && shown.opens_anew()
        && let Some(newest) = state.last_listings.get(&shown.heading_to().zone)
    {
        return match compared {
            Compared::Last(of, listing) if Arc::ptr_eq(&of, newest) && listing.order() == asked => {
                show_last(state, panel, &of, listing);
                Step::Ended(None)
            }
            _ => Step::ShowLast(Arc::clone(newest), asked),
        };
    }
    let by_size = shown.is_opening() && asked.sort.key == SortKey::Size;
    let sorted = match compared {
        Compared::Rows(job, places) if by_size && job.is_newest_of(shown) => Some((job, places)),
        _ => None,
    };
    let listed = match listed {
        Ok(listing) if listing.order() != asked => return Step::Reorder(listing, asked),
        Err(error) if by_size && sorted.is_none() => return Step::Sort(error, prepare_sort(state, panel)),
        settled => settled,
    };
    state.listings.remove(&panel);
    let shown = state.panels.get_mut(panel);
    if let Err(error) = &listed {
        shown.miss(*error);
    }
    match listed {
        Ok(listing) => {
            if let Some(arrived) = shown.arrive() {
                navigation::filters::arrived(shown, &arrived);
                navigation::history::arrived(state, panel, &arrived);
            }
            let shown = state.panels.get_mut(panel);
            let land_on = shown.take_land_on();
            if shown.listed(listing, &mut state.entry_ids, land_on.as_deref()).is_err() {
                shown.failed(SourceError::Failed);
            }
            let zone = shown.location().zone;
            if let Some(last) = last.filter(|_| state.zones.info(zone).is_some()) {
                state.last_listings.insert(zone, Arc::clone(last));
            }
            state.queue_panel(panel);
        }
        Err(error) => {
            if let Some(pending) = shown.abandon() {
                let unlinked = pending.arrival == Arrival::Linked
                    && navigation::both::follow_failed(state, &pending.location, error);
                let gone_to = match &pending.arrival {
                    Arrival::GoneTo { text } if matches!(error, SourceError::NotAFolder | SourceError::NotFound) => {
                        navigation::go_to::gone_to_failed(state, panel, &pending.location, text, error)
                    }
                    _ => None,
                };
                let reason = match &gone_to {
                    Some(_) => None,
                    None if unlinked => None,
                    None => Some(match navigation::history::missed(state, panel, &pending, error) {
                        // The next folder's listing ends the open.
                        Missed::Next(prepared) => return Step::Ended(Some(prepared)),
                        Missed::NoneLeft => core_text(HISTORY_GONE),
                        Missed::Other | Missed::Kept => Text::new(error.text()),
                    }),
                };
                if !sorted.is_some_and(|(job, places)| finish_sort(state, &job, &places)) {
                    state.queue_panel(panel);
                }
                // The parent's listing is the newer one: it wins over a refresh put off.
                if let Some(GoneToFailure::Parent(prepared)) = gone_to {
                    return Step::Ended(prepared);
                }
                if let Some(reason) = reason {
                    state.queue(Event::OpenFailed { panel, reason });
                }
                // A run ended meanwhile, and the folder the panel is left in may not be as it shows it.
                let shown = state.panels.get_mut(panel);
                let folder = shown.location().clone();
                if let Some(refresh) = shown.take_put_off()
                    && let Some(again) = list_again(state, panel, folder, refresh)
                {
                    // A list that waits is applied when that listing ends.
                    return Step::Ended(Some(again));
                }
            } else if let Some(next) = restored_next(state, panel, error) {
                // The next folder's listing ends the start's: the panel stays `Loading` until one is listed.
                return Step::Ended(Some(next));
            } else {
                let shown = state.panels.get_mut(panel);
                shown.failed(error);
                state.queue_panel(panel);
            }
        }
    }
    apply_waiting(state, panel);
    Step::Ended(None)
}

/// Under the state lock, as the start's listing of a kept folder failed with `error`: a folder that is not there
/// (`NotFound`, `NotAFolder`) gives way to its parent, up to its zone's root, then to the home folder on the startup
/// disk, unless that is the one that failed; each try is a listing of its own. `None`: the panel fails as today.
fn restored_next(state: &mut State, panel: PanelId, error: SourceError) -> Option<Prepared> {
    let shown = state.panels.get(panel);
    if !shown.is_restoring() || !matches!(error, SourceError::NotFound | SourceError::NotAFolder) {
        return None;
    }
    let failed = shown.location();
    // The home folder is the walk's end: a missing one fails as ever.
    if state.home().as_ref() == Some(failed) {
        return None;
    }
    let is_root = state.zones.info(failed.zone).is_none_or(|info| failed.path == info.root);
    let parent = failed.path.parent().filter(|_| !is_root);
    let next = match parent {
        Some(parent) => Location { zone: failed.zone, path: parent.to_path_buf() },
        None => state.home()?,
    };
    prepare(state, panel, next, Arrival::Restored)
}

/// Under the state lock: `panel`, whose open was not answered, shows `last`, sorted as `listing`, in the zone it was
/// going to; the events are queued, the reason after the panel.
fn show_last(state: &mut State, panel: PanelId, last: &LastListing, listing: SortedListing) {
    state.listings.remove(&panel);
    let shown = state.panels.get_mut(panel);
    let zone = shown.heading_to().zone;
    let location = Location { zone, path: last.folder.clone() };
    let is_shown = state
        .zones
        .info(zone)
        .is_some_and(|info| shown.listed_from_last(location, info.root.clone(), listing, &mut state.entry_ids).is_ok());
    if !is_shown {
        shown.failed(SourceError::Failed);
    }
    state.queue_panel(panel);
    state.queue(Event::OpenFailed { panel, reason: Text::new(SourceError::NotAnswering.text()) });
    apply_waiting(state, panel);
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use commander_core::{
        ByteSize, Entry, EntryKind, ListingState, PanelView, SizeView, Sort, SortDirection, VolumeInfo, VolumeKind,
        ZoneId, ZoneInfo, ZoneKind,
    };
    use commander_testing::{FakeFolderSource, Node};

    use super::*;
    use crate::testing::{Setup, engine_on, listed_folder, listed_state, next_event, queued, root, zone_info};

    const GUARD: Duration = Duration::from_secs(10);
    const LEFT: PanelId = PanelId::Left;
    const SIZE_DOWN: Sort = Sort { key: SortKey::Size, direction: SortDirection::Descending };

    /// `listed_state` whose left panel opens `docs`; by size, its folders already sized are not in their places yet.
    fn opening(key: SortKey) -> State {
        let mut state = listed_state();
        let panel = state.panels.get_mut(LEFT);
        if key != SortKey::Name {
            panel.ask_sort(key);
        }
        let folders: Vec<_> = panel.listed_rows()[1..3].iter().map(|(view, _)| view.id).collect();
        for (folder, bytes) in folders.into_iter().zip([1, 5]) {
            panel.set_size(folder, SizeView::Counted { bytes: ByteSize::new(bytes), partial: false });
        }
        let location = Location { path: "/root/a/docs".into(), ..listed_folder() };
        panel.begin(Pending { location, root: "/root".into(), arrival: Arrival::Opened });
        state
    }

    /// The left panel's denied open ends in `state`, as `failing` says.
    fn denied(state: &mut State, cancel: &CancelToken, meanwhile: impl FnMut(&mut State, usize)) -> usize {
        failing(state, cancel, SourceError::PermissionDenied, meanwhile)
    }

    /// The left panel's open ends with `error` in `state`; `meanwhile` happens each time something was compared and the
    /// lock is not taken again yet. Returns how many times that was.
    fn failing(
        state: &mut State,
        cancel: &CancelToken,
        error: SourceError,
        mut meanwhile: impl FnMut(&mut State, usize),
    ) -> usize {
        let (mut compared, mut sorts) = (Compared::Nothing, 0);
        loop {
            match end_listing(state, LEFT, cancel, Err(error), compared, None) {
                Step::Sort(_, job) => {
                    let places = job.places();
                    sorts += 1;
                    meanwhile(state, sorts);
                    compared = Compared::Rows(job, places);
                }
                Step::ShowLast(last, order) => {
                    let listing = SortedListing::with_sizes(last.entries.clone(), order, BTreeMap::new());
                    sorts += 1;
                    meanwhile(state, sorts);
                    compared = Compared::Last(last, listing);
                }
                Step::Reorder(..) => unreachable!("a failed open has no listing"),
                Step::Ended(_) | Step::Cancelled => return sorts,
            }
        }
    }

    /// The panel and the reason are all that one batch holds; returns the panel.
    fn published_with_its_reason(state: &mut State) -> PanelView {
        let view = state.panel_view(LEFT);
        let reason = Text::new(SourceError::PermissionDenied.text());
        assert_eq!(
            queued(state),
            [Event::PanelChanged { panel: LEFT, view: view.clone() }, Event::OpenFailed { panel: LEFT, reason }]
        );
        assert_eq!(view.listing, ListingState::Ready);
        view
    }

    fn names(view: &PanelView) -> Vec<&str> {
        view.rows.entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    /// The startup disk of `listed_state`'s panels.
    fn disk() -> ZoneInfo {
        zone_info("DISK", ZoneKind::StartupDisk, "/root".into())
    }

    fn share() -> ZoneInfo {
        let volume = VolumeInfo {
            kind: VolumeKind::Network,
            read_only: false,
            device: "SHARE".to_owned(),
            acts: Vec::new(),
            uuid: None,
        };
        ZoneInfo { volume: Some(volume), ..zone_info("SHARE", ZoneKind::Volume, "/share".into()) }
    }

    fn set_zones(state: &mut State, zones: Vec<ZoneInfo>) {
        state.zones.refresh(zones, &mut state.zone_ids).unwrap();
    }

    fn last_of(names: &[&str]) -> Arc<LastListing> {
        let entries = names.iter().map(|name| Entry::new(*name, EntryKind::File, 1)).collect();
        Arc::new(LastListing { folder: "/share/docs".into(), entries })
    }

    /// `listed_state` with the share connected, whose left panel opens the root of it; its id and the open's token.
    fn opening_the_share() -> (State, ZoneId, CancelToken) {
        let mut state = listed_state();
        set_zones(&mut state, vec![disk(), share()]);
        assert_eq!(state.zones.startup_disk(), Some(listed_folder().zone));
        let zone = state.zones.views().iter().find(|zone| zone.name == "SHARE").unwrap().id;
        let root = Location { zone, path: "/share".into() };
        let (_, cancel) = prepare_listing(&mut state, LEFT, &root, Arrival::Opened).unwrap();
        queued(&mut state);
        (state, zone, cancel)
    }

    /// Ends the left panel's listing with one file, to be kept as `last_of(["a"])`.
    fn arrives(state: &mut State, cancel: &CancelToken) -> Step {
        let listing = SortedListing::new(vec![Entry::new("a", EntryKind::File, 1)], Order::default());
        end_listing(state, LEFT, cancel, Ok(listing), Compared::Nothing, Some(&last_of(&["a"])))
    }

    /// How many last listings the engine keeps.
    fn kept(setup: &Setup) -> usize {
        setup.engine.inner().state.lock_lenient().last_listings.len()
    }

    /// An engine whose left panel listed the share.
    fn keeping_the_share() -> Setup {
        let setup = idle();
        setup.zones.add(share(), Arc::new(FakeFolderSource::new(Path::new("/share"), &[]).unwrap()));
        assert!(setup.engine.wait_idle(GUARD));
        let zones = setup.engine.snapshot().unwrap().zones;
        let zone = zones.iter().find(|zone| zone.name == "SHARE").unwrap().id;
        setup.engine.open_zone(LEFT, zone).unwrap();
        assert!(setup.engine.wait_idle(GUARD));
        assert_eq!(kept(&setup), 1);
        setup
    }

    /// An engine whose two first listings ended.
    fn idle() -> Setup {
        let setup = engine_on(&[Node::Folder("home")], Vec::new());
        assert!(setup.engine.wait_idle(GUARD));
        setup
    }

    /// Plugs `STICK` in, read through `source`.
    fn connect_stick(setup: &Setup, source: FakeFolderSource) -> ZoneId {
        setup.zones.add(zone_info("STICK", ZoneKind::Volume, "/Volumes/STICK".into()), Arc::new(source));
        assert!(setup.engine.wait_idle(GUARD));
        let zones = setup.engine.snapshot().unwrap().zones;
        zones.iter().find(|zone| zone.name == "STICK").unwrap().id
    }

    mod negative {
        use super::*;

        #[test]
        fn a_failed_open_by_name_queues_the_panel_and_the_reason_together() {
            let mut state = opening(SortKey::Name);
            assert_eq!(denied(&mut state, &CancelToken::new(), |_, _| ()), 0);
            let view = published_with_its_reason(&mut state);
            assert_eq!(
                (view.sort, names(&view)),
                (Sort::default(), vec!["..", "docs", "pics", "a.jpg", "b.jpg", "c.jpg"])
            );
        }

        #[test]
        fn a_failed_open_by_size_queues_the_panel_and_the_reason_together() {
            let mut state = opening(SortKey::Size);
            let sorts = denied(&mut state, &CancelToken::new(), |state, _| {
                assert_eq!(state.panel_view(LEFT).listing, ListingState::Loading);
                assert_eq!(queued(state), []);
            });
            assert_eq!(sorts, 1);
            let view = published_with_its_reason(&mut state);
            assert_eq!((view.sort, names(&view)), (SIZE_DOWN, vec!["..", "pics", "docs", "b.jpg", "a.jpg", "c.jpg"]));
        }

        #[test]
        fn a_listing_cancelled_after_its_places_were_computed_queues_nothing() {
            let mut state = opening(SortKey::Size);
            let cancel = CancelToken::new();
            assert_eq!(denied(&mut state, &cancel, |_, _| cancel.cancel()), 1);
            assert_eq!(queued(&mut state), []);
            assert_eq!(state.panel_view(LEFT).listing, ListingState::Loading);
        }

        #[test]
        fn a_key_pressed_while_a_failed_open_is_sorted_wins() {
            let mut state = opening(SortKey::Size);
            let sorts = denied(&mut state, &CancelToken::new(), |state, sorts| {
                if sorts == 1 {
                    state.panels.get_mut(LEFT).ask_sort(SortKey::Size);
                    prepare_sort(state, LEFT);
                }
            });
            assert_eq!(sorts, 2);
            let view = published_with_its_reason(&mut state);
            assert_eq!(view.sort, Sort { key: SortKey::Size, direction: SortDirection::Ascending });
            assert_eq!(names(&view), ["..", "docs", "pics", "c.jpg", "a.jpg", "b.jpg"]);
        }

        #[test]
        fn a_failed_refresh_puts_the_folders_already_sized_in_order() {
            let tree = [Node::File("home/alpha/x", 1), Node::File("home/beta/x", 5)];
            let setup = engine_on(&tree, Vec::new());
            for _ in 0..2 {
                next_event(
                    &setup.events,
                    |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
                );
            }
            let inner = setup.engine.inner();
            setup.engine.sort_by(PanelId::Left, SortKey::Size).unwrap();
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { view, .. } if view.sort.key == SortKey::Size),
            );
            // A sizing stored these sizes and still runs: its end did not sort the rows yet.
            let mut state = inner.state.lock_lenient();
            let panel = state.panels.get_mut(PanelId::Left);
            let folders: Vec<_> = panel.listed_rows()[1..].iter().map(|(view, _)| view.id).collect();
            for (folder, bytes) in folders.into_iter().zip([1, 5]) {
                panel.set_size(folder, SizeView::Counted { bytes: ByteSize::new(bytes), partial: false });
            }
            let shown = panel.location().clone();
            drop(state);

            setup.source.disappear();
            start_listing(inner, PanelId::Left, shown, Arrival::Refreshed { keep: Keep::None }).unwrap();
            next_event(&setup.events, |event| matches!(event, Event::OpenFailed { .. }));
            let view = setup.engine.snapshot().unwrap().left;
            let names: Vec<_> = view.rows.entries.iter().map(|entry| entry.name.as_str()).collect();
            assert_eq!((view.listing, names), (ListingState::Ready, vec!["..", "beta", "alpha"]));
        }

        #[test]
        fn a_listing_whose_order_is_no_longer_asked_is_sorted_again() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            for _ in 0..2 {
                next_event(
                    &setup.events,
                    |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
                );
            }
            let sizes = [("a", 1), ("b", 3), ("c", 2)];
            let entries = sizes.map(|(name, size)| Entry::new(name, EntryKind::File, size)).to_vec();
            let listing = SortedListing::new(entries, Order::default());
            // The key is pressed after the worker sorted the listing and before it takes the lock.
            setup.engine.inner().state.lock_lenient().panels.get_mut(PanelId::Left).ask_sort(SortKey::Size);

            let disk = ZoneKey::new(root().to_string_lossy());
            let home = root().join("home");
            finish(setup.engine.inner(), PanelId::Left, &home, &disk, &CancelToken::new(), Ok(listing), None);
            let view = setup.engine.snapshot().unwrap().left;
            let names: Vec<_> = view.rows.entries.iter().map(|entry| entry.name.as_str()).collect();
            assert_eq!((view.sort.key, names), (SortKey::Size, vec!["..", "b", "c", "a"]));
        }

        #[test]
        fn a_folder_opened_while_the_last_listing_is_sorted_wins() {
            let (mut state, zone, cancel) = opening_the_share();
            state.last_listings.insert(zone, last_of(&["a"]));
            let docs = Location { path: "/root/a/docs".into(), ..listed_folder() };

            let sorts = failing(&mut state, &cancel, SourceError::NotAnswering, |state, _| {
                prepare_listing(state, LEFT, &docs, Arrival::Opened).unwrap();
                queued(state);
            });

            assert_eq!((sorts, queued(&mut state)), (1, Vec::new()));
            let shown = state.panels.get(LEFT);
            assert_eq!((shown.location(), shown.heading_to()), (&listed_folder(), &docs));
            assert!(state.listings.contains_key(&LEFT), "the new listing is the panel's");
        }

        #[test]
        fn an_order_asked_meanwhile_is_the_one_shown() {
            let (mut state, zone, cancel) = opening_the_share();
            state.last_listings.insert(zone, last_of(&["a", "b", "c"]));

            let sorts = failing(&mut state, &cancel, SourceError::NotAnswering, |state, sorts| {
                if sorts == 1 {
                    state.panels.get_mut(LEFT).ask_sort(SortKey::Name);
                }
            });

            let view = state.panel_view(LEFT);
            assert_eq!((sorts, names(&view)), (2, vec!["..", "c", "b", "a"]));
            assert_eq!(view.sort, Sort { key: SortKey::Name, direction: SortDirection::Descending });
        }

        #[test]
        fn a_listing_kept_while_the_one_before_it_is_sorted_is_the_one_shown() {
            let (mut state, zone, cancel) = opening_the_share();
            state.last_listings.insert(zone, last_of(&["old"]));

            let sorts = failing(&mut state, &cancel, SourceError::NotAnswering, |state, sorts| {
                if sorts == 1 {
                    state.last_listings.insert(zone, last_of(&["new"]));
                }
            });

            assert_eq!((sorts, names(&state.panel_view(LEFT))), (2, vec!["..", "new"]));
        }

        #[test]
        fn a_zone_gone_while_its_last_listing_is_sorted_is_not_shown() {
            let (mut state, zone, cancel) = opening_the_share();
            state.last_listings.insert(zone, last_of(&["a"]));

            // The table alone knows it: what is stored is asked of the table.
            let sorts = failing(&mut state, &cancel, SourceError::NotAnswering, |state, _| {
                set_zones(state, vec![disk()]);
            });

            assert_eq!(sorts, 1);
            let view = state.panel_view(LEFT);
            assert_eq!((view.zone, view.listing, view.stale), (listed_folder().zone, ListingState::Ready, false));
            let reason = Text::new(SourceError::Gone.text());
            assert_eq!(
                queued(&mut state),
                [Event::PanelChanged { panel: LEFT, view }, Event::OpenFailed { panel: LEFT, reason }]
            );
        }

        #[test]
        fn a_listing_that_ends_after_its_zone_is_gone_is_not_kept() {
            let (mut state, _, cancel) = opening_the_share();
            set_zones(&mut state, vec![disk()]);

            assert!(matches!(arrives(&mut state, &cancel), Step::Ended(None)));

            assert!(state.last_listings.is_empty());
            assert_eq!(state.panel_view(LEFT).zone, listed_folder().zone);
        }

        #[test]
        fn a_listing_cancelled_after_it_was_read_is_not_kept() {
            let (mut state, _, cancel) = opening_the_share();
            cancel.cancel();

            assert!(matches!(arrives(&mut state, &cancel), Step::Cancelled));

            assert!(state.last_listings.is_empty());
        }

        #[test]
        fn a_last_listing_goes_with_its_zone() {
            let setup = keeping_the_share();

            setup.zones.remove(&share().key);
            assert!(setup.engine.wait_idle(GUARD));

            assert_eq!(kept(&setup), 0);
        }

        #[test]
        fn a_last_listing_goes_at_the_quit() {
            let setup = keeping_the_share();

            setup.engine.shutdown();

            assert_eq!(kept(&setup), 0);
        }

        /// The left panel shows `/share/docs`, kept, in place of `/share`.
        fn standing_in() -> (State, Location) {
            let (mut state, zone, cancel) = opening_the_share();
            state.last_listings.insert(zone, last_of(&["a"]));
            failing(&mut state, &cancel, SourceError::NotAnswering, |_, _| ());
            (state, Location { zone, path: "/share/docs".into() })
        }

        fn run_ended(state: &mut State, land_on: Option<&str>) -> Option<Prepared> {
            let refresh = Refresh { keep: Keep::None, land_on: land_on.map(OsString::from) };
            prepare_refresh(state, LEFT, refresh, &|_, _| true)
        }

        fn refused(state: &mut State, cancel: &CancelToken) -> Step {
            end_listing(state, LEFT, cancel, Err(SourceError::NotAnswering), Compared::Nothing, None)
        }

        #[test]
        fn a_run_that_ends_while_the_user_lists_the_folder_shown_begins_that_listing_anew() {
            for arrival in [Arrival::AskedAgain, Arrival::Opened] {
                let (mut state, docs) = standing_in();
                // What a run changed before it is made up for by the same listing.
                assert!(run_ended(&mut state, Some("a")).is_none());
                let (_, before_the_change) = prepare_listing(&mut state, LEFT, &docs, arrival).unwrap();

                let anew = run_ended(&mut state, None).unwrap();

                assert!(before_the_change.is_cancelled());
                assert_eq!(anew.folder, docs.path);
                let entries = ["0", "a"].map(|name| Entry::new(name, EntryKind::File, 1)).to_vec();
                let listing = SortedListing::new(entries, Order::default());
                end_listing(&mut state, LEFT, &anew.cancel, Ok(listing), Compared::Nothing, None);
                let view = state.panel_view(LEFT);
                assert_eq!((view.stale, view.cursor.map(|at| at.index)), (false, Some(2)));
            }
        }

        #[test]
        fn a_run_that_ends_while_the_user_lists_the_folder_shown_does_not_bring_back_the_one_left_behind() {
            let (mut state, docs) = standing_in();
            let tried = prepare_answered(&mut state, LEFT).unwrap();
            assert!(matches!(refused(&mut state, &tried.cancel), Step::Ended(None)));
            prepare_listing(&mut state, LEFT, &docs, Arrival::AskedAgain).unwrap();
            let anew = run_ended(&mut state, None).unwrap();

            assert!(matches!(refused(&mut state, &anew.cancel), Step::Ended(None)));

            assert_eq!(prepare_answered(&mut state, LEFT).unwrap().folder, docs.path);
        }

        #[test]
        fn runs_that_end_one_after_the_other_do_not_forget_the_folder_asked_for() {
            let (mut state, docs) = standing_in();
            let tried = prepare_answered(&mut state, LEFT).unwrap();
            assert!(matches!(refused(&mut state, &tried.cancel), Step::Ended(None)));
            run_ended(&mut state, None).unwrap();
            let anew = run_ended(&mut state, None).unwrap();
            assert_eq!(anew.folder, docs.path);

            assert!(matches!(refused(&mut state, &anew.cancel), Step::Ended(None)));

            assert_eq!(prepare_answered(&mut state, LEFT).unwrap().folder, Path::new("/share"));
        }

        /// The left panel shows `listed_folder` of a disk that is there.
        fn on_the_disk() -> State {
            let mut state = listed_state();
            set_zones(&mut state, vec![disk()]);
            state
        }

        /// The user opens the folder `path` of the disk; the open's token.
        fn opens(state: &mut State, path: &str) -> CancelToken {
            let folder = Location { path: path.into(), ..listed_folder() };
            prepare_listing(state, LEFT, &folder, Arrival::Opened).unwrap().1
        }

        /// The open of `cancel` is denied: the folder shown is listed again, and the cursor lands on the run's `b.jpg`.
        #[track_caller]
        fn denied_and_listed_again(state: &mut State, cancel: &CancelToken) {
            let denied = Err(SourceError::PermissionDenied);
            let step = end_listing(state, LEFT, cancel, denied, Compared::Nothing, None);
            let Step::Ended(Some(again)) = step else { unreachable!("the folder shown is listed again") };
            assert_eq!(again.folder, listed_folder().path);
            let entries = ["a.jpg", "b.jpg"].map(|name| Entry::new(name, EntryKind::File, 1)).to_vec();
            let listing = SortedListing::new(entries, Order::default());
            end_listing(state, LEFT, &again.cancel, Ok(listing), Compared::Nothing, None);
            let view = state.panel_view(LEFT);
            assert_eq!((names(&view), view.cursor.map(|at| at.index)), (vec!["..", "a.jpg", "b.jpg"], Some(2)));
        }

        #[test]
        fn a_failed_open_during_the_refresh_after_a_run_lists_the_folder_again() {
            // Also when the user opened the folder shown itself first.
            for opens_the_shown in [false, true] {
                let mut state = on_the_disk();
                run_ended(&mut state, Some("b.jpg")).unwrap();
                if opens_the_shown {
                    opens(&mut state, "/root/a");
                }

                let cancel = opens(&mut state, "/root/a/docs");

                denied_and_listed_again(&mut state, &cancel);
            }
        }

        #[test]
        fn a_failed_open_after_a_put_off_refresh_began_lists_the_folder_again() {
            let mut state = on_the_disk();
            opens(&mut state, "/root/a/pics");
            run_ended(&mut state, Some("b.jpg")).unwrap();
            opens(&mut state, "/root/a");
            assert_eq!(run_ended(&mut state, None).unwrap().folder, listed_folder().path);

            let cancel = opens(&mut state, "/root/a/docs");

            denied_and_listed_again(&mut state, &cancel);
        }

        #[test]
        fn the_refresh_of_a_later_run_is_not_made_twice() {
            let mut state = on_the_disk();
            run_ended(&mut state, None).unwrap();
            let later = run_ended(&mut state, None).unwrap();

            let failed = Err(SourceError::PermissionDenied);
            let step = end_listing(&mut state, LEFT, &later.cancel, failed, Compared::Nothing, None);

            assert!(matches!(step, Step::Ended(None)));
        }

        #[test]
        fn an_open_that_succeeds_during_the_refresh_after_a_run_drops_it() {
            let mut state = on_the_disk();
            run_ended(&mut state, Some("b.jpg")).unwrap();
            let cancel = opens(&mut state, "/root/a/docs");
            let entries = ["a.jpg", "b.jpg"].map(|name| Entry::new(name, EntryKind::File, 1)).to_vec();
            let listing = SortedListing::new(entries, Order::default());

            let arrived = end_listing(&mut state, LEFT, &cancel, Ok(listing), Compared::Nothing, None);

            assert!(matches!(arrived, Step::Ended(None)));
            let cursor = state.panel_view(LEFT).cursor.map(|at| at.index);
            assert_eq!(cursor, Some(0), "the run's item is of the folder that was left");
            let cancel = opens(&mut state, "/root/a/pics");
            let denied = Err(SourceError::PermissionDenied);
            let step = end_listing(&mut state, LEFT, &cancel, denied, Compared::Nothing, None);
            assert!(matches!(step, Step::Ended(None)), "nothing is left to list again");
        }

        #[test]
        fn a_refused_open_after_a_runs_end_does_not_forget_the_folder_asked_for() {
            let (mut state, zone, cancel) = opening_the_share();
            state.last_listings.insert(zone, last_of(&["a"]));
            failing(&mut state, &cancel, SourceError::NotAnswering, |_, _| ());
            let refresh = Refresh { keep: Keep::None, land_on: None };
            assert!(prepare_refresh(&mut state, LEFT, refresh, &|_, _| true).is_none());
            let root = Location { zone, path: "/share".into() };
            let (_, cancel) = prepare_listing(&mut state, LEFT, &root, Arrival::Opened).unwrap();

            let refused =
                end_listing(&mut state, LEFT, &cancel, Err(SourceError::NotAnswering), Compared::Nothing, None);

            assert!(matches!(refused, Step::Ended(None)), "the folder shown is not listed in its place");
            let asked = prepare_answered(&mut state, LEFT).unwrap();
            assert_eq!(asked.folder, Path::new("/share"));
            // That one try refused, the folder shown is listed for the run.
            let refused =
                end_listing(&mut state, LEFT, &asked.cancel, Err(SourceError::NotAnswering), Compared::Nothing, None);
            let Step::Ended(Some(again)) = refused else { unreachable!("the folder shown is listed again") };
            assert_eq!(again.folder, Path::new("/share/docs"));
        }

        #[test]
        fn an_open_begun_anew_by_a_runs_end_is_still_the_users() {
            let (mut state, zone, _) = opening_the_share();
            let root = Location { zone, path: "/share".into() };
            *state.panels.get_mut(LEFT) = Panel::loading(root, "/share".into());
            state.last_listings.insert(zone, last_of(&["a"]));
            let refresh = Refresh { keep: Keep::None, land_on: None };

            let anew = prepare_refresh(&mut state, LEFT, refresh, &|_, _| true).unwrap();
            failing(&mut state, &anew.cancel, SourceError::NotAnswering, |_, _| ());

            assert_eq!(names(&state.panel_view(LEFT)), ["..", "a"]);
        }

        #[test]
        fn a_run_that_ends_meanwhile_does_not_forget_the_folder_asked_for() {
            let (mut state, zone, cancel) = opening_the_share();
            state.last_listings.insert(zone, last_of(&["a"]));
            failing(&mut state, &cancel, SourceError::NotAnswering, |_, _| ());
            let refresh = Refresh { keep: Keep::None, land_on: None };

            assert!(prepare_refresh(&mut state, LEFT, refresh.clone(), &|_, _| true).is_none());

            let asked = prepare_answered(&mut state, LEFT).unwrap();
            assert_eq!(asked.folder, Path::new("/share"));
            // Nor one that ends while that folder is listed.
            let asked = prepare_refresh(&mut state, LEFT, refresh, &|_, _| true).unwrap();
            assert_eq!(asked.folder, Path::new("/share"));
            // Refused, it leaves the folder shown, which the runs changed: that is listed again now.
            let gone =
                end_listing(&mut state, LEFT, &asked.cancel, Err(SourceError::NotFound), Compared::Nothing, None);
            let Step::Ended(Some(again)) = gone else { unreachable!("the folder shown is listed again") };
            assert_eq!(again.folder, Path::new("/share/docs"));
        }

        #[test]
        fn a_cancelled_listing_asks_for_no_space() {
            let setup = idle();
            let disk = setup.engine.snapshot().unwrap().right.zone;
            let (held, gate) = FakeFolderSource::new(Path::new("/Volumes/STICK"), &[]).unwrap().held();
            let stick = connect_stick(&setup, held);
            let before = setup.zones.looks().len();
            setup.engine.open_zone(PanelId::Right, stick).unwrap();
            assert!(gate.wait_until_reached());

            setup.engine.open_zone(PanelId::Right, disk).unwrap();
            assert!(setup.engine.wait_idle(GUARD));

            assert_eq!(setup.zones.looks()[before..], [ZoneKey::new(root().to_string_lossy())]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_network_zone_keeps_its_newest_listing_alone() {
            let (mut state, zone, cancel) = opening_the_share();
            state.last_listings.insert(zone, last_of(&["old"]));

            assert!(matches!(arrives(&mut state, &cancel), Step::Ended(None)));

            assert_eq!(state.last_listings.len(), 1);
            assert_eq!(state.last_listings[&zone].entries, [Entry::new("a", EntryKind::File, 1)]);
        }

        #[test]
        fn the_folder_asked_for_on_the_way_up_has_the_cursor_on_the_folder_left() {
            let (mut state, zone, _) = opening_the_share();
            let failed = Location { zone, path: "/share/a".into() };
            *state.panels.get_mut(LEFT) = Panel::loading(failed, "/share".into());
            state.panels.get_mut(LEFT).failed(SourceError::NotFound);
            state.last_listings.insert(zone, last_of(&["b"]));
            let above = Location { zone, path: "/share".into() };
            let (_, cancel) = prepare_listing(&mut state, LEFT, &above, Arrival::Up { left: "a".into() }).unwrap();
            failing(&mut state, &cancel, SourceError::NotAnswering, |_, _| ());
            assert_eq!(names(&state.panel_view(LEFT)), ["..", "b"]);

            let asked = prepare_answered(&mut state, LEFT).unwrap();
            let entries = ["0", "a"].map(|name| Entry::new(name, EntryKind::Folder, 0)).to_vec();
            let listing = SortedListing::new(entries, Order::default());
            end_listing(&mut state, LEFT, &asked.cancel, Ok(listing), Compared::Nothing, None);

            let view = state.panel_view(LEFT);
            assert_eq!((names(&view), view.cursor.map(|at| at.index)), (vec!["0", "a"], Some(1)));
        }

        #[test]
        fn the_last_listing_is_queued_with_the_reason_after_it() {
            let (mut state, zone, cancel) = opening_the_share();
            state.last_listings.insert(zone, last_of(&["a"]));

            assert_eq!(failing(&mut state, &cancel, SourceError::NotAnswering, |_, _| ()), 1);

            let view = state.panel_view(LEFT);
            assert_eq!((view.zone, view.listing, view.stale), (zone, ListingState::Ready, true));
            let reason = Text::new(SourceError::NotAnswering.text());
            assert_eq!(
                queued(&mut state),
                [Event::PanelChanged { panel: LEFT, view }, Event::OpenFailed { panel: LEFT, reason }]
            );
            assert!(!state.listings.contains_key(&LEFT));
        }

        #[test]
        fn a_listing_asks_for_the_space_of_its_zone() {
            let setup = idle();
            let stick = connect_stick(&setup, FakeFolderSource::new(Path::new("/Volumes/STICK"), &[]).unwrap());
            let before = setup.zones.looks();
            assert_eq!(before, [ZoneKey::new(root().to_string_lossy()), ZoneKey::new(root().to_string_lossy())]);

            setup.engine.open_zone(PanelId::Right, stick).unwrap();
            assert!(setup.engine.wait_idle(GUARD));

            assert_eq!(setup.zones.looks()[before.len()..], [ZoneKey::new("STICK")]);
        }
    }
}
