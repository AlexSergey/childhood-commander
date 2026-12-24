//! Everything a command reads or changes, behind one lock.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use commander_core::{
    CancelToken, CommandError, CompareOptions, Event, FunctionKeys, KeyCommand, Location, PanelId, PanelView,
    RecentLists, Space, ViewId, ZoneId,
};

use crate::agent::AgentState;
use crate::breakdown::Breakdown;
use crate::ids::IdCounter;
use crate::keys::Keys;
use crate::last_listing::LastListing;
use crate::lists::ListResult;
use crate::menus::Menus;
use crate::navigation::{NavigationState, favourites};
use crate::operations::RunningOperation;
use crate::panels::Panels;
use crate::questions::QuestionQueue;
use crate::selection::Kept;
use crate::settings::SettingsState;
use crate::viewer::{self, Viewers};
use crate::zones::ZoneTable;

/// How many commands the palette remembers.
pub(crate) const RECENT_RUNS: usize = 20;

/// The zones, the panels, the home folder, the settings, the keymap, the function-key preference, the session ids,
/// the running listings, the last listings of the network zones, the list reads, sizings, action, operation and acts on
/// zones, the open views, the questions, the names kept for Restore and the events not yet sent.
#[derive(Debug)]
pub(crate) struct State {
    pub(crate) zones: ZoneTable,
    pub(crate) zone_ids: IdCounter,
    pub(crate) entry_ids: IdCounter,
    pub(crate) panels: Panels,
    /// The user's home folder, on the startup disk.
    pub(crate) home: PathBuf,
    pub(crate) settings: SettingsState,
    /// The keymap in use.
    pub(crate) keys: Keys,
    /// The system's function-key preference, as last read.
    pub(crate) function_keys: FunctionKeys,
    /// What the menu bar was last sent with.
    pub(crate) menus: Menus,
    /// The cancel token of each panel's running listing.
    pub(crate) listings: BTreeMap<PanelId, CancelToken>,
    /// The last listing of each network zone, whatever its folder; dropped with the zone. Never written to disk.
    pub(crate) last_listings: BTreeMap<ZoneId, Arc<LastListing>>,
    /// The running list read of each panel, with the zone of the folder it reads in.
    pub(crate) list_reads: BTreeMap<PanelId, (ZoneId, CancelToken)>,
    /// The list read of each panel that ended while the panel was listed anew: it waits for the end of that.
    pub(crate) list_results: BTreeMap<PanelId, ListResult>,
    /// The cancel tokens of each panel's running sizings and countings.
    pub(crate) sizings: BTreeMap<PanelId, Vec<CancelToken>>,
    /// The cancel token of the running action, if one runs.
    pub(crate) action: Option<CancelToken>,
    pub(crate) view_ids: IdCounter,
    /// The running operation, if one runs.
    pub(crate) operation: Option<RunningOperation>,
    pub(crate) operation_ids: IdCounter,
    /// The module views shown and not yet closed.
    pub(crate) views: BTreeSet<ViewId>,
    /// The window's questions: one shown, the others waiting.
    pub(crate) questions: QuestionQueue,
    pub(crate) question_ids: IdCounter,
    /// The number of the next sort; none is ever used again, so an overtaken sort is known by its number.
    pub(crate) next_sort: u64,
    /// Set by `shutdown`: no new work starts.
    pub(crate) shut_down: bool,
    /// The commands run through `run_action` and `run_user_command`, newest first, at most `RECENT_RUNS`; in memory
    /// only (read by the palette, plan 05).
    pub(crate) recent: Vec<KeyCommand>,
    /// The remembered lists, loaded at the start (empty when the file is missing, broken or newer).
    pub(crate) recent_lists: RecentLists,
    /// The compare's options, kept for the session.
    pub(crate) compare: CompareOptions,
    /// The names each panel had selected when its last operation was accepted; `Restore` selects them again.
    pub(crate) kept: BTreeMap<PanelId, Kept>,
    /// The breakdown open now, if any.
    pub(crate) breakdown: Option<Breakdown>,
    /// The files shown in the viewer.
    pub(crate) viewers: Viewers,
    pub(crate) viewer_ids: IdCounter,
    /// The tokens of the running acts on zones: set at shutdown, each taken out at its end.
    pub(crate) zone_acts: Vec<CancelToken>,
    /// The agent's switches, its open session and its answers not yet in a report.
    pub(crate) agent: AgentState,
    /// What the navigation keeps beside the panels.
    pub(crate) navigation: NavigationState,
    /// Events in the order the state changed; sent outside the lock by one sender at a time.
    outbox: Vec<Event>,
    sending: bool,
}

impl State {
    /// A state with the given zones, panels, home folder, settings, keymap and function-key preference, nothing
    /// running.
    pub(crate) fn new(
        zones: ZoneTable,
        zone_ids: IdCounter,
        panels: Panels,
        home: PathBuf,
        settings: SettingsState,
        keys: Keys,
        function_keys: FunctionKeys,
    ) -> Self {
        Self {
            zones,
            zone_ids,
            entry_ids: IdCounter::new(),
            panels,
            home,
            settings,
            keys,
            function_keys,
            menus: Menus::default(),
            listings: BTreeMap::new(),
            last_listings: BTreeMap::new(),
            list_reads: BTreeMap::new(),
            list_results: BTreeMap::new(),
            sizings: BTreeMap::new(),
            action: None,
            view_ids: IdCounter::new(),
            operation: None,
            operation_ids: IdCounter::new(),
            views: BTreeSet::new(),
            questions: QuestionQueue::default(),
            question_ids: IdCounter::new(),
            next_sort: 0,
            shut_down: false,
            recent: Vec::new(),
            recent_lists: RecentLists::default(),
            compare: CompareOptions::default(),
            kept: BTreeMap::new(),
            breakdown: None,
            viewers: Viewers::default(),
            viewer_ids: IdCounter::new(),
            zone_acts: Vec::new(),
            agent: AgentState::default(),
            navigation: NavigationState::default(),
            outbox: Vec::new(),
            sending: false,
        }
    }

    /// What the panel shows now, with its zone's space and its path from home when it is in the home folder.
    pub(crate) fn panel_view(&self, panel: PanelId) -> PanelView {
        let view = self.panels.get(panel).view(self.panel_space(panel), self.home().as_ref());
        PanelView { favourite: favourites::shown_by(self, panel), ..view }
    }

    /// The home folder on the startup disk; none while no startup disk is listed.
    pub(crate) fn home(&self) -> Option<Location> {
        self.zones.startup_disk().map(|zone| Location { zone, path: self.home.clone() })
    }

    /// The space of the zone the panel shows, as the table knows it.
    pub(crate) fn panel_space(&self, panel: PanelId) -> Option<Space> {
        self.zones.info(self.panels.get(panel).location().zone).and_then(|info| info.space)
    }

    /// Queues a `PanelChanged` with the panel's current view, and what it changes of the file shown.
    pub(crate) fn queue_panel(&mut self, panel: PanelId) {
        let view = self.panel_view(panel);
        self.queue(Event::PanelChanged { panel, view });
        viewer::panel_changed(self, panel);
    }

    /// Puts `command` first, dropping an equal one further down and the oldest past `RECENT_RUNS`.
    pub(crate) fn remember_run(&mut self, command: KeyCommand) {
        self.recent.retain(|recent| *recent != command);
        self.recent.insert(0, command);
        self.recent.truncate(RECENT_RUNS);
    }

    /// Queues `event`; it is sent after the lock is released, in the order of queueing.
    pub(crate) fn queue(&mut self, event: Event) {
        self.outbox.push(event);
    }

    /// The events to send now, or `None` when another thread is sending: it sends these too.
    pub(crate) fn take_outbox(&mut self) -> Option<Vec<Event>> {
        if self.sending {
            return None;
        }
        self.sending = !self.outbox.is_empty();
        self.sending.then(|| std::mem::take(&mut self.outbox))
    }

    /// The sender is done with its batch; returns the next batch it must send, if any.
    pub(crate) fn next_outbox(&mut self) -> Option<Vec<Event>> {
        self.sending = !self.outbox.is_empty();
        self.sending.then(|| std::mem::take(&mut self.outbox))
    }
}

/// `State` behind its lock.
#[derive(Debug)]
pub(crate) struct SharedState(Mutex<State>);

impl SharedState {
    /// Puts `state` behind the lock.
    pub(crate) fn new(state: State) -> Self {
        Self(Mutex::new(state))
    }

    /// The state for a command: a poisoned lock (a thread panicked mid-change) refuses with `Internal`.
    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, State>, CommandError> {
        self.0.lock().map_err(|_| CommandError::Internal)
    }

    /// The state for work that must finish (a listing's end, shutdown, sending events): taken as it was left.
    pub(crate) fn lock_lenient(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::Panel;
    use commander_core::{KeyCommand, Location};

    fn shared() -> SharedState {
        let loading = || Panel::loading(Location { zone: ZoneId::new(1), path: "/".into() }, "/".into());
        let schema = commander_core::SettingsSchema::new(&[]).unwrap();
        let settings = SettingsState::load(&schema, &commander_testing::MemorySettingsStore::new());
        SharedState::new(State::new(
            ZoneTable::default(),
            IdCounter::new(),
            Panels::new(loading(), loading()),
            "/Users/me".into(),
            settings,
            Keys::default(),
            FunctionKeys::Standard,
        ))
    }

    fn user_command(id: u32) -> KeyCommand {
        KeyCommand::RunUserCommand { command: commander_core::UserCommandId::new(id) }
    }

    fn event() -> Event {
        Event::ActivePanelChanged { panel: PanelId::Right }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_poisoned_state_is_an_internal_error() {
            let state = shared();
            std::thread::scope(|scope| {
                let poisoner = scope.spawn(|| {
                    let _held = state.lock_lenient();
                    std::panic::resume_unwind(Box::new("a thread fails while it holds the state"));
                });
                assert!(poisoner.join().is_err());
            });
            assert_eq!(state.lock().err(), Some(CommandError::Internal));
            assert!(!state.lock_lenient().shut_down);
        }

        #[test]
        fn the_recent_list_keeps_twenty() {
            let state = shared();
            let mut held = state.lock_lenient();
            for id in 0..=u32::try_from(RECENT_RUNS).unwrap() {
                held.remember_run(user_command(id));
            }
            assert_eq!(held.recent.len(), RECENT_RUNS);
            assert_eq!(held.recent.first(), Some(&user_command(20)));
            assert_eq!(held.recent.last(), Some(&user_command(1)));
        }

        #[test]
        fn a_second_sender_leaves_the_events_to_the_first() {
            let state = shared();
            let mut held = state.lock_lenient();
            held.queue(event());
            assert_eq!(held.take_outbox(), Some(vec![event()]));
            held.queue(event());
            assert_eq!(held.take_outbox(), None);
            assert_eq!(held.next_outbox(), Some(vec![event()]));
            assert_eq!(held.next_outbox(), None);
            assert_eq!(held.take_outbox(), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_command_run_again_moves_first() {
            let state = shared();
            let mut held = state.lock_lenient();
            for id in [1, 2, 3, 2] {
                held.remember_run(user_command(id));
            }
            assert_eq!(held.recent, [user_command(2), user_command(3), user_command(1)]);
        }

        #[test]
        fn queued_events_come_out_in_order() {
            let state = shared();
            let mut held = state.lock_lenient();
            let left = Event::ActivePanelChanged { panel: PanelId::Left };
            held.queue(left.clone());
            held.queue(event());
            assert_eq!(held.take_outbox(), Some(vec![left, event()]));
            assert_eq!(held.next_outbox(), None);
        }
    }
}
