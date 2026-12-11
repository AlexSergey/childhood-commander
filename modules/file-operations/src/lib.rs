//! New folder, new file, copy, move, rename, move to a new folder and delete: each action requests one operation; the
//! executor asks and acts.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod actions;

use commander_core::{
    ActionId, DescriptorError, ERROR_INTERNAL, Entry, EntryKind, Locales, MODULE_FAILED, Module, ModuleContext,
    ModuleDescriptor, ModuleError, ModuleId, NameSet, Outcomes, SourceError, Target, core_text, extension_of,
    free_name, start_name,
};

use crate::actions::{ACTIONS, descriptors, operation_of};

/// New folder, new file, copy, move, rename, move to a new folder and delete; each action requests one operation.
#[derive(Debug)]
pub struct FileOperationsModule {
    descriptor: ModuleDescriptor,
}

impl FileOperationsModule {
    /// The id `file-operations`, the nine actions with their default keys, no settings, its texts.
    pub fn new() -> Result<Self, DescriptorError> {
        let id = ModuleId::new("file-operations")
            .map_err(|_| DescriptorError::OutsideNamespace { id: "file-operations".to_owned() })?;
        let actions = descriptors(&id)?;
        let locales = Locales::new(include_str!("../locales/en.json"));
        Ok(Self { descriptor: ModuleDescriptor::new(id, actions, Vec::new(), &[], locales)? })
    }
}

impl Module for FileOperationsModule {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    /// Requests `operation_of(action, target)`; an action it does not know fails `ERROR_INTERNAL`; nothing to act on
    /// (no item) requests nothing.
    fn run(
        &self,
        action: &ActionId,
        target: &Target,
        cx: &ModuleContext<'_>,
        out: &mut dyn Outcomes,
    ) -> Result<(), ModuleError> {
        let name = action.name();
        if !ACTIONS.iter().any(|action| action.name == name) {
            return Err(ModuleError::Failed { reason: core_text(ERROR_INTERNAL) });
        }
        let start = match name {
            "make-folder" => Some(started(EntryKind::Folder, target, cx)?),
            "make-file" => Some(started(EntryKind::File, target, cx)?),
            "move-to-new-folder" => Some(proposed_folder(target, cx)?),
            _ => None,
        };
        if let Some(operation) = operation_of(name, target, start) {
            out.request(operation);
        }
        Ok(())
    }
}

/// The names the target's folder lists now.
fn listed_names(target: &Target, cx: &ModuleContext<'_>) -> Result<NameSet, ModuleError> {
    let mut entries: Vec<Entry> = Vec::new();
    cx.folders.list(&target.folder.path, cx.cancel, &mut entries).map_err(|error| match error {
        SourceError::Cancelled => ModuleError::Cancelled,
        other => ModuleError::Source(other),
    })?;
    Ok(NameSet::new(entries.into_iter().map(|entry| entry.name)))
}

/// The new folder's proposed name: with exactly one item (the one selected, else the cursor's), its name without
/// its extension (`extension_of`); with several, the core's start name of a folder (`start_name`, "New folder");
/// made free against the names the target's folder lists now (`free_name`, `name (2)`).
fn proposed_folder(target: &Target, cx: &ModuleContext<'_>) -> Result<String, ModuleError> {
    let taken = listed_names(target, cx)?;
    let single = match (target.selected.as_slice(), &target.cursor) {
        ([only], _) => Some(only),
        ([], Some(cursor)) => Some(cursor),
        _ => None,
    };
    let Some(item) = single else {
        return start_name(EntryKind::Folder, cx.locale, &taken)
            .map_err(|_| ModuleError::Failed { reason: core_text(MODULE_FAILED) });
    };
    let stem = match extension_of(&item.name, item.kind) {
        Some(extension) => item.name.strip_suffix(extension).and_then(|rest| rest.strip_suffix('.')),
        None => None,
    }
    .unwrap_or(&item.name);
    if taken.contains(stem) {
        Ok(free_name(stem, EntryKind::Folder, &taken).unwrap_or_else(|| stem.to_owned()))
    } else {
        Ok(stem.to_owned())
    }
}

/// The core's start name for a new item, made free against the names the target's folder lists now.
fn started(kind: EntryKind, target: &Target, cx: &ModuleContext<'_>) -> Result<String, ModuleError> {
    let taken = listed_names(target, cx)?;
    start_name(kind, cx.locale, &taken).map_err(|_| ModuleError::Failed { reason: core_text(MODULE_FAILED) })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::PathBuf;

    use commander_core::{
        CancelToken, CopyOptions, DeleteMode, Destination, KeyChord, Locale, Location, Modifier, ModuleSettings,
        Operation, Outcome, PanelId, ZoneId,
    };
    use commander_testing::{
        FakeClock, FakeFolderSource, HarnessError, ModuleHarness, Node, ScriptedQuestions, check_module,
    };

    use super::*;
    use commander_core::Applies;

    fn root() -> PathBuf {
        PathBuf::from("/fixture")
    }

    fn module() -> FileOperationsModule {
        FileOperationsModule::new().unwrap()
    }

    fn nodes() -> Vec<Node<'static>> {
        vec![
            Node::Folder("home"),
            Node::File("home/a.txt", 3),
            Node::File("home/b.txt", 5),
            Node::Folder("home/photos"),
            Node::Folder("other"),
        ]
    }

    fn source(nodes: &[Node<'_>]) -> FakeFolderSource {
        FakeFolderSource::new(&root(), nodes).unwrap()
    }

    fn harness<'m>(module: &'m FileOperationsModule, folder: &str) -> ModuleHarness<'m> {
        ModuleHarness::new(module, source(&nodes()), &root().join(folder)).other_folder(&root().join("other"))
    }

    fn at(path: &str) -> Location {
        Location { zone: ZoneId::new(1), path: root().join(path) }
    }

    fn requested(harness: &ModuleHarness<'_>, action: &str) -> Operation {
        let run = harness.run(action).unwrap();
        assert!(run.result.is_ok(), "{:?}", run.result);
        assert!(run.questions.is_empty(), "the module never asks");
        match run.outcomes.as_slice() {
            [Outcome::Request(operation)] => operation.clone(),
            other => unreachable!("one request expected: {other:?}"),
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_empty_folder_offers_no_copy() {
            let module = module();
            let error = harness(&module, "other").run("copy").unwrap_err();
            assert!(matches!(error, HarnessError::NotApplicable { action } if action == "copy"));
        }

        #[test]
        fn the_parent_row_is_never_an_item() {
            let module = module();
            let on_the_parent_row = harness(&module, "other");
            let run = on_the_parent_row.run_unchecked("trash").unwrap();
            assert!(run.result.is_ok());
            assert_eq!(run.outcomes, []);
            assert!(matches!(on_the_parent_row.run("copy"), Err(HarnessError::NotApplicable { .. })));
        }

        #[test]
        fn copy_as_needs_the_cursor() {
            let module = module();
            let error = harness(&module, "home").select(&["a.txt"]).run("copy-as").unwrap_err();
            assert!(matches!(error, HarnessError::NotApplicable { action } if action == "copy-as"));
        }

        #[test]
        fn an_unknown_action_fails_internal() {
            let module = module();
            let id = ActionId::new(module.descriptor().id(), "teleport").unwrap();
            let mut out: Vec<Outcome> = Vec::new();
            let result = unknown(&module, &id, &mut out);
            let Err(ModuleError::Failed { reason }) = result else { unreachable!("must fail: {result:?}") };
            assert_eq!(reason, core_text(ERROR_INTERNAL));
            assert_eq!(out, []);
        }

        #[test]
        fn the_module_never_asks() {
            let module = module();
            for action in [
                "copy",
                "copy-as",
                "move",
                "rename",
                "make-folder",
                "make-file",
                "trash",
                "delete",
                "move-to-new-folder",
            ] {
                let run = harness(&module, "home").cursor("a.txt").run(action).unwrap();
                assert_eq!(run.questions, [], "{action}");
            }
        }

        #[test]
        fn move_to_a_new_folder_needs_an_item() {
            let module = module();
            let error = harness(&module, "other").run("move-to-new-folder").unwrap_err();
            assert!(matches!(error, HarnessError::NotApplicable { action } if action == "move-to-new-folder"));
        }

        #[test]
        fn a_folder_that_cannot_be_listed_requests_no_move_to_a_new_folder() {
            let module = module();
            let on = harness(&module, "home").cursor("a.txt").listing_fails(SourceError::Gone);
            let run = on.run("move-to-new-folder").unwrap();
            assert!(matches!(run.result, Err(ModuleError::Source(SourceError::Gone))), "{:?}", run.result);
            assert_eq!(run.outcomes, []);
        }

        #[test]
        fn a_folder_that_cannot_be_listed_requests_no_new_folder() {
            let module = module();
            let run = harness(&module, "home").listing_fails(SourceError::Gone).run("make-folder").unwrap();
            assert!(matches!(run.result, Err(ModuleError::Source(SourceError::Gone))), "{:?}", run.result);
            assert_eq!(run.outcomes, []);
        }
    }

    mod positive {
        use super::*;

        fn options() -> CopyOptions {
            CopyOptions::default()
        }

        #[test]
        fn copy_names_the_selection_into_the_other_folder() {
            let module = module();
            let operation = requested(&harness(&module, "home").select(&["a.txt", "b.txt"]), "copy");
            let items = vec![at("home/a.txt"), at("home/b.txt")];
            assert_eq!(operation, Operation::Copy { items, to: Destination::Into(at("other")), options: options() });
        }

        #[test]
        fn copy_without_a_selection_names_the_cursor() {
            let module = module();
            let operation = requested(&harness(&module, "home").cursor("photos"), "copy");
            let items = vec![at("home/photos")];
            assert_eq!(operation, Operation::Copy { items, to: Destination::Into(at("other")), options: options() });
        }

        #[test]
        fn move_names_the_selection_into_the_other_folder() {
            let module = module();
            let operation = requested(&harness(&module, "home").cursor("a.txt").select(&["b.txt"]), "move");
            let items = vec![at("home/b.txt")];
            assert_eq!(operation, Operation::Move { items, to: Destination::Into(at("other")), options: options() });
        }

        #[test]
        fn rename_is_a_move_as_in_its_own_folder() {
            let module = module();
            let operation = requested(&harness(&module, "home").cursor("a.txt"), "rename");
            let to = Destination::As { folder: at("home"), name: OsString::from("a.txt") };
            assert_eq!(operation, Operation::Move { items: vec![at("home/a.txt")], to, options: options() });
        }

        #[test]
        fn copy_as_is_a_copy_as_in_its_own_folder() {
            let module = module();
            let operation = requested(&harness(&module, "home").cursor("a.txt"), "copy-as");
            let to = Destination::As { folder: at("home"), name: OsString::from("a.txt") };
            assert_eq!(operation, Operation::Copy { items: vec![at("home/a.txt")], to, options: options() });
        }

        #[test]
        fn make_folder_and_make_file_start_with_the_cores_names() {
            let module = module();
            let folder = requested(&harness(&module, "other"), "make-folder");
            assert_eq!(folder, Operation::MakeFolder { parent: at("other"), name: "New folder".to_owned() });
            let file = requested(&harness(&module, "other"), "make-file");
            assert_eq!(file, Operation::MakeFile { parent: at("other"), name: "New file".to_owned() });
        }

        #[test]
        fn a_new_folder_proposes_a_free_start_name() {
            let module = module();
            let listing = [Node::Folder("New folder"), Node::Folder("new folder (2)")];
            let harness = ModuleHarness::new(&module, source(&listing), &root());
            let operation = requested(&harness, "make-folder");
            assert_eq!(operation, Operation::MakeFolder { parent: at(""), name: "New folder (3)".to_owned() });
        }

        #[test]
        fn trash_and_delete_name_the_selection_with_their_mode() {
            let module = module();
            let on = harness(&module, "home").select(&["a.txt", "photos"]);
            let items = vec![at("home/photos"), at("home/a.txt")];
            assert_eq!(requested(&on, "trash"), Operation::Delete { items: items.clone(), mode: DeleteMode::Trash });
            assert_eq!(requested(&on, "delete"), Operation::Delete { items, mode: DeleteMode::Permanent });
        }

        #[test]
        fn move_to_a_new_folder_proposes_the_items_stem() {
            let module = module();
            let operation = requested(&harness(&module, "home").cursor("a.txt"), "move-to-new-folder");
            let (items, parent) = (vec![at("home/a.txt")], at("home"));
            assert_eq!(operation, Operation::MoveToNewFolder { items, parent, name: "a".to_owned() });
        }

        #[test]
        fn move_to_a_new_folder_of_several_items_proposes_new_folder() {
            let module = module();
            let on = harness(&module, "home").select(&["a.txt", "b.txt"]);
            let operation = requested(&on, "move-to-new-folder");
            let (items, parent) = (vec![at("home/a.txt"), at("home/b.txt")], at("home"));
            assert_eq!(operation, Operation::MoveToNewFolder { items, parent, name: "New folder".to_owned() });
        }

        #[test]
        fn a_taken_proposal_is_made_free() {
            let module = module();
            let operation = requested(&harness(&module, "home").cursor("photos"), "move-to-new-folder");
            let (items, parent) = (vec![at("home/photos")], at("home"));
            assert_eq!(operation, Operation::MoveToNewFolder { items, parent, name: "photos (2)".to_owned() });
        }

        #[test]
        fn the_trash_and_the_permanent_delete_have_their_keys() {
            let module = module();
            let keys = |name: &str| -> Vec<KeyChord> {
                let action = module.descriptor().actions().iter().find(|action| action.id.name() == name);
                action.map(|action| action.default_keys.clone()).unwrap_or_default()
            };
            let key = |key: &str, modifiers: &[Modifier]| KeyChord::new(key, modifiers).unwrap();
            assert_eq!(keys("trash"), [key("F8", &[]), key("Delete", &[])]);
            assert_eq!(keys("delete"), [key("F8", &[Modifier::Shift]), key("Delete", &[Modifier::Shift])]);
            assert_eq!(keys("copy"), [key("F5", &[])]);
            assert_eq!(keys("make-file"), [key("F4", &[Modifier::Shift])]);
            let applies =
                |name: &str| module.descriptor().actions().iter().find(|a| a.id.name() == name).map(|a| a.applies);
            assert_eq!(applies("copy-as"), Some(Applies::Entry));
            assert_eq!(applies("make-folder"), Some(Applies::Anywhere));
            assert_eq!(keys("move-to-new-folder"), []);
            assert_eq!(applies("move-to-new-folder"), Some(Applies::Selection));
            assert_eq!(module.descriptor().actions().len(), 9);
        }

        #[test]
        fn every_action_requests_what_check_listed_accepts() {
            let module = module();
            for action in [
                "copy",
                "copy-as",
                "move",
                "rename",
                "make-folder",
                "make-file",
                "trash",
                "delete",
                "move-to-new-folder",
            ] {
                assert!(harness(&module, "home").cursor("a.txt").run(action).is_ok(), "{action} on a cursor");
                if !matches!(action, "copy-as" | "rename") {
                    assert!(harness(&module, "home").select(&["a.txt", "b.txt"]).run(action).is_ok(), "{action}");
                }
            }
        }

        #[test]
        fn a_new_name_is_asked_for_the_cursor_while_another_entry_is_selected() {
            let module = module();
            for action in ["copy-as", "rename"] {
                assert!(harness(&module, "home").cursor("a.txt").select(&["b.txt"]).run(action).is_ok(), "{action}");
            }
        }

        #[test]
        fn the_module_keeps_the_contract() {
            assert_eq!(check_module(&module()), []);
        }
    }

    fn unknown(module: &FileOperationsModule, id: &ActionId, out: &mut Vec<Outcome>) -> Result<(), ModuleError> {
        let (settings, cancel, clock) = (ModuleSettings::default(), CancelToken::new(), FakeClock::at(0));
        let (questions, folders, locale) = (ScriptedQuestions::new(Vec::new()), source(&nodes()), Locale::english());
        let cx = ModuleContext::new(&clock, &folders, &settings, &cancel, &questions, &locale);
        let target = Target {
            panel: PanelId::Left,
            folder: at("home"),
            other_folder: at("other"),
            cursor: None,
            selected: Vec::new(),
        };
        module.run(id, &target, &cx, out)
    }
}
