//! A plain-text report of a tree: one line per entry, in the panel's order, to compare with a golden file.

use std::fs;
use std::path::{Path, PathBuf};

use commander_core::{Entry, EntryKind, sort_for_panel};

#[derive(Debug, thiserror::Error)]
pub enum ReportError {
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: std::io::Error },
    #[error("the name of an entry of {path} is not valid UTF-8")]
    NotUtf8 { path: PathBuf },
}

/// The tree under `root`, one line per entry: `folder <path>/`, `file <path> <size>` or `link <path>`, each folder's
/// entries in the panel's order, its children right after it. Links are listed, never followed.
pub fn tree_report(root: &Path) -> Result<String, ReportError> {
    let mut lines = Vec::new();
    report_folder(root, Path::new(""), &mut lines)?;
    Ok(lines.into_iter().map(|line| line + "\n").collect())
}

fn report_folder(root: &Path, relative: &Path, lines: &mut Vec<String>) -> Result<(), ReportError> {
    for entry in read_entries(&root.join(relative))? {
        let path = relative.join(&entry.name);
        let shown = path.display();
        match entry.kind {
            EntryKind::Folder => {
                lines.push(format!("folder {shown}/"));
                report_folder(root, &path, lines)?;
            }
            EntryKind::File => lines.push(format!("file {shown} {}", entry.size)),
            EntryKind::Link => lines.push(format!("link {shown}")),
            // Only a panel adds the parent row; a folder on disk never holds one.
            EntryKind::Parent => {}
        }
    }
    Ok(())
}

fn read_entries(folder: &Path) -> Result<Vec<Entry>, ReportError> {
    let read = |source| ReportError::Read { path: folder.to_path_buf(), source };
    let mut entries = Vec::new();
    for item in fs::read_dir(folder).map_err(read)? {
        let item = item.map_err(read)?;
        let metadata = item.path().symlink_metadata().map_err(read)?;
        let name = item.file_name().into_string().map_err(|_| ReportError::NotUtf8 { path: folder.to_path_buf() })?;
        let kind = if metadata.is_symlink() {
            EntryKind::Link
        } else if metadata.is_dir() {
            EntryKind::Folder
        } else {
            EntryKind::File
        };
        let size = if kind == EntryKind::File { metadata.len() } else { 0 };
        entries.push(Entry::new(name, kind, size));
    }
    sort_for_panel(&mut entries);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::path::Path;

        use crate::{ReportError, tree_report};

        #[test]
        fn reports_a_root_that_does_not_exist() {
            let result = tree_report(Path::new("/nonexistent/commander-fixture"));

            assert!(matches!(result, Err(ReportError::Read { .. })));
        }

        #[test]
        fn lists_a_link_without_following_it() {
            let tree = crate::FixtureTree::build(&[crate::Node::File("target/inside.txt", 3)]).unwrap();
            std::os::unix::fs::symlink(tree.root().join("target"), tree.root().join("shortcut")).unwrap();

            let report = tree_report(tree.root()).unwrap();

            assert_eq!(report, "folder target/\nfile target/inside.txt 3\nlink shortcut\n");
        }
    }

    mod positive {
        use crate::{FixtureTree, Node, tree_report};

        #[test]
        fn lists_folders_first_with_their_children_after_them() {
            let tree = FixtureTree::build(&[
                Node::File("b.txt", 2),
                Node::Folder("Music"),
                Node::File("docs/a.md", 1),
                Node::File("A.txt", 5),
            ])
            .unwrap();

            let report = tree_report(tree.root()).unwrap();

            assert_eq!(report, "folder docs/\nfile docs/a.md 1\nfolder Music/\nfile A.txt 5\nfile b.txt 2\n");
        }

        #[test]
        fn reports_an_empty_tree_as_nothing() {
            let tree = FixtureTree::build(&[]).unwrap();

            assert_eq!(tree_report(tree.root()).unwrap(), "");
        }
    }
}
