//! The commands of both panels: swap them, mirror one, open the folder under the cursor in the other, and the link
//! that makes the other panel follow an open. Each is a listing of the user's begun in the panel it lists, so each is
//! history and each replaces a pending Back or Forward as any open does (`history::replaced`, from `prepare_listing`).

use std::ffi::{OsStr, OsString};
use std::sync::Arc;

use commander_core::{CommandError, Event, LINKED_OFF, Location, PanelId, SourceError, TextArg, core_text};

use crate::engine::Inner;
use crate::listing::{Arrival, Prepared, prepare, prepare_listing, spawn_listing, spawn_prepared, zone_to_open};
use crate::menus::menu_bar_of;
use crate::navigation::places::root_of;
use crate::state::State;

/// What a panel is to list, and how it comes there.
pub(crate) type Open = (PanelId, Location, Arrival);

/// `Engine::swap_panels`: each panel lists the folder the other is heading to, both taken under one lock, the left
/// listing begun first. Two listings, never an exchange of the panels: each keeps its own order, selection rule and
/// mask.
pub(crate) fn swap_panels(inner: &Arc<Inner>) -> Result<(), CommandError> {
    begin(inner, |state| {
        let left = state.panels.get(PanelId::Left).heading_to().clone();
        let right = state.panels.get(PanelId::Right).heading_to().clone();
        Ok(vec![(PanelId::Left, right, Arrival::Opened), (PanelId::Right, left, Arrival::Opened)])
    })
}

/// `Engine::mirror_panel`: the other panel lists the folder `panel` is heading to.
pub(crate) fn mirror_panel(inner: &Arc<Inner>, panel: PanelId) -> Result<(), CommandError> {
    begin(inner, |state| {
        let folder = state.panels.get(panel).heading_to().clone();
        Ok(vec![(panel.other(), folder, Arrival::Opened)])
    })
}

/// `Engine::open_in_other`: the other panel lists the folder under `panel`'s cursor; on `..`, the folder above the one
/// `panel` is heading to, the cursor landing on the folder that was left (nothing at the zone's root); a file or a link
/// is `NotAFolder`; no cursor, nothing.
pub(crate) fn open_in_other(inner: &Arc<Inner>, panel: PanelId) -> Result<(), CommandError> {
    begin(inner, |state| {
        let shown = state.panels.get(panel);
        let Some(entry) = shown.cursor_entry().map(|entry| entry.id) else {
            return Ok(Vec::new());
        };
        if shown.is_parent(entry) {
            let above = shown.parent_of_heading();
            return Ok(above.map(|(folder, left)| (panel.other(), folder, Arrival::Up { left })).into_iter().collect());
        }
        Ok(vec![(panel.other(), shown.folder_of(entry)?, Arrival::Opened)])
    })
}

/// Under one lock, the opens `plan` makes (in this order): every zone must be open to a listing before any panel
/// begins, then the listings start, the first one's panel first. After shutdown nothing starts.
pub(crate) fn begin(
    inner: &Arc<Inner>,
    plan: impl FnOnce(&State) -> Result<Vec<Open>, CommandError>,
) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let opens = plan(&state)?;
    for (_, location, _) in &opens {
        zone_to_open(&state, location)?;
    }
    let mut started = Vec::new();
    for (panel, location, arrival) in opens {
        let (key, cancel) = prepare_listing(&mut state, panel, &location, arrival)?;
        started.push((panel, location.path, key, cancel));
    }
    drop(state);
    inner.send_events();
    let spawned: Vec<_> = started
        .iter()
        .map(|(panel, path, key, cancel)| spawn_listing(inner, *panel, path.clone(), key, cancel))
        .collect();
    spawned.into_iter().try_for_each(|result| result.map_err(|_| CommandError::Internal))
}

/// How a panel moved that the other follows while linked.
#[derive(Debug)]
pub(crate) enum Follow {
    /// Into its folder of this name.
    Into(OsString),
    /// Up to its parent.
    Up,
    /// To the root of its zone.
    Root,
}

/// `Engine::toggle_linked`: the link turned over, `LinkedChanged { linked, reason: None }`, then `MenuChanged` (the
/// check). After shutdown nothing changes.
pub(crate) fn toggle_linked(inner: &Arc<Inner>) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let linked = !state.navigation.linked;
    state.navigation.linked = linked;
    state.queue(Event::LinkedChanged { linked, reason: None });
    let menu = menu_bar_of(&inner.registry, &state);
    state.queue(Event::MenuChanged { menu });
    drop(state);
    inner.send_events();
    Ok(())
}

/// Under the lock, after `panel` began a linked move: the other panel's listing to start, or the link turned off. Into
/// a folder: the other's folder of that name among every row it listed (`folder_named`, whatever its filter shows), as
/// `Linked`; with none, `linked` turns off and `LinkedChanged` says why; while the other goes to another folder
/// (`heading_elsewhere`), that folder's own of the name, blind. Up: the other's parent (`Up { left }`), nothing
/// at its root, the link kept. Root: the root of the other's own zone, as `Linked`. Not linked: nothing.
pub(crate) fn follow(state: &mut State, panel: PanelId, step: Follow) -> Option<(Location, Arrival)> {
    if !state.navigation.linked {
        return None;
    }
    let other = panel.other();
    let shown = state.panels.get(other);
    match step {
        Follow::Into(name) => {
            // Going to a folder not listed yet: its rows are unknown, so the name is followed blind; a listing that
            // finds nothing there turns the link off (`follow_failed`).
            if let Some(heading) = shown.heading_elsewhere() {
                let folder = Location { zone: heading.zone, path: heading.path.join(&name) };
                return Some((folder, Arrival::Linked));
            }
            let found = shown.folder_named(&name).map(|folder| (folder, Arrival::Linked));
            if found.is_none() {
                unlink(state, &name);
            }
            found
        }
        Follow::Up => shown.parent_of_heading().map(|(folder, left)| (folder, Arrival::Up { left })),
        Follow::Root => root_of(state, other).ok().map(|root| (root, Arrival::Linked)),
    }
}

/// Under the lock, from `end_listing`, for a followed open of `folder` that failed with `error`: when the folder is not
/// there (`NotFound`, `NotAFolder`) and the panels are still linked, the link turns off as when no row is of that name;
/// `true` then, and the failure is told by `LinkedChanged` alone.
pub(crate) fn follow_failed(state: &mut State, folder: &Location, error: SourceError) -> bool {
    let missing = matches!(error, SourceError::NotFound | SourceError::NotAFolder);
    let Some(name) = folder.path.file_name().filter(|_| missing && state.navigation.linked) else {
        return false;
    };
    unlink(state, name);
    true
}

/// The link turned itself off: the other panel has no folder `name`.
fn unlink(state: &mut State, name: &OsStr) {
    state.navigation.linked = false;
    let name = TextArg::Text(name.to_string_lossy().into_owned());
    state.queue(Event::LinkedChanged { linked: false, reason: Some(core_text(LINKED_OFF).with("name", name)) });
}

/// Under the lock, after something that may have turned the link off by itself (it was `was_linked`): `MenuChanged`,
/// so the menu's check follows.
pub(crate) fn menu_after(inner: &Inner, state: &mut State, was_linked: bool) {
    if was_linked && !state.navigation.linked {
        let menu = menu_bar_of(&inner.registry, state);
        state.queue(Event::MenuChanged { menu });
    }
}

/// Under the lock that began `panel`'s open: `follow`, then the other panel's listing prepared (none when its zone
/// cannot be listed); `MenuChanged` after the link turned itself off.
pub(crate) fn prepare_follow(inner: &Inner, state: &mut State, panel: PanelId, step: Follow) -> Option<Prepared> {
    let was_linked = state.navigation.linked;
    let followed = follow(state, panel, step);
    menu_after(inner, state, was_linked);
    let (location, arrival) = followed?;
    prepare(state, panel.other(), location, arrival)
}

/// `start_listing` for an open of the user's that a link makes the other panel follow by `step`: `panel`'s listing is
/// prepared and `follow` decides under one lock, then `panel`'s listing starts, then the other's. After shutdown
/// nothing starts.
pub(crate) fn start_followed(
    inner: &Arc<Inner>,
    panel: PanelId,
    location: Location,
    arrival: Arrival,
    step: Follow,
) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let (key, cancel) = prepare_listing(&mut state, panel, &location, arrival)?;
    let followed = prepare_follow(inner, &mut state, panel, step);
    drop(state);
    inner.send_events();
    let started = spawn_listing(inner, panel, location.path, &key, &cancel).map_err(|_| CommandError::Internal);
    if let Some(followed) = followed {
        spawn_prepared(inner, followed);
    }
    started
}
