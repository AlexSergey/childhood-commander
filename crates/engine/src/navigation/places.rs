//! The root of a zone and the Mac's folders: the places a command opens in a panel. The folders are injected
//! (`EngineConfig`), never looked up here.

use std::sync::Arc;

use commander_core::{CommandError, Location, PanelId, Place, SourceError};

use crate::engine::Inner;
use crate::listing::{Arrival, prepare_listing, spawn_listing, spawn_prepared};
use crate::navigation::both::{self, Follow};
use crate::state::State;

/// The location of `place` for `panel`; `Root`: `Location { zone: heading_to().zone, path: info.root }`; Home:
/// `inner.home`; Desktop, Documents, Downloads: `inner.home.join("Desktop" | "Documents" | "Downloads")`;
/// Applications: `inner.applications`. A folder of the Mac's is in the zone that holds it (`ZoneTable::zone_at`);
/// one in no zone is `Source(NotFound)`.
pub(crate) fn place_of(inner: &Inner, state: &State, panel: PanelId, place: Place) -> Result<Location, CommandError> {
    let path = match place {
        Place::Root => return root_of(state, panel),
        Place::Home => inner.home.clone(),
        Place::Desktop => inner.home.join("Desktop"),
        Place::Documents => inner.home.join("Documents"),
        Place::Downloads => inner.home.join("Downloads"),
        Place::Applications => inner.applications.clone(),
    };
    let zone = state.zones.zone_at(&path).ok_or(CommandError::Source(SourceError::NotFound))?;
    Ok(Location { zone, path })
}

/// The root of the zone `panel` is heading to; `UnknownZone` when that zone is gone.
pub(crate) fn root_of(state: &State, panel: PanelId) -> Result<Location, CommandError> {
    let zone = state.panels.get(panel).heading_to().zone;
    let info = state.zones.info(zone).ok_or(CommandError::UnknownZone { zone })?;
    Ok(Location { zone, path: info.root.clone() })
}

/// `Engine::open_place`: lists the place in `panel` as the user's open, under one lock; while the panels are linked,
/// the root makes the other panel go to its own root too (`both::prepare_follow`).
pub(crate) fn open_place(inner: &Arc<Inner>, panel: PanelId, place: Place) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let location = place_of(inner, &state, panel, place)?;
    let (key, cancel) = prepare_listing(&mut state, panel, &location, Arrival::Opened)?;
    let followed = match place {
        Place::Root => both::prepare_follow(inner, &mut state, panel, Follow::Root),
        _ => None,
    };
    drop(state);
    inner.send_events();
    let started = spawn_listing(inner, panel, location.path, &key, &cancel).map_err(|_| CommandError::Internal);
    if let Some(followed) = followed {
        spawn_prepared(inner, followed);
    }
    started
}
