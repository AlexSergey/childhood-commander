//! What a zone in memory lists and what lies on its disk: the two differ, as they do on a phone.

mod disk;

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use commander_core::{ByteSize, EntryKind, ItemId, Timestamp, Why, ZoneError, ZoneItem};

use super::MemoryNode;
use crate::fake_phone::names::folded;

use disk::Disk;

/// The number of an entry: what stays the same when it is renamed or moved.
pub(super) type Number = u64;
type DirId = u64;
type FileId = u64;

const ROOT: DirId = 0;

/// An item by the entries that lead to it from the root; the root has none.
pub(super) type Chain = Vec<Number>;

/// The content of a file on the disk.
#[derive(Clone, Debug)]
pub(super) struct FileNode {
    pub(super) bytes: Arc<[u8]>,
    pub(super) modified: Option<Timestamp>,
    pub(super) protected: Option<Why>,
}

impl FileNode {
    fn facts(&self) -> Facts {
        let size = ByteSize::new(u64::try_from(self.bytes.len()).unwrap_or(u64::MAX));
        Facts { size, modified: self.modified, protected: self.protected }
    }
}

/// What an entry says of its file, also when the file is gone.
#[derive(Clone, Copy, Debug)]
struct Facts {
    size: ByteSize,
    modified: Option<Timestamp>,
    protected: Option<Why>,
}

#[derive(Clone, Copy, Debug)]
enum Body {
    /// Its file is gone when `Tree::files` has no such one.
    File {
        file: FileId,
        facts: Facts,
    },
    Folder(DirId),
}

/// One line of a folder's list.
#[derive(Clone, Debug)]
struct Entry {
    dir: DirId,
    /// The name it is listed under.
    name: OsString,
    /// The name it has on the zone.
    raw: OsString,
    body: Body,
    /// It is or was one of two entries of one file: another case of its name is one with it on any zone.
    paired: bool,
    /// A second entry of a folder: what is listed through it has ids of its own.
    alias: bool,
}

#[derive(Debug, Default)]
struct Dir {
    /// The folder is not on the disk, it is only listed.
    gone: bool,
    /// What lies in it and is listed nowhere.
    strays: BTreeMap<OsString, Disk>,
}

#[derive(Debug)]
pub(super) struct Tree {
    dirs: BTreeMap<DirId, Dir>,
    entries: BTreeMap<Number, Entry>,
    files: BTreeMap<FileId, FileNode>,
    next: u64,
    /// Two names that differ in case are one.
    pub(super) ignores_case: bool,
}

/// A name without its case and in one Unicode form: the rule of the fake phone's storage.
fn folded_name(name: &str) -> Vec<Result<char, u16>> {
    folded(&name.encode_utf16().collect::<Vec<_>>())
}

/// Whether two names differ in case, or in their Unicode form, at most.
fn same_but_case(one: &OsStr, other: &OsStr) -> bool {
    match (one.to_str(), other.to_str()) {
        (Some(one), Some(other)) => folded_name(one) == folded_name(other),
        _ => one == other,
    }
}

/// The names of an absolute, plain path; `None` for any other.
fn names(path: &Path) -> Option<Vec<&OsStr>> {
    let mut parts = path.components();
    if parts.next() != Some(Component::RootDir) {
        return None;
    }
    parts.map(|part| if let Component::Normal(name) = part { Some(name) } else { None }).collect()
}

impl Tree {
    pub(super) fn new() -> Self {
        Self {
            dirs: BTreeMap::from([(ROOT, Dir::default())]),
            entries: BTreeMap::new(),
            files: BTreeMap::new(),
            next: ROOT + 1,
            ignores_case: false,
        }
    }

    fn number(&mut self) -> u64 {
        let number = self.next;
        self.next += 1;
        number
    }

    /// The entries of a folder, the oldest first.
    fn listed(&self, dir: DirId) -> impl Iterator<Item = (Number, &Entry)> {
        self.entries.iter().filter(move |(_, entry)| entry.dir == dir).map(|(number, entry)| (*number, entry))
    }

    fn one_name(&self, entry: &Entry, name: &OsStr, paired: bool) -> bool {
        let one =
            |own: &OsStr| own == name || ((self.ignores_case || entry.paired || paired) && same_but_case(own, name));
        one(&entry.raw) || one(&entry.name)
    }

    /// The folder at the end of `chain`.
    fn dir(&self, chain: &[Number]) -> Option<DirId> {
        let Some(last) = chain.last() else { return Some(ROOT) };
        match self.entries.get(last)?.body {
            Body::Folder(dir) => Some(dir),
            Body::File { .. } => None,
        }
    }

    pub(super) fn is_folder_at(&self, chain: &[Number]) -> bool {
        self.dir(chain).is_some()
    }

    /// The entry listed at exactly `path`.
    pub(super) fn exact(&self, path: &Path) -> Option<Chain> {
        self.walk(path, |_, _| false)
    }

    /// The entry at `path` by the zone's rule of equal names.
    pub(super) fn find(&self, path: &Path) -> Option<Chain> {
        self.walk(path, |entry, name| self.one_name(entry, name, false))
    }

    fn walk(&self, path: &Path, or: impl Fn(&Entry, &OsStr) -> bool) -> Option<Chain> {
        let mut chain = Chain::new();
        for name in names(path)? {
            let dir = self.dir(&chain)?;
            let exact = self.listed(dir).find(|(_, entry)| entry.name == name);
            chain.push(exact.or_else(|| self.listed(dir).find(|(_, entry)| or(entry, name)))?.0);
        }
        Some(chain)
    }

    /// Whether each entry of `chain` is there still, each in the one before it.
    pub(super) fn holds(&self, chain: &[Number]) -> bool {
        (0..chain.len()).all(|at| {
            let dir = self.dir(&chain[..at]);
            dir.is_some() && self.entries.get(&chain[at]).map(|entry| entry.dir) == dir
        })
    }

    pub(super) fn knows(&self, number: Number) -> bool {
        self.entries.contains_key(&number)
    }

    pub(super) fn children(&self, chain: &[Number]) -> Vec<Chain> {
        let Some(dir) = self.dir(chain) else { return Vec::new() };
        let mut listed: Vec<(Number, &Entry)> = self.listed(dir).collect();
        listed.sort_by(|(_, one), (_, other)| one.name.cmp(&other.name));
        listed.into_iter().map(|(number, _)| [chain, &[number]].concat()).collect()
    }

    fn path(&self, chain: &[Number]) -> PathBuf {
        let mut path = PathBuf::from("/");
        path.extend(chain.iter().filter_map(|number| self.entries.get(number)).map(|entry| &entry.name));
        path
    }

    /// The item at `chain`, its id one of `connection`.
    pub(super) fn item(&self, connection: &str, chain: &[Number]) -> Option<ZoneItem> {
        let path = self.path(chain);
        let Some((last, above)) = chain.split_last() else {
            return Some(ZoneItem {
                path,
                kind: EntryKind::Folder,
                size: ByteSize::new(0),
                modified: None,
                id: ItemId::new(format!("{connection}:root")),
                protected: None,
                one_file_with: Vec::new(),
                twins: Vec::new(),
                own_name: true,
            });
        };
        let entry = self.entries.get(last)?;
        let aliases = above.iter().filter(|number| self.entries.get(number).is_some_and(|entry| entry.alias));
        let id = aliases.fold(format!("{connection}:{last}"), |id, alias| format!("{id}@{alias}"));
        let (kind, facts) = match entry.body {
            Body::File { facts, .. } => (EntryKind::File, facts),
            Body::Folder(_) => (EntryKind::Folder, Facts { size: ByteSize::new(0), modified: None, protected: None }),
        };
        let others = || self.listed(entry.dir).filter(|(number, _)| number != last).map(|(_, other)| other);
        Some(ZoneItem {
            path,
            kind,
            size: facts.size,
            modified: facts.modified,
            id: ItemId::new(id),
            protected: facts.protected,
            one_file_with: others()
                .filter(|other| other.raw != entry.raw)
                .filter(|other| {
                    (self.ignores_case || (other.paired && entry.paired)) && same_but_case(&other.raw, &entry.raw)
                })
                .map(|other| other.name.clone())
                .collect(),
            twins: others().filter(|other| other.raw == entry.raw).map(|other| other.name.clone()).collect(),
            own_name: entry.name == entry.raw,
        })
    }

    /// The names of `path` on the zone, as far as it is listed, as `same_but_case` compares them.
    pub(super) fn folded(&self, path: &Path) -> Vec<Vec<Result<char, u16>>> {
        let mut chain = Some(Chain::new());
        let mut folded = Vec::new();
        for name in names(path).unwrap_or_default() {
            chain = chain.and_then(|mut above| {
                let dir = self.dir(&above)?;
                above.push(self.listed(dir).find(|(_, entry)| entry.name == name)?.0);
                Some(above)
            });
            let entry = chain.as_ref().and_then(|chain| self.entries.get(chain.last()?));
            folded.push(folded_name(&entry.map_or(name, |entry| &entry.raw).to_string_lossy()));
        }
        folded
    }

    /// One for all the paths that are one by this zone's rule of names.
    pub(super) fn path_key(&self, path: &Path) -> String {
        let name = path.to_string_lossy();
        if !self.ignores_case {
            return name.into_owned();
        }
        folded_name(&name).into_iter().filter_map(Result::ok).collect()
    }

    /// The name of an entry and the entries that lead to its folder; `None` for one below a second entry.
    pub(super) fn name_and_folder(&self, number: Number) -> Option<(Chain, OsString)> {
        let entry = self.entries.get(&number)?;
        let (mut above, mut at) = (Chain::new(), entry.dir);
        while at != ROOT {
            let (folder, holds) =
                self.entries.iter().find(|(_, one)| matches!(one.body, Body::Folder(dir) if dir == at))?;
            above.insert(0, *folder);
            at = holds.dir;
        }
        Some((above, entry.name.clone()))
    }

    /// Whether `name` is taken in the folder `chain` by another entry than `own`.
    pub(super) fn is_taken(&self, chain: &[Number], name: &OsStr, own: Option<Number>) -> bool {
        let paired = own.and_then(|own| self.entries.get(&own)).is_some_and(|entry| entry.paired);
        self.dir(chain).is_some_and(|dir| {
            self.listed(dir).any(|(number, entry)| Some(number) != own && self.one_name(entry, name, paired))
        })
    }

    /// Whether another entry of its folder has the name of `number`, case aside, whatever the zone's own rule.
    pub(super) fn has_company(&self, number: Number) -> bool {
        self.entries.get(&number).is_some_and(|own| {
            self.listed(own.dir).any(|(other, entry)| {
                other != number && (same_but_case(&entry.raw, &own.raw) || same_but_case(&entry.name, &own.raw))
            })
        })
    }

    /// Whether the entry has no file, or no folder, on the disk. The root has.
    pub(super) fn is_lost(&self, chain: &[Number]) -> bool {
        chain.last().is_some_and(|number| self.entries.get(number).is_none_or(|entry| !self.is_there(&entry.body)))
    }

    fn is_there(&self, body: &Body) -> bool {
        match body {
            Body::File { file, .. } => self.files.contains_key(file),
            Body::Folder(dir) => self.dirs.get(dir).is_some_and(|dir| !dir.gone),
        }
    }

    /// The bytes of a file; `None` for a folder and for an entry without its file.
    pub(super) fn bytes(&self, number: Number) -> Option<Arc<[u8]>> {
        match self.entries.get(&number)?.body {
            Body::File { file, .. } => self.files.get(&file).map(|node| Arc::clone(&node.bytes)),
            Body::Folder(_) => None,
        }
    }

    /// Whether the folder `chain`, or one above it, is the folder `number`, by whatever entry.
    pub(super) fn is_inside(&self, chain: &[Number], number: Number) -> bool {
        let Some(Body::Folder(own)) = self.entries.get(&number).map(|entry| entry.body) else { return false };
        (1..=chain.len()).any(|depth| self.dir(&chain[..depth]) == Some(own))
    }
}

/// What an act changes.
impl Tree {
    fn insert(&mut self, dir: DirId, name: &OsStr, body: Body) -> Number {
        let number = self.number();
        let entry = Entry { dir, name: name.to_owned(), raw: name.to_owned(), body, paired: false, alias: false };
        self.entries.insert(number, entry);
        number
    }

    /// A new entry `name` in the folder `chain`, of 0 bytes and without its file; what lies there unlisted is its file.
    pub(super) fn announce(&mut self, chain: &[Number], name: &OsStr, modified: Option<Timestamp>) -> Option<Number> {
        let dir = self.dir(chain)?;
        let facts = Facts { size: ByteSize::new(0), modified, protected: None };
        let file = self.number();
        let number = self.insert(dir, name, Body::File { file, facts });
        self.land(number);
        Some(number)
    }

    /// A new folder `name` in the folder `chain`. A folder that lies there unlisted is it, what is in it still unlisted.
    pub(super) fn make_folder(&mut self, chain: &[Number], name: &OsStr) -> Result<Number, ZoneError> {
        let failed = || ZoneError::Failed { kind: "not-made".to_owned() };
        let dir = self.dir(chain).ok_or_else(failed)?;
        let strays = match self.take_stray(dir, name, name, false) {
            None => BTreeMap::new(),
            Some((_, Disk::Folder(inside))) => inside,
            Some((key, file)) => {
                self.dirs.entry(dir).or_default().strays.insert(key, file);
                return Err(failed());
            }
        };
        let made = self.number();
        self.dirs.insert(made, Dir { gone: false, strays });
        Ok(self.insert(dir, name, Body::Folder(made)))
    }

    /// The file of `number`, and of every other entry of it, holds `node` from now on.
    pub(super) fn write(&mut self, number: Number, node: FileNode) {
        let Some(Body::File { file: written, .. }) = self.entries.get(&number).map(|entry| entry.body) else { return };
        let now = node.facts();
        for entry in self.entries.values_mut() {
            if let Body::File { file, facts } = &mut entry.body
                && *file == written
            {
                *facts = now;
            }
        }
        self.files.insert(written, node);
        // A folder that lay there unlisted is replaced too.
        self.land(number);
    }

    /// Takes the entry off its list, and its file from the disk.
    pub(super) fn forget(&mut self, number: Number) {
        let Some(entry) = self.entries.remove(&number) else { return };
        match entry.body {
            Body::File { file, .. } => {
                self.files.remove(&file);
            }
            Body::Folder(dir) => {
                // Another entry of the folder stays, without it.
                self.dirs.insert(dir, Dir { gone: true, strays: BTreeMap::new() });
            }
        }
    }

    /// `number` is listed as `name` in the folder `chain` from now on, with its file. With `list_alone` the file stays
    /// where it was, listed nowhere.
    pub(super) fn relocate(&mut self, number: Number, chain: &[Number], name: &OsStr, list_alone: bool) {
        let Some(dir) = self.dir(chain) else { return };
        if list_alone {
            self.leave_behind(number);
        } else {
            self.part(number);
        }
        if let Some(entry) = self.entries.get_mut(&number) {
            entry.dir = dir;
            name.clone_into(&mut entry.name);
            name.clone_into(&mut entry.raw);
        }
        self.land(number);
    }

    /// The folder `number` lists nothing any more, whatever lies on the disk.
    pub(super) fn empty_the_list(&mut self, number: Number) {
        if let Some(Body::Folder(dir)) = self.entries.get(&number).map(|entry| entry.body) {
            self.entries.retain(|_, entry| entry.dir != dir);
        }
    }

    /// The two entries change places.
    pub(super) fn swap(&mut self, one: Number, other: Number) {
        self.part(one);
        self.part(other);
        let place = |entry: &Entry| (entry.dir, entry.name.clone(), entry.raw.clone());
        let (Some(first), Some(second)) = (self.entries.get(&one).map(place), self.entries.get(&other).map(place))
        else {
            return;
        };
        for (number, (dir, name, raw)) in [(one, second), (other, first)] {
            if let Some(entry) = self.entries.get_mut(&number) {
                (entry.dir, entry.name, entry.raw) = (dir, name, raw);
            }
        }
    }
}

/// What a test makes. The error is the test's mistake, in words.
impl Tree {
    /// Puts `node` at `path`, the missing folders above it first. Over a file it is written: the entry stays itself.
    pub(super) fn put(&mut self, path: &Path, node: MemoryNode) -> Result<(), String> {
        let (above, name) = self.place(path)?;
        let there = self.exact(path).and_then(|chain| chain.last().copied());
        if there.is_none() && self.is_taken(&above, name, None) {
            return Err(format!("{} would replace another case of its name", path.display()));
        }
        match (node, there) {
            (MemoryNode::Folder, Some(number)) if self.is_folder(number) => Ok(()),
            (MemoryNode::Folder, None) => {
                self.make_folder(&above, name).map(drop).map_err(|_| format!("a file lies at {}", path.display()))
            }
            (MemoryNode::File { .. }, Some(number)) if self.is_folder(number) => {
                Err(format!("{} is a folder", path.display()))
            }
            (MemoryNode::File { bytes, modified, protected }, there) => {
                let file = there.or_else(|| self.announce(&above, name, modified));
                let node = FileNode { bytes: Arc::from(bytes), modified, protected };
                if let Some(number) = file {
                    self.write(number, node);
                }
                Ok(())
            }
            (MemoryNode::Folder, Some(_)) => Err(format!("{} is a file", path.display())),
        }
    }

    /// The folder of `path`, made when it is missing, and its name in it.
    fn place<'a>(&mut self, path: &'a Path) -> Result<(Chain, &'a OsStr), String> {
        let wrong = || format!("{} is no absolute path of an item", path.display());
        let (name, above) =
            names(path).and_then(|names| names.split_last().map(|(l, a)| (*l, a.to_vec()))).ok_or_else(wrong)?;
        let mut folder = PathBuf::from("/");
        for part in above {
            folder.push(part);
            if self.exact(&folder).is_none() {
                self.put(&folder, MemoryNode::Folder)?;
            }
        }
        let chain = self.exact(&folder).filter(|chain| self.dir(chain).is_some() && !self.is_lost(chain));
        chain.map(|chain| (chain, name)).ok_or_else(|| format!("{} is no folder on the disk", folder.display()))
    }

    fn is_folder(&self, number: Number) -> bool {
        self.entries.get(&number).is_some_and(|entry| matches!(entry.body, Body::Folder(_)))
    }

    /// An entry of the size and date of `node`, without a file.
    pub(super) fn put_lost(&mut self, path: &Path, node: MemoryNode) -> Result<(), String> {
        if matches!(node, MemoryNode::Folder) || self.exact(path).is_some() {
            return Err(format!("{} can be no new entry without its file", path.display()));
        }
        self.put(path, node)?;
        self.lose(path)
    }

    /// Another item of exactly the name of `path`, listed as `listed`.
    pub(super) fn put_twin(&mut self, path: &Path, listed: &str, node: MemoryNode) -> Result<(), String> {
        let raw = self.entry_at(path)?.1.raw;
        let twin = path.with_file_name(listed);
        if self.exact(&twin).is_some() || twin.parent() != path.parent() {
            return Err(format!("{listed} is no free name beside {}", path.display()));
        }
        self.put(&twin, node)?;
        let number = self.entry_at(&twin)?.0;
        if let Some(entry) = self.entries.get_mut(&number) {
            entry.raw = raw;
        }
        Ok(())
    }

    /// `other` is a second entry of what `path` is.
    pub(super) fn put_second_entry(&mut self, path: &Path, other: &str) -> Result<(), String> {
        let (number, mut entry) = self.entry_at(path)?;
        let other = OsStr::new(other);
        if entry.raw == other || !same_but_case(&entry.raw, other) {
            return Err(format!("{} is not another case of {}", other.display(), path.display()));
        }
        if self.listed(entry.dir).any(|(_, beside)| beside.name == other) {
            return Err(format!("{} is there already", other.display()));
        }
        if let Some(first) = self.entries.get_mut(&number) {
            first.paired = true;
        }
        entry.paired = true;
        entry.alias = matches!(entry.body, Body::Folder(_));
        (entry.name, entry.raw) = (other.to_owned(), other.to_owned());
        let second = self.number();
        self.entries.insert(second, entry);
        Ok(())
    }

    /// The file of `path` goes, of a folder all in it; what is listed stays.
    pub(super) fn lose(&mut self, path: &Path) -> Result<(), String> {
        match self.entry_at(path)?.1.body {
            body if !self.is_there(&body) => Err(format!("{} has no file to lose", path.display())),
            Body::File { file, .. } => {
                self.files.remove(&file);
                Ok(())
            }
            Body::Folder(dir) => {
                self.take_all(dir);
                Ok(())
            }
        }
    }

    fn entry_at(&self, path: &Path) -> Result<(Number, Entry), String> {
        let number = self.exact(path).and_then(|chain| chain.last().copied());
        let entry = number.and_then(|number| Some((number, self.entries.get(&number)?.clone())));
        entry.ok_or_else(|| format!("there is no {}", path.display()))
    }

    /// The path of an item whose name is one with another's that is not a second entry of it.
    pub(super) fn clash(&self) -> Option<String> {
        let clashes = |one: &Entry, other: &Entry| {
            one.dir == other.dir
                && one.raw != other.raw
                && !(one.paired && other.paired)
                && same_but_case(&one.raw, &other.raw)
        };
        let mut entries = self.entries.values();
        let clash = entries.find(|one| self.ignores_case && self.entries.values().any(|other| clashes(one, other)));
        clash.map(|entry| format!("{} is there in two cases", entry.raw.display()))
    }
}
