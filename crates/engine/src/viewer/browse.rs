//! The place of the file shown among the pictures of its panel's rows, as the panel lists them now: its order, its
//! filter. The folder is never read for it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use commander_content::{FileKind, is_picture_name};
use commander_core::{BrowseStep, BrowseView, EntryId, EntryKind, EntryRef, EntryView, Location};

use crate::panels::Panel;

/// A row of a panel: what is shown of it, and its path.
type PanelRow = (EntryView, PathBuf);

/// The row a file shown was opened from, and where it stood among the pictures.
#[derive(Debug)]
pub(super) struct Opened {
    /// The folder of the panel.
    folder: Location,
    /// The row's: a link's own, never its target's. The ids of a panel's rows change with each listing.
    path: PathBuf,
    kind: EntryKind,
    /// Whether its name is a picture's.
    is_named: bool,
    /// Whether its bytes said that it is one, when they were read last.
    is_found: bool,
    /// For when its row is gone.
    had: Had,
}

/// The place a row had among the pictures, and its neighbours there.
#[derive(Debug, Default)]
struct Had {
    at: usize,
    before: Option<PathBuf>,
    after: Option<PathBuf>,
}

/// The pictures of a panel, with the place of the one shown.
pub(super) struct Among<'a> {
    pictures: Vec<&'a PanelRow>,
    place: Place,
}

#[derive(Clone, Copy, Debug)]
enum Place {
    /// The one shown is this one of them.
    At(usize),
    /// It is none of them: it was filtered out, or its row is gone. This one comes after it.
    Before(usize),
}

impl Opened {
    pub(super) fn new(folder: Location, entry: &EntryRef) -> Self {
        Self {
            folder,
            path: entry.location.path.clone(),
            kind: entry.kind,
            is_named: is_picture_name(&entry.name),
            is_found: false,
            had: Had::default(),
        }
    }

    /// The path of the row.
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// Its bytes were read: they are of `kind`.
    pub(super) fn found(&mut self, kind: FileKind) {
        self.is_found = matches!(kind, FileKind::Picture(_));
    }

    /// The pictures of `panel` with its own place; `None` when it is no picture or the panel shows another folder.
    pub(super) fn among<'a>(&self, panel: &'a Panel) -> Option<Among<'a>> {
        if !goes_through(self.kind) || !(self.is_named || self.is_found) || *panel.location() != self.folder {
            return None;
        }
        let is_one = |row: &&PanelRow| goes_through(row.0.kind) && (is_picture_name(&row.0.name) || row.1 == self.path);
        let pictures: Vec<&PanelRow> = panel.listed_rows().iter().filter(is_one).collect();
        let place = match position(&pictures, &self.path) {
            Some(at) => Place::At(at),
            None => Place::Before(self.place_in(panel, &pictures)),
        };
        Some(Among { pictures, place })
    }

    /// Where among `pictures` it would stand: by its row when only the filter leaves it out, else by the neighbours it
    /// had, else by its number.
    fn place_in(&self, panel: &Panel, pictures: &[&PanelRow]) -> usize {
        let all = panel.all_rows();
        if let Some(at) = all.iter().position(|(_, path)| *path == self.path) {
            let before: BTreeSet<EntryId> = all.iter().take(at).map(|(view, _)| view.id).collect();
            return pictures.iter().filter(|(view, _)| before.contains(&view.id)).count();
        }
        let place_of = |path: &Option<PathBuf>| position(pictures, path.as_deref()?);
        place_of(&self.had.after)
            .or_else(|| place_of(&self.had.before).map(|at| at + 1))
            .unwrap_or(self.had.at.min(pictures.len()))
    }

    /// Keeps the place it has in `panel`, while it has one there; its view.
    pub(super) fn keep_place(&mut self, panel: &Panel) -> Option<BrowseView> {
        let among = self.among(panel)?;
        let view = among.view(panel);
        if let Place::At(at) = among.place {
            let path_at = |at: Option<usize>| at.and_then(|at| among.pictures.get(at)).map(|(_, path)| path.clone());
            let had = Had { at, before: path_at(at.checked_sub(1)), after: path_at(Some(at + 1)) };
            self.had = had;
        }
        Some(view)
    }
}

impl<'a> Among<'a> {
    /// The row of the one shown; `None` when the panel does not list it.
    pub(super) fn shown(&self) -> Option<&'a EntryView> {
        let Place::At(at) = self.place else { return None };
        self.pictures.get(at).map(|(view, _)| view)
    }

    /// The one a step leads to, never the one shown; `None` at an end, unless it goes `around`.
    pub(super) fn neighbour(&self, step: BrowseStep, around: bool) -> Option<&'a PanelRow> {
        let count = self.pictures.len();
        let (next, previous) = match self.place {
            Place::At(at) => (at + 1, at.checked_sub(1)),
            Place::Before(at) => (at, at.checked_sub(1)),
        };
        let to = match step {
            BrowseStep::Next if next < count => next,
            BrowseStep::Next => around.then_some(0)?,
            BrowseStep::Previous => previous.or_else(|| count.checked_sub(1).filter(|_| around))?,
        };
        let is_shown = matches!(self.place, Place::At(at) if at == to);
        self.pictures.get(to).copied().filter(|_| !is_shown)
    }

    /// Counted from 1, the one shown too when the panel does not list it.
    fn view(&self, panel: &Panel) -> BrowseView {
        let (at, of) = match self.place {
            Place::At(at) => (at, self.pictures.len()),
            Place::Before(at) => (at, self.pictures.len() + 1),
        };
        let number = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
        let marked = self.shown().is_some_and(|row| panel.is_selected(row.id));
        BrowseView { at: number(at + 1), of: number(of), marked }
    }
}

/// Whether a row of `kind` can show a picture.
fn goes_through(kind: EntryKind) -> bool {
    matches!(kind, EntryKind::File | EntryKind::Link)
}

fn position(pictures: &[&PanelRow], path: &Path) -> Option<usize> {
    pictures.iter().position(|(_, other)| other == path)
}
