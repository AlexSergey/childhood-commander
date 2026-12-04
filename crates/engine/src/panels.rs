//! The two panels as plain data: folder, listing, cursor and selection.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use commander_core::{
    ByteSize, CommandError, CursorMove, Entry, EntryId, EntryKind, EntryRef, EntryView, ListingState, Location,
    PANEL_LOADING, PANEL_SUMMARY, PANEL_ZONE_GONE, PanelId, PanelView, PathView, Sort, SourceError, Space, Target,
    Text, TextArg, core_text, sort_for_panel,
};

use crate::ids::IdCounter;

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

/// One panel: the folder it shows (under its zone's root), what was listed there, the cursor and the selection.
#[derive(Debug)]
pub(crate) struct Panel {
    location: Location,
    root: PathBuf,
    entries: Vec<(EntryView, PathBuf)>,
    cursor: Option<EntryId>,
    selected: BTreeSet<EntryId>,
    listing: ListingState,
    status: Text,
    /// The panel was moved here because its zone is gone: once listed, the status says so until the next command.
    zone_gone: bool,
}

impl Panel {
    /// A panel whose folder is being read; `root` is the zone's root.
    pub(crate) fn loading(location: Location, root: PathBuf) -> Self {
        Self {
            location,
            root,
            entries: Vec::new(),
            cursor: None,
            selected: BTreeSet::new(),
            listing: ListingState::Loading,
            status: core_text(PANEL_LOADING),
            zone_gone: false,
        }
    }

    /// A panel moved to `location` because the zone it showed is gone; once listed, its status says so.
    pub(crate) fn moved_home(location: Location, root: PathBuf) -> Self {
        Self { zone_gone: true, ..Self::loading(location, root) }
    }

    /// The folder the panel shows.
    pub(crate) fn location(&self) -> &Location {
        &self.location
    }

    /// Sorts with `sort_for_panel`, gives ids, puts the cursor on the first entry, clears the selection.
    /// On an error the panel stays as it was.
    pub(crate) fn listed(&mut self, mut entries: Vec<Entry>, ids: &mut IdCounter) -> Result<(), CommandError> {
        sort_for_panel(&mut entries);
        let mut rows = Vec::with_capacity(entries.len());
        for entry in entries {
            let view = EntryView {
                id: EntryId::new(ids.next()?),
                kind: entry.kind,
                size: (entry.kind != EntryKind::Folder).then(|| ByteSize::new(entry.size)),
                name: entry.name,
            };
            let path = self.location.path.join(&view.name);
            rows.push((view, path));
        }
        self.entries = rows;
        self.cursor = self.entries.first().map(|(view, _)| view.id);
        self.selected.clear();
        self.listing = ListingState::Ready;
        if self.zone_gone {
            self.status = core_text(PANEL_ZONE_GONE);
        } else {
            self.refresh_status();
        }
        Ok(())
    }

    /// The folder could not be read: no entries, and the status says why. A panel moved home because its zone is
    /// gone keeps saying so: that is why it is here at all, and the `Failed` listing shows the home was not read.
    pub(crate) fn failed(&mut self, error: SourceError) {
        self.entries.clear();
        self.cursor = None;
        self.selected.clear();
        self.listing = ListingState::Failed;
        self.status = if self.zone_gone { core_text(PANEL_ZONE_GONE) } else { Text::new(error.text()) };
    }

    /// Moves the cursor; `Next` past the last entry and `Previous` before the first stay where they are.
    pub(crate) fn move_cursor(&mut self, to: &CursorMove) -> Result<(), CommandError> {
        let last = self.entries.len().checked_sub(1);
        let target = match to {
            CursorMove::To { entry } => Some(self.position(*entry)?),
            CursorMove::First => last.map(|_| 0),
            CursorMove::Last => last,
            CursorMove::Next => self.cursor_position().zip(last).map(|(at, last)| (at + 1).min(last)),
            CursorMove::Previous => self.cursor_position().map(|at| at.saturating_sub(1)),
        };
        if let Some(at) = target {
            self.cursor = self.entries.get(at).map(|(view, _)| view.id);
        }
        if self.listing == ListingState::Ready {
            self.refresh_status();
        }
        Ok(())
    }

    /// Selects `entry`, or unselects it when it is selected.
    pub(crate) fn toggle_select(&mut self, entry: EntryId) -> Result<(), CommandError> {
        self.position(entry)?;
        if !self.selected.remove(&entry) {
            self.selected.insert(entry);
        }
        self.refresh_status();
        Ok(())
    }

    /// The folder to open for `entry`: `NotAFolder` for a file or a link, `UnknownEntry` for a stale id.
    pub(crate) fn folder_of(&self, entry: EntryId) -> Result<Location, CommandError> {
        let (view, path) = self.row(entry)?;
        match view.kind {
            EntryKind::Folder => Ok(Location { zone: self.location.zone, path: path.clone() }),
            EntryKind::File | EntryKind::Link => Err(CommandError::NotAFolder),
        }
    }

    /// What an action started in this panel acts on.
    pub(crate) fn target(&self, panel: PanelId) -> Target {
        Target {
            panel,
            folder: self.location.clone(),
            cursor: self.cursor.and_then(|id| self.entry_ref(id)),
            selected: self.selected.iter().filter_map(|id| self.entry_ref(*id)).collect(),
        }
    }

    /// What the UI draws; `space` is the zone's, which the table knows and the panel does not.
    pub(crate) fn view(&self, space: Option<Space>) -> PanelView {
        PanelView {
            zone: self.location.zone,
            space,
            folder: self.path_view(),
            entries: self.entries.iter().map(|(view, _)| view.clone()).collect(),
            cursor: self.cursor,
            selected: self.selected.iter().copied().collect(),
            sort: Sort::default(),
            listing: self.listing,
            status: self.status.clone(),
        }
    }

    fn position(&self, entry: EntryId) -> Result<usize, CommandError> {
        self.entries.iter().position(|(view, _)| view.id == entry).ok_or(CommandError::UnknownEntry { entry })
    }

    fn row(&self, entry: EntryId) -> Result<&(EntryView, PathBuf), CommandError> {
        self.entries.get(self.position(entry)?).ok_or(CommandError::UnknownEntry { entry })
    }

    fn cursor_position(&self) -> Option<usize> {
        self.cursor.and_then(|id| self.position(id).ok())
    }

    fn entry_ref(&self, id: EntryId) -> Option<EntryRef> {
        let (view, path) = self.row(id).ok()?;
        Some(EntryRef {
            id,
            location: Location { zone: self.location.zone, path: path.clone() },
            name: view.name.clone(),
            kind: view.kind,
            size: view.size,
        })
    }

    fn path_view(&self) -> PathView {
        let relative = self.location.path.strip_prefix(&self.root).unwrap_or(Path::new(""));
        let segments = relative
            .components()
            .filter_map(|part| match part {
                Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        PathView { segments }
    }

    fn refresh_status(&mut self) {
        self.zone_gone = false;
        self.status = core_text(PANEL_SUMMARY)
            .with("count", TextArg::Count(count(self.entries.len())))
            .with("selected", TextArg::Count(count(self.selected.len())));
    }
}

/// The two panels and which one has the focus.
#[derive(Debug)]
pub(crate) struct Panels {
    left: Panel,
    right: Panel,
    active: PanelId,
}

impl Panels {
    /// Two panels; the left one is active.
    pub(crate) fn new(left: Panel, right: Panel) -> Self {
        Self { left, right, active: PanelId::Left }
    }

    /// The panel with this id.
    pub(crate) fn get(&self, id: PanelId) -> &Panel {
        match id {
            PanelId::Left => &self.left,
            PanelId::Right => &self.right,
        }
    }

    /// The panel with this id, to change it.
    pub(crate) fn get_mut(&mut self, id: PanelId) -> &mut Panel {
        match id {
            PanelId::Left => &mut self.left,
            PanelId::Right => &mut self.right,
        }
    }

    /// The panel that has the focus.
    pub(crate) fn active(&self) -> PanelId {
        self.active
    }

    /// Gives the focus to `id`.
    pub(crate) fn set_active(&mut self, id: PanelId) {
        self.active = id;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use commander_core::ZoneId;

    fn zone() -> ZoneId {
        ZoneId::new(1)
    }

    fn panel_at(path: &str) -> Panel {
        Panel::loading(Location { zone: zone(), path: path.into() }, "/root".into())
    }

    fn listed(entries: Vec<Entry>) -> Panel {
        let mut panel = panel_at("/root");
        panel.listed(entries, &mut IdCounter::new()).unwrap();
        panel
    }

    fn sample() -> Panel {
        listed(vec![
            Entry::new("b.txt", EntryKind::File, 7),
            Entry::new("docs", EntryKind::Folder, 0),
            Entry::new("a.link", EntryKind::Link, 1),
        ])
    }

    fn names(panel: &Panel) -> Vec<String> {
        panel.view(None).entries.into_iter().map(|entry| entry.name).collect()
    }

    fn id_of(panel: &Panel, name: &str) -> EntryId {
        panel.view(None).entries.into_iter().find(|entry| entry.name == name).map(|entry| entry.id).unwrap()
    }

    fn cursor_name(panel: &Panel) -> Option<String> {
        let view = panel.view(None);
        view.entries.into_iter().find(|entry| Some(entry.id) == view.cursor).map(|entry| entry.name)
    }

    mod negative {
        use super::*;

        #[test]
        fn a_stale_entry_id_is_unknown() {
            let mut panel = sample();
            let stale = EntryId::new(999);
            let unknown = Err(CommandError::UnknownEntry { entry: stale });
            assert_eq!(panel.move_cursor(&CursorMove::To { entry: stale }), unknown);
            assert_eq!(panel.toggle_select(stale), unknown);
            assert_eq!(panel.folder_of(stale), Err(CommandError::UnknownEntry { entry: stale }));
        }

        #[test]
        fn opening_a_file_is_not_a_folder() {
            let panel = sample();
            assert_eq!(panel.folder_of(id_of(&panel, "b.txt")), Err(CommandError::NotAFolder));
        }

        #[test]
        fn opening_a_link_is_not_a_folder() {
            let panel = sample();
            assert_eq!(panel.folder_of(id_of(&panel, "a.link")), Err(CommandError::NotAFolder));
        }

        #[test]
        fn next_on_the_last_entry_stays() {
            let mut panel = sample();
            panel.move_cursor(&CursorMove::Last).unwrap();
            let last = panel.view(None).cursor;
            panel.move_cursor(&CursorMove::Next).unwrap();
            assert_eq!(panel.view(None).cursor, last);
            panel.move_cursor(&CursorMove::First).unwrap();
            let first = panel.view(None).cursor;
            panel.move_cursor(&CursorMove::Previous).unwrap();
            assert_eq!(panel.view(None).cursor, first);
        }

        #[test]
        fn an_empty_listing_has_no_cursor() {
            let mut panel = listed(vec![]);
            assert_eq!(panel.view(None).cursor, None);
            for go in [CursorMove::Next, CursorMove::Previous, CursorMove::First, CursorMove::Last] {
                panel.move_cursor(&go).unwrap();
                assert_eq!(panel.view(None).cursor, None);
            }
            assert_eq!(panel.target(PanelId::Left).cursor, None);
        }

        #[test]
        fn a_failed_listing_keeps_no_entries_and_says_why() {
            let mut panel = sample();
            panel.toggle_select(id_of(&panel, "docs")).unwrap();
            panel.failed(SourceError::PermissionDenied);
            let view = panel.view(None);
            assert_eq!(view.listing, ListingState::Failed);
            assert!(view.entries.is_empty() && view.selected.is_empty() && view.cursor.is_none());
            assert_eq!(view.status, Text::new(SourceError::PermissionDenied.text()));
        }

        #[test]
        fn moving_on_a_failed_panel_keeps_the_text_saying_why() {
            let mut panel = panel_at("/root");
            panel.failed(SourceError::NotFound);
            panel.move_cursor(&CursorMove::First).unwrap();
            assert_eq!(panel.view(None).status, Text::new(SourceError::NotFound.text()));
        }

        #[test]
        fn a_panel_moved_home_that_cannot_list_it_still_says_its_zone_is_gone() {
            let mut panel = Panel::moved_home(Location { zone: zone(), path: "/root".into() }, "/root".into());
            panel.failed(SourceError::NotFound);
            panel.move_cursor(&CursorMove::First).unwrap();
            let view = panel.view(None);
            assert_eq!((view.listing, view.status), (ListingState::Failed, core_text(PANEL_ZONE_GONE)));
        }

        #[test]
        fn a_listing_that_runs_out_of_ids_leaves_the_panel_as_it_was() {
            let mut panel = sample();
            let before = names(&panel);
            let mut spent = IdCounter::starting_at(u32::MAX);
            assert_eq!(
                panel.listed(vec![Entry::new("x", EntryKind::File, 1)], &mut spent),
                Err(CommandError::Internal)
            );
            assert_eq!(names(&panel), before);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_new_panel_is_loading() {
            let view = panel_at("/root").view(None);
            assert_eq!(view.listing, ListingState::Loading);
            assert_eq!(view.status, core_text(PANEL_LOADING));
        }

        #[test]
        fn lists_folders_first_and_gives_fresh_ids() {
            let mut ids = IdCounter::new();
            let mut panel = panel_at("/root");
            panel
                .listed(vec![Entry::new("b", EntryKind::File, 7), Entry::new("a", EntryKind::Folder, 0)], &mut ids)
                .unwrap();
            let view = panel.view(None);
            assert_eq!(view.listing, ListingState::Ready);
            let found: Vec<_> = view.entries.iter().map(|e| (e.name.as_str(), e.size)).collect();
            assert_eq!(found, [("a", None), ("b", Some(ByteSize::new(7)))]);
            assert_eq!(view.cursor, Some(view.entries[0].id));

            panel.listed(vec![Entry::new("c", EntryKind::File, 1)], &mut ids).unwrap();
            let again = panel.view(None);
            assert!(again.entries[0].id > view.entries[1].id);
            assert_eq!(again.selected, Vec::<EntryId>::new());
            assert_eq!(
                again.status,
                core_text(PANEL_SUMMARY).with("count", TextArg::Count(1)).with("selected", TextArg::Count(0))
            );
        }

        #[test]
        fn moves_the_cursor_to_an_entry_and_by_steps() {
            let mut panel = sample();
            assert_eq!(cursor_name(&panel).as_deref(), Some("docs"));
            panel.move_cursor(&CursorMove::Next).unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some("a.link"));
            panel.move_cursor(&CursorMove::Last).unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some("b.txt"));
            panel.move_cursor(&CursorMove::Previous).unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some("a.link"));
            panel.move_cursor(&CursorMove::First).unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some("docs"));
            let to = CursorMove::To { entry: id_of(&panel, "b.txt") };
            panel.move_cursor(&to).unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some("b.txt"));
        }

        #[test]
        fn toggles_the_selection_and_keeps_it_in_listing_order() {
            let mut panel = sample();
            let (docs, file) = (id_of(&panel, "docs"), id_of(&panel, "b.txt"));
            panel.toggle_select(file).unwrap();
            panel.toggle_select(docs).unwrap();
            assert_eq!(panel.view(None).selected, [docs, file]);
            assert_eq!(
                panel.view(None).status,
                core_text(PANEL_SUMMARY).with("count", TextArg::Count(3)).with("selected", TextArg::Count(2))
            );
            panel.toggle_select(docs).unwrap();
            assert_eq!(panel.view(None).selected, [file]);
        }

        #[test]
        fn the_target_holds_the_cursor_and_the_selection() {
            let mut panel = sample();
            panel.toggle_select(id_of(&panel, "b.txt")).unwrap();
            let target = panel.target(PanelId::Right);
            assert_eq!(target.panel, PanelId::Right);
            assert_eq!(target.folder, Location { zone: zone(), path: "/root".into() });
            let cursor = target.cursor.unwrap();
            assert_eq!((cursor.name.as_str(), cursor.kind, cursor.size), ("docs", EntryKind::Folder, None));
            assert_eq!(cursor.location.path, PathBuf::from("/root/docs"));
            let selected = &target.selected;
            assert_eq!(selected.len(), 1);
            assert_eq!((selected[0].name.as_str(), selected[0].size), ("b.txt", Some(ByteSize::new(7))));
            assert_eq!(selected[0].location.path, PathBuf::from("/root/b.txt"));
        }

        #[test]
        fn opening_a_folder_gives_its_location() {
            let panel = sample();
            let folder = panel.folder_of(id_of(&panel, "docs")).unwrap();
            assert_eq!(folder, Location { zone: zone(), path: "/root/docs".into() });
        }

        #[test]
        fn path_view_names_the_folders_from_the_root() {
            assert_eq!(panel_at("/root").view(None).folder.segments, Vec::<String>::new());
            assert_eq!(panel_at("/root/a/b").view(None).folder.segments, ["a", "b"]);
        }

        #[test]
        fn the_view_carries_the_zone_and_its_space() {
            let space = Space { free: ByteSize::new(1), total: ByteSize::new(2) };
            let view = panel_at("/root").view(Some(space));
            assert_eq!((view.zone, view.space), (zone(), Some(space)));
        }

        #[test]
        fn a_panel_moved_home_says_why_until_the_next_command() {
            let mut panel = Panel::moved_home(Location { zone: zone(), path: "/root".into() }, "/root".into());
            assert_eq!(panel.view(None).status, core_text(PANEL_LOADING));
            panel.listed(vec![Entry::new("a", EntryKind::File, 1)], &mut IdCounter::new()).unwrap();
            assert_eq!(panel.view(None).status, core_text(PANEL_ZONE_GONE));
            panel.move_cursor(&CursorMove::First).unwrap();
            assert_eq!(
                panel.view(None).status,
                core_text(PANEL_SUMMARY).with("count", TextArg::Count(1)).with("selected", TextArg::Count(0))
            );
        }

        #[test]
        fn the_panels_hold_two_panels_and_the_focus() {
            let mut panels = Panels::new(panel_at("/root/l"), panel_at("/root/r"));
            assert_eq!(panels.active(), PanelId::Left);
            panels.set_active(PanelId::Right);
            assert_eq!(panels.active(), PanelId::Right);
            assert_eq!(panels.get(PanelId::Left).view(None).folder.segments, ["l"]);
            panels.get_mut(PanelId::Right).failed(SourceError::Gone);
            assert_eq!(panels.get(PanelId::Right).view(None).listing, ListingState::Failed);
            assert_eq!(panels.get(PanelId::Left).view(None).listing, ListingState::Loading);
        }
    }
}
