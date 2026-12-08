//! The eight actions and the operation each one asks for.

use std::ffi::OsString;

use commander_core::{
    ActionDescriptor, ActionId, Applies, CopyOptions, DeleteMode, DescriptorError, Destination, KeyChord, Location,
    Modifier, ModuleId, Operation, Target,
};

/// The keys of an action: a key name and its modifiers.
type Keys = &'static [(&'static str, &'static [Modifier])];

/// Each action: its name, where it applies and its default keys, in order.
pub(crate) const ACTIONS: [(&str, Applies, Keys); 8] = [
    ("copy", Applies::Selection, &[("F5", &[])]),
    ("copy-as", Applies::Entry, &[("F5", &[Modifier::Shift])]),
    ("move", Applies::Selection, &[("F6", &[])]),
    ("rename", Applies::Entry, &[("F6", &[Modifier::Shift])]),
    ("make-folder", Applies::Anywhere, &[("F7", &[])]),
    ("make-file", Applies::Anywhere, &[("F4", &[Modifier::Shift])]),
    ("trash", Applies::Selection, &[("F8", &[]), ("Delete", &[])]),
    ("delete", Applies::Selection, &[("F8", &[Modifier::Shift]), ("Delete", &[Modifier::Shift])]),
];

/// The descriptors of `ACTIONS` in the module `id`.
pub(crate) fn descriptors(id: &ModuleId) -> Result<Vec<ActionDescriptor>, DescriptorError> {
    let refused = |name: &str| DescriptorError::OutsideNamespace { id: name.to_owned() };
    ACTIONS
        .iter()
        .map(|(name, applies, keys)| {
            let default_keys = keys
                .iter()
                .map(|(key, modifiers)| KeyChord::new(key, modifiers).map_err(|_| refused(key)))
                .collect::<Result<_, _>>()?;
            Ok(ActionDescriptor {
                id: ActionId::new(id, name).map_err(|_| refused(name))?,
                applies: *applies,
                default_keys,
            })
        })
        .collect()
}

/// The operation an action asks for: `None` when the target holds nothing to act on. `start` is the new item's
/// start name, read by `run` only for `make-folder` and `make-file` (the folder listed through `cx.folders`).
pub(crate) fn operation_of(name: &str, target: &Target, start: Option<String>) -> Option<Operation> {
    let options = CopyOptions::default();
    let other = || Destination::Into(target.other_folder.clone());
    match name {
        "copy" => Some(Operation::Copy { items: items(target)?, to: other(), options }),
        "move" => Some(Operation::Move { items: items(target)?, to: other(), options }),
        "copy-as" => {
            let (item, to) = in_place(target)?;
            Some(Operation::Copy { items: vec![item], to, options })
        }
        "rename" => {
            let (item, to) = in_place(target)?;
            Some(Operation::Move { items: vec![item], to, options })
        }
        "make-folder" => Some(Operation::MakeFolder { parent: target.folder.clone(), name: start? }),
        "make-file" => Some(Operation::MakeFile { parent: target.folder.clone(), name: start? }),
        "trash" => Some(Operation::Delete { items: items(target)?, mode: DeleteMode::Trash }),
        "delete" => Some(Operation::Delete { items: items(target)?, mode: DeleteMode::Permanent }),
        _ => None,
    }
}

/// The selection's locations, else the cursor's alone; `None` when there is neither.
fn items(target: &Target) -> Option<Vec<Location>> {
    if target.selected.is_empty() {
        target.cursor.as_ref().map(|entry| vec![entry.location.clone()])
    } else {
        Some(target.selected.iter().map(|entry| entry.location.clone()).collect())
    }
}

/// The cursor's location and the destination that keeps it in its own folder under its own name.
fn in_place(target: &Target) -> Option<(Location, Destination)> {
    let cursor = target.cursor.as_ref()?;
    let name: OsString = cursor.location.path.file_name()?.to_owned();
    Some((cursor.location.clone(), Destination::As { folder: target.folder.clone(), name }))
}
