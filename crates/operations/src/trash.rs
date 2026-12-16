//! The two Trashes of a development build: the sandbox's and the one that refuses. Both implement the core's `Trash`.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

use std::sync::Arc;

use commander_core::{EntryKind, NameSet, RunTrace, Trash, TrashError, VolumeError, Volumes, free_name};

use crate::deletion::{self, RenameError, Renames};
use crate::io_kind::io_kind;
use crate::sandbox_root::names_the_trash;
use crate::{Admitted, Reach, Role, SandboxRoot};

/// A sandbox's Trash, `home/.Trash`: the item is renamed into it under its own name, else under the core's next free
/// name (`<stem> 2.<ext>`, ...); a name is taken only if nothing is there, so nothing in the Trash is ever replaced.
#[derive(Clone)]
pub struct SandboxTrash {
    root: SandboxRoot,
    volumes: Arc<dyn Volumes>,
}

impl std::fmt::Debug for SandboxTrash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SandboxTrash").field("root", &self.root).finish_non_exhaustive()
    }
}

impl SandboxTrash {
    /// The Trash of a sandbox; `volumes` says whether the item's volume has a Trash, so a sandbox can stand in for a
    /// volume without one.
    pub fn new(root: SandboxRoot, volumes: Arc<dyn Volumes>) -> SandboxTrash {
        SandboxTrash { root, volumes }
    }
}

/// The Trash of a development build outside a sandbox: refuses every call.
#[derive(Clone, Copy, Debug, Default)]
pub struct RefusingTrash;

impl Trash for RefusingTrash {
    fn trash(&self, _item: &Path) -> Result<PathBuf, TrashError> {
        Err(TrashError::Refused)
    }
}

impl Trash for SandboxTrash {
    fn trash(&self, item: &Path) -> Result<PathBuf, TrashError> {
        let home = self.root.home();
        let trash = self.root.trash();
        let parent = item.parent().ok_or_else(|| failed("outside-sandbox"))?;
        // The item's volume says whether it has `._` files. The Trash is taken to be on it: a volume mounted inside
        // `home` makes the rename fail (`EXDEV`), and nothing is moved.
        let sidecars = match self.volumes.facts(parent) {
            Ok(facts) if !facts.trash => {
                return Err(TrashError::Unavailable { detail: "the sandbox's volume has no Trash".to_owned() });
            }
            Ok(facts) => facts.sidecars,
            Err(VolumeError::Unreadable) => return Err(failed("unreadable-volume")),
        };
        let first = match item.strip_prefix(&home) {
            Ok(relative) if relative.components().all(|part| matches!(part, Component::Normal(_))) => {
                relative.components().next()
            }
            _ => None,
        };
        let Some(first) = first else { return Err(failed("outside-sandbox")) };
        if names_the_trash(first.as_os_str()) {
            return Err(failed("in-trash"));
        }
        ensure_trash(&trash)?;
        let kind = kind_of(item)?;
        let name = item.file_name().ok_or_else(|| failed("outside-sandbox"))?;
        let reach = Reach::Sandbox(self.root.clone());
        let item = admit(&reach, item, Role::Existing)?;
        let target = trash.join(name);
        if renamed_into(&reach, &item, &target, sidecars)? {
            return Ok(target);
        }
        let lossy = name.to_string_lossy();
        let mut taken = taken_names(&trash)?;
        loop {
            let set = NameSet::new(taken.iter().cloned());
            let free = free_name(&lossy, kind, &set).ok_or_else(|| failed("no-free-name"))?;
            let target = trash.join(&free);
            if renamed_into(&reach, &item, &target, sidecars)? {
                return Ok(target);
            }
            taken.push(free);
        }
    }
}

/// The path admitted by the sandbox's reach; a refusal is the port's failure, named by its code.
fn admit(reach: &Reach, path: &Path, role: Role) -> Result<Admitted, TrashError> {
    reach.admit(path, role).map_err(|refusal| failed(refusal.code()))
}

/// `target` admitted, then the item renamed onto it through the deletion point: `Ok(false)` when the name is taken.
/// `sidecars`: the volume has `._` files.
fn renamed_into(reach: &Reach, item: &Admitted, target: &Path, sidecars: bool) -> Result<bool, TrashError> {
    match deletion::rename_new(&Renames::System, &RunTrace::off(), item, &admit(reach, target, Role::New)?, sidecars) {
        Ok(()) => Ok(true),
        // A `._` file of the user's at the name is not touched: the next free name is tried, as for a taken one.
        Err(RenameError::Exists | RenameError::Sidecar(_)) => Ok(false),
        Err(error) => Err(not_renamed(&error)),
    }
}

/// Why the item was not renamed into the Trash.
fn not_renamed(error: &RenameError) -> TrashError {
    match error {
        RenameError::Exists => failed("already-exists"),
        // A `._` file of the user's at the name: it stays as it is.
        RenameError::Sidecar(_) => failed("sidecar"),
        RenameError::Io(error) => io_failed(error),
        RenameError::LeftEmpty { .. } => failed("left-empty"),
        // Of a Replace alone: nothing is replaced in the Trash.
        RenameError::LeftAside { .. } => failed("left-aside"),
        // Of a change of case alone: nothing in the Trash changes case.
        RenameError::CaseNotTaken { .. } => failed("case-not-taken"),
    }
}

/// The item's kind, its link not followed; a FIFO, a socket or a device is refused.
fn kind_of(item: &Path) -> Result<EntryKind, TrashError> {
    let file_type = fs::symlink_metadata(item).map_err(|error| io_failed(&error))?.file_type();
    if file_type.is_symlink() {
        Ok(EntryKind::Link)
    } else if file_type.is_dir() {
        Ok(EntryKind::Folder)
    } else if file_type.is_file() {
        Ok(EntryKind::File)
    } else {
        Err(failed("special"))
    }
}

/// The names in the Trash, lossy: they only feed the numbering; the exclusive rename is what decides.
fn taken_names(trash: &Path) -> Result<Vec<String>, TrashError> {
    let mut names = Vec::new();
    for entry in fs::read_dir(trash).map_err(|error| io_failed(&error))? {
        names.push(entry.map_err(|error| io_failed(&error))?.file_name().to_string_lossy().into_owned());
    }
    Ok(names)
}

/// Makes the Trash when it is missing; a link or a file there is refused.
fn ensure_trash(trash: &Path) -> Result<(), TrashError> {
    match fs::symlink_metadata(trash) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(failed("bad-trash")),
        Err(error) if error.kind() == ErrorKind::NotFound => fs::create_dir(trash).map_err(|error| io_failed(&error)),
        Err(error) => Err(io_failed(&error)),
    }
}

fn failed(kind: &str) -> TrashError {
    TrashError::Failed { kind: kind.to_owned() }
}

/// An IO error as the port's failure: its kind in kebab case, never a path.
fn io_failed(error: &io::Error) -> TrashError {
    TrashError::Failed { kind: io_kind(error) }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use commander_core::{Trash, TrashError, VolumeFacts};
    use commander_testing::{FakeVolumes, apfs_volume, fat_volume};

    use crate::test_sandbox::TestSandbox;
    use crate::{RefusingTrash, SandboxTrash};

    fn trash_item(sandbox: &TestSandbox, relative: &str) -> Result<PathBuf, TrashError> {
        sandbox_trash(sandbox).trash(&sandbox.path(relative))
    }

    fn failed(kind: &str) -> TrashError {
        TrashError::Failed { kind: kind.to_owned() }
    }

    fn sandbox_trash(sandbox: &TestSandbox) -> SandboxTrash {
        let volumes = FakeVolumes::new().with(Path::new("/"), apfs_volume(1));
        SandboxTrash::new(sandbox.root.clone(), Arc::new(volumes))
    }

    mod negative {
        use std::fs;

        use std::os::unix::fs::FileTypeExt;

        use super::*;
        use commander_core::SANDBOX_MARKER;
        use commander_testing::{FixtureTree, Node};

        use crate::test_sandbox::test_sandbox;

        #[test]
        fn an_empty_file_left_in_the_trash_is_named_by_its_kind() {
            let error = super::super::RenameError::LeftEmpty {
                path: PathBuf::from("/Trash/a.txt"),
                error: std::io::ErrorKind::Other.into(),
            };

            assert_eq!(super::super::not_renamed(&error), failed("left-empty"));
        }

        #[test]
        fn the_refusing_trash_refuses() {
            let sandbox = test_sandbox();

            let error = RefusingTrash.trash(&sandbox.path("home/a.txt")).unwrap_err();

            assert_eq!(error, TrashError::Refused);
            assert!(sandbox.path("home/a.txt").exists());
        }

        #[test]
        fn a_volume_without_a_trash_is_unavailable() {
            let sandbox = test_sandbox();
            let volumes = FakeVolumes::new().with(sandbox.root.path(), VolumeFacts { trash: false, ..apfs_volume(1) });

            let error = SandboxTrash::new(sandbox.root.clone(), Arc::new(volumes))
                .trash(&sandbox.path("home/a.txt"))
                .unwrap_err();

            assert_eq!(error, TrashError::Unavailable { detail: "the sandbox's volume has no Trash".to_owned() });
            assert!(sandbox.path("home/a.txt").exists());
            assert_eq!(fs::read_dir(sandbox.path("home/.Trash")).unwrap().count(), 0);
        }

        #[test]
        fn an_unreadable_volume_fails_and_moves_nothing() {
            let sandbox = test_sandbox();

            let error = SandboxTrash::new(sandbox.root.clone(), Arc::new(FakeVolumes::new()))
                .trash(&sandbox.path("home/a.txt"));

            assert_eq!(error.unwrap_err(), failed("unreadable-volume"));
            assert!(sandbox.path("home/a.txt").exists());
        }

        #[test]
        fn an_item_outside_the_sandbox_is_refused() {
            let sandbox = test_sandbox();
            let other = test_sandbox();

            let error = sandbox_trash(&sandbox).trash(&other.path("home/a.txt")).unwrap_err();

            assert_eq!(error, failed("outside-sandbox"));
            assert!(other.path("home/a.txt").exists());
            assert!(!sandbox.path("home/.Trash/a.txt").exists());
        }

        #[test]
        fn home_itself_and_a_path_climbing_out_are_refused() {
            let sandbox = test_sandbox();

            assert_eq!(trash_item(&sandbox, "home").unwrap_err(), failed("outside-sandbox"));
            assert_eq!(trash_item(&sandbox, "home/docs/../../EXPECTED.md").unwrap_err(), failed("outside-sandbox"));
            assert!(sandbox.path("EXPECTED.md").exists());
        }

        #[test]
        fn an_item_in_the_trash_is_refused() {
            let sandbox = test_sandbox();
            fs::write(sandbox.path("home/.Trash/old.txt"), "old").unwrap();

            assert_eq!(trash_item(&sandbox, "home/.Trash/old.txt").unwrap_err(), failed("in-trash"));
            assert_eq!(trash_item(&sandbox, "home/.Trash").unwrap_err(), failed("in-trash"));
            assert_eq!(trash_item(&sandbox, "home/.TRASH/old.txt").unwrap_err(), failed("in-trash"));
            assert!(sandbox.path("home/.Trash/old.txt").exists());
        }

        #[test]
        fn a_trash_that_is_a_link_is_refused() {
            let sandbox = test_sandbox();
            sandbox.tree.rename("sandbox/home/.Trash", "sandbox/home/.Trash-aside").unwrap();
            std::os::unix::fs::symlink(sandbox.path("home/docs"), sandbox.path("home/.Trash")).unwrap();

            let error = trash_item(&sandbox, "home/a.txt").unwrap_err();

            assert_eq!(error, failed("bad-trash"));
            assert!(sandbox.path("home/a.txt").exists());
            assert_eq!(fs::read_dir(sandbox.path("home/docs")).unwrap().count(), 1);
        }

        #[test]
        fn a_fifo_is_refused_not_counted_as_a_folder() {
            let sandbox = test_sandbox();
            sandbox.tree.fifo("sandbox/home/pipe").unwrap();

            let error = trash_item(&sandbox, "home/pipe").unwrap_err();

            assert_eq!(error, failed("special"));
            assert!(fs::symlink_metadata(sandbox.path("home/pipe")).unwrap().file_type().is_fifo());
            assert_eq!(fs::read_dir(sandbox.path("home/.Trash")).unwrap().count(), 0);
        }

        #[test]
        fn a_missing_item_fails_with_its_kind() {
            let sandbox = test_sandbox();

            assert_eq!(trash_item(&sandbox, "home/gone.txt").unwrap_err(), failed("not-found"));
        }

        #[test]
        fn a_taken_name_is_never_replaced() {
            let sandbox = test_sandbox();
            fs::write(sandbox.path("home/.Trash/a.txt"), "older").unwrap();

            let moved = trash_item(&sandbox, "home/a.txt").unwrap();

            assert_eq!(moved, sandbox.path("home/.Trash/a (2).txt"));
            assert_eq!(fs::read_to_string(sandbox.path("home/.Trash/a.txt")).unwrap(), "older");
        }

        #[test]
        fn a_name_taken_meanwhile_takes_the_next_free_name() {
            let sandbox = test_sandbox();
            fs::write(sandbox.path("home/.Trash/a.txt"), "1").unwrap();
            fs::write(sandbox.path("home/.Trash/a (2).txt"), "2").unwrap();

            let moved = trash_item(&sandbox, "home/a.txt").unwrap();

            assert_eq!(moved, sandbox.path("home/.Trash/a (3).txt"));
            assert_eq!(fs::read_to_string(sandbox.path("home/.Trash/a.txt")).unwrap(), "1");
            assert_eq!(fs::read_to_string(sandbox.path("home/.Trash/a (2).txt")).unwrap(), "2");
        }

        #[test]
        fn a_damaged_marker_refuses_the_trash() {
            let sandbox = test_sandbox();
            sandbox.tree.rename(&format!("sandbox/{SANDBOX_MARKER}"), "moved-marker").unwrap();

            let error = trash_item(&sandbox, "home/a.txt").unwrap_err();

            assert_eq!(error, failed("sandbox-marker"));
            assert!(sandbox.path("home/a.txt").exists());
            assert_eq!(fs::read_dir(sandbox.path("home/.Trash")).unwrap().count(), 0);
        }

        #[test]
        fn an_item_behind_a_link_to_outside_is_refused() {
            let sandbox = test_sandbox();
            let outside = FixtureTree::build(&[Node::File("x", 1)]).unwrap();
            std::os::unix::fs::symlink(outside.root(), sandbox.path("home/out")).unwrap();

            let error = trash_item(&sandbox, "home/out/x").unwrap_err();

            assert_eq!(error, failed("through-link"));
            assert!(outside.root().join("x").exists());
            assert_eq!(fs::read_dir(sandbox.path("home/.Trash")).unwrap().count(), 0);
        }
    }

    mod positive {
        use std::fs;

        use super::*;
        use crate::test_sandbox::test_sandbox;

        #[test]
        fn moves_an_item_into_the_trash() {
            let sandbox = test_sandbox();

            let moved = trash_item(&sandbox, "home/a.txt").unwrap();

            assert_eq!(moved, sandbox.path("home/.Trash/a.txt"));
            assert!(moved.exists());
            assert!(!sandbox.path("home/a.txt").exists());
        }

        #[test]
        fn makes_the_trash_when_missing() {
            let sandbox = test_sandbox();
            sandbox.tree.rename("sandbox/home/.Trash", "sandbox/home/.Trash-aside").unwrap();

            let moved = trash_item(&sandbox, "home/a.txt").unwrap();

            assert_eq!(moved, sandbox.path("home/.Trash/a.txt"));
            assert!(moved.exists());
        }

        #[test]
        fn numbers_with_the_cores_free_name() {
            let sandbox = test_sandbox();
            fs::write(sandbox.path("home/a.tar.gz"), "x").unwrap();
            fs::write(sandbox.path("home/.zshrc"), "x").unwrap();
            for taken in ["a.tar.gz", ".zshrc"] {
                fs::write(sandbox.path(&format!("home/.Trash/{taken}")), "older").unwrap();
            }
            fs::create_dir(sandbox.path("home/.Trash/docs")).unwrap();

            assert_eq!(trash_item(&sandbox, "home/a.tar.gz").unwrap(), sandbox.path("home/.Trash/a.tar (2).gz"));
            assert_eq!(trash_item(&sandbox, "home/.zshrc").unwrap(), sandbox.path("home/.Trash/.zshrc (2)"));
            assert_eq!(trash_item(&sandbox, "home/docs").unwrap(), sandbox.path("home/.Trash/docs (2)"));
            assert!(sandbox.path("home/.Trash/docs (2)/b.txt").exists());
        }

        #[test]
        fn a_lone_sidecar_in_the_trash_does_not_keep_its_name_from_an_item() {
            // As in Finder, macOS deals with it once the name is taken (the user's decision); a temporary folder keeps
            // it.
            let sandbox = test_sandbox();
            fs::write(sandbox.path("home/.Trash/._a.txt"), "mine").unwrap();
            let volumes = FakeVolumes::new().with(sandbox.root.path(), VolumeFacts { trash: true, ..fat_volume(1) });

            let moved = SandboxTrash::new(sandbox.root.clone(), Arc::new(volumes)).trash(&sandbox.path("home/a.txt"));

            assert_eq!(moved.unwrap(), sandbox.path("home/.Trash/a.txt"));
            assert!(!sandbox.path("home/a.txt").exists());
        }

        #[test]
        fn moves_a_link_as_a_link() {
            let sandbox = test_sandbox();
            std::os::unix::fs::symlink("/etc", sandbox.path("home/out")).unwrap();

            let moved = trash_item(&sandbox, "home/out").unwrap();

            assert_eq!(moved, sandbox.path("home/.Trash/out"));
            assert_eq!(fs::read_link(&moved).unwrap(), Path::new("/etc"));
            assert!(Path::new("/etc").exists());
        }
    }
}
