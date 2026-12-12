//! A panel's listing: one thread per listing, a new one cancels the old.

use std::ffi::OsString;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{CancelToken, CommandError, Event, Location, Order, PanelId, SortKey, SourceError, Text, ZoneKey};

use crate::engine::{Inner, refresh_zones};
use crate::panels::{Panel, Pending, SortedListing};
use crate::sizes::cancel_sizings;
use crate::sorting::{SortJob, finish_sort, prepare_sort};
use crate::state::State;

/// The name of every listing thread.
const THREAD_NAME: &str = "commander-listing";

/// Why a panel comes to a folder: the user asked, or the zone it showed is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Arrival {
    /// A command opened the folder.
    Opened,
    /// A command went up from the folder `left`: the cursor lands on it.
    Up {
        /// The name of the folder that was left.
        left: OsString,
    },
    /// The panel's zone is gone and the panel is moved home.
    ZoneGone,
    /// An operation's or a program's end lists the folder again: the cursor stays on its entry's name (unless the
    /// operation names one to land on); the selection as `keep` says.
    Refreshed {
        /// What stays selected.
        keep: Keep,
    },
}

/// What a folder listed again after a run keeps selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Keep {
    /// Nothing: the run completed cleanly.
    None,
    /// Every selected name still listed but these (the items the run finished).
    AllBut(Vec<OsString>),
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

/// Under the state lock: once the zone is known (`UnknownZone` changes nothing), cancels the panel's sizings (their
/// sizes go with the rows) and its running listing, registers a new one and shows the panel `Loading` (`PanelChanged`
/// queued): over its old listing when it has one and the open is the user's, else at `location`.
/// The panel keeps the order asked. Returns the zone's key and the new listing's token, for `spawn_listing`.
pub(crate) fn prepare_listing(
    state: &mut State,
    panel: PanelId,
    location: &Location,
    arrival: Arrival,
) -> Result<(ZoneKey, CancelToken), CommandError> {
    let info = state.zones.info(location.zone).ok_or(CommandError::UnknownZone { zone: location.zone })?;
    let (key, root) = (info.key.clone(), info.root.clone());
    cancel_sizings(state, panel);
    let cancel = CancelToken::new();
    if let Some(running) = state.listings.insert(panel, cancel.clone()) {
        running.cancel();
    }
    let shown = state.panels.get_mut(panel);
    if shown.is_ready() && arrival != Arrival::ZoneGone {
        shown.begin(Pending { location: location.clone(), root, arrival });
    } else {
        let (kept, asked) = (shown.window().count, shown.asked());
        let replaced = match arrival {
            Arrival::Opened | Arrival::Refreshed { .. } => Panel::loading(location.clone(), root),
            Arrival::Up { left } => {
                let mut loading = Panel::loading(location.clone(), root);
                loading.land_on(left);
                loading
            }
            Arrival::ZoneGone => Panel::moved_home(location.clone(), root),
        };
        *shown = replaced.with_order(asked);
        shown.show_rows(0, kept);
    }
    state.queue_panel(panel);
    Ok((key, cancel))
}

/// Lists `folder` of the zone `key` and sorts it by the order asked, on a thread, for a panel already shown `Loading`
/// with `cancel` registered. When the thread cannot start, the panel shows the listing failed.
pub(crate) fn spawn_listing(
    inner: &Arc<Inner>,
    panel: PanelId,
    folder: PathBuf,
    key: &ZoneKey,
    cancel: &CancelToken,
) -> io::Result<()> {
    let source = inner.ports.zones.source(key);
    let worker = Arc::clone(inner);
    let token = cancel.clone();
    let spawned = inner.workers.spawn(THREAD_NAME, move || {
        let listed = match source {
            Some(source) => {
                // A source that panics ends its listing as failed, so the panel never stays `Loading`.
                catch_unwind(AssertUnwindSafe(|| {
                    let mut entries = Vec::new();
                    source.list(&folder, &token, &mut entries)?;
                    let asked = worker.state.lock_lenient().panels.get(panel).asked();
                    Ok(SortedListing::new(entries, asked))
                }))
                .unwrap_or(Err(SourceError::Failed))
            }
            None => Err(SourceError::Gone),
        };
        finish(&worker, panel, &token, listed);
    });
    if spawned.is_err() {
        finish(inner, panel, cancel, Err(SourceError::Failed));
    }
    spawned
}

/// What `end_listing` did, or what it needs compared before it can end the listing.
#[derive(Debug)]
enum Step {
    /// The result is stored, its events queued.
    Ended,
    /// The listing was cancelled: nothing changed.
    Cancelled,
    /// The order asked changed: the listing is to be sorted by this one.
    Reorder(SortedListing, Order),
    /// The open failed over rows asked by size: the job gives their places.
    Sort(SourceError, SortJob),
}

/// Stores a listing's result in its panel, unless the listing was cancelled; then refreshes the zones outside the state
/// lock, the zones after the panel. Every order is compared with the lock released, before the result is stored.
fn finish(inner: &Arc<Inner>, panel: PanelId, cancel: &CancelToken, mut listed: Result<SortedListing, SourceError>) {
    let mut sorted = None;
    loop {
        let step = end_listing(&mut inner.state.lock_lenient(), panel, cancel, listed, sorted);
        (listed, sorted) = match step {
            Step::Ended => break,
            Step::Cancelled => return,
            Step::Reorder(listing, order) => (Ok(listing.reordered(order)), None),
            Step::Sort(error, job) => {
                let places = job.places();
                (Err(error), Some((job, places)))
            }
        };
    }
    refresh_zones(inner);
}

/// Under the state lock: stores `listed` in its panel and queues the events, once it is in the order asked. An open that
/// failed keeps the rows it was to replace: by size they need a sort, as the sizing it cancelled did not put its folders
/// in their places, so the open stays pending until `sorted` holds the newest one; then the panel and the reason are
/// queued together.
fn end_listing(
    state: &mut State,
    panel: PanelId,
    cancel: &CancelToken,
    listed: Result<SortedListing, SourceError>,
    sorted: Option<(SortJob, Vec<u32>)>,
) -> Step {
    if cancel.is_cancelled() {
        return Step::Cancelled;
    }
    let shown = state.panels.get(panel);
    let asked = shown.asked();
    let by_size = shown.is_opening() && asked.sort.key == SortKey::Size;
    let sorted = sorted.filter(|(job, _)| by_size && job.is_newest_of(shown));
    let listed = match listed {
        Ok(listing) if listing.order() != asked => return Step::Reorder(listing, asked),
        Err(error) if by_size && sorted.is_none() => return Step::Sort(error, prepare_sort(state, panel)),
        settled => settled,
    };
    state.listings.remove(&panel);
    let shown = state.panels.get_mut(panel);
    match listed {
        Ok(listing) => {
            shown.arrive();
            let land_on = shown.take_land_on();
            if shown.listed(listing, &mut state.entry_ids, land_on.as_deref()).is_err() {
                shown.failed(SourceError::Failed);
            }
            state.queue_panel(panel);
        }
        Err(error) if shown.abandon() => {
            if !sorted.is_some_and(|(job, places)| finish_sort(state, &job, &places)) {
                state.queue_panel(panel);
            }
            state.queue(Event::OpenFailed { panel, reason: Text::new(error.text()) });
        }
        Err(error) => {
            shown.failed(error);
            state.queue_panel(panel);
        }
    }
    Step::Ended
}

#[cfg(test)]
mod tests {
    use commander_core::{ByteSize, Entry, EntryKind, ListingState, PanelView, SizeView, Sort, SortDirection};
    use commander_testing::Node;

    use super::*;
    use crate::testing::{engine_on, listed_folder, listed_state, next_event, queued};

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

    /// The left panel's denied open ends in `state`; `meanwhile` happens each time places were computed and the lock is
    /// not taken again yet. Returns how many times that was.
    fn denied(state: &mut State, cancel: &CancelToken, mut meanwhile: impl FnMut(&mut State, usize)) -> usize {
        let (mut sorted, mut sorts) = (None, 0);
        loop {
            match end_listing(state, LEFT, cancel, Err(SourceError::PermissionDenied), sorted) {
                Step::Sort(_, job) => {
                    let places = job.places();
                    sorts += 1;
                    meanwhile(state, sorts);
                    sorted = Some((job, places));
                }
                Step::Reorder(..) => unreachable!("a failed open has no listing"),
                Step::Ended | Step::Cancelled => return sorts,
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

            finish(setup.engine.inner(), PanelId::Left, &CancelToken::new(), Ok(listing));
            let view = setup.engine.snapshot().unwrap().left;
            let names: Vec<_> = view.rows.entries.iter().map(|entry| entry.name.as_str()).collect();
            assert_eq!((view.sort.key, names), (SortKey::Size, vec!["..", "b", "c", "a"]));
        }
    }
}
