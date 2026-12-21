//! Back and forward: each panel's history, written on the user's arrivals and walked by `go_back` and `go_forward`. A
//! folder of the history is known gone only when its listing fails.

use std::ffi::OsString;
use std::path::Component;
use std::sync::Arc;

use commander_core::{
    CommandError, Event, HISTORY_GONE, History, Location, PanelId, SourceError, core_text, remember_folder,
};

use crate::engine::Inner;
use crate::listing::{Arrival, Prepared, prepare, prepare_listing, spawn_listing};
use crate::navigation::pickers;
use crate::panels::{Arrived, Pending};
use crate::state::State;

/// Which way along the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    Back,
    Forward,
}

impl Way {
    /// The folder this way goes to from `current`, `current` pushed the other way.
    fn take(self, history: &mut History<Location>, current: Location) -> Option<Location> {
        match self {
            Self::Back => history.back(current),
            Self::Forward => history.forward(current),
        }
    }

    /// Undoes `take`: `target` goes back where it was taken from, and the folder pushed the other way comes off.
    fn set_back(self, history: &mut History<Location>, target: Location) {
        let _ = match self {
            Self::Back => history.forward(target),
            Self::Forward => history.back(target),
        };
    }

    /// Drops the folder this way goes to next, alone.
    fn drop_next(self, history: &mut History<Location>) {
        match self {
            Self::Back => history.drop_back(),
            Self::Forward => history.drop_forward(),
        }
    }

    /// How the panel comes to the folder, the cursor landing on `land_on`.
    fn arrival(self, land_on: Option<OsString>) -> Arrival {
        match self {
            Self::Back => Arrival::Back { land_on },
            Self::Forward => Arrival::Forward { land_on },
        }
    }

    /// The way of an arrival that moves along the history.
    fn of(arrival: &Arrival) -> Option<Self> {
        match arrival {
            Arrival::Back { .. } => Some(Self::Back),
            Arrival::Forward { .. } => Some(Self::Forward),
            _ => None,
        }
    }
}

/// What an open of the history that failed comes to.
#[derive(Debug)]
pub(crate) enum Missed {
    /// Not a Back or Forward: the failure is told as today.
    Other,
    /// Failed otherwise than gone: the history is set back (the target stays), the failure is told as today.
    Kept,
    /// The target was gone and is forgotten; the next one is prepared: no `PanelChanged` `Ready`, no `OpenFailed`.
    Next(Prepared),
    /// The target was gone, none is left: the panel is told `Ready` as today and `OpenFailed` says
    /// `core.history.gone` in place of the source's words.
    NoneLeft,
}

/// `Engine::go_back` / `go_forward`, under one lock.
pub(crate) fn go(inner: &Arc<Inner>, panel: PanelId, way: Way) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let (target, arrival) = match press(&mut state, panel, way) {
        Ok(next) => next,
        Err(Forgot(false)) => return Ok(()),
        Err(Forgot(true)) => {
            state.queue(Event::OpenFailed { panel, reason: core_text(HISTORY_GONE) });
            drop(state);
            inner.send_events();
            return Ok(());
        }
    };
    let (key, cancel) = match prepare_listing(&mut state, panel, &target, arrival) {
        Ok(listing) => listing,
        Err(error) => {
            way.set_back(state.navigation.history_mut(panel), target);
            if pending_way(&state, panel).is_none() {
                *state.navigation.pressed_from_mut(panel) = None;
            }
            return Err(error);
        }
    };
    drop(state);
    inner.send_events();
    spawn_listing(inner, panel, target.path, &key, &cancel).map_err(|_| CommandError::Internal)
}

/// `go`'s press under the lock: the next target (`next_target`); the first press while no Back or Forward is pending
/// keeps the history as it is at the folder shown (`pressed_from`), for an open that replaces the presses.
fn press(state: &mut State, panel: PanelId, way: Way) -> Result<(Location, Arrival), Forgot> {
    let is_first = pending_way(state, panel).is_none();
    let (target, arrival) = next_target(state, panel, way)?;
    if is_first {
        keep_as_shown(state, panel, way, &target);
    }
    Ok((target, arrival))
}

/// Keeps the history as it is at the folder shown, from the one press of `way` to `target` just taken: the press's
/// take set back on a copy.
fn keep_as_shown(state: &mut State, panel: PanelId, way: Way, target: &Location) {
    let mut shown = state.navigation.history_mut(panel).clone();
    way.set_back(&mut shown, target.clone());
    *state.navigation.pressed_from_mut(panel) = Some(shown);
}

/// The folder a Back or Forward pending in `panel` goes to, and its way.
fn pending_way(state: &State, panel: PanelId) -> Option<(Location, Way)> {
    let (target, arrival) = state.panels.get(panel).user_open()?;
    Some((target, Way::of(&arrival)?))
}

/// Under the lock, from `prepare_listing` before `panel`'s pending open gives way to one by `arrival`: the Back and
/// Forward presses pending that another kind of open replaces (going up, an open, a zone's tab, its zone gone, a run's
/// refresh, a swap) are undone whole, the history put back as it was at the folder shown, as if never pressed (after a
/// round trip it is that history already). With no copy (Clear history since) the history stays. A further press, and
/// a run's end that begins the same one anew, come by `Back` or `Forward` and change nothing here.
pub(crate) fn replaced(state: &mut State, panel: PanelId, arrival: &Arrival) {
    if Way::of(arrival).is_some() {
        return;
    }
    let shown = state.navigation.pressed_from_mut(panel).take();
    if let Some(shown) = shown
        && pending_way(state, panel).is_some()
    {
        *state.navigation.history_mut(panel) = shown;
    }
}

/// Under the lock, from `end_listing` after `arrive`: when the user's arrival (`Opened`, `Linked`, `Picked`, `GoneTo`,
/// `Up`, `Back`, `Forward`) leaves the panel in another folder, the folder it left goes to the recent folders, then the
/// one it landed in (first); an `Opened`, `Linked`, `Picked`, `GoneTo` or `Up` also writes `arrived.left` to the
/// panel's history (`History::left`), never `Back` or `Forward`, which moved it at the press. A Back that another open
/// replaced never arrives, so it records nothing.
pub(crate) fn arrived(state: &mut State, panel: PanelId, arrived: &Arrived) {
    *state.navigation.pressed_from_mut(panel) = None;
    let moved = &arrived.left != state.panels.get(panel).location();
    if !moved {
        return;
    }
    if matches!(
        arrived.arrival,
        Arrival::Opened | Arrival::Linked | Arrival::Picked | Arrival::GoneTo { .. } | Arrival::Up { .. }
    ) {
        state.navigation.history_mut(panel).left(arrived.left.clone());
    }
    if matches!(
        arrived.arrival,
        Arrival::Opened
            | Arrival::Linked
            | Arrival::Picked
            | Arrival::GoneTo { .. }
            | Arrival::Up { .. }
            | Arrival::Back { .. }
            | Arrival::Forward { .. }
    ) {
        let landed = state.panels.get(panel).location().clone();
        remember_folder(&mut state.navigation.recent, arrived.left.clone());
        remember_folder(&mut state.navigation.recent, landed);
    }
}

/// `Engine::clear_history`, under the lock: both panels' back and forward and the recent folders emptied, an open list
/// of them closed.
pub(crate) fn clear(state: &mut State) {
    for history in &mut state.navigation.history {
        history.clear();
    }
    state.navigation.pressed_from = [None, None];
    state.navigation.recent.clear();
    pickers::history_cleared(state);
}

/// Under the lock, from `end_listing`, for an open that failed with `error`: the presses of the history pending are
/// undone (the copy kept at the first one restored and dropped); one found gone (`NotFound`, `NotAFolder`, `Gone`) is
/// forgotten and the next one prepared as one press from the folder shown, a fresh copy kept as `press` keeps one, so a
/// later press then a replace restores the history whole and nothing stale.
pub(crate) fn missed(state: &mut State, panel: PanelId, pending: &Pending, error: SourceError) -> Missed {
    let Some(way) = Way::of(&pending.arrival) else {
        return Missed::Other;
    };
    if let Some(shown) = state.navigation.pressed_from_mut(panel).take() {
        *state.navigation.history_mut(panel) = shown;
    }
    if !matches!(error, SourceError::NotFound | SourceError::NotAFolder | SourceError::Gone) {
        return Missed::Kept;
    }
    state.navigation.history_mut(panel).forget(&pending.location);
    let Ok((target, arrival)) = next_target(state, panel, way) else {
        return Missed::NoneLeft;
    };
    keep_as_shown(state, panel, way, &target);
    if let Some(prepared) = prepare(state, panel, target.clone(), arrival) {
        return Missed::Next(prepared);
    }
    // The next one's zone is leaving: it stays, and the failure is told as it came.
    if let Some(shown) = state.navigation.pressed_from_mut(panel).take() {
        *state.navigation.history_mut(panel) = shown;
    }
    Missed::Kept
}

/// Whether a target was forgotten on the way to none.
struct Forgot(bool);

/// The next folder along `way` from the panel's `history_place`, and how the panel comes to it. One whose zone is not
/// listed is set back and forgotten; one that is the folder counted from (two equal folders meet once a gone one
/// between them is forgotten) is dropped alone, as an older visit of it is still good; then the next one is tried.
/// `Err` when none is left.
fn next_target(state: &mut State, panel: PanelId, way: Way) -> Result<(Location, Arrival), Forgot> {
    let mut forgot = false;
    loop {
        let current = state.panels.get(panel).history_place().clone();
        let history = state.navigation.history_mut(panel);
        let Some(target) = way.take(history, current.clone()) else {
            return Err(Forgot(forgot));
        };
        if state.zones.info(target.zone).is_some() && target != current {
            let land_on = land_on(&current, &target);
            return Ok((target, way.arrival(land_on)));
        }
        let is_listed = state.zones.info(target.zone).is_some();
        let history = state.navigation.history_mut(panel);
        way.set_back(history, target.clone());
        if is_listed {
            way.drop_next(history);
        } else {
            history.forget(&target);
        }
        forgot = true;
    }
}

/// The first name of `current`'s path below `target`'s, when both are in one zone and `current` is below `target`.
fn land_on(current: &Location, target: &Location) -> Option<OsString> {
    if current.zone != target.zone {
        return None;
    }
    match current.path.strip_prefix(&target.path).ok()?.components().next()? {
        Component::Normal(name) => Some(name.to_os_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::Panel;
    use crate::testing::{listed_folder, listed_state};
    use commander_core::ZoneId;
    use std::ffi::OsString;

    /// The folder number `n`, in the zone of the listed folder.
    fn folder(n: usize) -> Location {
        Location { zone: ZoneId::new(1), path: format!("/root/f{n}").into() }
    }

    fn arrived_from(left: Location, arrival: Arrival) -> Arrived {
        Arrived { left, arrival }
    }

    /// `listed_state` on its disk, the left panel's back `[f1, f2]` from `listed_folder`.
    fn walked() -> State {
        let mut state = listed_state();
        let disk = crate::testing::zone_info("DISK", commander_core::ZoneKind::StartupDisk, "/root".into());
        state.zones.refresh(vec![disk], &mut state.zone_ids).unwrap();
        let history = state.navigation.history_mut(PanelId::Left);
        history.left(folder(1));
        history.left(folder(2));
        state
    }

    /// `walked`, the left panel's back `folders` in place of its own.
    fn listed_state_with_back(folders: &[Location]) -> State {
        let mut state = walked();
        let history = state.navigation.history_mut(PanelId::Left);
        history.clear();
        for folder in folders {
            history.left(folder.clone());
        }
        state
    }

    /// A press of `way` in the left panel, as `go` makes it: its target pending.
    fn pressed(state: &mut State, way: Way) -> Location {
        let (target, arrival) = press(state, PanelId::Left, way).unwrap_or_else(|_| unreachable!("a target is there"));
        prepare_listing(state, PanelId::Left, &target, arrival).unwrap();
        target
    }

    fn lists(state: &mut State) -> (Vec<Location>, Vec<Location>) {
        let history = state.navigation.history_mut(PanelId::Left);
        (history.back_list().to_vec(), history.forward_list().to_vec())
    }

    mod negative {
        use super::*;

        #[test]
        fn a_round_trip_then_a_refresh_leaves_the_history_as_it_was() {
            let mut state = walked();
            let before = lists(&mut state);
            pressed(&mut state, Way::Back);
            assert_eq!(pressed(&mut state, Way::Forward), listed_folder());

            let refresh = crate::listing::Refresh { keep: crate::listing::Keep::None, land_on: None };
            assert!(crate::listing::prepare_refresh(&mut state, PanelId::Left, refresh, &|_, _| true).is_some());

            assert_eq!(lists(&mut state), before);
            assert_eq!(state.navigation.pressed_from_mut(PanelId::Left), &None);
        }

        #[test]
        fn a_skip_keeps_a_fresh_copy_so_a_replace_restores_nothing_stale() {
            let mut state = walked();
            let gone = pressed(&mut state, Way::Back);
            let pending = state.panels.get_mut(PanelId::Left).abandon().unwrap();
            assert_eq!(pending.location, gone);

            let missed = missed(&mut state, PanelId::Left, &pending, SourceError::NotFound);

            assert!(matches!(missed, Missed::Next(_)));
            let copy = state.navigation.pressed_from_mut(PanelId::Left).clone().unwrap();
            assert_eq!((copy.back_list(), copy.forward_list()), (&[folder(1)][..], &[][..]));
            let elsewhere = Location { path: "/root/z".into(), ..listed_folder() };
            prepare_listing(&mut state, PanelId::Left, &elsewhere, Arrival::Opened).unwrap();
            assert_eq!(lists(&mut state), (vec![folder(1)], Vec::new()), "the gone `f2` is not restored");
        }

        #[test]
        fn a_press_after_a_skip_then_a_replace_restores_the_history_whole() {
            let mut state = walked();
            state.navigation.history_mut(PanelId::Left).left(folder(3));
            let gone = pressed(&mut state, Way::Back);
            let pending = state.panels.get_mut(PanelId::Left).abandon().unwrap();
            assert_eq!(pending.location, gone);
            assert!(matches!(missed(&mut state, PanelId::Left, &pending, SourceError::NotFound), Missed::Next(_)));
            assert_eq!(pressed(&mut state, Way::Back), folder(1));

            let elsewhere = Location { path: "/root/z".into(), ..listed_folder() };
            prepare_listing(&mut state, PanelId::Left, &elsewhere, Arrival::Opened).unwrap();

            assert_eq!(lists(&mut state), (vec![folder(1), folder(2)], Vec::new()), "only the gone `f3` goes");
        }

        #[test]
        fn two_presses_to_an_older_visit_of_the_folder_shown_then_a_replace_restore_the_history_whole() {
            let mut state = listed_state_with_back(&[folder(1), listed_folder(), folder(2)]);
            let before = lists(&mut state);
            pressed(&mut state, Way::Back);
            assert_eq!(pressed(&mut state, Way::Back), listed_folder());

            let elsewhere = Location { path: "/root/z".into(), ..listed_folder() };
            prepare_listing(&mut state, PanelId::Left, &elsewhere, Arrival::Opened).unwrap();

            assert_eq!(lists(&mut state), before);
        }

        #[test]
        fn an_arrival_drops_the_copy() {
            let mut state = walked();
            pressed(&mut state, Way::Back);
            assert!(state.navigation.pressed_from_mut(PanelId::Left).is_some());

            arrived(&mut state, PanelId::Left, &arrived_from(listed_folder(), Arrival::Back { land_on: None }));

            assert_eq!(state.navigation.pressed_from_mut(PanelId::Left), &None);
        }

        #[test]
        fn a_re_read_is_not_a_recent_folder() {
            let mut state = listed_state();
            let refreshed = Arrival::Refreshed { keep: crate::listing::Keep::None };
            arrived(&mut state, PanelId::Left, &arrived_from(folder(1), refreshed));
            arrived(&mut state, PanelId::Left, &arrived_from(folder(2), Arrival::ZoneGone));
            arrived(&mut state, PanelId::Left, &arrived_from(folder(3), Arrival::AnswersAgain));
            assert_eq!(state.navigation.recent, Vec::<Location>::new());
        }

        #[test]
        fn an_open_of_the_folder_shown_is_not_a_recent_folder() {
            let mut state = listed_state();
            arrived(&mut state, PanelId::Left, &arrived_from(listed_folder(), Arrival::Opened));
            assert_eq!(state.navigation.recent, Vec::<Location>::new());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn recent_keeps_100_distinct_newest_first() {
            let mut state = listed_state();
            for n in 0..120 {
                let panel = if n % 2 == 0 { PanelId::Left } else { PanelId::Right };
                // The panel has landed in `folder(1000 + n)`, coming from `folder(n)`.
                *state.panels.get_mut(panel) = Panel::loading(folder(1000 + n), "/root".into());
                let arrival = match n % 4 {
                    0 => Arrival::Opened,
                    1 => Arrival::Up { left: OsString::from("x") },
                    2 => Arrival::Back { land_on: None },
                    _ => Arrival::Forward { land_on: None },
                };
                arrived(&mut state, panel, &arrived_from(folder(n), arrival));
            }
            let expected: Vec<Location> = (70..120).rev().flat_map(|n| [folder(1000 + n), folder(n)]).collect();
            assert_eq!(state.navigation.recent, expected, "both panels' landings interleave, newest first");
        }

        #[test]
        fn clear_history_empties_back_forward_and_recent() {
            let mut state = listed_state();
            arrived(&mut state, PanelId::Left, &arrived_from(folder(1), Arrival::Opened));
            state.navigation.history_mut(PanelId::Left).left(folder(1));
            state.navigation.history_mut(PanelId::Right).left(folder(2));
            let _ = state.navigation.history_mut(PanelId::Right).back(folder(3));
            clear(&mut state);
            assert_eq!(state.navigation.recent, Vec::<Location>::new());
            for panel in [PanelId::Left, PanelId::Right] {
                assert_eq!(state.navigation.history_mut(panel), &mut History::default());
            }
        }
    }
}
