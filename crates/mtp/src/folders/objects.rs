//! What a phone says of the objects of a folder: shared by the listings and the files of a run, which differ only in
//! how long they have the phone's turn.

use std::path::{Component, Path};

use commander_core::EntryKind;

use crate::codes::{FORMAT_FOLDER, INVALID_HANDLE, Op};
use crate::datasets::Handle;
use crate::dates::read_date;
use crate::error::MtpError;
use crate::host::HostRules;
use crate::names::distinct_names;
use crate::properties::{Property, PropertyEntry, decode_property_list};
use crate::session::Turn;
use crate::session::questions::{LIST, ObjectSize, ROOT};
use crate::tree::{Object, Tree};

/// Depth 1 of a property list: the folder's own entry and those of its children.
const CHILDREN: u32 = 1;

/// What the phone says of an object, before it has the name it is listed under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Facts {
    pub(crate) raw: String,
    pub(crate) format: u64,
    pub(crate) size: ObjectSize,
    pub(crate) modified: String,
}

impl Facts {
    /// The object, its listed name still empty.
    pub(crate) fn object(self, handle: Handle, host: &HostRules) -> Object {
        let kind = if self.format == u64::from(FORMAT_FOLDER) { EntryKind::Folder } else { EntryKind::File };
        let modified = read_date(&self.modified, host);
        Object { handle, raw: self.raw, listed: String::new(), kind, size: self.size, modified }
    }
}

/// The answer of `GetObjectInfo`: the facts, and where the object is.
pub(crate) struct Said {
    pub(crate) facts: Facts,
    storage: u32,
    parent: u32,
}

impl Said {
    pub(crate) fn of(turn: &mut Turn<'_>, handle: Handle) -> Result<Self, MtpError> {
        let (info, size) = turn.object(handle)?;
        let facts = Facts { raw: info.name, format: info.format.into(), size, modified: info.modified };
        Ok(Self { facts, storage: info.storage, parent: info.parent })
    }

    /// `None` when the phone knows no such object: deleted meanwhile, or an entry without its file.
    pub(crate) fn if_known(turn: &mut Turn<'_>, handle: Handle) -> Result<Option<Self>, MtpError> {
        match Self::of(turn, handle) {
            Err(MtpError::Refused { code: INVALID_HANDLE }) => Ok(None),
            said => said.map(Some),
        }
    }

    /// Whether it is in the folder `parent` of `storage`.
    pub(crate) fn is_in(&self, storage: u32, parent: Option<Handle>) -> bool {
        let is_here = match parent {
            Some(parent) => self.parent == parent.get(),
            // A phone may name the root as the question for it does.
            None => self.parent == 0 || self.parent == ROOT,
        };
        // One that says no storage is believed: the handle was listed for this one.
        is_here && (self.storage == 0 || self.storage == storage)
    }
}

/// The facts of `handle` when it is in `parent`; `None` for an object deleted meanwhile, for an entry without its file,
/// and for one in another folder or storage.
pub(crate) fn facts_in(
    turn: &mut Turn<'_>,
    handle: Handle,
    storage: u32,
    parent: Option<Handle>,
) -> Result<Option<Facts>, MtpError> {
    let said = Said::if_known(turn, handle)?;
    Ok(said.filter(|said| said.is_in(storage, parent)).map(|said| said.facts))
}

/// One property of everything in `folder`; `None` when the phone refuses it. The folder's own entry is among them.
pub(crate) fn property_of_all(
    turn: &mut Turn<'_>,
    folder: Handle,
    property: Property,
) -> Result<Option<Vec<PropertyEntry>>, MtpError> {
    let params = [folder.get(), 0, property.code().into(), 0, CHILDREN];
    match turn.read_as(Op::GetObjectPropList, &params, LIST, decode_property_list) {
        Err(MtpError::Refused { .. }) => Ok(None),
        asked => asked.map(Some),
    }
}

/// The names `objects` of one folder are listed under, in their order; one listed before under the same raw name keeps
/// what it had.
pub(crate) fn listed_names(objects: &[(Handle, &str, EntryKind)], tree: &Tree) -> Vec<String> {
    let given = objects.iter().filter_map(|(handle, raw, _)| {
        tree.given(*handle).filter(|given| given.raw == *raw).map(|given| (*handle, given.listed.clone()))
    });
    distinct_names(objects, &given.collect())
}

/// The names from the root down; `None` for a path that cannot be one of a phone's: it is not absolute, climbs, or has
/// a name that is no text.
pub(crate) fn names_of(path: &Path) -> Option<Vec<&str>> {
    let mut parts = path.components();
    if parts.next() != Some(Component::RootDir) {
        return None;
    }
    parts.map(|part| if let Component::Normal(name) = part { name.to_str() } else { None }).collect()
}

/// Whether the phone named anything but the folder itself, also by a number that can be no handle.
pub(crate) fn names_something(said: &[u32], parent: Option<Handle>) -> bool {
    said.iter().any(|raw| Some(*raw) != parent.map(Handle::get))
}

/// The handles that can be children of `parent`, each once, in ascending order whatever the phone's.
pub(crate) fn children(handles: &[u32], parent: Option<Handle>) -> Vec<Handle> {
    let mut children: Vec<Handle> =
        handles.iter().filter_map(|raw| Handle::new(*raw)).filter(|handle| Some(*handle) != parent).collect();
    children.sort_unstable();
    children.dedup();
    children
}
