//! A file tree built in a temporary folder from a list of nodes.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

/// One node of a fixture tree, at a path relative to the tree's root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node<'a> {
    /// A folder; its parents are made as needed.
    Folder(&'a str),
    /// A file of a logical size in bytes, written as a sparse file so a big one costs no disk.
    File(&'a str, u64),
}

#[derive(Debug, thiserror::Error)]
pub enum FixtureError {
    #[error("the fixture path {path} must be relative and stay inside the root")]
    PathOutsideRoot { path: PathBuf },
    #[error("cannot create {path} in the fixture tree: {source}")]
    Create { path: PathBuf, source: std::io::Error },
    #[error("cannot read the fixture {path}: {source}")]
    Read { path: PathBuf, source: std::io::Error },
    #[error("the fixture {path} is not pairs of hexadecimal digits")]
    Hex { path: PathBuf },
}

/// A file tree in a temporary folder, removed when dropped.
#[derive(Debug)]
pub struct FixtureTree {
    folder: TempDir,
}

impl FixtureTree {
    /// Builds the nodes, in order, under a new temporary folder.
    pub fn build(nodes: &[Node<'_>]) -> Result<Self, FixtureError> {
        let folder = TempDir::new().map_err(|source| FixtureError::Create { path: PathBuf::from("<temp>"), source })?;
        for node in nodes {
            build_node(folder.path(), *node)?;
        }
        Ok(Self { folder })
    }

    /// Makes a FIFO at `relative` (inside the root) with `/usr/bin/mkfifo`, by its full path; never opens it.
    pub fn fifo(&self, relative: &str) -> Result<PathBuf, FixtureError> {
        let target = inside(self.root(), relative)?;
        let made = Command::new("/usr/bin/mkfifo").arg(&target).status();
        match made {
            Ok(status) if status.success() => Ok(target),
            Ok(status) => Err(FixtureError::Create { path: target, source: std::io::Error::other(status.to_string()) }),
            Err(source) => Err(FixtureError::Create { path: target, source }),
        }
    }

    /// Renames `from` to `to`, both relative to the root and inside it (std's rename: it replaces `to`).
    pub fn rename(&self, from: &str, to: &str) -> Result<(), FixtureError> {
        let source = inside(self.root(), from)?;
        let target = inside(self.root(), to)?;
        #[expect(clippy::disallowed_methods, reason = "tests rename inside their own fixture tree")]
        let renamed = fs::rename(&source, &target);
        renamed.map_err(|source| FixtureError::Create { path: target, source })
    }

    /// The tree's root folder.
    pub fn root(&self) -> &Path {
        self.folder.path()
    }
}

fn build_node(root: &Path, node: Node<'_>) -> Result<(), FixtureError> {
    match node {
        Node::Folder(path) => {
            let target = inside(root, path)?;
            fs::create_dir_all(&target).map_err(|source| FixtureError::Create { path: target, source })
        }
        Node::File(path, size) => {
            let target = inside(root, path)?;
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|source| FixtureError::Create { path: parent.into(), source })?;
            }
            let create = || fs::File::create(&target)?.set_len(size);
            create().map_err(|source| FixtureError::Create { path: target.clone(), source })
        }
    }
}

/// `path` joined to `root`, refused unless it is relative and made of plain names only.
pub(crate) fn inside(root: &Path, path: &str) -> Result<PathBuf, FixtureError> {
    let relative = Path::new(path);
    let plain = !path.is_empty() && relative.components().all(|component| matches!(component, Component::Normal(_)));
    if plain { Ok(root.join(relative)) } else { Err(FixtureError::PathOutsideRoot { path: relative.to_path_buf() }) }
}

#[cfg(test)]
mod tests {
    mod negative {
        use crate::{FixtureError, FixtureTree, Node};

        #[test]
        fn refuses_an_absolute_path() {
            let result = FixtureTree::build(&[Node::File("/etc/hosts", 1)]);

            assert!(matches!(result, Err(FixtureError::PathOutsideRoot { .. })));
        }

        #[test]
        fn refuses_a_path_that_climbs_out_of_the_root() {
            let result = FixtureTree::build(&[Node::Folder("a/../../outside")]);

            assert!(matches!(result, Err(FixtureError::PathOutsideRoot { .. })));
        }

        #[test]
        fn fifo_refuses_a_path_outside_the_root() {
            let tree = FixtureTree::build(&[]).unwrap();

            assert!(matches!(tree.fifo("../pipe"), Err(FixtureError::PathOutsideRoot { .. })));
            assert!(matches!(tree.fifo("/tmp/pipe"), Err(FixtureError::PathOutsideRoot { .. })));
        }

        #[test]
        fn rename_refuses_a_path_outside_the_root() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();

            assert!(matches!(tree.rename("a.txt", "../x"), Err(FixtureError::PathOutsideRoot { .. })));
            assert!(matches!(tree.rename("../x", "a.txt"), Err(FixtureError::PathOutsideRoot { .. })));
            assert!(tree.root().join("a.txt").exists());
        }

        #[test]
        fn refuses_an_empty_path() {
            let result = FixtureTree::build(&[Node::Folder("")]);

            assert!(matches!(result, Err(FixtureError::PathOutsideRoot { .. })));
        }

        #[test]
        fn reports_a_file_that_cannot_be_made() {
            let result = FixtureTree::build(&[Node::File("taken", 1), Node::File("taken/inner", 1)]);

            assert!(matches!(result, Err(FixtureError::Create { .. })));
        }

        #[test]
        fn reports_a_folder_that_cannot_be_made() {
            let result = FixtureTree::build(&[Node::File("taken", 1), Node::Folder("taken/inner")]);

            assert!(matches!(result, Err(FixtureError::Create { .. })));
        }
    }

    mod positive {
        use crate::{FixtureTree, Node};

        #[test]
        fn builds_folders_and_files_of_their_sizes() {
            let tree = FixtureTree::build(&[Node::Folder("empty"), Node::File("docs/notes/big.bin", 10 * 1024 * 1024)])
                .unwrap();

            assert!(tree.root().join("empty").is_dir());
            assert_eq!(tree.root().join("docs/notes/big.bin").metadata().unwrap().len(), 10 * 1024 * 1024);
        }

        #[test]
        fn fifo_makes_a_fifo() {
            use std::os::unix::fs::FileTypeExt;
            let tree = FixtureTree::build(&[]).unwrap();

            let path = tree.fifo("pipe").unwrap();

            assert!(std::fs::symlink_metadata(path).unwrap().file_type().is_fifo());
        }

        #[test]
        fn rename_moves_inside_the_tree() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 3), Node::Folder("docs")]).unwrap();

            tree.rename("a.txt", "docs/b.txt").unwrap();

            assert!(!tree.root().join("a.txt").exists());
            assert_eq!(tree.root().join("docs/b.txt").metadata().unwrap().len(), 3);
        }

        #[test]
        fn removes_the_tree_when_dropped() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();
            let root = tree.root().to_path_buf();

            drop(tree);

            assert!(!root.exists());
        }
    }
}
