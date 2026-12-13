//! What lies on the disk of the zone and no list says, and how a file and its entry come apart.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use super::{Body, Dir, DirId, Entry, FileNode, Number, ROOT, Tree, same_but_case};
use crate::memory_zone_files::MemoryNode;

/// An item no list says, a folder with all in it.
#[derive(Debug)]
pub(super) enum Disk {
    File(FileNode),
    Folder(BTreeMap<OsString, Disk>),
}

impl Tree {
    /// What lies at the place of the entry, listed nowhere: the file of an entry that has none, else replaced by it.
    pub(super) fn land(&mut self, number: Number) {
        let Some(Entry { dir, name, raw, body, paired, .. }) = self.entries.get(&number).cloned() else { return };
        let Some((key, stray)) = self.take_stray(dir, &name, &raw, paired) else { return };
        if self.is_there(&body) {
            return;
        }
        if let Some(other) = self.give(&body, stray) {
            self.dirs.entry(dir).or_default().strays.insert(key, other);
        }
    }

    pub(super) fn take_stray(
        &mut self,
        dir: DirId,
        name: &OsStr,
        raw: &OsStr,
        paired: bool,
    ) -> Option<(OsString, Disk)> {
        let any_case = self.ignores_case || paired;
        let strays = &mut self.dirs.get_mut(&dir)?.strays;
        let one = |key: &OsStr| key == name || key == raw || (any_case && same_but_case(key, raw));
        let key = strays.keys().find(|key| one(key))?.clone();
        strays.remove_entry(&key)
    }

    /// `disk` is what an entry of `body` names; given back when it is of another kind.
    fn give(&mut self, body: &Body, disk: Disk) -> Option<Disk> {
        match (body, disk) {
            // What the entry says of it stays: nobody told the list.
            (Body::File { file, .. }, Disk::File(node)) => drop(self.files.insert(*file, node)),
            (Body::Folder(dir), Disk::Folder(inside)) => self.fill(*dir, inside),
            (_, disk) => return Some(disk),
        }
        None
    }

    /// The folder is on the disk again, with `inside`: what it lists has its file again, the rest is listed nowhere.
    fn fill(&mut self, dir: DirId, mut inside: BTreeMap<OsString, Disk>) {
        self.dirs.insert(dir, Dir::default());
        let listed: Vec<Entry> = self.listed(dir).map(|(_, entry)| entry.clone()).collect();
        for entry in listed {
            if let Some((name, disk)) = inside.remove_entry(&entry.name)
                && let Some(other) = self.give(&entry.body, disk)
            {
                inside.insert(name, other);
            }
        }
        self.dirs.insert(dir, Dir { gone: false, strays: inside });
    }

    /// Takes all that lies in the folder off the disk, and the folder; its list stays as it was.
    pub(super) fn take_all(&mut self, dir: DirId) -> BTreeMap<OsString, Disk> {
        let emptied = self.dirs.insert(dir, Dir { gone: true, strays: BTreeMap::new() });
        let mut inside = emptied.unwrap_or_default().strays;
        let listed: Vec<(OsString, Body)> =
            self.listed(dir).map(|(_, entry)| (entry.name.clone(), entry.body)).collect();
        for (name, body) in listed {
            if let Some(disk) = self.take(&body) {
                inside.insert(name, disk);
            }
        }
        inside
    }

    fn take(&mut self, body: &Body) -> Option<Disk> {
        match body {
            Body::File { file, .. } => self.files.remove(file).map(Disk::File),
            Body::Folder(dir) if self.is_there(body) => Some(Disk::Folder(self.take_all(*dir))),
            Body::Folder(_) => None,
        }
    }

    /// Whether another entry names what `number` names.
    fn is_shared(&self, number: Number, body: &Body) -> bool {
        self.entries.iter().any(|(other, entry)| {
            *other != number
                && match (body, &entry.body) {
                    (Body::File { file, .. }, Body::File { file: other, .. }) => file == other,
                    (Body::Folder(dir), Body::Folder(other)) => dir == other,
                    _ => false,
                }
        })
    }

    /// The entry takes its file with it; a second entry of the file is without one from now on.
    pub(super) fn part(&mut self, number: Number) {
        let Some(body) = self.entries.get(&number).map(|entry| entry.body) else { return };
        if !self.is_shared(number, &body) {
            return;
        }
        match body {
            Body::File { file, facts } => {
                let own = self.number();
                if let Some(node) = self.files.remove(&file) {
                    self.files.insert(own, node);
                }
                self.name(number, Body::File { file: own, facts });
            }
            Body::Folder(dir) => {
                let others: Vec<Number> = self
                    .entries
                    .iter()
                    .filter(|(other, entry)| {
                        **other != number && matches!(entry.body, Body::Folder(shared) if shared == dir)
                    })
                    .map(|(other, _)| *other)
                    .collect();
                for other in others {
                    let ghost = self.ghost(dir);
                    self.name(other, Body::Folder(ghost));
                }
            }
        }
    }

    /// The entry goes without its file, which stays where it is: with its second entry, else listed nowhere.
    pub(super) fn leave_behind(&mut self, number: Number) {
        let Some(Entry { dir: holder, name, body, .. }) = self.entries.get(&number).cloned() else { return };
        if !self.is_there(&body) {
            return;
        }
        if self.is_shared(number, &body) {
            let ghost = match body {
                Body::File { facts, .. } => Body::File { file: self.number(), facts },
                Body::Folder(dir) => Body::Folder(self.ghost(dir)),
            };
            self.name(number, ghost);
        } else if let Some(disk) = self.take(&body) {
            self.dirs.entry(holder).or_default().strays.insert(name, disk);
        }
    }

    fn name(&mut self, number: Number, body: Body) {
        if let Some(entry) = self.entries.get_mut(&number) {
            entry.body = body;
        }
    }

    /// A list like that of the folder, of entries without their files.
    fn ghost(&mut self, dir: DirId) -> DirId {
        let ghost = self.number();
        self.dirs.insert(ghost, Dir { gone: true, strays: BTreeMap::new() });
        let listed: Vec<Entry> = self.listed(dir).map(|(_, entry)| entry.clone()).collect();
        for entry in listed {
            let body = match entry.body {
                Body::File { facts, .. } => Body::File { file: self.number(), facts },
                Body::Folder(inner) => Body::Folder(self.ghost(inner)),
            };
            let number = self.number();
            self.entries.insert(number, Entry { dir: ghost, body, ..entry });
        }
        ghost
    }

    /// All that lies on the disk, one file once.
    pub(in crate::memory_zone_files) fn on_disk(&self) -> BTreeMap<PathBuf, MemoryNode> {
        let mut found = BTreeMap::new();
        self.look_in(ROOT, Path::new("/"), &mut BTreeSet::new(), &mut found);
        found
    }

    fn look_in(&self, dir: DirId, path: &Path, seen: &mut BTreeSet<u64>, found: &mut BTreeMap<PathBuf, MemoryNode>) {
        for (name, stray) in self.dirs.get(&dir).iter().flat_map(|dir| &dir.strays) {
            stray.look_in(path.join(name), found);
        }
        for (_, entry) in self.listed(dir).filter(|(_, entry)| self.is_there(&entry.body)) {
            let path = path.join(&entry.name);
            // Files and folders are numbered by one counter.
            match entry.body {
                Body::File { file, .. } if seen.insert(file) => {
                    found.extend(self.files.get(&file).map(|node| (path, node.into())));
                }
                Body::Folder(inner) if seen.insert(inner) => {
                    found.insert(path.clone(), MemoryNode::Folder);
                    self.look_in(inner, &path, seen, found);
                }
                _ => {}
            }
        }
    }
}

impl Disk {
    fn look_in(&self, path: PathBuf, found: &mut BTreeMap<PathBuf, MemoryNode>) {
        match self {
            Self::File(node) => drop(found.insert(path, node.into())),
            Self::Folder(inside) => {
                for (name, disk) in inside {
                    disk.look_in(path.join(name), found);
                }
                found.insert(path, MemoryNode::Folder);
            }
        }
    }
}

impl From<&FileNode> for MemoryNode {
    fn from(node: &FileNode) -> Self {
        Self::File { bytes: node.bytes.to_vec(), modified: node.modified, protected: node.protected }
    }
}
