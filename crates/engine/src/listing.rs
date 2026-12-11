//! A panel's listing: one thread per listing, a new one cancels the old.

use std::ffi::OsString;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{CancelToken, CommandError, Entry, Event, Location, PanelId, SourceError, Text, ZoneKey};

use crate::engine::{Inner, refresh_zones};
use crate::panels::{Panel, Pending};
use crate::sizes::cancel_sizings;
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
/// Returns the zone's key and the new listing's token, for `spawn_listing`.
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
        let kept = shown.window().count;
        *shown = match arrival {
            Arrival::Opened | Arrival::Refreshed { .. } => Panel::loading(location.clone(), root),
            Arrival::Up { left } => {
                let mut loading = Panel::loading(location.clone(), root);
                loading.land_on(left);
                loading
            }
            Arrival::ZoneGone => Panel::moved_home(location.clone(), root),
        };
        shown.show_rows(0, kept);
    }
    state.queue_panel(panel);
    Ok((key, cancel))
}

/// Lists `folder` of the zone `key` on a thread for a panel already shown `Loading` with `cancel` registered.
/// When the thread cannot start, the panel shows the listing failed.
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
                    source.list(&folder, &token, &mut entries).map(|()| entries)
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

/// Stores a listing's result in its panel, unless the listing was cancelled; then refreshes the zones outside the state
/// lock, so the panel and any `ZonesChanged` go out in one batch, the zones after the panel.
fn finish(inner: &Arc<Inner>, panel: PanelId, cancel: &CancelToken, listed: Result<Vec<Entry>, SourceError>) {
    let mut guard = inner.state.lock_lenient();
    if cancel.is_cancelled() {
        return;
    }
    let state = &mut *guard;
    state.listings.remove(&panel);
    let shown = state.panels.get_mut(panel);
    match listed {
        Ok(entries) => {
            shown.arrive();
            let land_on = shown.take_land_on();
            if shown.listed(entries, &mut state.entry_ids, land_on.as_deref()).is_err() {
                shown.failed(SourceError::Failed);
            }
            state.queue_panel(panel);
        }
        Err(error) if shown.abandon() => {
            state.queue_panel(panel);
            state.queue(Event::OpenFailed { panel, reason: Text::new(error.text()) });
        }
        Err(error) => {
            shown.failed(error);
            state.queue_panel(panel);
        }
    }
    drop(guard);
    refresh_zones(inner);
}
