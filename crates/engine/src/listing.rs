//! A panel's listing: one thread per listing, a new one cancels the old.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{CancelToken, CommandError, Entry, Location, PanelId, SourceError, ZoneKey};

use crate::engine::Inner;
use crate::panels::Panel;
use crate::state::State;

/// The name of every listing thread.
const THREAD_NAME: &str = "commander-listing";

/// Why a panel comes to a folder: the user asked, or the zone it showed is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrival {
    /// A command opened the folder.
    Opened,
    /// The panel's zone is gone and the panel is moved home.
    ZoneGone,
}

/// Cancels the panel's running listing, shows the panel `Loading` at `location` and lists it on a thread; the
/// result is stored and published unless the listing was cancelled meanwhile. After shutdown nothing starts.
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

/// Under the state lock: cancels the panel's running listing, registers a new one and shows the panel `Loading` at
/// `location` (`PanelChanged` queued). Returns the zone's key and the new listing's token, for `spawn_listing`.
pub(crate) fn prepare_listing(
    state: &mut State,
    panel: PanelId,
    location: &Location,
    arrival: Arrival,
) -> Result<(ZoneKey, CancelToken), CommandError> {
    let info = state.zones.info(location.zone).ok_or(CommandError::UnknownZone { zone: location.zone })?;
    let (key, root) = (info.key.clone(), info.root.clone());
    let cancel = CancelToken::new();
    if let Some(running) = state.listings.insert(panel, cancel.clone()) {
        running.cancel();
    }
    *state.panels.get_mut(panel) = match arrival {
        Arrival::Opened => Panel::loading(location.clone(), root),
        Arrival::ZoneGone => Panel::moved_home(location.clone(), root),
    };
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

/// Stores a listing's result in its panel and publishes it, unless the listing was cancelled.
fn finish(inner: &Inner, panel: PanelId, cancel: &CancelToken, listed: Result<Vec<Entry>, SourceError>) {
    let mut guard = inner.state.lock_lenient();
    if cancel.is_cancelled() {
        return;
    }
    let state = &mut *guard;
    state.listings.remove(&panel);
    let shown = state.panels.get_mut(panel);
    match listed {
        Ok(entries) => {
            if shown.listed(entries, &mut state.entry_ids).is_err() {
                shown.failed(SourceError::Failed);
            }
        }
        Err(error) => shown.failed(error),
    }
    state.queue_panel(panel);
    drop(guard);
    inner.send_events();
}
