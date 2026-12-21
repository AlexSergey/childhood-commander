//! The user's favourite folders: one list of folders and groups of folders, every change a pure method. No IO.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::kept::KeptFolder;

mod view;

pub use view::{FavouriteEdit, FavouriteKind, FavouriteName, FavouriteTabView, FavouritesView, favourite_question};

/// The longest name of a favourite or a group, in characters.
pub const FAVOURITE_NAME_LIMIT: usize = 255;

/// What breaks a name's line.
const LINE_BREAKS: [char; 2] = ['\n', '\r'];

/// The id the first item of a list gets.
const FIRST_ID: u32 = 1;

/// A favourite's or a group's id, kept in the file: one more than the highest ever given, never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct FavouriteId(u32);

impl FavouriteId {
    /// The id `id`.
    pub fn new(id: u32) -> Self {
        Self(id)
    }

    /// The number of the id.
    pub fn get(self) -> u32 {
        self.0
    }
}

/// A favourite folder: its name, its letter in the list, its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favourite {
    /// Its id.
    pub id: FavouriteId,
    /// Its name, trimmed, one line.
    pub name: String,
    /// Its letter at its level, lower-case.
    pub letter: Option<char>,
    /// The folder it opens, in one panel or in both.
    pub place: FavouritePlace,
}

/// What a favourite opens: one folder in a panel, or a folder in each panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FavouritePlace {
    /// One folder, opened in the panel it is picked for.
    One(KeptFolder),
    /// A folder for each panel.
    Both {
        /// The left panel's folder.
        left: KeptFolder,
        /// The right panel's folder.
        right: KeptFolder,
    },
}

impl FavouritePlace {
    /// Its folder, or its two halves, left first.
    pub fn halves(&self) -> impl Iterator<Item = &KeptFolder> {
        let (first, second) = match self {
            Self::One(folder) => (folder, None),
            Self::Both { left, right } => (left, Some(right)),
        };
        std::iter::once(first).chain(second)
    }

    fn halves_mut(&mut self) -> impl Iterator<Item = &mut KeptFolder> {
        let (first, second) = match self {
            Self::One(folder) => (folder, None),
            Self::Both { left, right } => (left, Some(right)),
        };
        std::iter::once(first).chain(second)
    }
}

/// A group holds folders only: one level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FavouriteItem {
    /// A favourite folder.
    Folder(Favourite),
    /// A group of favourite folders.
    Group {
        /// Its id.
        id: FavouriteId,
        /// Its name, trimmed, one line.
        name: String,
        /// Its letter at the top level, lower-case.
        letter: Option<char>,
        /// Its folders, in order.
        items: Vec<Favourite>,
    },
}

impl FavouriteItem {
    fn id(&self) -> FavouriteId {
        match self {
            Self::Folder(favourite) => favourite.id,
            Self::Group { id, .. } => *id,
        }
    }

    fn letter(&self) -> Option<char> {
        match self {
            Self::Folder(favourite) => favourite.letter,
            Self::Group { letter, .. } => *letter,
        }
    }

    fn letter_mut(&mut self) -> &mut Option<char> {
        match self {
            Self::Folder(favourite) => &mut favourite.letter,
            Self::Group { letter, .. } => letter,
        }
    }
}

/// The user's list; every change is a pure method, refused with `FavouriteProblem` leaving the list as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favourites {
    items: Vec<FavouriteItem>,
    next: u32,
}

/// Empty, the first id 1 (a derived default would give 0).
impl Default for Favourites {
    fn default() -> Self {
        Self { items: Vec::new(), next: FIRST_ID }
    }
}

/// Why a change of the list was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FavouriteProblem {
    /// The name is empty after the trim.
    EmptyName,
    /// The name is longer than `FAVOURITE_NAME_LIMIT` characters.
    NameTooLong,
    /// The name holds a line break.
    LineBreak,
    /// Another item of the same level has the letter.
    LetterTaken {
        /// The letter, lower-case.
        letter: char,
    },
    /// No such item or group, or no id left.
    Unknown,
    /// A letter that is whitespace or a control.
    InvalidLetter,
    /// A group was moved into a group.
    GroupInGroup,
}

impl Favourites {
    /// A list read back: refused (`Unknown`) when two items share an id or an id is not below `next`, `GroupInGroup`
    /// never (the type holds folders alone in a group), and with each name's and letter's problem as `add` would say.
    pub fn from_kept(items: Vec<FavouriteItem>, next: u32) -> Result<Favourites, FavouriteProblem> {
        let mut seen = BTreeSet::new();
        let mut take = |id: FavouriteId| {
            if id.0 < next && seen.insert(id) { Ok(()) } else { Err(FavouriteProblem::Unknown) }
        };
        let mut top: Vec<FavouriteItem> = Vec::with_capacity(items.len());
        for item in items {
            let item = match item {
                FavouriteItem::Folder(favourite) => {
                    take(favourite.id)?;
                    FavouriteItem::Folder(checked_favourite(favourite)?)
                }
                FavouriteItem::Group { id, name, letter, items } => {
                    take(id)?;
                    let mut inner: Vec<Favourite> = Vec::with_capacity(items.len());
                    for favourite in items {
                        take(favourite.id)?;
                        let favourite = checked_favourite(favourite)?;
                        unique(inner.iter().filter_map(|other| other.letter), favourite.letter)?;
                        inner.push(favourite);
                    }
                    FavouriteItem::Group {
                        id,
                        name: checked_name(&name)?,
                        letter: checked_letter(letter)?,
                        items: inner,
                    }
                }
            };
            unique(top.iter().filter_map(FavouriteItem::letter), item.letter())?;
            top.push(item);
        }
        Ok(Favourites { items: top, next: next.max(FIRST_ID) })
    }

    /// The top level, in order.
    pub fn items(&self) -> &[FavouriteItem] {
        &self.items
    }

    /// The id the next item gets.
    pub fn next(&self) -> u32 {
        self.next
    }

    /// The folder favourite `id`, at the top level or in a group.
    pub fn favourite(&self, id: FavouriteId) -> Option<&Favourite> {
        self.items.iter().find_map(|item| match item {
            FavouriteItem::Folder(favourite) => (favourite.id == id).then_some(favourite),
            FavouriteItem::Group { items, .. } => items.iter().find(|favourite| favourite.id == id),
        })
    }

    /// The name of the favourite or the group `id`.
    pub fn name_of(&self, id: FavouriteId) -> Option<&str> {
        let group = self.items.iter().find_map(|item| match item {
            FavouriteItem::Group { id: group, name, .. } if *group == id => Some(name.as_str()),
            _ => None,
        });
        group.or_else(|| self.favourite(id).map(|favourite| favourite.name.as_str()))
    }

    /// Whether `id` is a group.
    pub fn is_group(&self, id: FavouriteId) -> bool {
        self.group_items(id).is_some()
    }

    /// Added at the end of the top level (`into`: of that group; `Unknown` unless it names a group); its letter the
    /// first free letter of its name at that level, else none. Names: trimmed, not empty, at most
    /// `FAVOURITE_NAME_LIMIT` characters, one line; two may be equal.
    pub fn add(
        &mut self,
        name: &str,
        place: FavouritePlace,
        into: Option<FavouriteId>,
    ) -> Result<FavouriteId, FavouriteProblem> {
        let name = checked_name(name)?;
        let id = self.new_id()?;
        let letter = first_free_letter(&name, &self.letters_at(into, id));
        let favourite = Favourite { id, name, letter, place };
        match into {
            None => self.items.push(FavouriteItem::Folder(favourite)),
            Some(group) => self.group_items_mut(group).ok_or(FavouriteProblem::Unknown)?.push(favourite),
        }
        self.next += 1;
        Ok(id)
    }

    /// Renames the favourite or the group `id`.
    pub fn rename(&mut self, id: FavouriteId, name: &str) -> Result<(), FavouriteProblem> {
        let name = checked_name(name)?;
        let (kept, _) = self.parts_mut(id).ok_or(FavouriteProblem::Unknown)?;
        *kept = name;
        Ok(())
    }

    /// `LetterTaken` when another item of the same level has it.
    pub fn set_letter(&mut self, id: FavouriteId, letter: Option<char>) -> Result<(), FavouriteProblem> {
        if self.name_of(id).is_none() {
            return Err(FavouriteProblem::Unknown);
        }
        let letter = checked_letter(letter)?;
        unique(self.letters_at(self.group_of(id), id).into_iter(), letter)?;
        let (_, kept) = self.parts_mut(id).ok_or(FavouriteProblem::Unknown)?;
        *kept = letter;
        Ok(())
    }

    /// To `index` (clamped) of the top level or of `group`; a group never into a group (`GroupInGroup`). A letter taken
    /// at the new level is dropped.
    pub fn move_to(&mut self, id: FavouriteId, group: Option<FavouriteId>, index: u32) -> Result<(), FavouriteProblem> {
        let mut item = self.item(id).ok_or(FavouriteProblem::Unknown)?;
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        match group {
            None => {
                self.take_out(id);
                let letter = free_letter(&self.letters_at(None, id), item.letter());
                *item.letter_mut() = letter;
                self.items.insert(index.min(self.items.len()), item);
            }
            Some(group) => {
                if !self.is_group(group) {
                    return Err(FavouriteProblem::Unknown);
                }
                let FavouriteItem::Folder(mut favourite) = item else {
                    return Err(FavouriteProblem::GroupInGroup);
                };
                self.take_out(id);
                favourite.letter = free_letter(&self.letters_at(Some(group), id), favourite.letter);
                let items = self.group_items_mut(group).ok_or(FavouriteProblem::Unknown)?;
                items.insert(index.min(items.len()), favourite);
            }
        }
        Ok(())
    }

    /// An empty group at the end of the top level.
    pub fn group(&mut self, name: &str) -> Result<FavouriteId, FavouriteProblem> {
        let name = checked_name(name)?;
        let id = self.new_id()?;
        let letter = first_free_letter(&name, &self.letters_at(None, id));
        self.items.push(FavouriteItem::Group { id, name, letter, items: Vec::new() });
        self.next += 1;
        Ok(id)
    }

    /// A group with its items.
    pub fn remove(&mut self, id: FavouriteId) -> Result<(), FavouriteProblem> {
        if self.name_of(id).is_none() {
            return Err(FavouriteProblem::Unknown);
        }
        self.take_out(id);
        Ok(())
    }

    /// A folder moved by the app: every favourite at `from` or below it now at the same place under `to`, but one at or
    /// below a folder of `except` (it landed elsewhere), which stays where it was.
    pub fn moved(&mut self, from: &KeptFolder, to: &KeptFolder, except: &[KeptFolder]) -> bool {
        let mut changed = false;
        for favourite in self.favourites_mut() {
            for half in favourite.place.halves_mut() {
                if except.iter().any(|beside| below(beside, half).is_some()) {
                    continue;
                }
                if let Some(rest) = below(from, half) {
                    *half = carried(to, &rest);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Every favourite at `gone` or below it removed (either half of a both-panels one); their names, in order. A group
    /// left empty stays.
    pub fn gone(&mut self, gone: &KeptFolder) -> Vec<String> {
        let hit = |favourite: &Favourite| favourite.place.halves().any(|half| below(gone, half).is_some());
        let mut names = Vec::new();
        let mut kept = Vec::with_capacity(self.items.len());
        for item in std::mem::take(&mut self.items) {
            match item {
                FavouriteItem::Folder(favourite) if hit(&favourite) => names.push(favourite.name),
                FavouriteItem::Folder(favourite) => kept.push(FavouriteItem::Folder(favourite)),
                FavouriteItem::Group { id, name, letter, items } => {
                    let mut inner = Vec::with_capacity(items.len());
                    for favourite in items {
                        if hit(&favourite) {
                            names.push(favourite.name);
                        } else {
                            inner.push(favourite);
                        }
                    }
                    kept.push(FavouriteItem::Group { id, name, letter, items: inner });
                }
            }
        }
        self.items = kept;
        names
    }

    /// The id the next item would take; `Unknown` when none is left.
    fn new_id(&self) -> Result<FavouriteId, FavouriteProblem> {
        match self.next {
            u32::MAX => Err(FavouriteProblem::Unknown),
            next => Ok(FavouriteId(next)),
        }
    }

    /// The item `id`, a folder of a group as a top-level folder.
    fn item(&self, id: FavouriteId) -> Option<FavouriteItem> {
        let top = self.items.iter().find(|item| item.id() == id).cloned();
        top.or_else(|| self.favourite(id).cloned().map(FavouriteItem::Folder))
    }

    /// The group holding the favourite `id`; `None` at the top level (or nowhere).
    fn group_of(&self, id: FavouriteId) -> Option<FavouriteId> {
        self.items.iter().find_map(|item| match item {
            FavouriteItem::Group { id: group, items, .. } if items.iter().any(|favourite| favourite.id == id) => {
                Some(*group)
            }
            _ => None,
        })
    }

    /// The letters of `level` but that of `except`.
    fn letters_at(&self, level: Option<FavouriteId>, except: FavouriteId) -> Vec<char> {
        match level {
            None => self.items.iter().filter(|item| item.id() != except).filter_map(FavouriteItem::letter).collect(),
            Some(group) => self
                .group_items(group)
                .unwrap_or_default()
                .iter()
                .filter(|favourite| favourite.id != except)
                .filter_map(|favourite| favourite.letter)
                .collect(),
        }
    }

    /// The folders of the group `group`; `None` when it is not a group.
    pub fn group_items(&self, group: FavouriteId) -> Option<&[Favourite]> {
        self.items.iter().find_map(|item| match item {
            FavouriteItem::Group { id, items, .. } if *id == group => Some(items.as_slice()),
            _ => None,
        })
    }

    fn group_items_mut(&mut self, group: FavouriteId) -> Option<&mut Vec<Favourite>> {
        self.items.iter_mut().find_map(|item| match item {
            FavouriteItem::Group { id, items, .. } if *id == group => Some(items),
            _ => None,
        })
    }

    /// The name and the letter of the favourite or the group `id`.
    fn parts_mut(&mut self, id: FavouriteId) -> Option<(&mut String, &mut Option<char>)> {
        self.items.iter_mut().find_map(|item| match item {
            FavouriteItem::Folder(favourite) if favourite.id == id => {
                Some((&mut favourite.name, &mut favourite.letter))
            }
            FavouriteItem::Folder(_) => None,
            FavouriteItem::Group { id: group, name, letter, .. } if *group == id => Some((name, letter)),
            FavouriteItem::Group { items, .. } => items
                .iter_mut()
                .find(|favourite| favourite.id == id)
                .map(|favourite| (&mut favourite.name, &mut favourite.letter)),
        })
    }

    /// Every favourite folder, a group's in its place.
    fn favourites_mut(&mut self) -> impl Iterator<Item = &mut Favourite> {
        self.items.iter_mut().flat_map(|item| match item {
            FavouriteItem::Folder(favourite) => std::slice::from_mut(favourite).iter_mut(),
            FavouriteItem::Group { items, .. } => items.iter_mut(),
        })
    }

    /// `id` taken out wherever it is (a group with its items).
    fn take_out(&mut self, id: FavouriteId) {
        self.items.retain(|item| item.id() != id);
        for item in &mut self.items {
            if let FavouriteItem::Group { items, .. } = item {
                items.retain(|favourite| favourite.id != id);
            }
        }
    }
}

/// `text` as a name nothing refuses but emptiness: each line break made a space, trimmed, cut to
/// `FAVOURITE_NAME_LIMIT` characters.
pub fn one_line_name(text: &str) -> String {
    let one_line: String =
        text.chars().map(|character| if LINE_BREAKS.contains(&character) { ' ' } else { character }).collect();
    one_line.trim().chars().take(FAVOURITE_NAME_LIMIT).collect()
}

/// A name trimmed; `LineBreak`, `EmptyName` or `NameTooLong` as the rules say, in that order.
fn checked_name(name: &str) -> Result<String, FavouriteProblem> {
    let name = name.trim();
    if name.contains(LINE_BREAKS) {
        return Err(FavouriteProblem::LineBreak);
    }
    if name.is_empty() {
        return Err(FavouriteProblem::EmptyName);
    }
    if name.chars().count() > FAVOURITE_NAME_LIMIT {
        return Err(FavouriteProblem::NameTooLong);
    }
    Ok(name.to_owned())
}

/// A letter kept lower-case; `InvalidLetter` for whitespace or a control.
fn checked_letter(letter: Option<char>) -> Result<Option<char>, FavouriteProblem> {
    letter.map(|letter| letter_of(letter).ok_or(FavouriteProblem::InvalidLetter)).transpose()
}

/// `character` as a letter: neither whitespace nor a control, lower-cased when that gives one character.
fn letter_of(character: char) -> Option<char> {
    if character.is_whitespace() || character.is_control() {
        return None;
    }
    let mut lower = character.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(one), None) => Some(one),
        _ => Some(character),
    }
}

/// The first letter of `name` not in `taken`.
fn first_free_letter(name: &str, taken: &[char]) -> Option<char> {
    name.chars().filter_map(letter_of).find(|letter| !taken.contains(letter))
}

fn checked_favourite(favourite: Favourite) -> Result<Favourite, FavouriteProblem> {
    let name = checked_name(&favourite.name)?;
    let letter = checked_letter(favourite.letter)?;
    Ok(Favourite { name, letter, ..favourite })
}

/// `LetterTaken` when `taken` holds `letter`.
fn unique(mut taken: impl Iterator<Item = char>, letter: Option<char>) -> Result<(), FavouriteProblem> {
    match letter {
        Some(letter) if taken.any(|other| other == letter) => Err(FavouriteProblem::LetterTaken { letter }),
        _ => Ok(()),
    }
}

/// `letter` unless `taken` holds it.
fn free_letter(taken: &[char], letter: Option<char>) -> Option<char> {
    letter.filter(|letter| !taken.contains(letter))
}

/// Surely one volume (ruling C17), as the user's list is changed by it: the same UUID, or neither has one and the key
/// is the same. `KeptFolder::same_volume` takes a UUID that is not known for the same one.
fn is_surely_on(place: &KeptFolder, half: &KeptFolder) -> bool {
    place.volume == half.volume && (place.volume.is_some() || place.zone == half.zone)
}

/// The path of `half` below `place` when `half` is at or below it: surely on the same volume, its inner path under
/// `place`'s.
fn below(place: &KeptFolder, half: &KeptFolder) -> Option<PathBuf> {
    if !is_surely_on(place, half) {
        return None;
    }
    half.inner_path().strip_prefix(place.inner_path()).ok().map(Path::to_path_buf)
}

/// `rest` under `to`: its zone, its volume, its path joined with `rest` (`to`'s path itself when `rest` is empty).
fn carried(to: &KeptFolder, rest: &Path) -> KeptFolder {
    let path = if rest.as_os_str().is_empty() { to.path.clone() } else { to.path.join(rest) };
    KeptFolder { zone: to.zone.clone(), volume: to.volume.clone(), path }
}

#[cfg(test)]
mod tests;
