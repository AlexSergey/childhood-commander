//! The Trash port and the two Trashes of a development build: the sandbox's and the one that refuses.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use commander_core::{EntryKind, extension_of};

use crate::{Admitted, SandboxRoot};

/// Moves an item to a Trash. Only an admitted path goes in.
pub trait Trash: Send + Sync {
    /// Where the item went.
    fn trash(&self, item: &Admitted) -> Result<PathBuf, TrashError>;
}

/// A sandbox's Trash, `home/.Trash`: the item is renamed into it as `<name>`, else `<stem> 2.<ext>`, ...
#[derive(Clone, Debug)]
pub struct SandboxTrash {
    root: SandboxRoot,
}

impl SandboxTrash {
    /// The Trash of a sandbox.
    pub fn new(root: SandboxRoot) -> SandboxTrash {
        SandboxTrash { root }
    }
}

/// The Trash of a development build outside a sandbox: refuses every call.
#[derive(Clone, Copy, Debug, Default)]
pub struct RefusingTrash;

/// Why an item did not go to the Trash.
#[derive(Debug, thiserror::Error)]
pub enum TrashError {
    /// This build has no Trash.
    #[error("this build has no Trash")]
    Refused,
    /// The item is not strictly inside the sandbox's `home`.
    #[error("{path} is not inside the sandbox")]
    OutsideSandbox {
        /// The item.
        path: PathBuf,
    },
    /// The item is the Trash or below it.
    #[error("{path} is already in the Trash")]
    InTrash {
        /// The item.
        path: PathBuf,
    },
    /// The Trash is a link or not a folder.
    #[error("the Trash {path} is a link or not a folder")]
    BadTrash {
        /// The Trash.
        path: PathBuf,
    },
    /// The move, or the making of the Trash, failed.
    #[error("cannot move {path} to the Trash: {source}")]
    Move {
        /// The item, or the Trash that could not be made.
        path: PathBuf,
        /// The error.
        source: std::io::Error,
    },
}

impl Trash for RefusingTrash {
    fn trash(&self, _item: &Admitted) -> Result<PathBuf, TrashError> {
        Err(TrashError::Refused)
    }
}

impl Trash for SandboxTrash {
    fn trash(&self, item: &Admitted) -> Result<PathBuf, TrashError> {
        let path = item.path();
        let home = self.root.home();
        if !path.starts_with(&home) || path == home {
            return Err(TrashError::OutsideSandbox { path: path.to_path_buf() });
        }
        let trash = self.root.trash();
        if path.starts_with(&trash) {
            return Err(TrashError::InTrash { path: path.to_path_buf() });
        }
        ensure_trash(&trash)?;
        let moving = |source| TrashError::Move { path: path.to_path_buf(), source };
        let kind =
            if fs::symlink_metadata(path).map_err(moving)?.is_file() { EntryKind::File } else { EntryKind::Folder };
        let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let target = free_name(&trash, &name, kind).map_err(moving)?;
        fs::rename(path, &target).map_err(moving)?;
        Ok(target)
    }
}

/// Makes the Trash when it is missing; a link or a file there is refused.
fn ensure_trash(trash: &Path) -> Result<(), TrashError> {
    match fs::symlink_metadata(trash) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(TrashError::BadTrash { path: trash.to_path_buf() }),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            fs::create_dir(trash).map_err(|source| TrashError::Move { path: trash.to_path_buf(), source })
        }
        Err(source) => Err(TrashError::Move { path: trash.to_path_buf(), source }),
    }
}

/// The first free path in `trash`: `<name>`, `<stem> 2.<ext>`, `<stem> 3.<ext>`, ...; free means nothing is there, a
/// link included.
fn free_name(trash: &Path, name: &str, kind: EntryKind) -> Result<PathBuf, std::io::Error> {
    let (stem, extension) = match (extension_of(name, kind), name.rsplit_once('.')) {
        (Some(_), Some((stem, extension))) => (stem, Some(extension)),
        _ => (name, None),
    };
    let mut number = 1_u32;
    loop {
        let candidate = match (number, extension) {
            (1, _) => name.to_owned(),
            (_, Some(extension)) => format!("{stem} {number}.{extension}"),
            (_, None) => format!("{stem} {number}"),
        };
        let path = trash.join(candidate);
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(path),
            Err(error) => return Err(error),
            Ok(_) => number += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::fs;

        use crate::test_sandbox::test_sandbox;
        use crate::{Reach, RefusingTrash, Role, SandboxTrash, Trash, TrashError};

        #[test]
        fn the_refusing_trash_refuses() {
            let sandbox = test_sandbox();
            let item = Reach::Sandbox(sandbox.root.clone()).admit(&sandbox.path("home/a.txt"), Role::Existing).unwrap();

            let error = RefusingTrash.trash(&item).unwrap_err();

            assert!(matches!(error, TrashError::Refused));
            assert!(sandbox.path("home/a.txt").exists());
        }

        #[test]
        fn an_item_outside_the_sandbox_is_refused() {
            let sandbox = test_sandbox();
            let other = test_sandbox();
            let item = Reach::Sandbox(other.root.clone()).admit(&other.path("home/a.txt"), Role::Existing).unwrap();

            let error = SandboxTrash::new(sandbox.root.clone()).trash(&item).unwrap_err();

            assert!(matches!(error, TrashError::OutsideSandbox { .. }));
            assert!(other.path("home/a.txt").exists());
            assert!(!sandbox.path("home/.Trash/a.txt").exists());
        }

        #[test]
        fn an_item_in_the_trash_is_refused() {
            let sandbox = test_sandbox();
            fs::write(sandbox.path("home/.Trash/old.txt"), "old").unwrap();
            let item = Reach::Sandbox(sandbox.root.clone())
                .admit(&sandbox.path("home/.Trash/old.txt"), Role::Existing)
                .unwrap();

            let error = SandboxTrash::new(sandbox.root.clone()).trash(&item).unwrap_err();

            assert!(matches!(error, TrashError::InTrash { .. }));
            assert!(sandbox.path("home/.Trash/old.txt").exists());
        }

        #[test]
        fn a_trash_that_is_a_link_is_refused() {
            let sandbox = test_sandbox();
            fs::rename(sandbox.path("home/.Trash"), sandbox.path("home/.Trash-aside")).unwrap();
            std::os::unix::fs::symlink(sandbox.path("home/docs"), sandbox.path("home/.Trash")).unwrap();
            let item = Reach::Sandbox(sandbox.root.clone()).admit(&sandbox.path("home/a.txt"), Role::Existing).unwrap();

            let error = SandboxTrash::new(sandbox.root.clone()).trash(&item).unwrap_err();

            assert!(matches!(error, TrashError::BadTrash { .. }));
            assert!(sandbox.path("home/a.txt").exists());
            assert_eq!(fs::read_dir(sandbox.path("home/docs")).unwrap().count(), 1);
        }

        #[test]
        fn a_taken_name_is_never_replaced() {
            let sandbox = test_sandbox();
            fs::write(sandbox.path("home/.Trash/a.txt"), "older").unwrap();
            let item = Reach::Sandbox(sandbox.root.clone()).admit(&sandbox.path("home/a.txt"), Role::Existing).unwrap();

            let moved = SandboxTrash::new(sandbox.root.clone()).trash(&item).unwrap();

            assert_eq!(moved, sandbox.path("home/.Trash/a 2.txt"));
            assert_eq!(fs::read_to_string(sandbox.path("home/.Trash/a.txt")).unwrap(), "older");
        }
    }

    mod positive {
        use std::fs;
        use std::path::PathBuf;

        use crate::test_sandbox::{TestSandbox, test_sandbox};
        use crate::{Reach, Role, SandboxTrash, Trash};

        fn trash_item(sandbox: &TestSandbox, relative: &str) -> PathBuf {
            let item = Reach::Sandbox(sandbox.root.clone()).admit(&sandbox.path(relative), Role::Existing).unwrap();
            SandboxTrash::new(sandbox.root.clone()).trash(&item).unwrap()
        }

        #[test]
        fn moves_an_item_into_the_trash() {
            let sandbox = test_sandbox();

            let moved = trash_item(&sandbox, "home/a.txt");

            assert_eq!(moved, sandbox.path("home/.Trash/a.txt"));
            assert!(moved.exists());
            assert!(!sandbox.path("home/a.txt").exists());
        }

        #[test]
        fn makes_the_trash_when_missing() {
            let sandbox = test_sandbox();
            fs::rename(sandbox.path("home/.Trash"), sandbox.path("home/.Trash-aside")).unwrap();

            let moved = trash_item(&sandbox, "home/a.txt");

            assert_eq!(moved, sandbox.path("home/.Trash/a.txt"));
            assert!(moved.exists());
        }

        #[test]
        fn numbers_a_taken_name() {
            let sandbox = test_sandbox();
            fs::write(sandbox.path("home/.Trash/a.txt"), "1").unwrap();
            fs::write(sandbox.path("home/.Trash/a 2.txt"), "2").unwrap();
            fs::create_dir(sandbox.path("home/.Trash/docs")).unwrap();

            assert_eq!(trash_item(&sandbox, "home/a.txt"), sandbox.path("home/.Trash/a 3.txt"));
            assert_eq!(trash_item(&sandbox, "home/docs"), sandbox.path("home/.Trash/docs 2"));
        }

        #[test]
        fn numbers_a_name_that_starts_with_a_dot() {
            let sandbox = test_sandbox();
            fs::write(sandbox.path("home/.zshrc"), "x").unwrap();
            fs::write(sandbox.path("home/.Trash/.zshrc"), "older").unwrap();

            assert_eq!(trash_item(&sandbox, "home/.zshrc"), sandbox.path("home/.Trash/.zshrc 2"));
        }

        #[test]
        fn moves_a_link_as_a_link() {
            let sandbox = test_sandbox();
            std::os::unix::fs::symlink("/etc", sandbox.path("home/out")).unwrap();

            let moved = trash_item(&sandbox, "home/out");

            assert_eq!(moved, sandbox.path("home/.Trash/out"));
            assert_eq!(fs::read_link(&moved).unwrap(), PathBuf::from("/etc"));
            assert!(PathBuf::from("/etc").exists());
        }
    }
}
