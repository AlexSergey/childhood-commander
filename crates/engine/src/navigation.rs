//! Navigation: what the panels show of their folders and how they move between them.

pub(crate) mod both;
pub(crate) mod favourites;
pub(crate) mod filters;
pub(crate) mod go_to;
pub(crate) mod history;
pub(crate) mod kept;
pub(crate) mod pickers;
pub(crate) mod places;
pub(crate) mod saver;

use commander_core::{CancelToken, Favourites, History, Location, PanelId, Text};

use crate::ids::IdCounter;
use crate::navigation::pickers::OpenPicker;

pub(crate) use filters::{
    FilterMaskAsk, after_setting, apply_filter_mask, ask_filter_mask, filter, quick_search, toggle_hidden,
};

/// What the navigation keeps in memory beside the panels: history, recent folders, the picker, the favourites, the
/// link. A panel's filter is not here: it is the panel's own (`Panel.filter`, ruling C8).
#[derive(Debug, Default)]
pub(crate) struct NavigationState {
    /// Each panel's back and forward: `[left, right]`.
    pub(crate) history: [History<Location>; 2],
    /// Each panel's history as it was at the first Back or Forward press still pending (`[left, right]`): what an open
    /// that replaces the pending one restores whole. Dropped when it arrives, fails or is replaced.
    pub(crate) pressed_from: [Option<History<Location>>; 2],
    /// Both panels' folders, newest first, at most `RECENT_FOLDERS`.
    pub(crate) recent: Vec<Location>,
    /// The token of the running completion; a new one cancels it.
    pub(crate) completion: Option<CancelToken>,
    /// The picker open now, if any.
    pub(crate) picker: Option<OpenPicker>,
    /// The numbers of the pickers' items, and of the pickers themselves; none is reused.
    pub(crate) picker_items: IdCounter,
    /// Whether the panels are linked. Off at every start, never kept.
    pub(crate) linked: bool,
    /// The user's favourites, as `favourites.json` holds them.
    pub(crate) favourites: Favourites,
    /// The file is newer, or could not be read at the start: the list is never changed nor written.
    pub(crate) favourites_read_only: bool,
    /// The start's notice (`core.favourites.broken`), waiting for the first `hello`.
    pub(crate) favourites_notice: Option<Text>,
    /// Whether the first `hello` came: a removal's notice before it waits in `favourites_removed`.
    pub(crate) greeted: bool,
    /// The names of the favourites removed before the first `hello`, which says them in one notice.
    pub(crate) favourites_removed: Vec<String>,
    /// The follows of operations ended and not yet saved: while one waits, or an operation runs, a look removes nothing
    /// (a folder it found gone may be one the operation moved).
    pub(crate) follows_waiting: usize,
}

impl NavigationState {
    /// The back and forward of `panel`, to read.
    pub(crate) fn history(&self, panel: PanelId) -> &History<Location> {
        match panel {
            PanelId::Left => &self.history[0],
            PanelId::Right => &self.history[1],
        }
    }

    /// The back and forward of `panel`.
    pub(crate) fn history_mut(&mut self, panel: PanelId) -> &mut History<Location> {
        match panel {
            PanelId::Left => &mut self.history[0],
            PanelId::Right => &mut self.history[1],
        }
    }

    /// `panel`'s history as it was at its first Back or Forward press still pending.
    pub(crate) fn pressed_from_mut(&mut self, panel: PanelId) -> &mut Option<History<Location>> {
        match panel {
            PanelId::Left => &mut self.pressed_from[0],
            PanelId::Right => &mut self.pressed_from[1],
        }
    }
}
