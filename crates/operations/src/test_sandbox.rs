//! The tests' sandbox: a generated sandbox's layout in a temporary folder, its marker written by the test.

use std::fs;
use std::path::PathBuf;

use commander_core::{SANDBOX_MARKER, SandboxMarker, Timestamp};
use commander_testing::{FixtureTree, Node};

use crate::SandboxRoot;

pub(crate) struct TestSandbox {
    pub(crate) tree: FixtureTree,
    pub(crate) root: SandboxRoot,
}

/// `<tree>/sandbox` with the marker, `EXPECTED.md`, `home/`, `home/.Trash/`, `home/a.txt`, `home/docs/b.txt` and
/// `.commander-data/`, opened.
pub(crate) fn test_sandbox() -> TestSandbox {
    let tree = FixtureTree::build(&[
        Node::File("sandbox/EXPECTED.md", 0),
        Node::Folder("sandbox/home/.Trash"),
        Node::File("sandbox/home/a.txt", 1),
        Node::File("sandbox/home/docs/b.txt", 1),
        Node::Folder("sandbox/.commander-data"),
    ])
    .unwrap();
    fs::write(tree.root().join("sandbox").join(SANDBOX_MARKER), marker_text()).unwrap();
    let root = SandboxRoot::open(&tree.root().join("sandbox")).unwrap();
    TestSandbox { tree, root }
}

/// A valid marker's text.
pub(crate) fn marker_text() -> String {
    SandboxMarker::new(Timestamp::from_secs(1_700_000_000), ["demo".to_owned()]).unwrap().render()
}

impl TestSandbox {
    /// `relative` under the canonical root.
    pub(crate) fn path(&self, relative: &str) -> PathBuf {
        self.root.path().join(relative)
    }
}
