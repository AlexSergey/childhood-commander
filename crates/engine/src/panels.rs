//! The two panels as plain data: folder, listing, cursor and selection.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};

use commander_core::{
    Availability, ByteSize, CommandError, ContextPlace, CursorAt, CursorMove, Entry, EntryId, EntryKind, EntryRef,
    EntryView, ListingState, Location, MaskMode, NamePattern, PANEL_LOADING, PANEL_MASK_MATCHED, PANEL_MASK_NONE,
    PANEL_SUMMARY, PANEL_ZONE_GONE, PanelId, PanelView, PathStart, PathView, RowWindow, Sort, SourceError, Space,
    Target, Text, TextArg, ZoneId, core_text, extension_of, sort_for_panel,
};

use crate::engine::MAX_WINDOW;
use crate::ids::IdCounter;
use crate::listing::Arrival;

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

fn row_index(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// The names of the folders from `root` down to `path`; none when `path` is not below `root`.
fn names_below<'a>(root: &Path, path: &'a Path) -> Vec<&'a OsStr> {
    path.strip_prefix(root)
        .unwrap_or(Path::new(""))
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect()
}

/// The rows of the listing a panel sends: `first..first + count`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Window {
    pub(crate) first: u32,
    pub(crate) count: u32,
}

impl Default for Window {
    fn default() -> Self {
        Self { first: 0, count: 64 }
    }
}

/// An open that waits for its listing while the panel keeps showing the old one.
#[derive(Debug)]
pub(crate) struct Pending {
    pub(crate) location: Location,
    pub(crate) root: PathBuf,
    pub(crate) arrival: Arrival,
}

/// One panel: the folder it shows (under its zone's root), what was listed there, the cursor and the selection.
#[derive(Debug)]
pub(crate) struct Panel {
    location: Location,
    root: PathBuf,
    entries: Vec<(EntryView, PathBuf)>,
    cursor: Option<EntryId>,
    selected: BTreeSet<EntryId>,
    window: Window,
    listing: ListingState,
    status: Text,
    /// The panel was moved here because its zone is gone: once listed, the status says so until the next command.
    zone_gone: bool,
    /// The name of the entry the cursor lands on when the listing arrives; none: the first row.
    land_on: Option<OsString>,
    /// The names of the entries selected again when the listing arrives (a folder listed again after an operation).
    reselect: Vec<OsString>,
    /// The open waiting for its listing; the panel shows `Loading` over its old rows.
    pending: Option<Pending>,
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
            window: Window::default(),
            listing: ListingState::Loading,
            status: core_text(PANEL_LOADING),
            zone_gone: false,
            land_on: None,
            reselect: Vec::new(),
            pending: None,
        }
    }

    /// A panel moved to `location` because the zone it showed is gone; once listed, its status says so.
    pub(crate) fn moved_home(location: Location, root: PathBuf) -> Self {
        Self { zone_gone: true, ..Self::loading(location, root) }
    }

    /// Whether the panel shows a listing that is in, so a failed open can leave it as it is.
    pub(crate) fn is_ready(&self) -> bool {
        self.listing == ListingState::Ready
    }

    /// On a `Ready` panel: keeps folder, rows, cursor, selection and window; the view says `Loading`.
    /// A pending open it already had is dropped.
    pub(crate) fn begin(&mut self, pending: Pending) {
        self.pending = Some(pending);
    }

    /// The read failed: the panel is as it was before `begin`, `Ready` with its summary.
    /// Returns whether an open was pending.
    pub(crate) fn abandon(&mut self) -> bool {
        self.pending.take().is_some()
    }

    /// The zone of the open that waits for its listing, if one does.
    pub(crate) fn pending_zone(&self) -> Option<ZoneId> {
        self.pending.as_ref().map(|pending| pending.location.zone)
    }

    /// The pending open's listing is in: the panel moves to its folder; the rows are replaced by `listed`. A folder
    /// listed again keeps the cursor on its entry's name (a name to land on already asked for wins) and, when asked,
    /// the selected entries' names.
    pub(crate) fn arrive(&mut self) {
        if let Some(Pending { location, root, arrival }) = self.pending.take() {
            self.location = location;
            self.root = root;
            self.zone_gone = false;
            match arrival {
                Arrival::Up { left } => self.land_on = Some(left),
                Arrival::Refreshed { keep_selection } => {
                    if self.land_on.is_none() {
                        self.land_on = self.names_of(|id| self.cursor == Some(id)).pop();
                    }
                    if keep_selection {
                        self.reselect = self.names_of(|id| self.selected.contains(&id));
                    }
                }
                Arrival::Opened | Arrival::ZoneGone => {}
            }
        }
    }

    /// The names of the listed entries (never the parent row) whose id `pick` takes.
    fn names_of(&self, pick: impl Fn(EntryId) -> bool) -> Vec<OsString> {
        self.entries
            .iter()
            .filter(|(view, _)| view.kind != EntryKind::Parent && pick(view.id))
            .filter_map(|(_, path)| path.file_name().map(OsStr::to_os_string))
            .collect()
    }

    /// Asks the cursor to land on the entry `name` when the listing arrives.
    pub(crate) fn land_on(&mut self, name: OsString) {
        self.land_on = Some(name);
    }

    /// Takes the name the cursor is to land on, once.
    pub(crate) fn take_land_on(&mut self) -> Option<OsString> {
        self.land_on.take()
    }

    /// The rows the panel sends.
    pub(crate) fn window(&self) -> Window {
        self.window
    }

    /// Shows `count` rows from `first`: `count` is clamped to `1..=MAX_WINDOW`, `first` to the listing (0 when empty).
    /// The cursor stays where it is.
    pub(crate) fn show_rows(&mut self, first: u32, count: u32) {
        self.window.count = count.clamp(1, MAX_WINDOW);
        self.window.first = first.min(row_index(self.entries.len().saturating_sub(1)));
    }

    /// The folder the panel shows.
    pub(crate) fn location(&self) -> &Location {
        &self.location
    }

    /// Sorts with `sort_for_panel`, gives ids, adds the parent row first when the folder is below the zone's root,
    /// puts the cursor on the entry named `land_on` (else on the first row), selects again the entries named in
    /// `reselect` (none unless the folder is listed again after an operation that did not complete).
    /// On an error the panel stays as it was.
    pub(crate) fn listed(
        &mut self,
        mut entries: Vec<Entry>,
        ids: &mut IdCounter,
        land_on: Option<&OsStr>,
    ) -> Result<(), CommandError> {
        sort_for_panel(&mut entries);
        let mut rows = Vec::with_capacity(entries.len() + 1);
        if let Some(above) = self.location.path.parent().filter(|_| self.depth() > 0) {
            let view = EntryView {
                id: EntryId::new(ids.next()?),
                name: "..".to_owned(),
                kind: EntryKind::Parent,
                size: None,
                extension: None,
                modified: None,
                hidden: false,
                selected: false,
            };
            rows.push((view, above.to_path_buf()));
        }
        for entry in entries {
            let path = self.location.path.join(entry.os_name());
            let view = EntryView {
                id: EntryId::new(ids.next()?),
                kind: entry.kind,
                size: (entry.kind != EntryKind::Folder).then(|| ByteSize::new(entry.size)),
                extension: extension_of(&entry.name, entry.kind).map(str::to_owned),
                modified: entry.modified,
                hidden: entry.hidden,
                selected: false,
                name: entry.name,
            };
            rows.push((view, path));
        }
        self.entries = rows;
        let landed = land_on.and_then(|name| {
            self.entries.iter().find(|(view, path)| view.kind != EntryKind::Parent && path.file_name() == Some(name))
        });
        self.cursor = landed.or_else(|| self.entries.first()).map(|(view, _)| view.id);
        let reselect = std::mem::take(&mut self.reselect);
        self.selected = self
            .entries
            .iter()
            .filter(|(view, path)| {
                view.kind != EntryKind::Parent
                    && path.file_name().is_some_and(|name| reselect.iter().any(|r| r == name))
            })
            .map(|(view, _)| view.id)
            .collect();
        self.window.first = 0;
        if let Some(at) = self.cursor_position() {
            self.keep_cursor_in_window(at);
        }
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
        self.window.first = 0;
        self.pending = None;
        self.listing = ListingState::Failed;
        self.status = if self.zone_gone { core_text(PANEL_ZONE_GONE) } else { Text::new(error.text()) };
    }

    /// Moves the cursor and shifts the window to keep it in view; a move past the last or before the first entry
    /// stays where it is. A page is the window's count less one row, at least one.
    pub(crate) fn move_cursor(&mut self, to: &CursorMove) -> Result<(), CommandError> {
        let last = self.entries.len().checked_sub(1);
        let page = usize::try_from(self.window.count.saturating_sub(1).max(1)).unwrap_or(1);
        let target = match to {
            CursorMove::To { entry } => Some(self.position(*entry)?),
            CursorMove::First => last.map(|_| 0),
            CursorMove::Last => last,
            CursorMove::Next => self.cursor_position().zip(last).map(|(at, last)| (at + 1).min(last)),
            CursorMove::Previous => self.cursor_position().map(|at| at.saturating_sub(1)),
            CursorMove::PageDown => {
                self.cursor_position().zip(last).map(|(at, last)| at.saturating_add(page).min(last))
            }
            CursorMove::PageUp => self.cursor_position().map(|at| at.saturating_sub(page)),
        };
        if let Some(at) = target {
            self.cursor = self.entries.get(at).map(|(view, _)| view.id);
            self.keep_cursor_in_window(at);
        }
        if self.listing == ListingState::Ready {
            self.refresh_status();
        }
        Ok(())
    }

    fn keep_cursor_in_window(&mut self, at: usize) {
        let at = row_index(at);
        if at < self.window.first {
            self.window.first = at;
        } else if at >= self.window.first.saturating_add(self.window.count) {
            self.window.first = at + 1 - self.window.count;
        }
    }

    /// Selects `entry`, or unselects it when it is selected.
    /// The parent row cannot be selected: toggling it changes nothing.
    pub(crate) fn toggle_select(&mut self, entry: EntryId) -> Result<(), CommandError> {
        if self.row(entry)?.0.kind == EntryKind::Parent {
            return Ok(());
        }
        if !self.selected.remove(&entry) {
            self.selected.insert(entry);
        }
        self.refresh_status();
        Ok(())
    }

    /// Selects (`Add`) or unselects (`Remove`) every row `pattern` selects; the status says how many matched `mask`
    /// and how many are selected now. The cursor and the window do not move.
    pub(crate) fn select_by_mask(&mut self, pattern: &NamePattern, mode: MaskMode, mask: &str) {
        let matches: Vec<EntryId> = self
            .entries
            .iter()
            .filter(|(view, _)| pattern.selects(&view.name, view.kind))
            .map(|(view, _)| view.id)
            .collect();
        for id in &matches {
            match mode {
                MaskMode::Add => self.selected.insert(*id),
                MaskMode::Remove => self.selected.remove(id),
            };
        }
        self.zone_gone = false;
        let mask = TextArg::Text(mask.to_owned());
        let selected = TextArg::Count(count(self.selected.len()));
        self.status = if matches.is_empty() {
            core_text(PANEL_MASK_NONE).with("mask", mask).with("selected", selected)
        } else {
            core_text(PANEL_MASK_MATCHED)
                .with("count", TextArg::Count(count(matches.len())))
                .with("mask", mask)
                .with("selected", selected)
        };
    }

    /// The row under the cursor, if any.
    pub(crate) fn cursor_entry(&self) -> Option<&EntryView> {
        self.cursor.and_then(|id| self.row(id).ok()).map(|(view, _)| view)
    }

    /// Where a right-click on `entry` lands: `Background` for `None` and for the parent row, `Selection` whenever
    /// something is selected (the actions act on the whole selection), else `Entry`; `UnknownEntry` for an id the
    /// panel does not list.
    pub(crate) fn context_place(&self, entry: Option<EntryId>) -> Result<ContextPlace, CommandError> {
        let Some(entry) = entry else {
            return Ok(ContextPlace::Background);
        };
        let (view, _) = self.row(entry)?;
        Ok(if view.kind == EntryKind::Parent {
            ContextPlace::Background
        } else if !self.selected.is_empty() {
            ContextPlace::Selection
        } else {
            ContextPlace::Entry
        })
    }

    /// The folder to open for `entry`: `NotAFolder` for a file or a link, `UnknownEntry` for a stale id.
    pub(crate) fn folder_of(&self, entry: EntryId) -> Result<Location, CommandError> {
        let (view, path) = self.row(entry)?;
        match view.kind {
            EntryKind::Folder => Ok(Location { zone: self.location.zone, path: path.clone() }),
            EntryKind::File | EntryKind::Link | EntryKind::Parent => Err(CommandError::NotAFolder),
        }
    }

    /// Whether `entry` is the parent row.
    pub(crate) fn is_parent(&self, entry: EntryId) -> bool {
        self.row(entry).is_ok_and(|(view, _)| view.kind == EntryKind::Parent)
    }

    /// The first `depth` segments of the folder below the zone's root as a location, with the name of the segment
    /// after them (the folder left when going up to it); none when `depth` reaches the folder itself or beyond.
    pub(crate) fn ancestor(&self, depth: u32) -> Option<(Location, OsString)> {
        let names = names_below(&self.root, &self.location.path);
        let depth = usize::try_from(depth).ok()?;
        let left = (*names.get(depth)?).to_os_string();
        let path = names.iter().take(depth).fold(self.root.clone(), |path, name| path.join(name));
        Some((Location { zone: self.location.zone, path }, left))
    }

    /// How many folders the panel is below its zone's root.
    pub(crate) fn depth(&self) -> usize {
        names_below(&self.root, &self.location.path).len()
    }

    /// The folder the panel shows, or the one it is going to while an open waits for its listing.
    pub(crate) fn heading_to(&self) -> &Location {
        self.pending.as_ref().map_or(&self.location, |pending| &pending.location)
    }

    /// What an action started in this panel acts on.
    pub(crate) fn target(&self, panel: PanelId, other_folder: &Location) -> Target {
        Target {
            panel,
            folder: self.location.clone(),
            other_folder: other_folder.clone(),
            cursor: self.cursor.and_then(|id| self.entry_ref(id)),
            selected: self.selected.iter().filter_map(|id| self.entry_ref(*id)).collect(),
        }
    }

    /// What the menus allow here: the same rule as `target(..).applies(..)`, through the same `entry_ref`.
    pub(crate) fn availability(&self) -> Availability {
        let is_entry = |id: &EntryId| self.entry_ref(*id).is_some();
        Availability {
            cursor: self.cursor.as_ref().is_some_and(is_entry),
            selection: self.selected.iter().any(is_entry),
        }
    }

    /// What the UI draws; `space` is the zone's and `home` the home folder on the startup disk, which the state knows
    /// and the panel does not.
    pub(crate) fn view(&self, space: Option<Space>, home: Option<&Location>) -> PanelView {
        PanelView {
            zone: self.location.zone,
            space,
            folder: self.path_view(home),
            total: row_index(self.entries.len()),
            rows: self.rows(),
            cursor: self.cursor.zip(self.cursor_position()).map(|(entry, at)| CursorAt { entry, index: row_index(at) }),
            selected: row_index(self.selected.len()),
            sort: Sort::default(),
            listing: if self.pending.is_some() { ListingState::Loading } else { self.listing },
            status: if self.pending.is_some() { core_text(PANEL_LOADING) } else { self.status.clone() },
        }
    }

    fn rows(&self) -> RowWindow {
        let first = usize::try_from(self.window.first).unwrap_or(usize::MAX);
        let wanted = usize::try_from(self.window.count).unwrap_or(usize::MAX);
        let entries = self
            .entries
            .iter()
            .skip(first)
            .take(wanted)
            .map(|(view, _)| EntryView { selected: self.selected.contains(&view.id), ..view.clone() })
            .collect();
        RowWindow { first: self.window.first, entries }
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
        if view.kind == EntryKind::Parent {
            return None;
        }
        Some(EntryRef {
            id,
            location: Location { zone: self.location.zone, path: path.clone() },
            name: view.name.clone(),
            kind: view.kind,
            size: view.size,
        })
    }

    /// The folder's names below the zone's root; the path starts at `home` when the folder is in home's zone and is
    /// home or below it, home being below the zone's root.
    fn path_view(&self, home: Option<&Location>) -> PathView {
        let segments = names_below(&self.root, &self.location.path)
            .iter()
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        let start = home
            .filter(|home| home.zone == self.location.zone && self.location.path.starts_with(&home.path))
            .filter(|home| home.path.starts_with(&self.root))
            .and_then(|home| u32::try_from(names_below(&self.root, &home.path).len()).ok())
            .filter(|depth| *depth > 0)
            .map_or(PathStart::ZoneRoot, |depth| PathStart::Home { depth });
        PathView { segments, start }
    }

    fn parent_rows(&self) -> usize {
        usize::from(self.entries.first().is_some_and(|(view, _)| view.kind == EntryKind::Parent))
    }

    fn refresh_status(&mut self) {
        self.zone_gone = false;
        self.status = core_text(PANEL_SUMMARY)
            .with("count", TextArg::Count(count(self.entries.len().saturating_sub(self.parent_rows()))))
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
    use std::ffi::{OsStr, OsString};
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    use super::*;
    use commander_core::{ContextPlace, MaskMode, NamePattern, PANEL_MASK_MATCHED, PANEL_MASK_NONE, ZoneId};

    fn zone() -> ZoneId {
        ZoneId::new(1)
    }

    fn panel_at(path: &str) -> Panel {
        Panel::loading(Location { zone: zone(), path: path.into() }, "/root".into())
    }

    fn listed(entries: Vec<Entry>) -> Panel {
        let mut panel = panel_at("/root");
        panel.listed(entries, &mut IdCounter::new(), None).unwrap();
        panel
    }

    fn sample() -> Panel {
        listed(vec![
            Entry::new("b.txt", EntryKind::File, 7),
            Entry::new("docs", EntryKind::Folder, 0),
            Entry::new("a.link", EntryKind::Link, 1),
        ])
    }

    fn below_the_root() -> Panel {
        let mut panel = panel_at("/root/a");
        panel
            .listed(
                vec![Entry::new("f.txt", EntryKind::File, 1), Entry::new("docs", EntryKind::Folder, 0)],
                &mut IdCounter::new(),
                None,
            )
            .unwrap();
        panel
    }

    /// Below the root: `..`, the folder `old.txt`, `a.jpg`, `b.jpg` and `c.txt`.
    fn pictures() -> Panel {
        let mut panel = panel_at("/root/a");
        let entries = vec![
            Entry::new("a.jpg", EntryKind::File, 1),
            Entry::new("b.jpg", EntryKind::File, 2),
            Entry::new("c.txt", EntryKind::File, 3),
            Entry::new("old.txt", EntryKind::Folder, 0),
        ];
        panel.listed(entries, &mut IdCounter::new(), None).unwrap();
        panel
    }

    fn by_mask(panel: &mut Panel, mode: MaskMode, mask: &str) {
        panel.select_by_mask(&NamePattern::parse(mask).unwrap(), mode, mask);
    }

    fn selected_names(panel: &Panel) -> Vec<String> {
        panel.view(None, None).rows.entries.into_iter().filter(|entry| entry.selected).map(|entry| entry.name).collect()
    }

    fn matched(count: u64, mask: &str, selected: u64) -> Text {
        core_text(PANEL_MASK_MATCHED)
            .with("count", TextArg::Count(count))
            .with("mask", TextArg::Text(mask.to_owned()))
            .with("selected", TextArg::Count(selected))
    }

    fn numbered(total: usize) -> Panel {
        listed((0..total).map(|at| Entry::new(format!("f{at:05}"), EntryKind::File, 1)).collect())
    }

    fn id_of_at(panel: &Panel, at: usize) -> EntryId {
        panel.entries[at].0.id
    }

    fn cursor_index(panel: &Panel) -> Option<u32> {
        panel.view(None, None).cursor.map(|at| at.index)
    }

    fn names(panel: &Panel) -> Vec<String> {
        panel.view(None, None).rows.entries.into_iter().map(|entry| entry.name).collect()
    }

    fn id_of(panel: &Panel, name: &str) -> EntryId {
        panel.view(None, None).rows.entries.into_iter().find(|entry| entry.name == name).map(|entry| entry.id).unwrap()
    }

    fn cursor_name(panel: &Panel) -> Option<String> {
        let view = panel.view(None, None);
        let at = view.cursor?.entry;
        view.rows.entries.into_iter().find(|entry| entry.id == at).map(|entry| entry.name)
    }

    fn pending_at(path: &str, arrival: Arrival) -> Pending {
        Pending { location: Location { zone: zone(), path: path.into() }, root: "/root".into(), arrival }
    }

    /// The home folder: two folders below the root of the panels' zone.
    fn home() -> Location {
        Location { zone: zone(), path: "/root/Users/me".into() }
    }

    fn home_start() -> PathStart {
        PathStart::Home { depth: 2 }
    }

    fn start_at(panel: &Panel, home: &Location) -> PathStart {
        panel.view(None, Some(home)).folder.start
    }

    mod negative {
        use super::*;

        #[test]
        fn a_stale_entry_has_no_context_place() {
            let panel = below_the_root();
            let stale = EntryId::new(999);
            assert_eq!(panel.context_place(Some(stale)), Err(CommandError::UnknownEntry { entry: stale }));
        }

        #[test]
        fn the_parent_row_is_the_background() {
            let panel = below_the_root();
            let parent = panel.view(None, None).rows.entries[0].id;
            assert_eq!(panel.context_place(Some(parent)), Ok(ContextPlace::Background));
        }

        #[test]
        fn a_mask_matching_nothing_selects_nothing_and_says_so() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Add, "*.png");
            let view = panel.view(None, None);
            assert_eq!(view.selected, 0);
            assert_eq!(
                view.status,
                core_text(PANEL_MASK_NONE)
                    .with("mask", TextArg::Text("*.png".to_owned()))
                    .with("selected", TextArg::Count(0))
            );
        }

        #[test]
        fn a_file_mask_selects_neither_the_parent_row_nor_a_folder() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Add, "*.txt");
            assert_eq!(selected_names(&panel), ["c.txt"]);
            assert_eq!(panel.view(None, None).status, matched(1, "*.txt", 1));
        }

        #[test]
        fn unselecting_from_an_empty_selection_changes_nothing() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Remove, "*.jpg");
            assert_eq!(panel.view(None, None).selected, 0);
            assert_eq!(panel.view(None, None).status, matched(2, "*.jpg", 0));
        }

        #[test]
        fn a_path_above_home_starts_at_the_zone_root() {
            assert_eq!(start_at(&panel_at("/root/Users"), &home()), PathStart::ZoneRoot);
            assert_eq!(start_at(&panel_at("/root"), &home()), PathStart::ZoneRoot);
        }

        #[test]
        fn a_path_beside_home_starts_at_the_zone_root() {
            assert_eq!(start_at(&panel_at("/root/Users/me2"), &home()), PathStart::ZoneRoot);
            assert_eq!(start_at(&panel_at("/root/Users/other/me"), &home()), PathStart::ZoneRoot);
        }

        #[test]
        fn a_path_on_another_zone_starts_at_its_root_even_below_the_home_path() {
            let elsewhere = Location { zone: ZoneId::new(2), path: "/root/Users/me".into() };
            assert_eq!(start_at(&panel_at("/root/Users/me/docs"), &elsewhere), PathStart::ZoneRoot);
        }

        #[test]
        fn a_home_at_the_zone_root_or_outside_it_starts_the_path_at_the_root() {
            let at_root = Location { zone: zone(), path: "/root".into() };
            assert_eq!(start_at(&panel_at("/root/docs"), &at_root), PathStart::ZoneRoot);
            let outside = Location { zone: zone(), path: "/".into() };
            assert_eq!(start_at(&panel_at("/root/docs"), &outside), PathStart::ZoneRoot);
        }

        #[test]
        fn without_a_home_the_path_starts_at_the_zone_root() {
            assert_eq!(panel_at("/root/Users/me").view(None, None).folder.start, PathStart::ZoneRoot);
        }

        fn lossy_pair() -> Panel {
            listed(vec![
                Entry::from_os(OsStr::from_bytes(b"a\xff"), EntryKind::File, 1),
                Entry::from_os(OsStr::from_bytes(b"a\xfe"), EntryKind::File, 2),
            ])
        }

        #[test]
        fn two_lossy_names_never_share_a_path() {
            let mut panel = lossy_pair();
            let first = panel.target(PanelId::Left, &panel.location().clone()).cursor.unwrap();
            panel.move_cursor(&CursorMove::Next).unwrap();
            let second = panel.target(PanelId::Left, &panel.location().clone()).cursor.unwrap();
            assert_eq!((first.name.as_str(), second.name.as_str()), ("a\u{FFFD}", "a\u{FFFD}"));
            assert_ne!(first.location.path, second.location.path);
        }

        #[test]
        fn a_lossy_name_keeps_its_exact_path() {
            let panel = listed(vec![Entry::from_os(OsStr::from_bytes(b"a\xff"), EntryKind::File, 1)]);
            let at = panel.target(PanelId::Left, &panel.location().clone()).cursor.unwrap();
            assert_eq!(at.location.path, PathBuf::from("/root").join(OsString::from_vec(b"a\xff".to_vec())));
        }

        #[test]
        fn abandoning_without_a_pending_open_changes_nothing() {
            let mut panel = sample();
            let before = panel.view(None, None);
            assert!(!panel.abandon());
            assert_eq!(panel.view(None, None), before);
        }

        #[test]
        fn an_abandoned_open_leaves_the_panel_as_it_was() {
            let mut panel = sample();
            let before = panel.view(None, None);
            panel.begin(pending_at("/root/docs", Arrival::Opened));
            assert!(panel.abandon());
            assert_eq!(panel.view(None, None), before);
        }

        #[test]
        fn a_failed_panel_drops_its_pending_open() {
            let mut panel = sample();
            panel.begin(pending_at("/root/docs", Arrival::Opened));
            panel.failed(SourceError::Gone);
            assert!(!panel.abandon());
            assert_eq!(panel.view(None, None).listing, ListingState::Failed);
        }

        #[test]
        fn the_root_lists_no_parent_row() {
            let panel = sample();
            assert!(names(&panel).iter().all(|name| name != ".."));
            assert_eq!(panel.view(None, None).total, 3);
        }

        #[test]
        fn toggling_the_parent_row_changes_nothing() {
            let mut panel = below_the_root();
            let parent = id_of(&panel, "..");
            panel.toggle_select(parent).unwrap();
            let view = panel.view(None, None);
            assert_eq!(view.selected, 0);
            assert!(view.rows.entries.iter().all(|row| !row.selected));
        }

        #[test]
        fn the_parent_row_is_never_in_the_target() {
            let panel = below_the_root();
            assert_eq!(cursor_name(&panel).as_deref(), Some(".."));
            let target = panel.target(PanelId::Left, &panel.location().clone());
            assert_eq!(target.cursor, None);
            assert_eq!(target.selected, []);
        }

        #[test]
        fn the_status_count_leaves_the_parent_row_out() {
            let panel = below_the_root();
            assert_eq!(panel.view(None, None).total, 3);
            assert_eq!(
                panel.view(None, None).status,
                core_text(PANEL_SUMMARY).with("count", TextArg::Count(2)).with("selected", TextArg::Count(0))
            );
        }

        #[test]
        fn the_parent_row_is_not_a_folder_to_open_here() {
            let panel = below_the_root();
            assert_eq!(panel.folder_of(id_of(&panel, "..")), Err(CommandError::NotAFolder));
        }

        #[test]
        fn a_left_folder_gone_meanwhile_lands_on_the_first_row() {
            let mut panel = panel_at("/root/a");
            panel
                .listed(
                    vec![Entry::new("other", EntryKind::Folder, 0)],
                    &mut IdCounter::new(),
                    Some(OsStr::new("gone")),
                )
                .unwrap();
            assert_eq!(cursor_name(&panel).as_deref(), Some(".."));
        }

        #[test]
        fn no_ancestor_at_or_below_the_current_depth() {
            let panel = panel_at("/root/a/b");
            assert_eq!(panel.depth(), 2);
            assert_eq!(panel.ancestor(2), None);
            assert_eq!(panel.ancestor(9), None);
            assert_eq!(panel_at("/root").ancestor(0), None);
        }

        #[test]
        fn page_down_on_the_last_row_stays() {
            let mut panel = numbered(100);
            panel.move_cursor(&CursorMove::Last).unwrap();
            panel.move_cursor(&CursorMove::PageDown).unwrap();
            assert_eq!(cursor_index(&panel), Some(99));
        }

        #[test]
        fn page_up_on_the_first_row_stays() {
            let mut panel = numbered(100);
            panel.move_cursor(&CursorMove::PageUp).unwrap();
            assert_eq!(cursor_index(&panel), Some(0));
            assert_eq!(panel.view(None, None).rows.first, 0);
        }

        #[test]
        fn show_rows_beyond_the_total_clamps_to_the_last_row() {
            let mut panel = numbered(10);
            panel.show_rows(500, 4);
            let view = panel.view(None, None);
            assert_eq!((view.rows.first, view.rows.entries.len()), (9, 1));
        }

        #[test]
        fn show_rows_clamps_the_count_to_max_window() {
            let mut panel = numbered(1_000);
            panel.show_rows(0, 10_000);
            assert_eq!(panel.window().count, MAX_WINDOW);
            assert_eq!(panel.view(None, None).rows.entries.len(), 256);
        }

        #[test]
        fn show_rows_with_count_zero_shows_one_row() {
            let mut panel = numbered(10);
            panel.show_rows(3, 0);
            let view = panel.view(None, None);
            assert_eq!((view.rows.first, view.rows.entries.len()), (3, 1));
        }

        #[test]
        fn an_empty_panel_has_no_cursor_and_no_rows() {
            let mut panel = listed(vec![]);
            panel.show_rows(5, 10);
            let view = panel.view(None, None);
            assert_eq!((view.total, view.rows.first, view.cursor), (0, 0, None));
            assert_eq!(view.rows.entries, []);
            panel.move_cursor(&CursorMove::PageDown).unwrap();
            assert_eq!(panel.view(None, None).cursor, None);
        }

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
            let last = panel.view(None, None).cursor;
            panel.move_cursor(&CursorMove::Next).unwrap();
            assert_eq!(panel.view(None, None).cursor, last);
            panel.move_cursor(&CursorMove::First).unwrap();
            let first = panel.view(None, None).cursor;
            panel.move_cursor(&CursorMove::Previous).unwrap();
            assert_eq!(panel.view(None, None).cursor, first);
        }

        #[test]
        fn an_empty_listing_has_no_cursor() {
            let mut panel = listed(vec![]);
            assert_eq!(panel.view(None, None).cursor, None);
            for go in [CursorMove::Next, CursorMove::Previous, CursorMove::First, CursorMove::Last] {
                panel.move_cursor(&go).unwrap();
                assert_eq!(panel.view(None, None).cursor, None);
            }
            assert_eq!(panel.target(PanelId::Left, &panel.location().clone()).cursor, None);
        }

        #[test]
        fn a_failed_listing_keeps_no_entries_and_says_why() {
            let mut panel = sample();
            panel.toggle_select(id_of(&panel, "docs")).unwrap();
            panel.failed(SourceError::PermissionDenied);
            let view = panel.view(None, None);
            assert_eq!(view.listing, ListingState::Failed);
            assert!(view.rows.entries.is_empty() && view.selected == 0 && view.cursor.is_none());
            assert_eq!(view.status, Text::new(SourceError::PermissionDenied.text()));
        }

        #[test]
        fn moving_on_a_failed_panel_keeps_the_text_saying_why() {
            let mut panel = panel_at("/root");
            panel.failed(SourceError::NotFound);
            panel.move_cursor(&CursorMove::First).unwrap();
            assert_eq!(panel.view(None, None).status, Text::new(SourceError::NotFound.text()));
        }

        #[test]
        fn a_panel_moved_home_that_cannot_list_it_still_says_its_zone_is_gone() {
            let mut panel = Panel::moved_home(Location { zone: zone(), path: "/root".into() }, "/root".into());
            panel.failed(SourceError::NotFound);
            panel.move_cursor(&CursorMove::First).unwrap();
            let view = panel.view(None, None);
            assert_eq!((view.listing, view.status), (ListingState::Failed, core_text(PANEL_ZONE_GONE)));
        }

        #[test]
        fn a_listing_that_runs_out_of_ids_leaves_the_panel_as_it_was() {
            let mut panel = sample();
            let before = names(&panel);
            let mut spent = IdCounter::starting_at(u32::MAX);
            assert_eq!(
                panel.listed(vec![Entry::new("x", EntryKind::File, 1)], &mut spent, None),
                Err(CommandError::Internal)
            );
            assert_eq!(names(&panel), before);
        }
    }

    mod positive {
        use super::*;
        use commander_core::Timestamp;

        #[test]
        fn no_entry_is_the_background() {
            assert_eq!(below_the_root().context_place(None), Ok(ContextPlace::Background));
        }

        #[test]
        fn an_entry_not_selected_is_an_entry() {
            let panel = below_the_root();
            assert_eq!(panel.context_place(Some(id_of(&panel, "f.txt"))), Ok(ContextPlace::Entry));
        }

        #[test]
        fn an_unselected_entry_beside_a_selection_is_the_selection() {
            let mut panel = below_the_root();
            panel.toggle_select(id_of(&panel, "f.txt")).unwrap();
            assert_eq!(panel.context_place(Some(id_of(&panel, "docs"))), Ok(ContextPlace::Selection));
            assert_eq!(selected_names(&panel), ["f.txt"]);
        }

        #[test]
        fn a_selected_entry_is_the_selection() {
            let mut panel = below_the_root();
            let id = id_of(&panel, "f.txt");
            panel.toggle_select(id).unwrap();
            assert_eq!(panel.context_place(Some(id)), Ok(ContextPlace::Selection));
        }

        #[test]
        fn a_mask_adds_its_matches_to_the_selection() {
            let mut panel = pictures();
            let text = id_of(&panel, "c.txt");
            panel.toggle_select(text).unwrap();
            let (cursor, window) = (panel.view(None, None).cursor, panel.window());
            by_mask(&mut panel, MaskMode::Add, "*.jpg");
            assert_eq!(selected_names(&panel), ["a.jpg", "b.jpg", "c.txt"]);
            assert_eq!(panel.view(None, None).status, matched(2, "*.jpg", 3));
            assert_eq!((panel.view(None, None).cursor, panel.window()), (cursor, window));
        }

        #[test]
        fn a_mask_removes_its_matches_from_the_selection() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Add, "*");
            assert_eq!(selected_names(&panel), ["a.jpg", "b.jpg", "c.txt"]);
            by_mask(&mut panel, MaskMode::Remove, "*.jpg");
            assert_eq!(selected_names(&panel), ["c.txt"]);
            assert_eq!(panel.view(None, None).status, matched(2, "*.jpg", 1));
        }

        #[test]
        fn the_next_cursor_move_brings_the_summary_back() {
            let mut panel = pictures();
            by_mask(&mut panel, MaskMode::Add, "*.jpg");
            panel.move_cursor(&CursorMove::Next).unwrap();
            assert_eq!(
                panel.view(None, None).status,
                core_text(PANEL_SUMMARY).with("count", TextArg::Count(4)).with("selected", TextArg::Count(2))
            );
        }

        #[test]
        fn the_cursor_entry_is_the_row_under_the_cursor() {
            let mut panel = pictures();
            assert_eq!(panel.cursor_entry().map(|entry| entry.name.as_str()), Some(".."));
            panel.move_cursor(&CursorMove::Last).unwrap();
            assert_eq!(panel.cursor_entry().map(|entry| entry.name.as_str()), Some("c.txt"));
        }

        #[test]
        fn a_listed_row_carries_extension_date_and_hidden() {
            let panel = listed(vec![
                Entry::new("a.tar.gz", EntryKind::File, 1).with_modified(Timestamp::from_secs(9)),
                Entry::new(".env", EntryKind::File, 1),
                Entry::new("docs.d", EntryKind::Folder, 0),
            ]);
            let rows = panel.view(None, None).rows.entries;
            let row = |name: &str| rows.iter().find(|row| row.name == name).unwrap();
            assert_eq!(row("a.tar.gz").extension.as_deref(), Some("gz"));
            assert_eq!(row("a.tar.gz").modified, Some(Timestamp::from_secs(9)));
            assert!(!row("a.tar.gz").hidden);
            assert_eq!((row(".env").extension.clone(), row(".env").hidden, row(".env").modified), (None, true, None));
            assert_eq!(row("docs.d").extension, None);
        }

        #[test]
        fn a_selected_row_says_so() {
            let mut panel = sample();
            let file = id_of(&panel, "b.txt");
            panel.toggle_select(file).unwrap();
            let selected: Vec<(String, bool)> =
                panel.view(None, None).rows.entries.into_iter().map(|row| (row.name, row.selected)).collect();
            assert_eq!(
                selected,
                [("docs".to_owned(), false), ("a.link".to_owned(), false), ("b.txt".to_owned(), true)]
            );
        }

        #[test]
        fn a_folder_below_the_root_lists_the_parent_row_first() {
            let panel = below_the_root();
            let rows = panel.view(None, None).rows.entries;
            let parent = &rows[0];
            assert_eq!((parent.name.as_str(), parent.kind), ("..", EntryKind::Parent));
            assert_eq!((parent.size, parent.extension.clone(), parent.modified), (None, None, None));
            assert!(!parent.hidden && !parent.selected);
            assert!(panel.is_parent(parent.id));
            assert_eq!(names(&panel), ["..", "docs", "f.txt"]);
        }

        #[test]
        fn the_parent_row_stands_for_the_folder_above() {
            let panel = below_the_root();
            assert_eq!(panel.entries[0].1, PathBuf::from("/root"));
        }

        #[test]
        fn landing_on_a_folder_puts_the_cursor_and_the_window_on_it() {
            let mut panel = panel_at("/root/a");
            let entries = (0..200).map(|at| Entry::new(format!("d{at:03}"), EntryKind::Folder, 0)).collect();
            panel.listed(entries, &mut IdCounter::new(), Some(OsStr::new("d150"))).unwrap();
            let view = panel.view(None, None);
            let at = view.cursor.unwrap();
            assert_eq!(at.index, 151);
            assert!(
                view.rows.first <= at.index
                    && at.index < view.rows.first + view.rows.entries.len().try_into().unwrap_or(0)
            );
            assert!(view.rows.entries.iter().any(|row| row.id == at.entry));
        }

        #[test]
        fn an_ancestor_is_the_root_and_the_first_segments() {
            let panel = panel_at("/root/a/b");
            let (location, left) = panel.ancestor(0).unwrap();
            assert_eq!((location.path, left), (PathBuf::from("/root"), OsString::from("a")));
            let (location, left) = panel.ancestor(1).unwrap();
            assert_eq!((location.path, left), (PathBuf::from("/root/a"), OsString::from("b")));
        }

        #[test]
        fn lands_on_an_exact_name() {
            let mut panel = panel_at("/root");
            let exact = OsStr::from_bytes(b"a\xff");
            let entries =
                vec![Entry::from_os(OsStr::new("b"), EntryKind::File, 1), Entry::from_os(exact, EntryKind::File, 1)];
            panel.listed(entries, &mut IdCounter::new(), Some(exact)).unwrap();
            let view = panel.view(None, None);
            let cursor = view.cursor.unwrap();
            assert_eq!(view.rows.entries[cursor.index as usize].name, "a\u{FFFD}");
        }

        #[test]
        fn going_up_from_a_lossy_folder_lands_on_it() {
            let exact = OsString::from_vec(b"a\xff".to_vec());
            let mut panel = panel_at("/root");
            panel.location.path = PathBuf::from("/root").join(&exact).join("b");
            let (location, left) = panel.ancestor(1).unwrap();
            assert_eq!(location.path, PathBuf::from("/root").join(&exact));
            assert_eq!(left, OsString::from("b"));
            let (location, left) = panel.ancestor(0).unwrap();
            assert_eq!((location.path, left.as_os_str()), (PathBuf::from("/root"), exact.as_os_str()));
            let mut above = panel_at("/root");
            let entries = vec![
                Entry::from_os(OsStr::new("z"), EntryKind::Folder, 0),
                Entry::from_os(&exact, EntryKind::Folder, 0),
            ];
            above.listed(entries, &mut IdCounter::new(), Some(&left)).unwrap();
            let view = above.view(None, None);
            assert_eq!(view.rows.entries[view.cursor.unwrap().index as usize].name, "a\u{FFFD}");
        }

        #[test]
        fn the_left_folder_is_asked_for_once() {
            let mut panel = panel_at("/root/a");
            panel.land_on(OsString::from("x"));
            assert_eq!(panel.take_land_on(), Some(OsString::from("x")));
            assert_eq!(panel.take_land_on(), None);
        }

        #[test]
        fn holding_next_past_the_window_shifts_it() {
            let mut panel = numbered(200);
            for _ in 0..64 {
                panel.move_cursor(&CursorMove::Next).unwrap();
            }
            let view = panel.view(None, None);
            assert_eq!((view.rows.first, view.rows.entries.len()), (1, 64));
            assert_eq!(view.cursor.map(|at| at.index), Some(64));
            assert!(view.rows.entries.iter().any(|row| Some(row.id) == view.cursor.map(|at| at.entry)));
        }

        #[test]
        fn page_down_moves_by_the_window_less_one() {
            let mut panel = numbered(200);
            panel.move_cursor(&CursorMove::PageDown).unwrap();
            assert_eq!(cursor_index(&panel), Some(63));
            panel.move_cursor(&CursorMove::PageDown).unwrap();
            assert_eq!(cursor_index(&panel), Some(126));
            assert_eq!(panel.view(None, None).rows.first, 63);
            panel.move_cursor(&CursorMove::PageUp).unwrap();
            assert_eq!(cursor_index(&panel), Some(63));
            assert_eq!(panel.view(None, None).rows.first, 63);
        }

        #[test]
        fn a_window_of_one_row_pages_by_one() {
            let mut panel = numbered(5);
            panel.show_rows(0, 1);
            panel.move_cursor(&CursorMove::PageDown).unwrap();
            assert_eq!(cursor_index(&panel), Some(1));
        }

        #[test]
        fn show_rows_sets_the_window_and_leaves_the_cursor() {
            let mut panel = numbered(100);
            panel.show_rows(50, 10);
            let view = panel.view(None, None);
            assert_eq!((view.rows.first, view.rows.entries.len(), view.total), (50, 10, 100));
            assert_eq!(view.rows.entries[0].name, "f00050");
            assert_eq!(view.cursor.map(|at| at.index), Some(0));
        }

        #[test]
        fn the_cursor_index_matches_its_row() {
            let mut panel = sample();
            panel.move_cursor(&CursorMove::Last).unwrap();
            let view = panel.view(None, None);
            let at = view.cursor.unwrap();
            assert_eq!(at.index, 2);
            assert_eq!(view.rows.entries[2].id, at.entry);
        }

        #[test]
        fn selected_counts_the_selection() {
            let mut panel = numbered(100);
            panel.show_rows(90, 5);
            let (far, near) = (id_of_at(&panel, 0), id_of_at(&panel, 91));
            panel.toggle_select(far).unwrap();
            panel.toggle_select(near).unwrap();
            let view = panel.view(None, None);
            assert_eq!(view.selected, 2);
            assert_eq!(view.rows.entries.iter().filter(|row| row.selected).count(), 1);
        }

        #[test]
        fn a_new_listing_puts_the_window_on_the_cursor_and_keeps_its_size() {
            let mut panel = numbered(300);
            panel.show_rows(100, 32);
            panel.listed(vec![Entry::new("x", EntryKind::File, 1)], &mut IdCounter::starting_at(10_000), None).unwrap();
            assert_eq!((panel.window().first, panel.window().count), (0, 32));
        }

        #[test]
        fn a_new_panel_is_loading() {
            let view = panel_at("/root").view(None, None);
            assert_eq!(view.listing, ListingState::Loading);
            assert_eq!(view.status, core_text(PANEL_LOADING));
        }

        #[test]
        fn lists_folders_first_and_gives_fresh_ids() {
            let mut ids = IdCounter::new();
            let mut panel = panel_at("/root");
            panel
                .listed(
                    vec![Entry::new("b", EntryKind::File, 7), Entry::new("a", EntryKind::Folder, 0)],
                    &mut ids,
                    None,
                )
                .unwrap();
            let view = panel.view(None, None);
            assert_eq!(view.listing, ListingState::Ready);
            let found: Vec<_> = view.rows.entries.iter().map(|e| (e.name.as_str(), e.size)).collect();
            assert_eq!(found, [("a", None), ("b", Some(ByteSize::new(7)))]);
            assert_eq!(view.cursor, Some(CursorAt { entry: view.rows.entries[0].id, index: 0 }));

            panel.listed(vec![Entry::new("c", EntryKind::File, 1)], &mut ids, None).unwrap();
            let again = panel.view(None, None);
            assert!(again.rows.entries[0].id > view.rows.entries[1].id);
            assert_eq!(again.selected, 0);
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
            assert_eq!(panel.view(None, None).selected, 2);
            assert_eq!(
                panel.view(None, None).status,
                core_text(PANEL_SUMMARY).with("count", TextArg::Count(3)).with("selected", TextArg::Count(2))
            );
            panel.toggle_select(docs).unwrap();
            assert_eq!(panel.view(None, None).selected, 1);
        }

        #[test]
        fn the_target_holds_the_cursor_and_the_selection() {
            let mut panel = sample();
            panel.toggle_select(id_of(&panel, "b.txt")).unwrap();
            let target = panel.target(PanelId::Right, &panel.location().clone());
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
            assert_eq!(panel_at("/root").view(None, None).folder.segments, Vec::<String>::new());
            assert_eq!(panel_at("/root/a/b").view(None, None).folder.segments, ["a", "b"]);
        }

        #[test]
        fn the_path_of_the_home_folder_starts_at_home() {
            let folder = panel_at("/root/Users/me").view(None, Some(&home())).folder;
            assert_eq!(folder, PathView { segments: vec!["Users".into(), "me".into()], start: home_start() });
        }

        #[test]
        fn the_path_below_home_starts_at_home_and_keeps_its_depth_from_the_root() {
            let panel = panel_at("/root/Users/me/docs/old");
            let folder = panel.view(None, Some(&home())).folder;
            assert_eq!(folder.segments, ["Users", "me", "docs", "old"]);
            assert_eq!(folder.start, home_start());
            assert_eq!(panel.depth(), 4);
            assert_eq!(panel.ancestor(1).unwrap().0.path, PathBuf::from("/root/Users"));
        }

        #[test]
        fn a_panel_heads_to_its_pending_folder_else_to_its_own() {
            let mut panel = listed(vec![Entry::new("docs", EntryKind::Folder, 0)]);
            assert_eq!(panel.heading_to().path, PathBuf::from("/root"));
            panel.begin(pending_at("/root/docs", Arrival::Opened));
            assert_eq!(panel.heading_to().path, PathBuf::from("/root/docs"));
        }

        #[test]
        fn the_view_carries_the_zone_and_its_space() {
            let space = Space { free: ByteSize::new(1), total: ByteSize::new(2) };
            let view = panel_at("/root").view(Some(space), None);
            assert_eq!((view.zone, view.space), (zone(), Some(space)));
        }

        #[test]
        fn a_panel_moved_home_says_why_until_the_next_command() {
            let mut panel = Panel::moved_home(Location { zone: zone(), path: "/root".into() }, "/root".into());
            assert_eq!(panel.view(None, None).status, core_text(PANEL_LOADING));
            panel.listed(vec![Entry::new("a", EntryKind::File, 1)], &mut IdCounter::new(), None).unwrap();
            assert_eq!(panel.view(None, None).status, core_text(PANEL_ZONE_GONE));
            panel.move_cursor(&CursorMove::First).unwrap();
            assert_eq!(
                panel.view(None, None).status,
                core_text(PANEL_SUMMARY).with("count", TextArg::Count(1)).with("selected", TextArg::Count(0))
            );
        }

        #[test]
        fn the_panels_hold_two_panels_and_the_focus() {
            let mut panels = Panels::new(panel_at("/root/l"), panel_at("/root/r"));
            assert_eq!(panels.active(), PanelId::Left);
            panels.set_active(PanelId::Right);
            assert_eq!(panels.active(), PanelId::Right);
            assert_eq!(panels.get(PanelId::Left).view(None, None).folder.segments, ["l"]);
            panels.get_mut(PanelId::Right).failed(SourceError::Gone);
            assert_eq!(panels.get(PanelId::Right).view(None, None).listing, ListingState::Failed);
            assert_eq!(panels.get(PanelId::Left).view(None, None).listing, ListingState::Loading);
        }
    }
}
