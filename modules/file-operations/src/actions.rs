//! The nine actions and the operation each one asks for.

use std::ffi::OsString;

use commander_core::{
    ActionDescriptor, ActionId, Applies, ContextPlace, CopyOptions, DeleteMode, DescriptorError, Destination, KeyChord,
    Location, MenuId, MenuPlace, Modifier, ModuleId, Operation, Target,
};

/// The keys of an action: a key name and its modifiers.
type Keys = &'static [(&'static str, &'static [Modifier])];

/// What one action declares.
pub(crate) struct Action {
    /// The action's name.
    pub name: &'static str,
    /// Where it applies.
    pub applies: Applies,
    /// Its default keys, in order.
    pub keys: Keys,
    /// Its place in the menu bar.
    pub place: MenuPlace,
    /// The right-click menus it is in.
    pub contexts: &'static [ContextPlace],
}

const ON_ITEMS: &[ContextPlace] = &[ContextPlace::Entry, ContextPlace::Selection];
const ON_BACKGROUND: &[ContextPlace] = &[ContextPlace::Background];

/// Each action, in order.
pub(crate) const ACTIONS: [Action; 9] = [
    Action {
        name: "copy",
        applies: Applies::Selection,
        keys: &[("F5", &[])],
        place: MenuPlace::new(MenuId::File, 3, 0),
        contexts: ON_ITEMS,
    },
    Action {
        name: "copy-as",
        applies: Applies::Entry,
        keys: &[("F5", &[Modifier::Shift])],
        place: MenuPlace::new(MenuId::File, 3, 3),
        contexts: ON_ITEMS,
    },
    Action {
        name: "move",
        applies: Applies::Selection,
        keys: &[("F6", &[])],
        place: MenuPlace::new(MenuId::File, 3, 1),
        contexts: ON_ITEMS,
    },
    Action {
        name: "rename",
        applies: Applies::Entry,
        keys: &[("F6", &[Modifier::Shift])],
        place: MenuPlace::new(MenuId::File, 3, 2),
        contexts: ON_ITEMS,
    },
    Action {
        name: "make-folder",
        applies: Applies::Anywhere,
        keys: &[("F7", &[])],
        place: MenuPlace::new(MenuId::File, 1, 0),
        contexts: ON_BACKGROUND,
    },
    Action {
        name: "make-file",
        applies: Applies::Anywhere,
        keys: &[("F4", &[Modifier::Shift])],
        place: MenuPlace::new(MenuId::File, 1, 1),
        contexts: ON_BACKGROUND,
    },
    Action {
        name: "trash",
        applies: Applies::Selection,
        keys: &[("F8", &[]), ("Delete", &[])],
        place: MenuPlace::new(MenuId::File, 6, 0),
        contexts: ON_ITEMS,
    },
    Action {
        name: "delete",
        applies: Applies::Selection,
        keys: &[("F8", &[Modifier::Shift]), ("Delete", &[Modifier::Shift])],
        place: MenuPlace::new(MenuId::File, 6, 1),
        contexts: ON_ITEMS,
    },
    Action {
        name: "move-to-new-folder",
        applies: Applies::Selection,
        keys: &[],
        place: MenuPlace::new(MenuId::File, 3, 4),
        contexts: ON_ITEMS,
    },
];

/// The descriptors of `ACTIONS` in the module `id`.
pub(crate) fn descriptors(id: &ModuleId) -> Result<Vec<ActionDescriptor>, DescriptorError> {
    let refused = |name: &str| DescriptorError::OutsideNamespace { id: name.to_owned() };
    ACTIONS
        .iter()
        .map(|action| {
            let default_keys = action
                .keys
                .iter()
                .map(|(key, modifiers)| KeyChord::new(key, modifiers).map_err(|_| refused(key)))
                .collect::<Result<_, _>>()?;
            Ok(ActionDescriptor {
                id: ActionId::new(id, action.name).map_err(|_| refused(action.name))?,
                applies: action.applies,
                default_keys,
                menu: Some(action.place),
                context: action.contexts.to_vec(),
            })
        })
        .collect()
}

/// The operation an action asks for: `None` when the target holds nothing to act on. `start` is the new item's start
/// name, read by `run` for `make-folder`, `make-file` and `move-to-new-folder` (the folder listed through
/// `cx.folders`).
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
        "move-to-new-folder" => {
            Some(Operation::MoveToNewFolder { items: items(target)?, parent: target.folder.clone(), name: start? })
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn declared() -> Vec<ActionDescriptor> {
        descriptors(&ModuleId::new("file-operations").unwrap()).unwrap()
    }

    fn place_of(name: &str) -> (MenuId, u8, u8) {
        let action = ACTIONS.iter().find(|action| action.name == name).unwrap();
        (action.place.menu, action.place.group, action.place.order)
    }

    mod negative {
        use super::*;

        #[test]
        fn no_two_actions_share_a_place() {
            for (at, action) in ACTIONS.iter().enumerate() {
                assert!(ACTIONS[..at].iter().all(|earlier| earlier.place != action.place), "{}", action.name);
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_places_are_the_designs() {
            let places = [
                ("make-folder", 1, 0),
                ("make-file", 1, 1),
                ("copy", 3, 0),
                ("move", 3, 1),
                ("rename", 3, 2),
                ("copy-as", 3, 3),
                ("trash", 6, 0),
                ("delete", 6, 1),
                ("move-to-new-folder", 3, 4),
            ];
            for (name, group, order) in places {
                assert_eq!(place_of(name), (MenuId::File, group, order), "{name}");
            }
            for action in declared() {
                let name = action.id.name().to_owned();
                let expected: &[ContextPlace] = if name.starts_with("make-") {
                    &[ContextPlace::Background]
                } else {
                    &[ContextPlace::Entry, ContextPlace::Selection]
                };
                assert_eq!(action.context, expected, "{name}");
                assert_eq!(action.menu.map(|place| (place.menu, place.group, place.order)), Some(place_of(&name)));
            }
        }

        #[test]
        fn make_folder_and_make_file_are_in_the_background_menu() {
            let declared = declared();
            let in_background: Vec<&str> = declared
                .iter()
                .filter(|action| action.context.contains(&ContextPlace::Background))
                .map(|action| action.id.name())
                .collect();
            assert_eq!(in_background, ["make-folder", "make-file"]);
        }
    }
}
