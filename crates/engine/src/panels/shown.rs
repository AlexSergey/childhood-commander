//! The rows a panel shows: those of its listing that its filter keeps.

use std::collections::BTreeSet;

use commander_core::{CursorMove, EntryId, EntryKind, ListingState, Location, PanelFilter, search_key};

use super::{Panel, row_index};

impl Panel {
    /// The same panel with `filter`; its rows (none yet) follow it.
    pub(crate) fn with_filter(self, filter: PanelFilter) -> Self {
        Self { filter, ..self }
    }

    /// The panel's filter.
    pub(crate) fn filter(&self) -> &PanelFilter {
        &self.filter
    }

    /// The filter a panel made anew at `location` takes: this one, its quick text dropped unless `location` is the
    /// folder shown.
    pub(crate) fn filter_for(&self, location: &Location) -> PanelFilter {
        let mut filter = self.filter.clone();
        if location != &self.location {
            filter.quick = None;
        }
        filter
    }

    /// Takes `filter` and shows the rows again (`reshow`); nothing when it is the same.
    pub(crate) fn set_filter(&mut self, filter: PanelFilter) {
        if self.filter != filter {
            self.filter = filter;
            self.reshow();
        }
    }

    /// Moves the cursor to the first shown row (never `..`) whose name, folded, starts with `text` folded, else to the
    /// first that holds it; keeps it in the window and refreshes the status. `false`, nothing moved, for an empty text
    /// or one no shown name holds.
    pub(crate) fn quick_search(&mut self, text: &str) -> bool {
        if text.is_empty() {
            return false;
        }
        let wanted = search_key(text);
        let names: Vec<_> = self
            .entries
            .iter()
            .filter(|(view, _)| view.kind != EntryKind::Parent)
            .map(|(view, _)| (view.id, search_key(&view.name)))
            .collect();
        let found = names
            .iter()
            .find(|(_, name)| name.starts_with(&wanted))
            .or_else(|| names.iter().find(|(_, name)| name.contains(&wanted)));
        match found {
            Some(&(entry, _)) => self.move_cursor(&CursorMove::To { entry }).is_ok(),
            None => false,
        }
    }

    /// The rows not shown: `all` less `entries`.
    pub(crate) fn left_out(&self) -> u32 {
        row_index(self.all.len().saturating_sub(self.entries.len()))
    }

    /// `entries` made again from `all` through the filter, never reading the disk. Ids stay. A selected row left out
    /// leaves the selection; a cursor on a row left out goes to the next shown row after its place in `all`, else to the
    /// last shown one, else to the first; the window keeps the cursor in view. The status of a `Ready` panel is
    /// refreshed when the rows shown changed: a notice (`say`, the zone gone) stays while they are the same, so a key
    /// typed into the quick filter that shows the same rows keeps it.
    fn reshow(&mut self) {
        let cursor_place = self.cursor.and_then(|id| self.all.iter().position(|(view, _)| view.id == id));
        let before = std::mem::take(&mut self.entries);
        self.reshow_rows();
        let same_rows = before.iter().map(|(view, _)| view.id).eq(self.entries.iter().map(|(view, _)| view.id));
        let shown: BTreeSet<EntryId> = self.entries.iter().map(|(view, _)| view.id).collect();
        self.selected.retain(|id| shown.contains(id));
        if !self.cursor.is_some_and(|id| shown.contains(&id)) {
            let next = cursor_place
                .and_then(|place| self.all.iter().skip(place).map(|(view, _)| view.id).find(|id| shown.contains(id)));
            let last = || self.entries.last().filter(|_| cursor_place.is_some()).map(|(view, _)| view.id);
            self.cursor = next.or_else(last).or_else(|| self.entries.first().map(|(view, _)| view.id));
        }
        match self.cursor_position() {
            Some(at) => self.keep_cursor_in_window(at),
            None => self.window.first = 0,
        }
        let last_first = row_index(self.entries.len().saturating_sub(1));
        self.window.first = self.window.first.min(last_first);
        if self.listing == ListingState::Ready && !same_rows {
            self.refresh_status();
        }
    }

    /// `entries` made again from `all` through the filter; nothing else changes.
    pub(super) fn reshow_rows(&mut self) {
        let rule = self.filter.rule();
        self.entries = self.all.iter().filter(|(view, _)| rule.shows(view)).cloned().collect();
    }
}
